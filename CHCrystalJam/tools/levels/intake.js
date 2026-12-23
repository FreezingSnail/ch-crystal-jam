'use strict';

const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { createHash } = require('node:crypto');
const { spawnSync } = require('node:child_process');
const { isDeepStrictEqual } = require('node:util');
const game = require('../../../shared/campaign/rules');

// Only load trusted repository modules. New submissions are data-only JSON.
require('../../../shared/campaign/lessons');
require('../../../shared/campaign/generated-campaign');
const baseline = [...globalThis.CorewardLessons, ...globalThis.CorewardPractice,
    ...globalThis.CorewardMedium, ...globalThis.CorewardHard];
const read = file => JSON.parse(fs.readFileSync(file, 'utf8'));
const directions = { U: 'up', D: 'down', L: 'left', R: 'right' };

const {encodeRecord, MAX_LEVELS} = require("./compact.js");
const ID_PATTERN = /^(story|bonus)-[a-z0-9-]+$/;
const PROVENANCE_KEYS = ['generator', 'recipe_version', 'solver_version', 'rules_version', 'width', 'height', 'budget'];
const ANALYSIS_KEYS = ['minimum_energy', 'route_spent', 'paid_cuts', 'free_steps', 'changed_cells', 'search_states', 'search_expansions'];
const PROOF_KEYS = ['status', 'min', 'spent', 'budget', 'states', 'expansions', 'search_cap', 'capped'];

function check(level, collection) {
    if (level && typeof level === 'object' && level.campaign_level !== undefined)
        throw Error('Late-game campaign candidates are host-only and unsupported for shared catalog/device export');
    const { name, rows, route, limit, conductive, seed, attempt } = level;
    if (!['story', 'bonus'].includes(collection)) throw Error('Invalid collection');
    if (level.mode !== undefined && ![0,1,2].includes(level.mode)) throw Error('Unsupported game mode');
    if (typeof name !== 'string' || !name.trim() || conductive !== true ||
        !Number.isInteger(limit) || limit < 1 || limit > 254)
        throw Error('Expected a name, conductive rules and energy 1..254');
    if (collection === 'bonus' && !globalThis.CorewardPractice.includes(level) &&
        (!Number.isSafeInteger(seed) || seed < 0 ||
        seed > 0xffffffff || !Number.isSafeInteger(attempt) || attempt < 0))
        throw Error('Bonus needs a generator seed and attempt');
    const w = rows?.[0]?.length;
    if (!Array.isArray(rows) || !w || w > 255 || rows.length > 255 || w * rows.length > 900 ||
        rows.some(r => typeof r !== 'string' || r.length !== w || /[^@>do+#srgatqw.]/.test(r)))
        throw Error('Invalid board dimensions or tiles');
    const cells = rows.join('');
    if (cells.split('@').length !== 2 || cells.split('>').length !== 2 || !/[srgatqw]/.test(cells))
        throw Error('Expected one rig, one exit and at least one gem');
    if (typeof route !== 'string' || !route || /[^UDLR]/.test(route))
        throw Error('Expected UDLR route');
    const state = game.create(0, 0, level);
    for (let i = 0; i < route.length; i++) {
        const dir = route[i];
        const prev = state.pos;
        if (state.won || (dir === 'L' && prev % w === 0) || (dir === 'R' && prev % w === w - 1))
            throw Error('Invalid route at step ' + (i + 1));
        game.input(state, directions[dir]);
        if (state.pos === prev) game.input(state, 'a');
        if (state.pos === prev) throw Error('Invalid route at step ' + (i + 1));
    }
    if (!state.won) throw Error('Route does not win');
    const energySpent = limit - state.left;
    const digest = createHash('sha256').update(JSON.stringify([rows, limit, conductive])).digest('hex');
    return { digest, energySpent, recordBytes: encodeRecord(level).length };
}

function replayLevel(level) {
    const { rows, route, limit } = level;
    const w = rows[0].length;
    const state = game.create(0, 0, level);
    for (let i = 0; i < route.length; i++) {
        const dir = route[i];
        const prev = state.pos;
        if (state.won || (dir === 'L' && prev % w === 0) || (dir === 'R' && prev % w === w - 1))
            throw Error('Invalid route at step ' + (i + 1));
        game.input(state, directions[dir]);
        if (state.pos === prev) game.input(state, 'a');
        if (state.pos === prev) throw Error('Invalid route at step ' + (i + 1));
    }
    if (!state.won) throw Error('Route does not win');
    const original = rows.join('');
    let changedCells = 0;
    for (let i = 0; i < original.length; i++) {
        if ('srgatqwdo+'.includes(original[i]) && state.board[i] === '.') changedCells++;
    }
    return {
        paidCuts: state.history.length,
        freeSteps: route.length - state.history.length,
        changedCells,
        energySpent: limit - state.left
    };
}

function assemble(entries, load, candidate) {
    const result = { story: [], bonus: [], packBytes: 2 };
    const ids = new Set(), slots = new Set(), layouts = new Set();
    function append({ id, slot, digest }, level) {
        if (typeof id === 'string' && id.startsWith('late-'))
            throw Error('Late-game candidates are host-only and unsupported for shared catalog/device export');
        if (level && typeof level === 'object' && level.campaign_level !== undefined)
            throw Error('Late-game campaign candidates are host-only and unsupported for shared catalog/device export');
        if (typeof id !== 'string' || !/^(story|bonus)-[a-z0-9-]+$/.test(id) || ids.has(id))
            throw Error('Invalid or duplicate ID ' + id);
        if (!Number.isInteger(slot) || slot < 0 || slot >= MAX_LEVELS || slots.has(slot))
            throw Error('Invalid or duplicate save slot ' + slot);
        const collection = id.split('-')[0];
        const stats = check(level, collection);
        if (digest !== stats.digest) throw Error('Changed gameplay for ' + id + ', allocate a fresh slot');
        const layout = level.rows.join('\n');
        if (layouts.has(layout)) throw Error('Duplicate layout ' + id);
        layouts.add(layout);
        slots.add(slot);
        ids.add(id);
        result[collection].push({ ...level, id, slot, ...stats });
        result.packBytes += stats.recordBytes;
        if (result.packBytes > 65535) throw Error('Pack exceeds 16-bit capacity');
    }
    for (const entry of entries) append(entry, load(entry));
    if (candidate) append(candidate.entry, candidate.level);
    return result;
}

function catalog(candidate, root = __dirname) {
    const entries = read(path.join(root, 'catalog.json'));
    if (baseline.length !== 42) throw Error('Unexpected baseline campaign size');
    for (let i = 0; i < 42; i++) {
        const entry = entries.find(e => e.slot === i);
        // Bonus IDs 001–004 were retired when slots 8–11 became lessons.
        const group = i < 12 ? 'story' : 'bonus';
        if (!entry || entry.id !== group + '-' + String(i < 12 ? i + 1 : i - 7).padStart(3, '0'))
            throw Error('Missing baseline level at slot ' + i);
    }
    return assemble(entries, e => {
        if (e.slot < 42) return baseline[e.slot];
        if (!/^(story|bonus)-[a-z0-9-]+$/.test(e.id)) throw Error('Invalid ID');
        return read(path.join(root, 'approved', e.id + '.json'));
    }, candidate);
}

function assertDataOnly(value, seen = new Set()) {
    if (value === null) return;
    const type = typeof value;
    if (type === 'string' || type === 'boolean' || type === 'undefined') return;
    if (type === 'number') {
        if (!Number.isFinite(value)) throw Error('Candidate contains a non-finite number');
        return;
    }
    if (type !== 'object') throw Error('Candidate must be data-only JSON');
    if (seen.has(value)) throw Error('Candidate contains circular data');
    seen.add(value);
    if (Array.isArray(value)) {
        for (const item of value) assertDataOnly(item, seen);
    } else {
        const proto = Object.getPrototypeOf(value);
        if (proto !== Object.prototype && proto !== null)
            throw Error('Candidate must be data-only JSON');
        for (const key of Object.keys(value)) assertDataOnly(value[key], seen);
    }
    seen.delete(value);
}

function parseCandidateText(text) {
    let parsed;
    try {
        parsed = JSON.parse(text);
    } catch (err) {
        throw Error('Invalid candidate JSON');
    }
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed))
        throw Error('Candidate must be a JSON object');
    assertDataOnly(parsed);
    return parsed;
}

function loadCandidateSource(id, source, root, allowStaged) {
    if (source === undefined) {
        if (!allowStaged) throw Error('Missing candidate source');
        const stagedPath = path.join(root, 'staging', id + '.json');
        let text;
        try {
            text = fs.readFileSync(stagedPath, 'utf8');
        } catch (err) {
            throw Error('No staged candidate for ' + id);
        }
        return { level: parseCandidateText(text), stagedPath };
    }
    if (typeof source === 'string') {
        let text;
        try {
            text = fs.readFileSync(source, 'utf8');
        } catch (err) {
            throw Error('Cannot read candidate file: ' + source);
        }
        return { level: parseCandidateText(text), stagedPath: null };
    }
    if (!source || typeof source !== 'object' || Array.isArray(source))
        throw Error('Candidate must be a JSON object');
    assertDataOnly(source);
    return { level: source, stagedPath: null };
}

function requireExactObject(value, keys, label) {
    if (!value || typeof value !== 'object' || Array.isArray(value))
        throw Error('Missing or invalid ' + label);
    const actual = Object.keys(value).sort();
    const expected = [...keys].sort();
    if (actual.length !== expected.length || actual.some((k, i) => k !== expected[i]))
        throw Error(label + ' has missing or unknown fields');
}

function requireInteger(value, label, min = 0) {
    if (!Number.isSafeInteger(value) || value < min)
        throw Error(label + ' must be an integer >= ' + min);
    return value;
}

function solverBinary() {
    if (process.env.COREWARD_PUZZLES_BIN) {
        const override = process.env.COREWARD_PUZZLES_BIN;
        if (!fs.existsSync(override)) throw Error('COREWARD_PUZZLES_BIN not found: ' + override);
        return override;
    }
    const bin = path.resolve(__dirname, '..', 'puzzles', 'target', 'release', 'puzzles');
    if (fs.existsSync(bin)) return bin;
    const puzzlesDir = path.resolve(__dirname, '..', 'puzzles');
    const build = spawnSync('cargo', ['build', '--locked', '--release', '--bin', 'puzzles'], {
        cwd: puzzlesDir,
        encoding: 'utf8',
        maxBuffer: 16 * 1024 * 1024
    });
    if (build.error) throw Error('Failed to run cargo build for puzzles: ' + build.error.message);
    if (build.status !== 0) throw Error('Failed to build puzzles CLI: ' + (build.stderr || build.stdout || ('exit ' + build.status)));
    if (!fs.existsSync(bin)) throw Error('puzzles binary missing after build');
    return bin;
}

function parseSolveOutput(stdout) {
    const fields = {};
    for (const raw of stdout.split(/\r?\n/)) {
        if (!raw) continue;
        const at = raw.indexOf('=');
        if (at < 0) throw Error('Unexpected solver output');
        fields[raw.slice(0, at)] = raw.slice(at + 1);
    }
    return fields;
}

function parseSolverInteger(value, label) {
    if (typeof value !== 'string' || !/^\d+$/.test(value))
        throw Error('Invalid solver ' + label);
    const number = Number(value);
    if (!Number.isSafeInteger(number)) throw Error('Invalid solver ' + label);
    return number;
}

function verifyBonusEvidence(level, stats) {
    const { rows, limit, seed, attempt, provenance, analysis, proof } = level;
    if (!Number.isSafeInteger(seed) || seed < 0 || seed > 0xffffffff)
        throw Error('Bonus needs a valid integer seed');
    if (!Number.isSafeInteger(attempt) || attempt < 1)
        throw Error('Bonus needs a positive integer attempt');

    requireExactObject(provenance, PROVENANCE_KEYS, 'provenance');
    if (provenance.generator !== 'bonus-chambers') throw Error('Unexpected generator');
    if (provenance.recipe_version !== 1) throw Error('Unexpected recipe_version');
    if (provenance.solver_version !== 3) throw Error('Unexpected solver_version');
    if (provenance.rules_version !== 1) throw Error('Unexpected rules_version');
    requireInteger(provenance.width, 'provenance.width', 1);
    requireInteger(provenance.height, 'provenance.height', 1);
    requireInteger(provenance.budget, 'provenance.budget', 1);
    if (provenance.width !== rows[0].length || provenance.height !== rows.length)
        throw Error('Provenance dimensions do not match board');
    if (provenance.budget !== limit) throw Error('Provenance budget does not match limit');

    requireExactObject(analysis, ANALYSIS_KEYS, 'analysis');
    for (const key of ANALYSIS_KEYS) requireInteger(analysis[key], 'analysis.' + key, 0);
    if (analysis.minimum_energy < 1) throw Error('analysis.minimum_energy must be positive');

    requireExactObject(proof, PROOF_KEYS, 'proof');
    if (proof.status !== 'proven_win') throw Error('Proof is not proven_win');
    if (proof.capped !== false) throw Error('Proof search was capped or invalid');
    requireInteger(proof.min, 'proof.min', 1);
    requireInteger(proof.spent, 'proof.spent', 0);
    requireInteger(proof.budget, 'proof.budget', 1);
    requireInteger(proof.states, 'proof.states', 0);
    requireInteger(proof.expansions, 'proof.expansions', 0);
    requireInteger(proof.search_cap, 'proof.search_cap', 1);
    if (proof.budget !== limit) throw Error('Proof budget does not match limit');
    if (!(proof.min === proof.spent &&
          proof.spent === analysis.minimum_energy &&
          analysis.minimum_energy === analysis.route_spent &&
          analysis.route_spent === stats.energySpent &&
          stats.energySpent === limit))
        throw Error('Proof minimum energy does not match candidate');
    if (proof.states !== analysis.search_states || proof.expansions !== analysis.search_expansions)
        throw Error('Proof search counts do not match analysis');

    const replay = replayLevel(level);
    if (replay.energySpent !== stats.energySpent) throw Error('Replay energy mismatch');
    if (analysis.paid_cuts !== replay.paidCuts) throw Error('analysis.paid_cuts mismatch');
    if (analysis.free_steps !== replay.freeSteps) throw Error('analysis.free_steps mismatch');
    if (analysis.changed_cells !== replay.changedCells) throw Error('analysis.changed_cells mismatch');

    const bin = solverBinary();

    // Reproduce the candidate with the same deterministic generator recipe.
    const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'coreward-reproduce-'));
    try {
        const generated = spawnSync(bin, [
            'bonus',
            '--seed', String(seed),
            '--width', String(provenance.width),
            '--height', String(provenance.height),
            '--budget', String(provenance.budget),
            '--attempts', String(attempt),
            '--search-cap', String(proof.search_cap),
            '--out', tmp
        ], { encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 });
        if (generated.error) throw Error('Failed to run puzzles bonus: ' + generated.error.message);
        if (generated.status !== 0)
            throw Error('puzzles bonus failed: ' + (generated.stderr || generated.stdout || ('exit ' + generated.status)));
        const expectedFile = path.join(tmp, 'bonus-' + seed + '-' + attempt + '.json');
        if (!fs.existsSync(expectedFile))
            throw Error('Generator did not produce the expected candidate file');
        let reproduced;
        try {
            reproduced = read(expectedFile);
        } catch (err) {
            throw Error('Generated candidate is invalid JSON');
        }
        for (const key of ['rows', 'route', 'limit', 'conductive', 'seed', 'attempt', 'provenance', 'analysis', 'proof']) {
            if (!isDeepStrictEqual(reproduced[key], level[key]))
                throw Error('Candidate does not match reproduced output: ' + key);
        }
    } finally {
        fs.rmSync(tmp, { recursive: true, force: true });
    }

    // Independently verify the claimed difficulty and search cost.
    const solved = spawnSync(bin, ['solve', '--limit', String(proof.search_cap)], {
        input: rows.join('\n') + '\n',
        encoding: 'utf8',
        maxBuffer: 16 * 1024 * 1024
    });
    if (solved.error) throw Error('Failed to run puzzles solve: ' + solved.error.message);
    if (solved.status !== 0)
        throw Error('puzzles solve failed: ' + (solved.stderr || solved.stdout || ('exit ' + solved.status)));
    const fields = parseSolveOutput(solved.stdout);
    if (fields.result !== 'solved')
        throw Error('Independent solver did not prove a win: ' + (fields.result || 'missing result'));
    if (parseSolverInteger(fields.minimum_energy, 'minimum_energy') !== proof.min)
        throw Error('Independent solver minimum energy mismatch');
    if (parseSolverInteger(fields.insertions, 'insertions') !== proof.states)
        throw Error('Independent solver insertions mismatch');
    if (parseSolverInteger(fields.expansions, 'expansions') !== proof.expansions)
        throw Error('Independent solver expansions mismatch');
}

function readCatalogEntries(root) {
    const entries = read(path.join(root, 'catalog.json'));
    if (!Array.isArray(entries)) throw Error('Invalid catalog');
    return entries;
}

function writeAtomic(file, data) {
    const dir = path.dirname(file);
    fs.mkdirSync(dir, { recursive: true });
    const tmp = path.join(dir, '.' + path.basename(file) + '.' + process.pid + '.' + Math.random().toString(16).slice(2) + '.tmp');
    try {
        fs.writeFileSync(tmp, data);
        fs.renameSync(tmp, file);
    } catch (err) {
        try { fs.rmSync(tmp, { force: true }); } catch (_) {}
        throw err;
    }
}

function reviewInternal(id, source, root, allowStaged) {
    if (typeof id === 'string' && id.startsWith('late-'))
        throw Error('Late-game IDs are host-only; use late-review, late-stage or late-select');
    if (typeof id !== 'string' || !ID_PATTERN.test(id))
        throw Error('Invalid level ID ' + id);
    const collection = id.split('-')[0];
    const loaded = loadCandidateSource(id, source, root, allowStaged);
    const level = loaded.level;
    const stats = check(level, collection);
    if (collection === 'bonus') verifyBonusEvidence(level, stats);

    const entries = readCatalogEntries(root);
    let maxSlot = -1;
    for (const entry of entries) {
        if (entry && Number.isInteger(entry.slot) && entry.slot > maxSlot) maxSlot = entry.slot;
    }
    const slot = maxSlot + 1;
    if (slot >= MAX_LEVELS) throw Error('Save slot overflow: ' + slot);
    const entry = { id, slot, digest: stats.digest };
    const built = catalog({ entry, level }, root);
    const review = {
        entry,
        energySpent: stats.energySpent,
        recordBytes: stats.recordBytes,
        packBytes: built.packBytes
    };
    if (collection === 'bonus') review.proof = level.proof;
    return { review, level, stagedPath: loaded.stagedPath };
}

function reviewCandidate(id, source, root = __dirname) {
    return reviewInternal(id, source, root, false).review;
}

function stageCandidate(id, source, root = __dirname) {
    const { review, level } = reviewInternal(id, source, root, false);
    const stagingDir = path.join(root, 'staging');
    fs.mkdirSync(stagingDir, { recursive: true });
    const stagedPath = path.join(stagingDir, id + '.json');
    writeAtomic(stagedPath, JSON.stringify(level, null, 2) + '\n');
    return { ...review, staged: stagedPath };
}

function selectCandidate(id, source, root = __dirname) {
    const { review, level, stagedPath } = reviewInternal(id, source, root, true);
    const approvedPath = path.join(root, 'approved', id + '.json');
    if (fs.existsSync(approvedPath))
        throw Error('Approved level already exists for ' + id);
    const catalogPath = path.join(root, 'catalog.json');
    const originalCatalog = fs.readFileSync(catalogPath);
    const entries = readCatalogEntries(root);
    const nextEntries = [...entries, review.entry];

    const approvedDir = path.dirname(approvedPath);
    fs.mkdirSync(approvedDir, { recursive: true });
    const suffix = process.pid + '.' + Math.random().toString(16).slice(2);
    const approvedTmp = path.join(approvedDir, '.' + id + '.json.' + suffix + '.tmp');
    const catalogTmp = path.join(root, '.catalog.json.' + suffix + '.tmp');
    let approvedCreated = false;
    let catalogChanged = false;
    try {
        fs.writeFileSync(approvedTmp, JSON.stringify(level, null, 2) + '\n');
        fs.writeFileSync(catalogTmp, JSON.stringify(nextEntries, null, 2) + '\n');
        fs.renameSync(approvedTmp, approvedPath);
        approvedCreated = true;
        fs.renameSync(catalogTmp, catalogPath);
        catalogChanged = true;
        catalog(null, root);
    } catch (err) {
        for (const tmp of [approvedTmp, catalogTmp]) {
            try { fs.rmSync(tmp, { force: true }); } catch (_) {}
        }
        if (approvedCreated) {
            try { fs.rmSync(approvedPath, { force: true }); } catch (_) {}
        }
        if (catalogChanged) {
            try { writeAtomic(catalogPath, originalCatalog); } catch (_) {}
        }
        throw err;
    }
    const result = {
        entry: review.entry,
        slot: review.entry.slot,
        energySpent: review.energySpent,
        recordBytes: review.recordBytes,
        packBytes: review.packBytes,
        approvedPath,
        catalogPath
    };
    if (stagedPath) result.staged = stagedPath;
    return result;
}

// ---------------------------------------------------------------------------
// Late-game host-only review path (campaign levels 43..=254).
// ---------------------------------------------------------------------------

const LATE_FORMAT = 'coreward-late-candidates';
const LATE_VERSION = 1;
const LATE_RULES_VERSION = 1;
const LATE_RECIPE_VERSION = 1;
const LATE_SOLVER_VERSION = 3;
const LATE_GENERATOR = 'late-selection';
const LATE_SOLUTIONS_FORMAT = 'coreward-late-host-solutions';
const LATE_HOST_DIR = 'host-late';
const LATE_MAX_CAP = 10000000;
const LATE_ID_PATTERN = /^late-([1-9][0-9]*)-([0-9a-f]{16})$/;
const LATE_TILE_CODES = {
    '@': 0, '>': 1, d: 2, o: 3, '+': 4, '#': 5,
    s: 6, r: 7, g: 8, a: 9, '.': 10, t: 11, q: 12, w: 13
};
const LATE_GEM_SET = new Set(['s', 'r', 'g', 'a', 't', 'q', 'w']);
const LATE_SPECIAL_SET = new Set(['t', 'q', 'w']);
const LATE_CANDIDATE_KEYS = [
    'id', 'name', 'campaign_level', 'rows', 'limit', 'conductive',
    'rules_version', 'recipe_version', 'solver_version',
    'provenance', 'analysis', 'primary', 'alternatives', 'recovery',
    'openings', 'strategy', 'status', 'limits', 'chain', 'criteria',
    'digest', 'canonical_key'
];
const LATE_PROVENANCE_KEYS = [
    'generator', 'recipe_version', 'solver_version', 'rules_version',
    'width', 'height', 'budget', 'level', 'digest'
];
const LATE_ANALYSIS_KEYS = [
    'minimum', 'primary_spend', 'proof_limit', 'proof_states',
    'proof_expansions', 'proof_reinsertions', 'proof_bound_checks',
    'proof_bound_pruned', 'strategy_status', 'recovery_status',
    'within_budget_plans', 'optimal_plans', 'winning_openings',
    'optimal_openings'
];
const LATE_PRIMARY_KEYS = ['slot', 'route', 'spend', 'optimal', 'paid_cuts'];
const LATE_ALTERNATIVE_KEYS = ['route', 'spend', 'optimal', 'paid_cuts'];
const LATE_OPENINGS_KEYS = ['winning_openings', 'optimal_openings'];
const LATE_STRATEGY_KEYS = [
    'status', 'counts_incomplete', 'counts_saturated',
    'within_budget_plans', 'optimal_plans', 'winning_openings',
    'optimal_openings', 'states', 'routes_saved'
];
const LATE_LIMITS_KEYS = [
    'proof_cap', 'strategy_cap', 'recovery_cap', 'analysis_cap', 'disabled_cap'
];
const LATE_CHAIN_KEYS = [
    'present', 'featured', 'featured_tile', 'trigger', 'trigger_tile',
    'cost_saved', 'route_step', 'linked_cost', 'linked_hits',
    'direct_cost', 'direct_hits', 'cascade_depth'
];
const LATE_CRITERIA_LABELS = new Set([
    'multiple-strategies', 'proven-recovery', 'strict-recovery', 'tight-exact'
]);

function lateBandInfo(level) {
    if (!Number.isSafeInteger(level) || level < 43 || level > 254)
        throw Error('campaign_level must be an integer 43..254');
    if (level <= 49)
        return { name: 'Expert', maxWidth: 18, maxHeight: 16, allowed: new Set('srga'), special: null, tight: true };
    if (level <= 59)
        return { name: 'Super Expert', maxWidth: 24, maxHeight: 20, allowed: new Set('srgat'), special: 't', tight: false };
    if (level <= 69)
        return { name: 'Super Expert', maxWidth: 26, maxHeight: 22, allowed: new Set('srgatq'), special: 'q', tight: false };
    if (level <= 79)
        return { name: 'Super Expert', maxWidth: 28, maxHeight: 24, allowed: new Set('srgatqw'), special: 'w', tight: false };
    return { name: 'Master', maxWidth: 30, maxHeight: 30, allowed: new Set('srgatqw'), special: 'any', tight: true };
}

function lateBandSpecialOk(level, tile) {
    if (level <= 49) return false;
    if (level <= 59) return tile === 't';
    if (level <= 69) return tile === 'q';
    if (level <= 79) return tile === 'w';
    return LATE_SPECIAL_SET.has(tile);
}

function fnv1a64(bytes) {
    let hash = 0xcbf29ce484222325n;
    const prime = 0x100000001b3n;
    const mask = 0xffffffffffffffffn;
    for (const byte of bytes) {
        hash ^= BigInt(byte);
        hash = (hash * prime) & mask;
    }
    return hash;
}

function hexBytes(bytes) {
    return Array.from(bytes, b => b.toString(16).padStart(2, '0')).join('');
}

function canonicalBoardKey(rows) {
    const width = rows[0].length;
    const height = rows.length;
    if (width < 1 || height < 1 || width > 255 || height > 255)
        throw Error('Late board dimensions must fit 1..255');
    const transforms = [[false, false], [true, false], [false, true], [true, true]];
    let best = null;
    for (const [flipH, flipV] of transforms) {
        const key = new Uint8Array(2 + width * height);
        key[0] = width;
        key[1] = height;
        let at = 2;
        for (let row = 0; row < height; row++) {
            const sourceRow = flipV ? height - 1 - row : row;
            for (let col = 0; col < width; col++) {
                const sourceCol = flipH ? width - 1 - col : col;
                const tile = rows[sourceRow][sourceCol];
                const code = LATE_TILE_CODES[tile];
                if (code === undefined) throw Error('Invalid late tile ' + JSON.stringify(tile));
                key[at++] = code;
            }
        }
        if (best === null) {
            best = key;
        } else {
            for (let i = 0; i < key.length; i++) {
                if (key[i] < best[i]) { best = key; break; }
                if (key[i] > best[i]) break;
            }
        }
    }
    return best;
}

function parseLateJsonText(text) {
    let parsed;
    try {
        parsed = JSON.parse(text);
    } catch (err) {
        throw Error('Invalid late candidate JSON');
    }
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed))
        throw Error('Late candidate input must be a JSON object');
    assertDataOnly(parsed);
    return parsed;
}

function loadLateInput(source) {
    let parsed;
    if (typeof source === 'string') {
        let text;
        try {
            text = fs.readFileSync(source, 'utf8');
        } catch (err) {
            throw Error('Cannot read late candidate file: ' + source);
        }
        parsed = parseLateJsonText(text);
    } else {
        if (!source || typeof source !== 'object' || Array.isArray(source))
            throw Error('Late candidate input must be a JSON object or file path');
        assertDataOnly(source);
        parsed = source;
    }
    const hasFormat = Object.prototype.hasOwnProperty.call(parsed, 'format');
    const hasVersion = Object.prototype.hasOwnProperty.call(parsed, 'version');
    const hasCandidates = Object.prototype.hasOwnProperty.call(parsed, 'candidates');
    if (hasFormat || hasVersion || hasCandidates) {
        if (parsed.format !== LATE_FORMAT)
            throw Error('Unsupported late bundle format ' + JSON.stringify(parsed.format) + ' (expected ' + LATE_FORMAT + ')');
        if (parsed.version !== LATE_VERSION)
            throw Error('Unsupported late review bundle version ' + JSON.stringify(parsed.version) + ' (expected ' + LATE_VERSION + ')');
        requireExactObject(parsed, ['format', 'version', 'candidates'], 'late review bundle');
        if (!Array.isArray(parsed.candidates))
            throw Error('Late review bundle candidates must be an array');
        if (parsed.candidates.length === 0)
            throw Error('Late review bundle has no candidates');
        for (const candidate of parsed.candidates) {
            if (!candidate || typeof candidate !== 'object' || Array.isArray(candidate))
                throw Error('Late review bundle candidate must be a JSON object');
            assertDataOnly(candidate);
        }
        return { kind: 'bundle', candidates: parsed.candidates };
    }
    return { kind: 'single', candidates: [parsed] };
}

function requireLateInteger(value, label, min = 0) {
    if (!Number.isSafeInteger(value) || value < min)
        throw Error(label + ' must be an integer >= ' + min);
    return value;
}

function requireLateRoute(value, label) {
    if (typeof value !== 'string' || !value || /[^UDLR]/.test(value))
        throw Error(label + ' must be a nonempty UDLR route');
    return value;
}

function lateAimOffset(letter, width) {
    if (width === 1)
        return letter === 'U' ? -1 : letter === 'D' ? 1 : 0;
    if (letter === 'U') return -width;
    if (letter === 'D') return width;
    if (letter === 'L') return -1;
    if (letter === 'R') return 1;
    return 0;
}

function lateReplaySequence(level, route, budget, label) {
    requireLateRoute(route, label);
    const width = level.rows[0].length;
    const state = game.create(0, 0, level);
    state.left = budget;
    const trace = [];
    let paidCuts = 0;
    let freeSteps = 0;
    for (let i = 0; i < route.length; i++) {
        if (state.won)
            throw Error(label + ' continues after winning at step ' + (i + 1));
        const letter = route[i];
        const prev = state.pos;
        if ((letter === 'L' && prev % width === 0) || (letter === 'R' && prev % width === width - 1))
            throw Error(label + ' invalid route at step ' + (i + 1));
        const beforeBoard = state.board.slice();
        const beforeLeft = state.left;
        game.input(state, directions[letter]);
        if (state.pos === prev) {
            game.input(state, 'a');
            if (state.pos === prev)
                throw Error(label + ' invalid route at step ' + (i + 1));
            const cleared = [];
            for (let j = 0; j < beforeBoard.length; j++) {
                if (beforeBoard[j] !== state.board[j]) cleared.push(j);
            }
            paidCuts++;
            trace.push({
                step: i, action: 'cut', letter, from: prev, to: state.pos,
                cost: beforeLeft - state.left, cleared, boardBefore: beforeBoard
            });
        } else {
            freeSteps++;
            trace.push({
                step: i, action: 'walk', letter, from: prev, to: state.pos,
                cost: 0, cleared: [], boardBefore: beforeBoard
            });
        }
    }
    return {
        state, spent: budget - state.left, paidCuts, freeSteps, trace,
        won: state.won
    };
}

function lateReplayRoute(level, route, budget, label) {
    const replay = lateReplaySequence(level, route, budget, label);
    if (!replay.won) throw Error(label + ' route does not win');
    return replay;
}

function latePreviewClone(level, board, pos, letter) {
    const width = level.rows[0].length;
    const height = level.rows.length;
    const aim = lateAimOffset(letter, width);
    const state = {
        mode: 0, level: 0, sample: level, width, height,
        board: board.slice(), pos, aim, left: 1000000, won: false,
        history: [], effects: [], falls: [], slide: null, message: ''
    };
    const target = game.next(pos, aim, width, height);
    const before = state.board.slice();
    const beforeLeft = state.left;
    game.input(state, 'a');
    const cleared = [];
    for (let i = 0; i < before.length; i++) {
        if (before[i] !== state.board[i]) cleared.push(i);
    }
    return {
        target, origin: state.pos, cost: beforeLeft - state.left,
        cleared, hits: cleared.length, state
    };
}

const LATE_PULSE_DIRS = {
    up: [-1, 0], ne: [-1, 1], right: [0, 1], se: [1, 1],
    down: [1, 0], sw: [1, -1], left: [0, -1], nw: [-1, -1]
};
const LATE_COMPASS = ['up', 'ne', 'right', 'se', 'down', 'sw', 'left', 'nw'];
const LATE_LETTER_PULSE = { U: 'up', R: 'right', D: 'down', L: 'left' };

function latePulseStep(pos, dir, width, height) {
    const delta = LATE_PULSE_DIRS[dir];
    const row = Math.floor(pos / width);
    const col = pos % width;
    const nr = row + delta[0];
    const nc = col + delta[1];
    if (nr < 0 || nr >= height || nc < 0 || nc >= width) return -1;
    return nr * width + nc;
}

function lateRotatePulse(dir, steps) {
    const index = LATE_COMPASS.indexOf(dir);
    return LATE_COMPASS[(index + steps + 8) % 8];
}

function lateLayeredPreview(board, width, height, origin, letter) {
    const affected = new Set();
    const queue = [];
    let maxGeneration = 0;
    const closedTile = t => t === 'd' || t === 'o' || t === '+' ||
        LATE_GEM_SET.has(t);
    function enqueue(cell, dir, generation) {
        if (cell < 0 || !closedTile(board[cell])) return false;
        if (affected.has(cell)) return false;
        affected.add(cell);
        if (generation > maxGeneration) maxGeneration = generation;
        queue.push({ cell, dir, generation });
        return true;
    }
    enqueue(origin, LATE_LETTER_PULSE[letter], 0);
    for (let head = 0; head < queue.length; head++) {
        const { cell, dir, generation } = queue[head];
        const tile = board[cell];
        const nextGeneration = generation + 1;
        if (tile === 's') {
            const seen = new Set([cell]);
            const group = [cell];
            for (let at = 0; at < group.length; at++) {
                const current = group[at];
                enqueue(current, dir, nextGeneration);
                for (const stepDir of ['up', 'down', 'left', 'right']) {
                    const neighbor = latePulseStep(current, stepDir, width, height);
                    if (neighbor >= 0 && board[neighbor] === 's' && !seen.has(neighbor)) {
                        seen.add(neighbor);
                        group.push(neighbor);
                    }
                }
            }
            for (const stepDir of ['up', 'right', 'down', 'left']) {
                const neighbor = latePulseStep(cell, stepDir, width, height);
                if (neighbor >= 0 && LATE_GEM_SET.has(board[neighbor]))
                    enqueue(neighbor, dir, nextGeneration);
            }
        } else if (tile === 'r') {
            const row = Math.floor(cell / width);
            const col = cell % width;
            for (let dy = -1; dy <= 1; dy++) {
                for (let dx = -1; dx <= 1; dx++) {
                    const nr = row + dy;
                    const nc = col + dx;
                    if (nr >= 0 && nr < height && nc >= 0 && nc < width)
                        enqueue(nr * width + nc, dir, nextGeneration);
                }
            }
        } else if (tile === 'g' || tile === 'a' || tile === 't' || tile === 'q' || tile === 'w') {
            let rays;
            if (tile === 'g') rays = [dir];
            else if (tile === 'a') rays = [lateRotatePulse(dir, 2)];
            else if (tile === 't') rays = [dir, lateRotatePulse(dir, -1), lateRotatePulse(dir, 1)];
            else if (tile === 'q') rays = ['ne', 'se', 'sw', 'nw'];
            else rays = [lateRotatePulse(dir, -2), lateRotatePulse(dir, 2)];
            for (const ray of rays) {
                let current = cell;
                for (;;) {
                    const neighbor = latePulseStep(current, ray, width, height);
                    if (neighbor < 0) break;
                    const neighborTile = board[neighbor];
                    if (neighborTile === '#' || neighborTile === undefined) break;
                    enqueue(neighbor, ray, nextGeneration);
                    if (neighborTile === 'a' || neighborTile === 'w') break;
                    current = neighbor;
                }
            }
        }
    }
    return { affected: [...affected].sort((a, b) => a - b), hits: affected.size, cascadeDepth: maxGeneration };
}

function verifyLateChain(level, chain, primaryReplay) {
    const width = level.rows[0].length;
    const height = level.rows.length;
    const stepIndex = chain.route_step;
    if (!Number.isSafeInteger(stepIndex) || stepIndex < 0 || stepIndex >= primaryReplay.trace.length)
        throw Error('Late chain route_step is out of range');
    const step = primaryReplay.trace[stepIndex];
    if (step.action !== 'cut')
        throw Error('Late chain route_step is not a paid cut');
    const triggerTile = step.boardBefore[step.to];
    if (!LATE_GEM_SET.has(triggerTile))
        throw Error('Late chain trigger is not a crystal');
    if (chain.trigger !== triggerTile || chain.trigger_tile !== triggerTile)
        throw Error('Late chain trigger tile mismatch');
    if (chain.featured !== chain.featured_tile || !LATE_SPECIAL_SET.has(chain.featured_tile))
        throw Error('Late chain featured tile is not a special gem');
    if (!lateBandSpecialOk(level.campaign_level, chain.featured_tile))
        throw Error('Late chain featured tile does not match band special');
    if (chain.featured_tile === triggerTile)
        throw Error('Late chain must be cross-type');
    const featuredCells = step.cleared.filter(cell =>
        cell !== step.to && step.boardBefore[cell] === chain.featured_tile);
    if (featuredCells.length === 0)
        throw Error('Late chain route_step does not clear the featured special');

    const layered = lateLayeredPreview(step.boardBefore, width, height, step.to, step.letter);
    const clearedSorted = step.cleared.slice().sort((a, b) => a - b);
    if (layered.affected.length !== clearedSorted.length ||
        layered.affected.some((v, i) => v !== clearedSorted[i]))
        throw Error('Late chain linked preview does not match route cut');
    if (chain.linked_cost !== step.cost || chain.linked_hits !== step.cleared.length)
        throw Error('Late chain linked preview cost/hits mismatch');
    if (chain.cascade_depth !== layered.cascadeDepth)
        throw Error('Late chain cascade_depth mismatch');
    if (chain.direct_cost !== game.terrain[chain.featured_tile][1])
        throw Error('Late chain direct preview cost mismatch');

    // The compact review bundle omits direct_from/direct_dir, so verify that
    // the reported direct hit count is achievable by at least one legal
    // adjacent firing position/direction on the route's pre-step state.
    let directMatched = false;
    for (const featuredCell of featuredCells) {
        for (let firing = 0; firing < level.rows.length * width && !directMatched; firing++) {
            if (firing === featuredCell) continue;
            for (const dir of ['U', 'R', 'D', 'L']) {
                const offset = lateAimOffset(dir, width);
                if (offset === 0) continue;
                if (game.next(firing, offset, width, height) !== featuredCell) continue;
                const direct = latePreviewClone(level, step.boardBefore, firing, dir);
                if (direct.target === featuredCell &&
                    direct.cost === game.terrain[chain.featured_tile][1] &&
                    direct.hits === chain.direct_hits) {
                    directMatched = true;
                    break;
                }
            }
        }
        if (directMatched) break;
    }
    if (!directMatched)
        throw Error('Late chain direct preview cost/hits mismatch');
    const expectedSaved = chain.linked_cost < chain.direct_cost
        ? chain.direct_cost - chain.linked_cost : null;
    if (!isDeepStrictEqual(chain.cost_saved, expectedSaved))
        throw Error('Late chain cost_saved mismatch');
}

function recheckLateSolver(level, analysis, minimum) {
    const bin = solverBinary();
    const solved = spawnSync(bin, ['solve', '--limit', String(analysis.proof_limit)], {
        input: level.rows.join('\n') + '\n',
        encoding: 'utf8',
        maxBuffer: 16 * 1024 * 1024
    });
    if (solved.error) throw Error('Failed to run puzzles solve: ' + solved.error.message);
    if (solved.status !== 0)
        throw Error('puzzles solve failed: ' + (solved.stderr || solved.stdout || ('exit ' + solved.status)));
    const fields = parseSolveOutput(solved.stdout);
    if (fields.result !== 'solved')
        throw Error('Independent solver did not prove a win: ' + (fields.result || 'missing result'));
    if (parseSolverInteger(fields.minimum_energy, 'minimum_energy') !== minimum)
        throw Error('Independent solver minimum energy mismatch');
    if (parseSolverInteger(fields.insertions, 'insertions') !== analysis.proof_states)
        throw Error('Independent solver insertions mismatch');
    if (parseSolverInteger(fields.expansions, 'expansions') !== analysis.proof_expansions)
        throw Error('Independent solver expansions mismatch');
    if (parseSolverInteger(fields.reinsertions, 'reinsertions') !== analysis.proof_reinsertions)
        throw Error('Independent solver reinsertions mismatch');
    if (fields.bound_checks !== undefined &&
        parseSolverInteger(fields.bound_checks, 'bound_checks') !== analysis.proof_bound_checks)
        throw Error('Independent solver bound_checks mismatch');
    if (fields.bound_pruned !== undefined &&
        parseSolverInteger(fields.bound_pruned, 'bound_pruned') !== analysis.proof_bound_pruned)
        throw Error('Independent solver bound_pruned mismatch');
}

function validateLateCandidate(level, options = {}) {
    assertDataOnly(level);
    requireExactObject(level, LATE_CANDIDATE_KEYS, 'late candidate');

    const campaignLevel = level.campaign_level;
    const band = lateBandInfo(campaignLevel);

    if (typeof level.name !== 'string' || !level.name.trim())
        throw Error('Late candidate name must be a nonempty string');
    if (level.conductive !== true)
        throw Error('Late candidate must use conductive rules');
    if (level.rules_version !== LATE_RULES_VERSION)
        throw Error('Unsupported late candidate rules_version ' + JSON.stringify(level.rules_version));
    if (level.recipe_version !== LATE_RECIPE_VERSION)
        throw Error('Unsupported late candidate recipe_version ' + JSON.stringify(level.recipe_version));
    if (level.solver_version !== LATE_SOLVER_VERSION)
        throw Error('Unsupported late candidate solver_version ' + JSON.stringify(level.solver_version));

    if (!Array.isArray(level.rows) || level.rows.length === 0 ||
        level.rows.some(r => typeof r !== 'string' || r.length === 0))
        throw Error('Late candidate rows must be nonempty strings');
    const width = level.rows[0].length;
    const height = level.rows.length;
    if (width > 255 || height > 255)
        throw Error('Late candidate dimensions exceed 255');
    if (width * height > 900)
        throw Error('Late board area exceeds 900 cells');
    if (width > band.maxWidth || height > band.maxHeight)
        throw Error('Late board ' + width + 'x' + height + ' exceeds ' + band.name +
            ' ceiling ' + band.maxWidth + 'x' + band.maxHeight);
    if (level.rows.some(r => r.length !== width || /[^@>do+#srgatqw.tqw]/.test(r)))
        throw Error('Late candidate rows must be rectangular with allowed tiles');
    const cells = level.rows.join('');
    if (cells.split('@').length !== 2 || cells.split('>').length !== 2 || !/[srgatqw]/.test(cells))
        throw Error('Late board requires one @, one > and at least one gem');
    const presentGems = new Set();
    for (const ch of cells) if (LATE_GEM_SET.has(ch)) presentGems.add(ch);
    for (const gem of presentGems) {
        if (!band.allowed.has(gem))
            throw Error('Late gem ' + gem + ' is not unlocked at campaign level ' + campaignLevel);
    }
    if (band.special === 'any') {
        if (![...presentGems].some(g => LATE_SPECIAL_SET.has(g)))
            throw Error('Master late board requires at least one special gem');
    } else if (band.special !== null && !presentGems.has(band.special)) {
        throw Error('Late board at level ' + campaignLevel + ' requires special gem ' + band.special);
    }

    const budget = level.limit;
    if (!Number.isSafeInteger(budget) || budget < 1 || budget > 254)
        throw Error('Late candidate limit must be an integer 1..254');

    const idMatch = typeof level.id === 'string' ? LATE_ID_PATTERN.exec(level.id) : null;
    if (!idMatch) throw Error('Invalid late candidate ID ' + JSON.stringify(level.id));
    if (Number(idMatch[1]) !== campaignLevel)
        throw Error('Late candidate ID level does not match campaign_level');

    const canonicalBytes = canonicalBoardKey(level.rows);
    const canonicalHex = hexBytes(canonicalBytes);
    const digestHex = fnv1a64(canonicalBytes).toString(16).padStart(16, '0');
    if (typeof level.canonical_key !== 'string' || level.canonical_key !== canonicalHex)
        throw Error('Late candidate canonical_key mismatch');
    if (typeof level.digest !== 'string' || level.digest !== digestHex)
        throw Error('Late candidate digest mismatch');
    if (idMatch[2] !== digestHex)
        throw Error('Late candidate ID digest suffix mismatch');

    const provenance = level.provenance;
    requireExactObject(provenance, LATE_PROVENANCE_KEYS, 'late provenance');
    if (provenance.generator !== LATE_GENERATOR)
        throw Error('Unexpected late provenance generator ' + JSON.stringify(provenance.generator));
    if (provenance.recipe_version !== LATE_RECIPE_VERSION ||
        provenance.solver_version !== LATE_SOLVER_VERSION ||
        provenance.rules_version !== LATE_RULES_VERSION)
        throw Error('Late provenance version mismatch');
    requireLateInteger(provenance.width, 'provenance.width', 1);
    requireLateInteger(provenance.height, 'provenance.height', 1);
    requireLateInteger(provenance.budget, 'provenance.budget', 1);
    requireLateInteger(provenance.level, 'provenance.level', 1);
    if (provenance.width !== width || provenance.height !== height ||
        provenance.budget !== budget || provenance.level !== campaignLevel ||
        provenance.digest !== digestHex)
        throw Error('Late provenance does not match candidate');

    if (level.status !== 'qualified')
        throw Error('Late candidate status must be qualified');

    const analysis = level.analysis;
    requireExactObject(analysis, LATE_ANALYSIS_KEYS, 'late analysis');
    for (const key of ['minimum', 'primary_spend', 'proof_limit', 'proof_states',
        'proof_expansions', 'proof_reinsertions', 'proof_bound_checks',
        'proof_bound_pruned', 'within_budget_plans', 'optimal_plans',
        'winning_openings', 'optimal_openings'])
        requireLateInteger(analysis[key], 'analysis.' + key, 0);
    if (analysis.minimum < 1 || analysis.primary_spend < 1)
        throw Error('Late analysis minimum/spend must be positive');
    if (analysis.proof_limit < 1)
        throw Error('Late analysis proof_limit must be positive');
    if (analysis.proof_states < 1)
        throw Error('Late analysis proof_states must be positive');
    if (analysis.proof_expansions > analysis.proof_limit ||
        analysis.proof_reinsertions > analysis.proof_limit)
        throw Error('Late proof work exceeds proof_limit');
    if (analysis.proof_states > analysis.proof_limit)
        throw Error('Late proof states exceed proof_limit');
    if (analysis.proof_bound_checks > LATE_MAX_CAP ||
        analysis.proof_bound_pruned > LATE_MAX_CAP)
        throw Error('Late proof bound counts exceed cap');
    if (analysis.proof_bound_pruned > analysis.proof_bound_checks)
        throw Error('Late proof bound_pruned exceeds bound_checks');
    if (analysis.strategy_status !== 'complete')
        throw Error('Late strategy analysis is not complete');
    if (analysis.recovery_status !== 'complete')
        throw Error('Late recovery analysis is not complete');

    const limits = level.limits;
    requireExactObject(limits, LATE_LIMITS_KEYS, 'late limits');
    for (const key of LATE_LIMITS_KEYS)
        if (!Number.isSafeInteger(limits[key]) || limits[key] < 1 || limits[key] > LATE_MAX_CAP)
            throw Error('late limits.' + key + ' must be an integer 1..' + LATE_MAX_CAP);
    if (analysis.proof_limit > limits.proof_cap)
        throw Error('Late proof_limit exceeds proof_cap');

    const primary = level.primary;
    requireExactObject(primary, LATE_PRIMARY_KEYS, 'late primary');
    requireLateInteger(primary.slot, 'primary.slot', 0);
    requireLateRoute(primary.route, 'Late primary');
    const minimum = requireLateInteger(primary.spend, 'primary.spend', 1);
    if (primary.optimal !== true)
        throw Error('Late primary route must be marked optimal');
    requireLateInteger(primary.paid_cuts, 'primary.paid_cuts', 0);
    if (analysis.minimum !== minimum || analysis.primary_spend !== minimum)
        throw Error('Late analysis minimum/primary_spend does not match primary spend');

    if (!Array.isArray(level.alternatives) || level.alternatives.length > 3)
        throw Error('Late alternatives must be an array of at most three entries');
    for (const alt of level.alternatives) {
        requireExactObject(alt, LATE_ALTERNATIVE_KEYS, 'late alternative');
        requireLateRoute(alt.route, 'Late alternative');
        requireLateInteger(alt.spend, 'alternative.spend', 1);
        requireLateInteger(alt.paid_cuts, 'alternative.paid_cuts', 0);
        if (typeof alt.optimal !== 'boolean')
            throw Error('alternative.optimal must be boolean');
        if (alt.spend < minimum || alt.spend > budget)
            throw Error('Late alternative spend is outside minimum..budget');
        if (alt.optimal !== (alt.spend === minimum))
            throw Error('Late alternative optimal flag does not match spend');
    }

    if (!Array.isArray(level.recovery))
        throw Error('Late recovery must be an array');
    for (const example of level.recovery) {
        if (!example || typeof example !== 'object' || Array.isArray(example))
            throw Error('Late recovery example must be an object');
        const allowedKeys = new Set(['decision', 'total_spend', 'route',
            'prefix_route', 'prefix_spend', 'deviation_cost', 'continuation_cost']);
        for (const key of Object.keys(example))
            if (!allowedKeys.has(key)) throw Error('Late recovery example has unknown field ' + key);
        if (!Object.prototype.hasOwnProperty.call(example, 'decision') ||
            !Object.prototype.hasOwnProperty.call(example, 'total_spend') ||
            !Object.prototype.hasOwnProperty.call(example, 'route'))
            throw Error('Late recovery example is missing required fields');
        requireLateInteger(example.decision, 'recovery.decision', 0);
        requireLateInteger(example.total_spend, 'recovery.total_spend', 1);
        requireLateRoute(example.route, 'Late recovery');
        const hasRich = ['prefix_route', 'prefix_spend', 'deviation_cost', 'continuation_cost']
            .filter(k => Object.prototype.hasOwnProperty.call(example, k));
        if (hasRich.length > 0 && hasRich.length < 4)
            throw Error('Late recovery example has partial richer evidence');
        if (hasRich.length === 4) {
            if (typeof example.prefix_route !== 'string' || /[^UDLR]/.test(example.prefix_route))
                throw Error('Late recovery prefix_route must be a UDLR route');
            requireLateInteger(example.prefix_spend, 'recovery.prefix_spend', 0);
            requireLateInteger(example.deviation_cost, 'recovery.deviation_cost', 1);
            requireLateInteger(example.continuation_cost, 'recovery.continuation_cost', 0);
        }
    }
    const seenDecisions = new Set();
    for (const example of level.recovery) {
        if (seenDecisions.has(example.decision))
            throw Error('Duplicate late recovery decision ' + example.decision);
        seenDecisions.add(example.decision);
    }

    const openings = level.openings;
    requireExactObject(openings, LATE_OPENINGS_KEYS, 'late openings');
    requireLateInteger(openings.winning_openings, 'openings.winning_openings', 0);
    requireLateInteger(openings.optimal_openings, 'openings.optimal_openings', 0);

    const strategy = level.strategy;
    requireExactObject(strategy, LATE_STRATEGY_KEYS, 'late strategy');
    if (strategy.status !== 'complete')
        throw Error('Late strategy status is not complete');
    if (strategy.counts_incomplete !== false || strategy.counts_saturated !== false)
        throw Error('Late strategy counts are incomplete or saturated');
    for (const key of ['within_budget_plans', 'optimal_plans', 'winning_openings',
        'optimal_openings', 'states', 'routes_saved'])
        requireLateInteger(strategy[key], 'strategy.' + key, 0);
    if (strategy.within_budget_plans < 1 || strategy.optimal_plans < 1)
        throw Error('Late strategy counts must include a winning optimal plan');
    if (strategy.optimal_plans > strategy.within_budget_plans)
        throw Error('Late strategy optimal_plans exceeds within_budget_plans');
    if (strategy.optimal_openings < 1 || strategy.winning_openings < strategy.optimal_openings)
        throw Error('Late strategy opening counts are inconsistent');
    if (strategy.winning_openings > strategy.within_budget_plans ||
        strategy.optimal_openings > strategy.optimal_plans)
        throw Error('Late strategy opening counts exceed plan counts');
    if (strategy.routes_saved !== 1 + level.alternatives.length ||
        strategy.routes_saved > 4)
        throw Error('Late strategy routes_saved does not match witnesses');
    if (strategy.within_budget_plans !== analysis.within_budget_plans ||
        strategy.optimal_plans !== analysis.optimal_plans ||
        strategy.winning_openings !== analysis.winning_openings ||
        strategy.optimal_openings !== analysis.optimal_openings ||
        openings.winning_openings !== strategy.winning_openings ||
        openings.optimal_openings !== strategy.optimal_openings)
        throw Error('Late strategy/analysis/opening counts disagree');

    if (!Array.isArray(level.criteria))
        throw Error('Late criteria must be an array');
    const labels = level.criteria;
    const seenLabels = new Set();
    for (const label of labels) {
        if (typeof label !== 'string' || !LATE_CRITERIA_LABELS.has(label))
            throw Error('Unknown late qualification criterion ' + JSON.stringify(label));
        if (seenLabels.has(label)) throw Error('Duplicate late qualification criterion ' + label);
        seenLabels.add(label);
    }
    const hasTight = seenLabels.has('tight-exact');
    const hasStrict = seenLabels.has('strict-recovery');
    if (hasTight && hasStrict)
        throw Error('Conflicting late qualification criteria');
    const mode = hasTight ? 'tight' : hasStrict ? 'strict' : 'standard';
    const spare = mode === 'tight' ? 0 : 1;
    if (mode === 'tight' && !band.tight)
        throw Error('Tight profile is not allowed at campaign level ' + campaignLevel);
    if (minimum > budget)
        throw Error('Late primary spend exceeds limit');
    if (budget !== minimum + spare)
        throw Error('Late budget does not match M + spare (' + minimum + '+' + spare + ' != ' + budget + ')');
    if (mode === 'strict' && level.recovery.length < 1)
        throw Error('Strict late candidate requires a proven recovery example');
    if (mode === 'standard' && level.recovery.length < 1 && strategy.within_budget_plans < 2)
        throw Error('Standard late candidate needs multiple strategies or a proven recovery');
    if (mode === 'tight' && strategy.optimal_plans < 1)
        throw Error('Tight late candidate requires an optimal plan at B=M');
    const expectedCriteria = [];
    if (strategy.within_budget_plans >= 2) expectedCriteria.push('multiple-strategies');
    if (mode === 'strict' || level.recovery.length >= 1) expectedCriteria.push('proven-recovery');
    if (mode === 'strict') expectedCriteria.push('strict-recovery');
    if (mode === 'tight') expectedCriteria.push('tight-exact');
    if (labels.length !== expectedCriteria.length ||
        labels.some((label, i) => label !== expectedCriteria[i]))
        throw Error('Late qualification criteria do not match profile/evidence');

    // Independent browser replay of every witness.
    const primaryReplay = lateReplayRoute(level, primary.route, budget, 'Late primary');
    if (primaryReplay.spent !== minimum)
        throw Error('Primary route spend does not match minimum');
    if (primaryReplay.paidCuts !== primary.paid_cuts)
        throw Error('Primary paid_cuts mismatch');
    const seenRoutes = new Set([primary.route]);
    for (const alt of level.alternatives) {
        if (seenRoutes.has(alt.route))
            throw Error('Duplicate late alternative route');
        seenRoutes.add(alt.route);
        const replay = lateReplayRoute(level, alt.route, budget, 'Late alternative');
        if (replay.spent !== alt.spend)
            throw Error('Late alternative spend mismatch');
        if (replay.paidCuts !== alt.paid_cuts)
            throw Error('Late alternative paid_cuts mismatch');
    }
    for (const example of level.recovery) {
        if (example.total_spend !== minimum + 1 || example.total_spend > budget)
            throw Error('Recovery total_spend must equal M + 1 within budget');
        const replay = lateReplayRoute(level, example.route, budget, 'Late recovery');
        if (replay.spent !== example.total_spend)
            throw Error('Late recovery route spend mismatch');
        if (Object.prototype.hasOwnProperty.call(example, 'prefix_route')) {
            if (!example.route.startsWith(example.prefix_route))
                throw Error('Late recovery route does not start with prefix_route');
            let prefixSpent = 0;
            if (example.prefix_route.length > 0) {
                const prefix = lateReplaySequence(level, example.prefix_route, budget, 'Late recovery prefix');
                prefixSpent = prefix.spent;
            }
            if (prefixSpent !== example.prefix_spend)
                throw Error('Late recovery prefix_spend mismatch');
            const deviation = replay.trace[example.prefix_route.length];
            if (!deviation || deviation.action !== 'cut' || deviation.cost !== example.deviation_cost)
                throw Error('Late recovery deviation_cost mismatch');
            if (example.total_spend !== example.prefix_spend + example.deviation_cost + example.continuation_cost)
                throw Error('Late recovery continuation_cost mismatch');
        }
    }

    // Chain evidence / late special interaction.
    if (!level.chain || typeof level.chain !== 'object' || Array.isArray(level.chain))
        throw Error('Late chain must be an object');
    if (campaignLevel <= 49) {
        requireExactObject(level.chain, ['present'], 'late chain');
        if (level.chain.present !== false)
            throw Error('Expert late candidate must not carry chain evidence');
    } else {
        requireExactObject(level.chain, LATE_CHAIN_KEYS, 'late chain');
        if (level.chain.present !== true)
            throw Error('Late candidate at level ' + campaignLevel + ' requires chain evidence');
        verifyLateChain(level, level.chain, primaryReplay);
    }

    // Independent Rust solver recheck.
    if (options.rust !== false) recheckLateSolver(level, analysis, minimum);

    return {
        candidate: level,
        id: level.id,
        campaignLevel,
        digest: digestHex,
        canonicalKey: canonicalHex,
        canonicalBytes,
        mode,
        profile: mode,
        spare,
        minimum,
        budget,
        width,
        height,
        energySpent: minimum
    };
}

function validateLateInput(source, options = {}) {
    const raw = loadLateInput(source);
    const infos = raw.candidates.map(candidate => validateLateCandidate(candidate, options));
    const ids = new Set();
    const identities = new Set();
    const layouts = new Set();
    for (const info of infos) {
        if (ids.has(info.id)) throw Error('Duplicate late candidate ID ' + info.id);
        ids.add(info.id);
        const identity = info.campaignLevel + ':' + info.digest;
        if (identities.has(identity)) throw Error('Duplicate late candidate identity ' + identity);
        identities.add(identity);
        if (layouts.has(info.canonicalKey)) throw Error('Duplicate late canonical layout ' + info.digest);
        layouts.add(info.canonicalKey);
    }
    return { kind: raw.kind, infos };
}

function lateEntryFor(info) {
    return {
        id: info.id,
        campaign_level: info.campaignLevel,
        digest: info.digest,
        canonical_key: info.canonicalKey
    };
}

function lateReviewFor(info) {
    const level = info.candidate;
    return {
        entry: lateEntryFor(info),
        id: info.id,
        campaign_level: info.campaignLevel,
        name: level.name,
        status: level.status,
        digest: info.digest,
        canonical_key: info.canonicalKey,
        width: info.width,
        height: info.height,
        limit: info.budget,
        minimum: info.minimum,
        energySpent: info.minimum,
        mode: info.mode,
        profile: info.profile,
        spare: info.spare,
        primary: level.primary,
        alternatives: level.alternatives,
        recovery: level.recovery,
        openings: level.openings,
        strategy: level.strategy,
        criteria: level.criteria,
        limits: level.limits,
        proof: {
            minimum: info.minimum,
            limit: level.analysis.proof_limit,
            states: level.analysis.proof_states,
            expansions: level.analysis.proof_expansions,
            reinsertions: level.analysis.proof_reinsertions,
            bound_checks: level.analysis.proof_bound_checks,
            bound_pruned: level.analysis.proof_bound_pruned
        }
    };
}

function pickLateInfo(infos, id) {
    if (id === undefined || id === null) {
        if (infos.length !== 1) throw Error('Multiple late candidates require an explicit ID');
        return infos[0];
    }
    const matches = infos.filter(info => info.id === id);
    if (matches.length === 0) throw Error('Late candidate ID not found: ' + id);
    if (matches.length > 1) throw Error('Duplicate late candidate ID ' + id);
    return matches[0];
}

function lateHostPaths(root) {
    const dir = path.join(root, LATE_HOST_DIR);
    return {
        dir,
        catalog: path.join(dir, 'catalog.json'),
        staging: path.join(dir, 'staging'),
        approved: path.join(dir, 'approved'),
        solutions: path.join(dir, 'solutions.json')
    };
}

function readLateCatalogEntries(root) {
    const paths = lateHostPaths(root);
    if (!fs.existsSync(paths.catalog)) return [];
    let entries;
    try {
        entries = JSON.parse(fs.readFileSync(paths.catalog, 'utf8'));
    } catch (err) {
        throw Error('Invalid host late catalog JSON');
    }
    assertDataOnly(entries);
    if (!Array.isArray(entries)) throw Error('Invalid host late catalog');
    const ids = new Set();
    const identities = new Set();
    const layouts = new Set();
    for (const entry of entries) {
        requireExactObject(entry, ['id', 'campaign_level', 'digest', 'canonical_key'], 'host late catalog entry');
        const match = typeof entry.id === 'string' ? LATE_ID_PATTERN.exec(entry.id) : null;
        if (!match) throw Error('Invalid host late catalog entry ID');
        lateBandInfo(entry.campaign_level);
        if (Number(match[1]) !== entry.campaign_level)
            throw Error('Host late catalog entry ID/level mismatch');
        if (typeof entry.digest !== 'string' || !/^[0-9a-f]{16}$/.test(entry.digest) ||
            match[2] !== entry.digest)
            throw Error('Host late catalog entry digest mismatch');
        if (typeof entry.canonical_key !== 'string' || !/^[0-9a-f]+$/.test(entry.canonical_key) ||
            entry.canonical_key.length < 6 || entry.canonical_key.length % 2 !== 0)
            throw Error('Invalid host late catalog canonical_key');
        if (ids.has(entry.id)) throw Error('Duplicate host late catalog ID ' + entry.id);
        const identity = entry.campaign_level + ':' + entry.digest;
        if (identities.has(identity)) throw Error('Duplicate host late catalog identity ' + identity);
        if (layouts.has(entry.canonical_key)) throw Error('Duplicate host late canonical layout ' + entry.digest);
        ids.add(entry.id);
        identities.add(identity);
        layouts.add(entry.canonical_key);
    }
    return entries;
}

function storedLateIdentity(file, label) {
    let raw;
    try {
        raw = parseLateJsonText(fs.readFileSync(file, 'utf8'));
    } catch (err) {
        throw Error('Invalid ' + label + ' late candidate file ' + file);
    }
    if (!raw || typeof raw !== 'object' || Array.isArray(raw) ||
        typeof raw.id !== 'string' || !LATE_ID_PATTERN.test(raw.id) ||
        !Number.isSafeInteger(raw.campaign_level) ||
        typeof raw.digest !== 'string' || typeof raw.canonical_key !== 'string')
        throw Error('Corrupt ' + label + ' late candidate file ' + file);
    return { id: raw.id, campaign_level: raw.campaign_level, digest: raw.digest, canonical_key: raw.canonical_key };
}

function assertNoLateDuplicate(info, root, options = {}) {
    const paths = lateHostPaths(root);
    const existing = [];
    for (const entry of readLateCatalogEntries(root))
        existing.push({ source: 'catalog', entry });
    if (fs.existsSync(paths.approved)) {
        for (const name of fs.readdirSync(paths.approved).sort()) {
            if (!name.endsWith('.json') || name.startsWith('.')) continue;
            existing.push({ source: 'approved', entry: storedLateIdentity(path.join(paths.approved, name), 'approved') });
        }
    }
    if (options.includeStaging !== false && fs.existsSync(paths.staging)) {
        for (const name of fs.readdirSync(paths.staging).sort()) {
            if (!name.endsWith('.json') || name.startsWith('.')) continue;
            const entry = storedLateIdentity(path.join(paths.staging, name), 'staged');
            if (options.skipStagedId && entry.id === options.skipStagedId) continue;
            existing.push({ source: 'staging', entry });
        }
    }
    for (const { source, entry } of existing) {
        if (entry.id === info.id)
            throw Error('Duplicate late candidate ID ' + info.id + ' in host ' + source);
        if (entry.campaign_level === info.campaignLevel && entry.digest === info.digest)
            throw Error('Duplicate late candidate identity ' + info.campaignLevel + ':' + info.digest + ' in host ' + source);
        if (entry.canonical_key === info.canonicalKey)
            throw Error('Duplicate late canonical layout ' + info.digest + ' in host ' + source);
    }
}

function reviewLateCandidate(source, root = __dirname) {
    const { infos } = validateLateInput(source);
    if (infos.length === 1) return lateReviewFor(infos[0]);
    return {
        format: LATE_FORMAT,
        version: LATE_VERSION,
        candidates: infos.map(lateReviewFor)
    };
}

function reviewLateCandidateById(id, source, root = __dirname) {
    const { infos } = validateLateInput(source);
    return lateReviewFor(pickLateInfo(infos, id));
}

function stageLateCandidate(id, source, root = __dirname) {
    const { infos } = validateLateInput(source);
    const info = pickLateInfo(infos, id);
    assertNoLateDuplicate(info, root);
    const stagedPath = path.join(lateHostPaths(root).staging, info.id + '.json');
    writeAtomic(stagedPath, JSON.stringify(info.candidate, null, 2) + '\n');
    return { ...lateReviewFor(info), staged: stagedPath };
}

function selectLateCandidate(id, source, root = __dirname) {
    const paths = lateHostPaths(root);
    let loadedSource = source;
    let stagedPath = null;
    if (loadedSource === undefined) {
        if (!id) throw Error('Missing late candidate ID');
        stagedPath = path.join(paths.staging, id + '.json');
        if (!fs.existsSync(stagedPath))
            throw Error('No staged late candidate for ' + id);
        loadedSource = stagedPath;
    }
    const { infos } = validateLateInput(loadedSource);
    const info = pickLateInfo(infos, id);
    assertNoLateDuplicate(info, root, { skipStagedId: info.id });
    const entry = lateEntryFor(info);
    const approvedPath = path.join(paths.approved, info.id + '.json');
    const catalogPath = paths.catalog;
    const originalCatalog = fs.existsSync(catalogPath) ? fs.readFileSync(catalogPath) : null;
    const entries = readLateCatalogEntries(root);
    const nextEntries = [...entries, entry];
    const approvedDir = paths.approved;
    fs.mkdirSync(approvedDir, { recursive: true });
    const suffix = process.pid + '.' + Math.random().toString(16).slice(2);
    const approvedTmp = path.join(approvedDir, '.' + info.id + '.json.' + suffix + '.tmp');
    const catalogTmp = path.join(paths.dir, '.catalog.json.' + suffix + '.tmp');
    let approvedCreated = false;
    let catalogChanged = false;
    try {
        fs.writeFileSync(approvedTmp, JSON.stringify(info.candidate, null, 2) + '\n');
        fs.writeFileSync(catalogTmp, JSON.stringify(nextEntries, null, 2) + '\n');
        fs.renameSync(approvedTmp, approvedPath);
        approvedCreated = true;
        fs.renameSync(catalogTmp, catalogPath);
        catalogChanged = true;
        readLateCatalogEntries(root);
    } catch (err) {
        for (const tmp of [approvedTmp, catalogTmp]) {
            try { fs.rmSync(tmp, { force: true }); } catch (_) {}
        }
        if (approvedCreated) {
            try { fs.rmSync(approvedPath, { force: true }); } catch (_) {}
        }
        if (catalogChanged) {
            try {
                if (originalCatalog === null) fs.rmSync(catalogPath, { force: true });
                else writeAtomic(catalogPath, originalCatalog);
            } catch (_) {}
        }
        throw err;
    }
    const result = {
        entry,
        id: info.id,
        campaign_level: info.campaignLevel,
        digest: info.digest,
        canonical_key: info.canonicalKey,
        mode: info.mode,
        profile: info.profile,
        spare: info.spare,
        minimum: info.minimum,
        limit: info.budget,
        energySpent: info.minimum,
        approvedPath,
        catalogPath
    };
    if (stagedPath) result.staged = stagedPath;
    return result;
}

function lateCatalog(root = __dirname) {
    const paths = lateHostPaths(root);
    const entries = readLateCatalogEntries(root);
    const infos = entries.map(entry => {
        const file = path.join(paths.approved, entry.id + '.json');
        if (!fs.existsSync(file))
            throw Error('Missing approved host late candidate ' + entry.id);
        const info = validateLateCandidate(loadLateInput(file).candidates[0]);
        const actual = lateEntryFor(info);
        if (actual.id !== entry.id || actual.campaign_level !== entry.campaign_level ||
            actual.digest !== entry.digest || actual.canonical_key !== entry.canonical_key)
            throw Error('Host late catalog entry does not match approved candidate ' + entry.id);
        return info;
    });
    return {
        format: 'coreward-late-host-catalog',
        version: LATE_VERSION,
        entries,
        candidates: infos.map(info => info.candidate)
    };
}

function lateSolutions(root = __dirname) {
    const paths = lateHostPaths(root);
    const entries = readLateCatalogEntries(root);
    const infos = entries.map(entry => {
        const file = path.join(paths.approved, entry.id + '.json');
        if (!fs.existsSync(file))
            throw Error('Missing approved host late candidate ' + entry.id);
        const info = validateLateCandidate(loadLateInput(file).candidates[0]);
        const actual = lateEntryFor(info);
        if (actual.id !== entry.id || actual.campaign_level !== entry.campaign_level ||
            actual.digest !== entry.digest || actual.canonical_key !== entry.canonical_key)
            throw Error('Host late catalog entry does not match approved candidate ' + entry.id);
        return info;
    });
    infos.sort((a, b) => a.campaignLevel - b.campaignLevel ||
        (a.digest < b.digest ? -1 : a.digest > b.digest ? 1 : 0) ||
        (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
    const solutions = {};
    for (const info of infos) {
        const level = info.candidate;
        solutions[info.id] = {
            id: info.id,
            campaign_level: info.campaignLevel,
            digest: info.digest,
            canonical_key: info.canonicalKey,
            name: level.name,
            status: level.status,
            mode: info.mode,
            profile: info.profile,
            spare: info.spare,
            minimum: info.minimum,
            budget: info.budget,
            limit: level.limit,
            width: info.width,
            height: info.height,
            rows: level.rows,
            conductive: level.conductive,
            rules_version: level.rules_version,
            recipe_version: level.recipe_version,
            solver_version: level.solver_version,
            provenance: level.provenance,
            analysis: level.analysis,
            primary: level.primary,
            alternatives: level.alternatives,
            recovery: level.recovery,
            openings: level.openings,
            strategy: level.strategy,
            limits: level.limits,
            criteria: level.criteria,
            chain: level.chain
        };
    }
    const payload = {
        format: LATE_SOLUTIONS_FORMAT,
        version: LATE_VERSION,
        recipe: LATE_GENERATOR,
        recipe_version: LATE_RECIPE_VERSION,
        rules_version: LATE_RULES_VERSION,
        solver_version: LATE_SOLVER_VERSION,
        solutions
    };
    writeAtomic(paths.solutions, JSON.stringify(payload, null, 2) + '\n');
    return {
        destination: paths.solutions,
        count: infos.length,
        format: LATE_SOLUTIONS_FORMAT,
        version: LATE_VERSION
    };
}

const USAGE = 'Usage: node intake.js build | solutions | review <story-id|bonus-id> <file.json> | stage <story-id|bonus-id> <file.json> | select <story-id|bonus-id> [file.json] | late-review <file.json> [--id ID] | late-stage <id> <file.json> | late-select <id> [file.json] | late-solutions | late-catalog [--root DIR]';

function parseCliArgs(argv) {
    let root = process.env.COREWARD_INTAKE_ROOT || __dirname;
    let id = null;
    const positional = [];
    for (let i = 0; i < argv.length; i++) {
        const arg = argv[i];
        if (arg === '--root') {
            if (i + 1 >= argv.length) throw Error('--root requires a directory');
            root = argv[++i];
        } else if (arg.startsWith('--root=')) {
            root = arg.slice('--root='.length);
            if (!root) throw Error('--root requires a directory');
        } else if (arg === '--id') {
            if (i + 1 >= argv.length) throw Error('--id requires a value');
            id = argv[++i];
        } else if (arg.startsWith('--id=')) {
            id = arg.slice('--id='.length);
            if (!id) throw Error('--id requires a value');
        } else if (arg.startsWith('-')) {
            throw Error('Unknown option ' + arg);
        } else {
            positional.push(arg);
        }
    }
    return { root, id, positional };
}

function isLateId(value) {
    return typeof value === 'string' && /^late-[0-9]+-[0-9a-f]{16}$/.test(value);
}

if (require.main === module) {
    try {
        const { root, id: optionId, positional } = parseCliArgs(process.argv.slice(2));
        const [command] = positional;
        let output;
        if (command === 'build' && positional.length === 1) {
            output = catalog(null, root);
        } else if (command === 'solutions' && positional.length === 1) {
            const { story, bonus } = catalog(null, root);
            const rows = [...story, ...bonus].sort((a, b) => a.slot - b.slot)
                .map(({ slot, route }) => JSON.stringify({ slot, route }));
            const destination = path.join(root, 'solutions.json');
            writeAtomic(destination, '[\n  ' + rows.join(',\n  ') + '\n]\n');
            output = { destination, count: rows.length };
        } else if (command === 'review' && positional.length === 3) {
            output = reviewCandidate(positional[1], positional[2], root);
        } else if (command === 'stage' && positional.length === 3) {
            output = stageCandidate(positional[1], positional[2], root);
        } else if (command === 'select' && positional.length >= 2 && positional.length <= 3) {
            output = selectCandidate(positional[1], positional[2], root);
        } else if (command === 'late-review') {
            if (positional.length === 3) {
                output = reviewLateCandidateById(positional[1], positional[2], root);
            } else if (positional.length === 2) {
                const arg = positional[1];
                if (optionId) {
                    output = reviewLateCandidateById(optionId, arg, root);
                } else if (isLateId(arg) && !fs.existsSync(arg)) {
                    const stagedPath = path.join(lateHostPaths(root).staging, arg + '.json');
                    output = reviewLateCandidateById(arg, stagedPath, root);
                } else {
                    output = reviewLateCandidate(arg, root);
                }
            } else {
                throw Error(USAGE);
            }
        } else if (command === 'late-stage') {
            if (positional.length === 3) {
                output = stageLateCandidate(positional[1], positional[2], root);
            } else if (positional.length === 2) {
                output = stageLateCandidate(optionId || undefined, positional[1], root);
            } else {
                throw Error(USAGE);
            }
        } else if (command === 'late-select' && positional.length >= 2 && positional.length <= 3) {
            output = selectLateCandidate(positional[1], positional[2], root);
        } else if (command === 'late-solutions' && positional.length === 1) {
            output = lateSolutions(root);
        } else if (command === 'late-catalog' && positional.length === 1) {
            output = lateCatalog(root);
        } else {
            throw Error(USAGE);
        }
        console.log(JSON.stringify(output, null, 2));
    } catch (err) {
        console.error(err.message);
        process.exitCode = 1;
    }
}
module.exports = {
    check,
    assemble,
    catalog,
    baseline,
    reviewCandidate,
    stageCandidate,
    selectCandidate,
    review: reviewCandidate,
    stage: stageCandidate,
    select: selectCandidate,
    reviewLateCandidate,
    reviewLateCandidateById,
    stageLateCandidate,
    selectLateCandidate,
    lateCatalog,
    lateSolutions,
    validateLateCandidate
};

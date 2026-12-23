'use strict';
const { test } = require('node:test');
const assert = require('node:assert/strict');
const { catalog, baseline, check, assemble, reviewCandidate, stageCandidate, selectCandidate, review, stage, select, reviewLateCandidate, reviewLateCandidateById, stageLateCandidate, selectLateCandidate, lateCatalog, lateSolutions, validateLateCandidate: validateLate } = require('./intake');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { spawnSync, execFileSync } = require('node:child_process');
const initial = require('./catalog.json').filter(e => e.slot < 42).sort((a,b) => a.slot - b.slot);
const intakePath = path.join(__dirname, 'intake.js');

function solverBinary() {
    if (process.env.COREWARD_PUZZLES_BIN) return process.env.COREWARD_PUZZLES_BIN;
    const bin = path.resolve(__dirname, '..', 'puzzles', 'target', 'release', 'puzzles');
    if (fs.existsSync(bin)) return bin;
    const built = spawnSync('cargo', ['build', '--locked', '--release', '--bin', 'puzzles'], {
        cwd: path.resolve(__dirname, '..', 'puzzles'),
        encoding: 'utf8'
    });
    assert.equal(built.status, 0, built.stderr || built.stdout);
    return bin;
}

function generateRealCandidate(t) {
    const out = fs.mkdtempSync(path.join(os.tmpdir(), 'coreward-real-'));
    t.after(() => fs.rmSync(out, { recursive: true, force: true }));
    const result = spawnSync(solverBinary(), [
        'bonus', '--seed', '42', '--width', '30', '--height', '30',
        '--budget', '12', '--attempts', '4', '--search-cap', '60000', '--out', out
    ], { encoding: 'utf8' });
    assert.equal(result.status, 0, result.stderr || result.stdout);
    const file = path.join(out, 'bonus-42-1.json');
    assert.ok(fs.existsSync(file));
    return { file, level: JSON.parse(fs.readFileSync(file, 'utf8')) };
}

function catalogRoot(t) {
    const root = fs.mkdtempSync(path.join(os.tmpdir(), 'coreward-root-'));
    t.after(() => fs.rmSync(root, { recursive: true, force: true }));
    fs.writeFileSync(path.join(root, 'catalog.json'), JSON.stringify(initial));
    return root;
}

function snapshotDir(dir) {
    if (!fs.existsSync(dir)) return null;
    const out = {};
    for (const name of fs.readdirSync(dir).sort()) {
        const full = path.join(dir, name);
        const stat = fs.statSync(full);
        out[name] = stat.isDirectory() ? snapshotDir(full) : fs.readFileSync(full).toString('hex');
    }
    return out;
}

function snapshotRoot(root) {
    return {
        catalog: fs.existsSync(path.join(root, 'catalog.json'))
            ? fs.readFileSync(path.join(root, 'catalog.json')).toString('hex') : null,
        approved: snapshotDir(path.join(root, 'approved')),
        staging: snapshotDir(path.join(root, 'staging'))
    };
}

function clone(value) {
    return JSON.parse(JSON.stringify(value));
}

function fixture(t) {
    const root = fs.mkdtempSync(path.join(os.tmpdir(), 'coreward-intake-'));
    t.after(() => fs.rmSync(root, { recursive: true, force: true }));
    fs.writeFileSync(path.join(root, 'catalog.json'), JSON.stringify(initial));
    return candidate => catalog(candidate, root);
}
const level = { name: 'Test mine', conductive: true, limit: 1, rows: ['@s>'], route: 'RR', seed: 11, attempt: 1 };
const entry = { id: 'bonus-test', slot: 42, digest: check(level, 'bonus').digest };

test('both collections retain the device order and cost', t => {
    const catalog = fixture(t);
    const a = catalog();
    assert.deepEqual(a, catalog());
    assert.deepEqual([a.story.length, a.bonus.length, a.packBytes], [12,30,1150]);
    for (const [i, l] of [...a.story, ...a.bonus].entries()) {
        assert.equal(l.slot, i);
        assert.deepEqual(l.rows, baseline[i].rows);
    }
});

test('previewing either source leaves published levels unchanged', t => {
    const catalog = fixture(t);
    const before = catalog();
    const bonus = catalog({entry, level});
    assert.equal(bonus.bonus.at(-1).energySpent, 1);
    assert.equal(bonus.packBytes, before.packBytes + 9);
    const story = catalog({entry: {...entry, id:'story-test'}, level:{...level, seed:undefined}});
    assert.equal(story.story.at(-1).slot, 42);
    assert.equal(story.bonus[0].slot, 12);
    assert.deepEqual(catalog(), before);
});

test('reject collisions and incompatible edits', t => {
    const catalog = fixture(t);
    for (const edit of [{slot:0}, {slot:250}, {id:'story-001'}, {digest:'stale'}, {id:'../file'}])
        assert.throws(() => catalog({entry:{...entry, ...edit}, level}));
    assert.throws(() => assemble([entry,{...entry,id:'story-copy',slot:43}], () => level), /Duplicate layout/);
    assert.throws(() => assemble([entry], () => ({...level,limit:2})), /Changed gameplay/);
});

test('reject malformed records, invalid actions and losing routes', () => {
    for (const edit of [{limit:255},{limit:0},{conductive:false},{mode:3},{seed:null},{route:'R'},
        {route:'RRR'},{route:'X'},{route:'LRR'},{rows:['@e>']},{rows:['@@s>']},{rows:['@s>','.']},
        {rows:['@#s>']},{rows:['@os>'],route:'RRR'},{rows:['@s>', ...Array(255).fill('...')]}])
        assert.throws(() => check({...level,...edit}, 'bonus'));
});

test('accepts narrow boards and rejects horizontal boundary routes', () => {
    const narrow1 = {...level, rows:['@','.','s','>'], route:'DDD'};
    assert.equal(check(narrow1,'story').energySpent, 1);
    assert.throws(() => check({...narrow1, route:'LDDD'}, 'story'), /Invalid route at step 1/);
    assert.throws(() => check({...narrow1, route:'RDDD'}, 'story'), /Invalid route at step 1/);
    const narrow2 = {...level, rows:['@.','s>'], route:'DR'};
    assert.equal(check(narrow2,'story').energySpent, 1);
    assert.throws(() => check({...narrow2, route:'LDR'}, 'story'), /Invalid route at step 1/);
    assert.throws(() => check({...level, rows:['@s','.>'], route:'RR'}, 'story'), /Invalid route at step 2/);
});

test('replay a full-size rectangular input and reject overflow', () => {
    const rows = ['@s>' + '#'.repeat(27), ...Array(29).fill('#'.repeat(30))];
    assert.equal(check({...level,rows},'story').energySpent, 1);
    assert.throws(() => check({...level,rows:[...rows,rows[1]]},'story'));
});

test('the current selection builds and unlisted candidates stay out', t => {
    assert.ok(catalog().story.length >= 12);
    const root = fs.mkdtempSync(path.join(os.tmpdir(), 'coreward-approved-'));
    t.after(() => fs.rmSync(root, { recursive:true, force:true }));
    fs.mkdirSync(path.join(root,'approved'));
    fs.writeFileSync(path.join(root,'approved',entry.id+'.json'), JSON.stringify(level));
    const write = entries => fs.writeFileSync(path.join(root,'catalog.json'), JSON.stringify(entries));
    write(initial);
    assert.equal(catalog(null,root).bonus.length,30);
    write([entry, ...initial]);
    const published = catalog(null,root);
    assert.equal(published.bonus[0].slot,42);
    assert.equal(published.bonus[1].slot,12);
});

test('stage, review and select a real generated bonus candidate in isolation', t => {
    const { level: generated, file } = generateRealCandidate(t);
    const root = catalogRoot(t);
    const id = 'bonus-seed42';
    const originalCatalog = fs.readFileSync(path.join(root, 'catalog.json'), 'utf8');

    const staged = stageCandidate(id, generated, root);
    assert.equal(staged.entry.id, id);
    assert.equal(staged.entry.slot, 42);
    assert.equal(staged.energySpent, 12);
    assert.equal(staged.recordBytes, check(generated, 'bonus').recordBytes);
    assert.ok(staged.packBytes > 1183);
    assert.ok(fs.existsSync(staged.staged));
    assert.equal(fs.readFileSync(path.join(root, 'catalog.json'), 'utf8'), originalCatalog);
    assert.equal(fs.existsSync(path.join(root, 'approved')), false);

    const reviewed = reviewCandidate(id, staged.staged, root);
    assert.deepEqual(reviewed.entry, staged.entry);
    assert.equal(reviewed.energySpent, 12);
    assert.equal(reviewed.packBytes, staged.packBytes);
    assert.equal(reviewed.proof.status, 'proven_win');
    assert.equal(fs.readFileSync(path.join(root, 'catalog.json'), 'utf8'), originalCatalog);
    assert.equal(fs.existsSync(path.join(root, 'approved')), false);

    const before = catalog(null, root);
    assert.equal(before.bonus.length, 30);
    assert.ok(!before.bonus.some(l => l.id === id));
    const cliBuilt = JSON.parse(execFileSync(process.execPath, [intakePath, 'build', '--root', root], { encoding: 'utf8' }));
    assert.equal(cliBuilt.bonus.length, 30);
    assert.ok(!cliBuilt.bonus.some(l => l.id === id));

    const selected = selectCandidate(id, file, root);
    assert.deepEqual(selected.entry, staged.entry);
    assert.equal(selected.slot, 42);
    assert.equal(selected.energySpent, 12);
    assert.equal(selected.packBytes, reviewed.packBytes);
    assert.ok(fs.existsSync(path.join(root, 'approved', id + '.json')));
    const entries = JSON.parse(fs.readFileSync(path.join(root, 'catalog.json'), 'utf8'));
    assert.equal(entries.length, 43);
    assert.deepEqual(entries.find(e => e.id === id), selected.entry);
    const published = catalog(null, root);
    assert.equal(published.bonus.length, 31);
    const added = published.bonus.find(l => l.id === id);
    assert.equal(added.slot, 42);
    assert.equal(added.energySpent, 12);
    assert.deepEqual(added.rows, generated.rows);

    const accepted = snapshotRoot(root);
    assert.throws(() => selectCandidate(id, file, root));
    assert.deepEqual(snapshotRoot(root), accepted);
    assert.throws(() => selectCandidate('bonus-copy', { ...generated, name: 'Copy name' }, root), /Duplicate layout/i);
    assert.deepEqual(snapshotRoot(root), accepted);
});

test('authored story stages, reviews and selects with a hand-written witness', t => {
    const root = catalogRoot(t);
    const id = 'story-witness';
    const authored = { name: 'Witness chamber', rows: ['@s>'], limit: 1, conductive: true, route: 'RR' };

    const reviewed = reviewCandidate(id, authored, root);
    assert.equal(reviewed.entry.slot, 42);
    assert.equal(reviewed.energySpent, 1);
    assert.equal(reviewed.proof, undefined);
    assert.equal(fs.existsSync(path.join(root, 'staging')), false);

    const staged = stageCandidate(id, authored, root);
    assert.deepEqual(staged.entry, reviewed.entry);
    assert.ok(fs.existsSync(staged.staged));
    assert.equal(fs.existsSync(path.join(root, 'approved')), false);

    const selected = selectCandidate(id, undefined, root);
    assert.equal(selected.entry.slot, 42);
    assert.equal(selected.staged, path.join(root, 'staging', id + '.json'));
    assert.ok(fs.existsSync(path.join(root, 'approved', id + '.json')));
    const stored = JSON.parse(fs.readFileSync(path.join(root, 'approved', id + '.json'), 'utf8'));
    assert.equal(stored.route, 'RR');
    assert.equal(stored.provenance, undefined);
    assert.equal(stored.proof, undefined);
    const published = catalog(null, root);
    assert.equal(published.story.length, 13);
    const story = published.story.find(l => l.id === id);
    assert.equal(story.slot, 42);
    assert.equal(story.energySpent, 1);
    assert.equal(story.route, 'RR');
});

test('reject stale, mismatched, invalid and incomplete candidates without changing accepted state', t => {
    const { level: generated } = generateRealCandidate(t);
    const root = catalogRoot(t);
    fs.mkdirSync(path.join(root, 'approved'));
    fs.writeFileSync(path.join(root, 'approved', 'unlisted.json'), '{"sentinel":true}\n');
    const badId = 'bonus-reject';
    const before = snapshotRoot(root);

    const mutate = edit => {
        const copy = clone(generated);
        edit(copy);
        return copy;
    };
    const mutations = [
        ['proof.min', mutate(c => { c.proof.min += 1; })],
        ['proof.spent', mutate(c => { c.proof.spent -= 1; })],
        ['proof.status', mutate(c => { c.proof.status = 'limit'; })],
        ['proof.capped', mutate(c => { c.proof.capped = true; })],
        ['no provenance', mutate(c => { delete c.provenance; })],
        ['no proof', mutate(c => { delete c.proof; })],
        ['no analysis', mutate(c => { delete c.analysis; })],
        ['wrong generator', mutate(c => { c.provenance.generator = 'other'; })],
        ['wrong recipe_version', mutate(c => { c.provenance.recipe_version = 2; })],
        ['wrong solver_version', mutate(c => { c.provenance.solver_version = 2; })],
        ['wrong rules_version', mutate(c => { c.provenance.rules_version = 2; })],
        ['seed mismatch', mutate(c => { c.seed = 43; })],
        ['attempt mismatch', mutate(c => { c.attempt = 2; })],
        ['provenance budget mismatch', mutate(c => { c.provenance.budget += 1; })],
        ['limit budget mismatch', mutate(c => { c.limit += 1; })],
        ['rows altered', mutate(c => { c.rows[2] = '.' + c.rows[2].slice(1); })],
        ['route invalid', mutate(c => { c.route = 'X'; })],
        ['route non-winning', mutate(c => { c.route = c.route.slice(0, -1); })],
        ['analysis paid_cuts', mutate(c => { c.analysis.paid_cuts += 1; })],
        ['analysis free_steps', mutate(c => { c.analysis.free_steps += 1; })],
        ['analysis changed_cells', mutate(c => { c.analysis.changed_cells += 1; })],
        ['analysis search_states', mutate(c => { c.analysis.search_states += 1; })],
        ['proof search_cap type', mutate(c => { c.proof.search_cap = '60000'; })],
        ['unknown proof field', mutate(c => { c.proof.extra = 1; })],
        ['missing analysis field', mutate(c => { delete c.analysis.free_steps; })],
        ['missing name', mutate(c => { delete c.name; })],
        ['missing rows', mutate(c => { delete c.rows; })],
        ['missing route', mutate(c => { delete c.route; })]
    ];

    const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'coreward-bad-'));
    t.after(() => fs.rmSync(tmp, { recursive: true, force: true }));
    const badJson = path.join(tmp, 'invalid.json');
    const arrayJson = path.join(tmp, 'array.json');
    const codeFile = path.join(tmp, 'candidate.js');
    fs.writeFileSync(badJson, '{ not json');
    fs.writeFileSync(arrayJson, JSON.stringify([generated]));
    fs.writeFileSync(codeFile, 'module.exports = ' + JSON.stringify(generated) + ';');
    const badSources = [
        ['invalid JSON', badJson],
        ['array file', arrayJson],
        ['code file', codeFile],
        ['array object', [generated]],
        ['null object', null],
        ['missing fields object', { name: 'Only a name' }]
    ];

    for (const [label, candidate] of [...mutations, ...badSources]) {
        assert.throws(() => reviewCandidate(badId, candidate, root), undefined, label + ' review');
        assert.deepEqual(snapshotRoot(root), before, label + ' review changed state');
        assert.throws(() => selectCandidate(badId, candidate, root), undefined, label + ' select');
        assert.deepEqual(snapshotRoot(root), before, label + ' select changed state');
        assert.throws(() => stageCandidate(badId, candidate, root), undefined, label + ' stage');
        assert.deepEqual(snapshotRoot(root), before, label + ' stage changed state');
        assert.equal(fs.existsSync(path.join(root, 'staging', badId + '.json')), false, label + ' left staging file');
    }
});

test('slot exhaustion and direct collisions reject without changing accepted state', t => {
    const root = catalogRoot(t);
    const entries = [...initial];
    fs.mkdirSync(path.join(root, 'approved'));
    for (let slot = 42; slot < 250; slot++) {
        const i = slot - 42;
        const rows = ['@s' + '.'.repeat(i) + '>'];
        const slotLevel = { name: 'Slot ' + slot, rows, route: 'R'.repeat(i + 2), limit: 1, conductive: true };
        const id = 'story-slot' + slot;
        const digest = check(slotLevel, 'story').digest;
        entries.push({ id, slot, digest });
        fs.writeFileSync(path.join(root, 'approved', id + '.json'), JSON.stringify(slotLevel));
    }
    fs.writeFileSync(path.join(root, 'catalog.json'), JSON.stringify(entries));
    const full = catalog(null, root);
    assert.equal(full.story.length, 220);
    const before = snapshotRoot(root);

    const overflow = { name: 'One more', rows: ['@s' + '.'.repeat(208) + '>'], route: 'R'.repeat(210), limit: 1, conductive: true };
    assert.throws(() => reviewCandidate('story-next', overflow, root), /overflow|slot/i);
    assert.throws(() => stageCandidate('story-next', overflow, root), /overflow|slot/i);
    assert.throws(() => selectCandidate('story-next', overflow, root), /overflow|slot/i);
    assert.deepEqual(snapshotRoot(root), before);

    const existing = JSON.parse(fs.readFileSync(path.join(root, 'approved', 'story-slot42.json'), 'utf8'));
    assert.throws(() => reviewCandidate('story-slot42', existing, root), /overflow|slot/i);
    assert.throws(() => selectCandidate('story-slot42', existing, root), /overflow|slot/i);
    assert.throws(() => selectCandidate('story-copy42', existing, root), /overflow|slot/i);
    assert.deepEqual(snapshotRoot(root), before);

    const last = full.story.find(l => l.id === 'story-slot249');
    assert.throws(() => catalog({ entry: { ...last, slot: 250 }, level: existing }, root));
    assert.throws(() => assemble([{ id: 'story-dup', slot: 42, digest: check(existing, 'story').digest },
        { id: 'story-dup', slot: 43, digest: check(existing, 'story').digest }], () => existing), /duplicate/i);
    assert.deepEqual(snapshotRoot(root), before);

    const dupRoot = catalogRoot(t);
    const dupLevel = { name: 'Dup base', rows: ['@s>'], route: 'RR', limit: 1, conductive: true };
    const dupId = 'story-dupbase';
    const dupEntry = { id: dupId, slot: 42, digest: check(dupLevel, 'story').digest };
    fs.mkdirSync(path.join(dupRoot, 'approved'));
    fs.writeFileSync(path.join(dupRoot, 'approved', dupId + '.json'), JSON.stringify(dupLevel));
    fs.writeFileSync(path.join(dupRoot, 'catalog.json'), JSON.stringify([...initial, dupEntry]));
    const dupBefore = snapshotRoot(dupRoot);
    assert.throws(() => reviewCandidate(dupId, dupLevel, dupRoot), /duplicate/i);
    assert.throws(() => selectCandidate(dupId, dupLevel, dupRoot), /duplicate/i);
    assert.throws(() => selectCandidate('story-dupcopy', dupLevel, dupRoot), /Duplicate layout/i);
    assert.deepEqual(snapshotRoot(dupRoot), dupBefore);
});

test('unlisted approved and staged levels never publish automatically', t => {
    const root = catalogRoot(t);
    const unlistedId = 'story-unlisted';
    const unlisted = { name: 'Unlisted chamber', rows: ['@s>'], route: 'RR', limit: 1, conductive: true };
    fs.mkdirSync(path.join(root, 'approved'));
    fs.mkdirSync(path.join(root, 'staging'));
    fs.writeFileSync(path.join(root, 'approved', unlistedId + '.json'), JSON.stringify(unlisted));
    fs.writeFileSync(path.join(root, 'staging', unlistedId + '.json'), JSON.stringify(unlisted));

    const built = catalog(null, root);
    assert.equal(built.story.length, 12);
    assert.equal(built.bonus.length, 30);
    assert.ok(![...built.story, ...built.bonus].some(l => l.id === unlistedId));
    const cliBuilt = JSON.parse(execFileSync(process.execPath, [intakePath, 'build', '--root', root], { encoding: 'utf8' }));
    assert.ok(![...cliBuilt.story, ...cliBuilt.bonus].some(l => l.id === unlistedId));

    const unlistedBefore = fs.readFileSync(path.join(root, 'approved', unlistedId + '.json'), 'utf8');
    assert.throws(() => selectCandidate(unlistedId, undefined, root), /already exists/i);
    assert.equal(fs.readFileSync(path.join(root, 'approved', unlistedId + '.json'), 'utf8'), unlistedBefore);

    const fresh = { name: 'Fresh witness', rows: ['@s.>'], route: 'RRR', limit: 1, conductive: true };
    selectCandidate('story-fresh', fresh, root);
    const published = catalog(null, root);
    assert.equal(published.story.length, 13);
    assert.ok(published.story.some(l => l.id === 'story-fresh' && l.slot === 42));
    assert.ok(![...published.story, ...published.bonus].some(l => l.id === unlistedId));
    assert.equal(fs.readFileSync(path.join(root, 'approved', unlistedId + '.json'), 'utf8'), unlistedBefore);
});

test('CLI stage, review and select work against an isolated root', t => {
    const { file } = generateRealCandidate(t);
    const root = catalogRoot(t);
    const id = 'bonus-cli';

    const staged = JSON.parse(execFileSync(process.execPath, [intakePath, 'stage', id, file, '--root', root], { encoding: 'utf8' }));
    assert.equal(staged.entry.slot, 42);
    assert.equal(staged.energySpent, 12);
    assert.ok(fs.existsSync(staged.staged));

    const reviewed = JSON.parse(execFileSync(process.execPath, [intakePath, 'review', id, file, '--root', root], { encoding: 'utf8' }));
    assert.equal(reviewed.entry.slot, 42);
    assert.equal(reviewed.energySpent, 12);
    assert.equal(fs.existsSync(path.join(root, 'approved', id + '.json')), false);

    const envReviewed = JSON.parse(execFileSync(process.execPath, [intakePath, 'review', id, file], {
        encoding: 'utf8',
        env: { ...process.env, COREWARD_INTAKE_ROOT: root }
    }));
    assert.equal(envReviewed.entry.slot, 42);

    const selected = JSON.parse(execFileSync(process.execPath, [intakePath, 'select', id, '--root', root], { encoding: 'utf8' }));
    assert.equal(selected.slot, 42);
    assert.equal(selected.staged, path.join(root, 'staging', id + '.json'));
    assert.ok(fs.existsSync(path.join(root, 'approved', id + '.json')));
    assert.ok(catalog(null, root).bonus.some(l => l.id === id && l.slot === 42));

    const unknown = spawnSync(process.execPath, [intakePath, 'build', '--bogus', '--root', root], { encoding: 'utf8' });
    assert.notEqual(unknown.status, 0);
});

test('saved solutions match verified routes by slot regardless of catalog order', t => {
    const root = fs.mkdtempSync(path.join(os.tmpdir(), 'coreward-solutions-'));
    t.after(() => fs.rmSync(root, { recursive: true, force: true }));
    fs.writeFileSync(path.join(root, 'catalog.json'), JSON.stringify([...initial].reverse()));
    execFileSync(process.execPath, [intakePath, 'solutions', '--root', root]);
    const saved = JSON.parse(fs.readFileSync(path.join(root, 'solutions.json'), 'utf8'));
    assert.deepEqual(saved, baseline.map(({ route }, slot) => ({ slot, route })));
    const { story, bonus } = catalog();
    const current = [...story, ...bonus].sort((a, b) => a.slot - b.slot);
    assert.deepEqual(require('./solutions.json'), current.map(({ slot, route }) => ({ slot, route })));
});

// ---------------------------------------------------------------------------
// Late-game host-only review tests.
// ---------------------------------------------------------------------------

function generateLateBundle(t, args) {
    const base = fs.mkdtempSync(path.join(os.tmpdir(), 'coreward-late-'));
    t.after(() => fs.rmSync(base, { recursive: true, force: true }));
    const out = path.join(base, 'pack');
    const result = spawnSync(solverBinary(), ['late', ...args, '--out', out], {
        encoding: 'utf8',
        maxBuffer: 16 * 1024 * 1024
    });
    assert.equal(result.status, 0, result.stderr || result.stdout);
    const file = path.join(out, 'late_review.json');
    const bundle = JSON.parse(fs.readFileSync(file, 'utf8'));
    assert.equal(bundle.format, 'coreward-late-candidates');
    assert.equal(bundle.version, 1);
    assert.equal(bundle.candidates.length, 1);
    return { out, file, bundle, candidate: bundle.candidates[0] };
}

function lateRoot(t) {
    const root = fs.mkdtempSync(path.join(os.tmpdir(), 'coreward-late-root-'));
    t.after(() => fs.rmSync(root, { recursive: true, force: true }));
    fs.writeFileSync(path.join(root, 'catalog.json'), JSON.stringify(initial));
    return root;
}

function snapshotRepoFiles() {
    const repo = path.resolve(__dirname, '..', '..');
    const shared = path.resolve(repo, '..', 'shared', 'campaign');
    const files = [
        'tools/levels/catalog.json',
        'tools/levels/solutions.json',
        'src/levels_data.hpp',
        'tst/levels_expected.txt'
    ];
    const out = {};
    for (const file of files) {
        const full = path.join(repo, file);
        out[file] = fs.existsSync(full) ? fs.readFileSync(full).toString('hex') : null;
    }
    out['shared/campaign'] = snapshotDir(shared);
    return out;
}

function lateRetarget(base, level) {
    const copy = clone(base);
    copy.campaign_level = level;
    copy.provenance.level = level;
    copy.id = copy.id.replace(/^late-[0-9]+-/, 'late-' + level + '-');
    return copy;
}

function replaceLateTile(candidate, from, to) {
    const copy = clone(candidate);
    let changed = false;
    copy.rows = copy.rows.map(row => {
        if (changed) return row;
        const index = row.indexOf(from);
        if (index < 0) return row;
        changed = true;
        return row.slice(0, index) + to + row.slice(index + 1);
    });
    assert.ok(changed, 'fixture tile ' + from + ' not found');
    return copy;
}

test('late host review round-trips standard M+1 and tight Master candidates without shared writes', t => {
    const repoBefore = snapshotRepoFiles();
    const standard = generateLateBundle(t, [
        '--level', '50', '--seed', '2026', '--size', '12x10',
        '--profile', 'standard', '--attempts', '4'
    ]);
    const tight = generateLateBundle(t, [
        '--level', '80', '--seed', '2026', '--size', '30x30',
        '--profile', 'tight', '--attempts', '1'
    ]);
    const std = standard.candidate;
    const tig = tight.candidate;
    assert.equal(std.campaign_level, 50);
    assert.equal(std.limit, std.analysis.minimum + 1);
    assert.deepEqual(std.criteria, ['multiple-strategies', 'proven-recovery']);
    assert.equal(tig.campaign_level, 80);
    assert.equal(tig.limit, tig.analysis.minimum);
    assert.deepEqual(tig.criteria, ['tight-exact']);

    const root = lateRoot(t);
    const sharedBefore = snapshotRoot(root);

    const reviewedStd = reviewLateCandidate(standard.file, root);
    assert.equal(reviewedStd.mode, 'standard');
    assert.equal(reviewedStd.profile, 'standard');
    assert.equal(reviewedStd.spare, 1);
    assert.equal(reviewedStd.minimum, std.analysis.minimum);
    assert.equal(reviewedStd.limit, std.limit);
    assert.equal(reviewedStd.entry.id, std.id);
    assert.equal(reviewedStd.entry.campaign_level, 50);
    assert.equal(fs.existsSync(path.join(root, 'host-late')), false);

    const reviewedTight = reviewLateCandidate(tight.file, root);
    assert.equal(reviewedTight.mode, 'tight');
    assert.equal(reviewedTight.spare, 0);
    assert.equal(reviewedTight.minimum, tig.limit);

    const stagedStd = stageLateCandidate(std.id, standard.file, root);
    assert.ok(fs.existsSync(stagedStd.staged));
    assert.ok(stagedStd.staged.startsWith(path.join(root, 'host-late', 'staging')));
    const stagedTight = stageLateCandidate(tig.id, tight.file, root);
    assert.ok(fs.existsSync(stagedTight.staged));
    assert.deepEqual(snapshotRoot(root), sharedBefore);

    const selectedStd = selectLateCandidate(std.id, undefined, root);
    assert.ok(fs.existsSync(selectedStd.approvedPath));
    assert.ok(selectedStd.approvedPath.startsWith(path.join(root, 'host-late', 'approved')));
    assert.equal(selectedStd.catalogPath, path.join(root, 'host-late', 'catalog.json'));
    const selectedTight = selectLateCandidate(tig.id, tight.file, root);
    assert.ok(fs.existsSync(selectedTight.approvedPath));
    assert.deepEqual(snapshotRoot(root), sharedBefore);

    const catalogView = lateCatalog(root);
    assert.equal(catalogView.candidates.length, 2);
    assert.deepEqual(catalogView.entries.map(e => e.id).sort(), [std.id, tig.id].sort());

    const solved = lateSolutions(root);
    assert.equal(solved.count, 2);
    assert.equal(solved.destination, path.join(root, 'host-late', 'solutions.json'));
    const firstSolutionsText = fs.readFileSync(solved.destination, 'utf8');
    const payload = JSON.parse(firstSolutionsText);
    assert.equal(payload.format, 'coreward-late-host-solutions');
    assert.equal(payload.version, 1);
    assert.deepEqual(Object.keys(payload.solutions).sort(), [std.id, tig.id].sort());
    for (const candidate of [std, tig]) {
        const stored = payload.solutions[candidate.id];
        assert.equal(stored.campaign_level, candidate.campaign_level);
        assert.equal(stored.digest, candidate.digest);
        assert.deepEqual(stored.primary, candidate.primary);
        assert.deepEqual(stored.alternatives, candidate.alternatives);
        assert.deepEqual(stored.recovery, candidate.recovery);
        assert.deepEqual(stored.openings, candidate.openings);
        assert.deepEqual(stored.strategy, candidate.strategy);
        assert.equal(stored.status, candidate.status);
        assert.deepEqual(stored.limits, candidate.limits);
    }

    // Stable identity survives display reordering.
    const hostEntries = JSON.parse(fs.readFileSync(path.join(root, 'host-late', 'catalog.json'), 'utf8'));
    fs.writeFileSync(path.join(root, 'host-late', 'catalog.json'), JSON.stringify([...hostEntries].reverse(), null, 2));
    assert.deepEqual(lateCatalog(root).entries.map(e => e.id), [...catalogView.entries].map(e => e.id).reverse());
    execFileSync(process.execPath, [intakePath, 'late-solutions', '--root', root], { encoding: 'utf8' });
    assert.equal(fs.readFileSync(solved.destination, 'utf8'), firstSolutionsText);

    // Shared catalog and device-facing workflows remain untouched.
    assert.deepEqual(snapshotRoot(root), sharedBefore);
    const built = catalog(null, root);
    assert.equal(built.story.length, 12);
    assert.equal(built.bonus.length, 30);
    assert.ok(![...built.story, ...built.bonus].some(l => l.id.startsWith('late-')));
    execFileSync(process.execPath, [intakePath, 'solutions', '--root', root], { encoding: 'utf8' });
    const sharedSaved = JSON.parse(fs.readFileSync(path.join(root, 'solutions.json'), 'utf8'));
    assert.equal(sharedSaved.length, 42);
    assert.ok(!sharedSaved.some(r => String(r.id || '').startsWith('late-')));

    // Old shared review/stage/select and catalog/assemble reject late exports.
    assert.throws(() => reviewCandidate(std.id, std, root), /host-only/i);
    assert.throws(() => stageCandidate(std.id, std, root), /host-only/i);
    assert.throws(() => selectCandidate(std.id, std, root), /host-only/i);
    assert.throws(() => catalog({
        entry: { id: std.id, slot: 42, digest: reviewedStd.digest }, level: std
    }, root), /host-only/i);
    assert.throws(() => assemble([
        { id: std.id, slot: 42, digest: reviewedStd.digest }
    ], () => std), /host-only/i);
    assert.throws(() => assemble([
        { id: 'bonus-copy', slot: 42, digest: check(std, 'bonus').digest }
    ], () => std), /host-only/i);

    assert.deepEqual(snapshotRepoFiles(), repoBefore);
});

test('late CLI review, stage, select, catalog and solutions work in an isolated root', t => {
    const tight = generateLateBundle(t, [
        '--level', '80', '--seed', '2026', '--size', '30x30',
        '--profile', 'tight', '--attempts', '1'
    ]);
    const id = tight.candidate.id;
    const root = lateRoot(t);
    const sharedBefore = snapshotRoot(root);

    const reviewed = JSON.parse(execFileSync(process.execPath, [
        intakePath, 'late-review', tight.file, '--root', root
    ], { encoding: 'utf8' }));
    assert.equal(reviewed.id, id);
    assert.equal(reviewed.mode, 'tight');
    assert.equal(reviewed.spare, 0);

    const reviewedById = JSON.parse(execFileSync(process.execPath, [
        intakePath, 'late-review', id, tight.file, '--root', root
    ], { encoding: 'utf8' }));
    assert.equal(reviewedById.id, id);

    const staged = JSON.parse(execFileSync(process.execPath, [
        intakePath, 'late-stage', id, tight.file, '--root', root
    ], { encoding: 'utf8' }));
    assert.ok(fs.existsSync(staged.staged));
    const selected = JSON.parse(execFileSync(process.execPath, [
        intakePath, 'late-select', id, '--root', root
    ], { encoding: 'utf8' }));
    assert.ok(fs.existsSync(selected.approvedPath));
    const solutions = JSON.parse(execFileSync(process.execPath, [
        intakePath, 'late-solutions', '--root', root
    ], { encoding: 'utf8' }));
    assert.equal(solutions.count, 1);
    const catalogOutput = JSON.parse(execFileSync(process.execPath, [
        intakePath, 'late-catalog', '--root', root
    ], { encoding: 'utf8' }));
    assert.equal(catalogOutput.candidates.length, 1);
    assert.equal(catalogOutput.candidates[0].id, id);
    assert.deepEqual(snapshotRoot(root), sharedBefore);
});

test('late validation rejects malformed candidates, evidence, versions and non-data inputs without writes', t => {
    const repoBefore = snapshotRepoFiles();
    const standard = generateLateBundle(t, [
        '--level', '50', '--seed', '2026', '--size', '12x10',
        '--profile', 'standard', '--attempts', '4'
    ]);
    const tight = generateLateBundle(t, [
        '--level', '80', '--seed', '2026', '--size', '30x30',
        '--profile', 'tight', '--attempts', '1'
    ]);
    const std = standard.candidate;
    const tig = tight.candidate;
    const root = lateRoot(t);
    const sharedBefore = snapshotRoot(root);
    const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'coreward-late-bad-'));
    t.after(() => fs.rmSync(tmp, { recursive: true, force: true }));
    const badJson = path.join(tmp, 'bad.json');
    fs.writeFileSync(badJson, '{ not json');
    const codeFile = path.join(tmp, 'candidate.js');
    fs.writeFileSync(codeFile, 'module.exports = ' + JSON.stringify(std) + ';');

    const mutate = (base, edit) => {
        const copy = clone(base);
        edit(copy);
        return copy;
    };
    const bad = [];
    const add = (label, value, pattern) => bad.push({ label, value, pattern });

    // Early specials and band policy.
    add('Expert special', lateRetarget(std, 49), /unlocked|special/i);
    add('50s Quartz', replaceLateTile(std, '.', 'q'), /unlocked|special/i);
    add('60s Aquamarine', replaceLateTile(lateRetarget(std, 60), '.', 'w'), /unlocked|special/i);
    add('50s missing Topaz', replaceLateTile(std, 't', 's'), /requires special gem t/i);
    add('60s missing Quartz', lateRetarget(std, 60), /requires special gem q/i);
    add('70s missing Aquamarine', lateRetarget(std, 70), /requires special gem w/i);
    add('invalid low level', lateRetarget(std, 42), /campaign_level|43\.\.254/i);
    add('invalid high level', lateRetarget(std, 255), /campaign_level|43\.\.254/i);
    add('oversized band board', lateRetarget(tig, 79), /exceeds|ceiling/i);
    add('oversized area', mutate(tig, c => { c.rows.push('#'.repeat(30)); }), /area|exceeds/i);
    add('invalid tile', replaceLateTile(std, '.', 'z'), /tiles|rectangular|allowed/i);
    add('missing gems', mutate(std, c => {
        c.rows = c.rows.map(r => r.replace(/[srgatqw]/g, '.'));
    }), /at least one gem|requires special/i);
    add('two starts', replaceLateTile(std, '>', '@'), /one @|one >/i);
    add('missing exit', replaceLateTile(std, '>', '.'), /one @|one >/i);
    add('tight in 50-79', mutate(std, c => { c.criteria = ['tight-exact']; }), /tight profile is not allowed/i);

    // Budget / spare fabrication.
    add('standard extra spare budget', mutate(std, c => {
        c.limit = c.analysis.minimum + 2;
        c.provenance.budget = c.limit;
    }), /budget|spare/i);
    add('standard zero spare budget', mutate(std, c => {
        c.limit = c.analysis.minimum;
        c.provenance.budget = c.limit;
    }), /budget|spare/i);
    add('tight extra spare budget', mutate(tig, c => {
        c.limit = c.analysis.minimum + 1;
        c.provenance.budget = c.limit;
    }), /budget|spare/i);

    // Stale / mismatched / capped evidence.
    add('stale proof states', mutate(std, c => { c.analysis.proof_states += 1; }), /insertions|proof/i);
    add('stale analysis minimum', mutate(std, c => { c.analysis.minimum += 1; }), /minimum|primary/i);
    add('zero proof limit', mutate(std, c => { c.analysis.proof_limit = 0; }), /proof_limit/i);
    add('proof exceeds limit', mutate(std, c => {
        c.analysis.proof_states = c.analysis.proof_limit + 1;
    }), /proof_limit|exceed/i);
    add('proof exceeds cap', mutate(std, c => { c.analysis.proof_limit = c.limits.proof_cap + 1; }), /proof_cap|limit/i);
    add('bound pruned mismatch', mutate(std, c => {
        c.analysis.proof_bound_pruned = c.analysis.proof_bound_checks + 1;
    }), /bound_pruned/i);
    add('strategy status limit', mutate(std, c => { c.strategy.status = 'limit:60000'; }), /strategy status/i);
    add('analysis strategy incomplete', mutate(std, c => { c.analysis.strategy_status = 'limit:60000'; }), /strategy analysis/i);
    add('analysis recovery partial', mutate(std, c => { c.analysis.recovery_status = 'partial:60000'; }), /recovery analysis/i);
    add('strategy counts incomplete', mutate(std, c => { c.strategy.counts_incomplete = true; }), /incomplete|saturated/i);
    add('strategy counts saturated', mutate(std, c => { c.strategy.counts_saturated = true; }), /incomplete|saturated/i);
    add('strategy count disagreement', mutate(std, c => { c.strategy.within_budget_plans = 1; }), /disagree/i);
    add('routes_saved mismatch', mutate(std, c => { c.strategy.routes_saved = 3; }), /routes_saved/i);
    add('optimal exceeds within', mutate(std, c => {
        c.strategy.optimal_plans = c.strategy.within_budget_plans + 1;
        c.analysis.optimal_plans = c.strategy.optimal_plans;
    }), /optimal_plans/i);
    add('criteria mismatch', mutate(std, c => { c.criteria = ['multiple-strategies']; }), /criteria/i);

    // Malformed witnesses.
    add('alternative invalid tile char', mutate(std, c => { c.alternatives[0].route = 'X'; }), /UDLR/i);
    add('alternative losing route', mutate(std, c => { c.alternatives[0].route = 'U'; }), /route|win|invalid/i);
    add('alternative duplicate route', mutate(std, c => { c.alternatives[0].route = c.primary.route; }), /duplicate late alternative/i);
    add('alternative spend mismatch', mutate(std, c => {
        c.alternatives[0].spend = c.analysis.minimum;
        c.alternatives[0].optimal = true;
    }), /spend|optimal/i);
    add('alternative paid_cuts mismatch', mutate(std, c => { c.alternatives[0].paid_cuts += 1; }), /paid_cuts/i);
    add('primary losing route', mutate(std, c => { c.primary.route = c.primary.route.slice(0, -1); }), /win|invalid/i);
    add('recovery losing route', mutate(std, c => { c.recovery[0].route = 'U'; }), /route|win|invalid/i);
    add('recovery spend mismatch', mutate(std, c => { c.recovery[0].total_spend += 1; }), /total_spend|budget/i);
    add('recovery duplicate decision', mutate(std, c => { c.recovery[1].decision = c.recovery[0].decision; }), /duplicate late recovery decision/i);

    // Digest / identity / chain.
    add('wrong candidate digest', mutate(std, c => { c.digest = '0000000000000000'; }), /digest/i);
    add('wrong provenance digest', mutate(std, c => { c.provenance.digest = '0000000000000000'; }), /provenance/i);
    add('wrong canonical key', mutate(std, c => { c.canonical_key = '00'; }), /canonical_key/i);
    add('wrong ID digest', mutate(std, c => {
        c.id = c.id.replace(/-[0-9a-f]{16}$/, '-0000000000000000');
    }), /digest suffix|ID/i);
    add('stale rows', replaceLateTile(std, '.', '#'), /canonical_key|digest/i);
    add('chain missing', mutate(tig, c => { c.chain = { present: false }; }), /chain/i);
    add('chain featured mismatch', mutate(tig, c => {
        c.chain.featured = 'q';
        c.chain.featured_tile = 'q';
    }), /chain/i);
    add('chain hit mismatch', mutate(tig, c => { c.chain.linked_hits += 1; }), /chain|linked/i);
    add('chain cascade mismatch', mutate(tig, c => { c.chain.cascade_depth += 1; }), /cascade/i);
    add('chain direct hit mismatch', mutate(tig, c => { c.chain.direct_hits = 999; }), /direct preview/i);
    add('chain cost_saved mismatch', mutate(tig, c => { c.chain.cost_saved = 2; }), /cost_saved/i);
    add('Expert chain present', mutate(std, c => { c.chain = { present: true }; }), /chain/i);

    // Version downgrade / confusion.
    add('bundle version 0', { format: 'coreward-late-candidates', version: 0, candidates: [clone(std)] }, /version/i);
    add('bundle version 2', { format: 'coreward-late-candidates', version: 2, candidates: [clone(std)] }, /version/i);
    add('bundle version string', { format: 'coreward-late-candidates', version: '1', candidates: [clone(std)] }, /version/i);
    add('bundle missing version', { format: 'coreward-late-candidates', candidates: [clone(std)] }, /version/i);
    add('bundle wrong format', { format: 'coreward-late-solutions', version: 1, candidates: [clone(std)] }, /format/i);
    add('bundle extra field', { format: 'coreward-late-candidates', version: 1, candidates: [clone(std)], extra: true }, /unknown|missing|fields/i);
    add('candidate rules version 0', mutate(std, c => { c.rules_version = 0; }), /rules_version/i);
    add('candidate recipe version 2', mutate(std, c => { c.recipe_version = 2; }), /recipe_version/i);
    add('candidate solver version 2', mutate(std, c => { c.solver_version = 2; }), /solver_version/i);
    add('provenance generator', mutate(std, c => { c.provenance.generator = 'bonus-chambers'; }), /generator/i);
    add('provenance rules version', mutate(std, c => { c.provenance.rules_version = 0; }), /provenance|rules_version/i);
    add('provenance recipe version', mutate(std, c => { c.provenance.recipe_version = 2; }), /provenance|recipe_version/i);
    add('provenance solver version', mutate(std, c => { c.provenance.solver_version = 2; }), /provenance|solver_version/i);

    // Duplicate identity / layout.
    add('duplicate bundle ID', {
        format: 'coreward-late-candidates', version: 1, candidates: [clone(std), clone(std)]
    }, /duplicate late candidate ID/i);
    add('duplicate canonical layout', {
        format: 'coreward-late-candidates', version: 1,
        candidates: [clone(std), lateRetarget(std, 51)]
    }, /duplicate late canonical layout/i);

    // Non-data-only inputs.
    const cyclic = clone(std);
    cyclic.self = cyclic;
    add('cyclic candidate', cyclic, /circular|data-only/i);
    add('non-finite candidate', mutate(std, c => { c.limit = Infinity; }), /non-finite/i);
    add('function candidate', mutate(std, c => { c.extra = () => {}; }), /data-only/i);
    const proto = Object.create({ inherited: true });
    for (const [key, value] of Object.entries(clone(std))) proto[key] = value;
    add('prototype candidate', proto, /data-only/i);
    add('array candidate input', [clone(std)], /JSON object/i);
    add('invalid JSON file', badJson, /Invalid late candidate JSON/i);
    add('code file', codeFile, /Invalid late candidate JSON/i);

    for (const { label, value, pattern } of bad) {
        assert.throws(() => reviewLateCandidate(value, root), pattern, label);
    }
    assert.deepEqual(snapshotRoot(root), sharedBefore);

    // Failed duplicate/invalid stage and select operations leave stores unchanged.
    const stdReviewed = reviewLateCandidate(standard.file, root);
    const staged = stageLateCandidate(std.id, standard.file, root);
    assert.ok(fs.existsSync(staged.staged));
    const hostAfterStage = snapshotDir(path.join(root, 'host-late'));
    assert.throws(() => stageLateCandidate(std.id, standard.file, root), /duplicate late candidate ID/i);
    assert.deepEqual(snapshotDir(path.join(root, 'host-late')), hostAfterStage);
    const stale = mutate(std, c => { c.analysis.proof_states += 1; });
    assert.throws(() => stageLateCandidate(std.id, stale, root), /insertions|proof/i);
    assert.deepEqual(snapshotDir(path.join(root, 'host-late')), hostAfterStage);
    assert.deepEqual(snapshotRoot(root), sharedBefore);

    const selected = selectLateCandidate(std.id, undefined, root);
    assert.ok(fs.existsSync(selected.approvedPath));
    const hostAfterSelect = snapshotDir(path.join(root, 'host-late'));
    assert.throws(() => selectLateCandidate(std.id, std, root), /duplicate late candidate ID/i);
    assert.deepEqual(snapshotDir(path.join(root, 'host-late')), hostAfterSelect);
    assert.throws(() => selectLateCandidate(lateRetarget(std, 51).id, lateRetarget(std, 51), root),
        /duplicate late canonical layout/i);
    assert.deepEqual(snapshotDir(path.join(root, 'host-late')), hostAfterSelect);
    assert.deepEqual(snapshotRoot(root), sharedBefore);
    assert.equal(stdReviewed.entry.id, std.id);
    assert.deepEqual(snapshotRepoFiles(), repoBefore);
});

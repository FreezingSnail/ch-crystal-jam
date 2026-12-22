'use strict';

const fs = require('node:fs');
const path = require('node:path');
const game = require('../shared/campaign/rules');
const intake = require('../CHCrystalJam/tools/levels/intake');

const DEFAULT_ROOT = path.resolve(__dirname, '..', 'CHCrystalJam', 'tools', 'levels');
const DIRECTIONS = { U: 'up', D: 'down', L: 'left', R: 'right' };
const OPPOSITE = { U: 'D', D: 'U', L: 'R', R: 'L' };
const DELTAS = { U: [-1, 0], D: [1, 0], L: [0, -1], R: [0, 1] };
const ALLOWED_TILES = /^[@>do+#srgatqw.]+$/;

function fail(message) {
  throw new Error(message);
}

function validateLevel(level, label) {
  if (!level || typeof level !== 'object' || Array.isArray(level)) fail(`${label}: level must be an object`);
  const { rows, limit } = level;
  if (!Array.isArray(rows) || rows.length === 0 || rows.some((r) => typeof r !== 'string' || r.length === 0)) {
    fail(`${label}: rows must be a nonempty array of strings`);
  }
  const width = rows[0].length;
  if (rows.some((r) => r.length !== width)) fail(`${label}: rows must be rectangular`);
  if (rows.some((r) => !ALLOWED_TILES.test(r))) fail(`${label}: rows contain a disallowed tile`);
  const cells = rows.join('');
  const starts = cells.split('@').length - 1;
  const exits = cells.split('>').length - 1;
  if (starts !== 1) fail(`${label}: expected exactly one start (@), got ${starts}`);
  if (exits !== 1) fail(`${label}: expected exactly one exit (>), got ${exits}`);
  if (!/[srgatqw]/.test(cells)) fail(`${label}: expected at least one gem`);
  if (!Number.isInteger(limit) || limit < 1 || limit > 254) fail(`${label}: limit must be an integer in 1..254`);
  return { width, height: rows.length, cells };
}

function validateRoute(route, label) {
  if (typeof route !== 'string' || route.length === 0 || /[^UDLR]/.test(route)) {
    fail(`${label}: route must be a nonempty UDLR string`);
  }
  return route;
}

function replayLevel(level, route = level && level.route) {
  const label = level && level.id ? `level ${level.id}` : 'level';
  const { width, height } = validateLevel(level, label);
  validateRoute(route, label);
  const state = game.create(0, 0, level);
  const start = state.pos;
  const steps = [{ pos: start, cost: 0, changes: [] }];

  for (let i = 0; i < route.length; i++) {
    const stepNo = i + 1;
    const dir = route[i];
    if (state.won) fail(`${label}: premature win before step ${stepNo}`);
    const prev = state.pos;
    const row = Math.floor(prev / width);
    const col = prev % width;
    const [dr, dc] = DELTAS[dir];
    const nr = row + dr;
    const nc = col + dc;
    if (nr < 0 || nr >= height || nc < 0 || nc >= width) {
      fail(`${label}: out-of-bounds/row-wrap move at step ${stepNo} (${dir} from ${prev})`);
    }
    const expected = nr * width + nc;
    const beforeBoard = state.board.slice();
    const beforeLeft = state.left;

    game.input(state, DIRECTIONS[dir]);
    if (state.pos === prev) game.input(state, 'a');
    if (state.pos === prev) fail(`${label}: stationary result at step ${stepNo} (${dir} from ${prev})`);
    if (!Number.isInteger(state.pos) || state.pos < 0 || state.pos >= width * height) {
      fail(`${label}: final position out of bounds at step ${stepNo}`);
    }
    // Guard against any row wrap produced by the arrow/drill sequence.
    if (dir === 'L' && Math.floor(state.pos / width) !== row) fail(`${label}: row wrap at step ${stepNo}`);
    if (dir === 'R' && Math.floor(state.pos / width) !== row) fail(`${label}: row wrap at step ${stepNo}`);
    if (dir === 'U' && state.pos % width !== col) fail(`${label}: column wrap at step ${stepNo}`);
    if (dir === 'D' && state.pos % width !== col) fail(`${label}: column wrap at step ${stepNo}`);
    if (state.pos !== expected) fail(`${label}: move at step ${stepNo} ended at ${state.pos}, expected neighbor ${expected}`);
    if (state.left < 0) fail(`${label}: negative energy at step ${stepNo}`);
    const cost = beforeLeft - state.left;
    if (!Number.isInteger(cost) || cost < 0) fail(`${label}: invalid energy delta at step ${stepNo}`);

    const changes = [];
    for (let cell = 0; cell < state.board.length; cell++) {
      if (state.board[cell] !== beforeBoard[cell]) changes.push([cell, state.board[cell]]);
    }
    steps.push({ pos: state.pos, cost, changes });
    if (state.won && i < route.length - 1) fail(`${label}: premature win at step ${stepNo}`);
    if (state.left < 0) fail(`${label}: negative energy at step ${stepNo}`);
  }

  if (!state.won) fail(`${label}: route does not win (non-winning path)`);
  if (state.left < 0) fail(`${label}: negative energy at end of route`);
  return { start, steps, left: state.left, won: state.won, state };
}

function loadSolutions(solutionsPath) {
  let parsed;
  try {
    parsed = JSON.parse(fs.readFileSync(solutionsPath, 'utf8'));
  } catch (err) {
    fail(`solutions: cannot read/parse ${solutionsPath}: ${err.message}`);
  }
  if (!Array.isArray(parsed)) fail('solutions: expected an array');
  if (parsed.length !== 250) fail(`solutions: expected exactly 250 entries, got ${parsed.length}`);
  const bySlot = new Map();
  for (const entry of parsed) {
    if (!entry || typeof entry !== 'object' || Array.isArray(entry)) fail('solutions: each entry must be an object');
    const { slot, route } = entry;
    if (!Number.isInteger(slot) || slot < 0 || slot > 249) fail(`solutions: invalid slot ${JSON.stringify(slot)}`);
    if (bySlot.has(slot)) fail(`solutions: duplicate slot ${slot}`);
    if (typeof route !== 'string' || route.length === 0 || /[^UDLR]/.test(route)) {
      fail(`solutions: invalid UDLR route for slot ${slot}`);
    }
    bySlot.set(slot, route);
  }
  for (let slot = 0; slot < 250; slot++) {
    if (!bySlot.has(slot)) fail(`solutions: missing slot ${slot}`);
  }
  return bySlot;
}

function buildMaps(options = {}) {
  if (!options || typeof options !== 'object' || Array.isArray(options)) fail('buildMaps: options must be an object');
  const root = options.root ? path.resolve(options.root) : DEFAULT_ROOT;
  const solutionsPath = options.solutionsPath ? path.resolve(options.solutionsPath) : path.join(root, 'solutions.json');

  let catalogResult;
  try {
    catalogResult = intake.catalog(undefined, root);
  } catch (err) {
    fail(`catalog: ${err.message}`);
  }
  const { story, bonus } = catalogResult || {};
  if (!Array.isArray(story) || !Array.isArray(bonus)) fail('catalog: expected story and bonus collections');
  const levels = [...story, ...bonus];
  if (levels.length !== 250) fail(`catalog: expected exactly 250 levels, got ${levels.length}`);
  levels.sort((a, b) => a.slot - b.slot);

  const seenSlots = new Set();
  const seenIds = new Set();
  levels.forEach((level, index) => {
    if (!level || typeof level !== 'object') fail(`catalog: level at index ${index} must be an object`);
    if (!Number.isInteger(level.slot) || level.slot < 0 || level.slot > 249) {
      fail(`catalog: invalid slot ${JSON.stringify(level.slot)} at index ${index}`);
    }
    if (level.slot !== index) fail(`catalog: slots must cover 0..249 in order; index ${index} has slot ${level.slot}`);
    if (seenSlots.has(level.slot)) fail(`catalog: duplicate slot ${level.slot}`);
    seenSlots.add(level.slot);
    if (typeof level.id !== 'string' || !level.id) fail(`catalog: missing id for slot ${level.slot}`);
    if (seenIds.has(level.id)) fail(`catalog: duplicate id ${level.id}`);
    seenIds.add(level.id);
  });
  for (let slot = 0; slot < 250; slot++) {
    if (!seenSlots.has(slot)) fail(`catalog: missing slot ${slot}`);
  }

  const solutionsBySlot = loadSolutions(solutionsPath);

  return levels.map((level) => {
    const slot = level.slot;
    const label = `slot ${slot} (${level.id})`;
    const solutionRoute = solutionsBySlot.get(slot);
    validateRoute(level.route, label);
    if (solutionRoute !== level.route) {
      fail(`${label}: solution route mismatch (catalog ${JSON.stringify(level.route)}, solutions ${JSON.stringify(solutionRoute)})`);
    }
    validateLevel(level, label);
    let replay;
    try {
      replay = replayLevel(level, solutionRoute);
    } catch (err) {
      fail(`${label}: ${err.message}`);
    }
    return {
      slot,
      id: level.id,
      name: level.name,
      rows: [...level.rows],
      limit: level.limit,
      start: replay.start,
      route: solutionRoute,
      steps: replay.steps,
    };
  });
}

function serializeMaps(maps) {
  if (!Array.isArray(maps)) fail('serializeMaps: maps must be an array');
  const canonical = maps.map((m, index) => {
    if (!m || typeof m !== 'object') fail(`serializeMaps: record ${index} must be an object`);
    return {
      slot: m.slot,
      id: m.id,
      name: m.name,
      rows: m.rows,
      limit: m.limit,
      start: m.start,
      route: m.route,
      steps: (m.steps || []).map((s) => ({
        pos: s.pos,
        cost: s.cost,
        changes: (s.changes || []).map((c) => [c[0], c[1]]),
      })),
    };
  });
  return JSON.stringify(canonical);
}

function writeMaps(outPath, options = {}) {
  if (typeof outPath !== 'string' || !outPath) fail('writeMaps: outPath must be a nonempty string');
  const maps = buildMaps(options);
  const dir = path.dirname(path.resolve(outPath));
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(outPath, serializeMaps(maps));
  return maps;
}

function parseCliArgs(argv) {
  let out = path.resolve(__dirname, 'out', 'maps.json');
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--out') {
      const value = argv[++i];
      if (!value) fail('CLI: --out requires a path');
      out = value;
    } else if (arg.startsWith('--out=')) {
      const value = arg.slice('--out='.length);
      if (!value) fail('CLI: --out requires a path');
      out = value;
    } else {
      fail(`CLI: unknown argument ${JSON.stringify(arg)} (expected --out PATH)`);
    }
  }
  return out;
}

if (require.main === module) {
  try {
    const out = parseCliArgs(process.argv.slice(2));
    const maps = writeMaps(out, {});
    process.stdout.write(`Wrote ${maps.length} maps to ${out}\n`);
  } catch (err) {
    process.stderr.write(`${err && err.message ? err.message : String(err)}\n`);
    process.exitCode = 1;
  }
}

module.exports = { buildMaps, serializeMaps, writeMaps, replayLevel, DEFAULT_ROOT, OPPOSITE };

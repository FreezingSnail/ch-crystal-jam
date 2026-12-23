'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawnSync } = require('node:child_process');

const { buildMaps, serializeMaps, writeMaps, replayLevel } = require('../render');
const game = require('../../shared/campaign/rules');
const intake = require('../../CHCrystalJam/tools/levels/intake');

const REPO = path.resolve(__dirname, '..', '..');
const RENDER = path.join(REPO, 'web', 'render.js');
const LEVELS_DIR = path.join(REPO, 'CHCrystalJam', 'tools', 'levels');
const DIRECTIONS = { U: 'up', D: 'down', L: 'left', R: 'right' };
const OPPOSITE = { U: 'D', D: 'U', L: 'R', R: 'L' };
const RECORD_KEYS = ['slot', 'id', 'name', 'rows', 'limit', 'start', 'route', 'steps'];

function catalogLevels() {
  const { story, bonus } = intake.catalog();
  return [...story, ...bonus].sort((a, b) => a.slot - b.slot);
}

function makeTemp(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'coreward-maps-test-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return dir;
}

function copyMinimalLevels(destLevels) {
  fs.mkdirSync(path.join(destLevels, 'approved'), { recursive: true });
  for (const file of ['catalog.json', 'solutions.json', 'intake.js', 'compact.js']) {
    fs.copyFileSync(path.join(LEVELS_DIR, file), path.join(destLevels, file));
  }
  for (const file of fs.readdirSync(path.join(LEVELS_DIR, 'approved'))) {
    fs.copyFileSync(path.join(LEVELS_DIR, 'approved', file), path.join(destLevels, 'approved', file));
  }
}

function copyMinimalTree(tmp) {
  const webDir = path.join(tmp, 'web');
  const campaignDir = path.join(tmp, 'shared', 'campaign');
  const levelsDir = path.join(tmp, 'CHCrystalJam', 'tools', 'levels');
  fs.mkdirSync(webDir, { recursive: true });
  fs.mkdirSync(campaignDir, { recursive: true });
  copyMinimalLevels(levelsDir);
  fs.copyFileSync(RENDER, path.join(webDir, 'render.js'));
  for (const file of ['rules.js', 'lessons.js', 'generated-campaign.js']) {
    fs.copyFileSync(path.join(REPO, 'shared', 'campaign', file), path.join(campaignDir, file));
  }
  return { webDir, campaignDir, levelsDir };
}

function runNode(args) {
  return spawnSync(process.execPath, args, { encoding: 'utf8' });
}

test('buildMaps: 250 ordered records with invariants', () => {
  const maps = buildMaps();
  const levels = catalogLevels();
  assert.equal(maps.length, 250);
  const ids = new Set();
  maps.forEach((record, index) => {
    assert.deepEqual(Object.keys(record), RECORD_KEYS, `slot ${index} key order`);
    assert.equal(record.slot, index);
    assert.equal(record.id, levels[index].id);
    assert.equal(record.name, levels[index].name);
    assert.deepEqual(record.rows, levels[index].rows, `slot ${index} rows unchanged`);
    assert.equal(record.limit, levels[index].limit);
    assert.equal(record.route, levels[index].route);
    assert.match(record.id, /^(story|bonus)-[a-z0-9-]+$/);
    assert.ok(!ids.has(record.id), `duplicate id ${record.id}`);
    ids.add(record.id);

    const width = record.rows[0].length;
    assert.ok(record.rows.every((r) => r.length === width), `slot ${index} rectangular`);
    const joined = record.rows.join('');
    assert.equal(joined.split('@').length - 1, 1);
    assert.equal(joined.split('>').length - 1, 1);
    assert.equal(record.start, joined.indexOf('@'));

    assert.equal(record.steps.length, record.route.length + 1);
    assert.deepEqual(Object.keys(record.steps[0]), ['pos', 'cost', 'changes']);
    assert.deepEqual(record.steps[0], { pos: record.start, cost: 0, changes: [] });
    let spent = 0;
    record.steps.forEach((step, k) => {
      assert.deepEqual(Object.keys(step), ['pos', 'cost', 'changes']);
      assert.ok(Number.isInteger(step.pos) && step.pos >= 0 && step.pos < joined.length);
      assert.ok(Number.isInteger(step.cost) && step.cost >= 0);
      spent += step.cost;
      assert.ok(record.limit - spent >= 0, `slot ${index} energy never negative at step ${k}`);
      const indices = step.changes.map((c) => c[0]);
      assert.deepEqual(indices, [...indices].sort((a, b) => a - b), `slot ${index} step ${k} changes ascending`);
      assert.equal(new Set(indices).size, indices.length, `slot ${index} step ${k} changes unique`);
      for (const [cell, tile] of step.changes) {
        assert.ok(Number.isInteger(cell) && cell >= 0 && cell < joined.length);
        assert.equal(typeof tile, 'string');
        assert.equal(tile.length, 1);
      }
      if (k > 0) assert.notEqual(step.pos, record.steps[k - 1].pos, `slot ${index} step ${k} moves`);
    });
  });
  assert.equal(ids.size, 250);
});

test('puzzle 1 Sapphire Seam: exact route, costs, positions, final energy 2', () => {
  const maps = buildMaps();
  const first = maps[0];
  assert.equal(first.slot, 0);
  assert.equal(first.id, 'story-001');
  assert.equal(first.name, 'Sapphire Seam');
  assert.equal(first.route, 'UDRRR');
  assert.deepEqual(first.steps.map((s) => s.cost), [0, 1, 0, 1, 0, 0]);
  assert.deepEqual(first.steps.map((s) => s.pos), [6, 1, 6, 7, 8, 9]);
  assert.deepEqual(first.steps[1].changes, [[0, '.'], [1, '.']]);
  assert.deepEqual(first.steps[2].changes, []);
  assert.deepEqual(first.steps[3].changes, [[7, '.'], [8, '.'], [13, '.'], [14, '.']]);
  assert.deepEqual(first.steps[4].changes, []);
  assert.deepEqual(first.steps[5].changes, []);
  const spent = first.steps.reduce((sum, s) => sum + s.cost, 0);
  assert.equal(first.limit - spent, 2);
});

test('reconstruct every intermediate board and compare with live rules for all 250', () => {
  const maps = buildMaps();
  const levels = catalogLevels();
  for (const record of maps) {
    const level = levels[record.slot];
    const width = record.rows[0].length;
    let board = record.rows.join('').replace('@', '.').split('');
    let left = record.limit;
    const state = game.create(0, 0, level);

    assert.deepEqual(board, state.board, `slot ${record.slot} step 0 board`);
    assert.equal(record.steps[0].pos, state.pos);
    assert.equal(left, state.left);
    assert.equal(state.won, false);

    for (let k = 1; k < record.steps.length; k++) {
      const dir = record.route[k - 1];
      const prevPos = state.pos;
      game.input(state, DIRECTIONS[dir]);
      if (state.pos === prevPos) game.input(state, 'a');

      for (const [cell, tile] of record.steps[k].changes) board[cell] = tile;
      left -= record.steps[k].cost;

      assert.deepEqual(board, state.board, `slot ${record.slot} step ${k} board`);
      assert.equal(record.steps[k].pos, state.pos, `slot ${record.slot} step ${k} pos`);
      assert.equal(left, state.left, `slot ${record.slot} step ${k} energy`);
      assert.equal(state.won, k === record.steps.length - 1 ? true : state.won);
      if (k < record.steps.length - 1) assert.equal(state.won, false, `slot ${record.slot} premature win at ${k}`);
      assert.equal(state.pos % width >= 0, true);
    }
    assert.equal(state.won, true, `slot ${record.slot} terminal win`);
  }
});

test('multi-cell reaction fixture: Ruby Trail first move', () => {
  const maps = buildMaps();
  const record = maps[1];
  assert.equal(record.id, 'story-002');
  assert.equal(record.name, 'Ruby Trail');
  assert.equal(record.route, 'RDLLD');
  assert.equal(record.route[0], 'R');
  assert.deepEqual(record.steps[1], {
    pos: 6,
    cost: 1,
    changes: [1,2,3,6,7,9,10,11].map(i => [i, '.']),
  });
  assert.ok(record.steps[1].changes.length > 1);
});

test('reversal fixture: consecutive opposite directions recorded exactly', () => {
  const maps = buildMaps();
  const record = maps[32];
  assert.equal(record.id, 'bonus-025');
  assert.equal(record.name, 'E07');
  assert.equal(record.route.slice(0, 2), 'LR');
  assert.equal(OPPOSITE[record.route[0]], record.route[1]);
  assert.deepEqual(record.steps[1], {
    pos: 18,
    cost: 1,
    changes: [[9, '.'], [10, '.'], [18, '.'], [27, '.'], [28, '.']],
  });
  assert.deepEqual(record.steps[2], { pos: 19, cost: 0, changes: [] });
});

test('determinism: build/serialize twice and CLI twice are byte-identical', (t) => {
  const tmp = makeTemp(t);
  const a = serializeMaps(buildMaps());
  const b = serializeMaps(buildMaps());
  assert.equal(a, b);
  assert.ok(Buffer.from(a).equals(Buffer.from(b)));
  assert.ok(a.startsWith('[{"slot":0,"id":"story-001","name":"Sapphire Seam","rows":['));
  assert.ok(!/timestamp|generatedAt|createdAt|"date":/i.test(a));
  const parsed = JSON.parse(a);
  assert.deepEqual(Object.keys(parsed[0]), RECORD_KEYS);
  assert.deepEqual(Object.keys(parsed[0].steps[0]), ['pos', 'cost', 'changes']);

  const out1 = path.join(tmp, 'maps1.json');
  const out2 = path.join(tmp, 'nested', 'maps2.json');
  const run1 = runNode([RENDER, '--out', out1]);
  assert.equal(run1.status, 0, run1.stderr);
  const run2 = runNode([RENDER, `--out=${out2}`]);
  assert.equal(run2.status, 0, run2.stderr);
  const bytes1 = fs.readFileSync(out1);
  const bytes2 = fs.readFileSync(out2);
  assert.ok(bytes1.equals(bytes2));
  assert.ok(bytes1.equals(Buffer.from(a)));
});

test('writeMaps creates parent directory and returns maps', (t) => {
  const tmp = makeTemp(t);
  const out = path.join(tmp, 'deep', 'deeper', 'maps.json');
  const maps = writeMaps(out);
  assert.equal(maps.length, 250);
  assert.equal(fs.readFileSync(out, 'utf8'), serializeMaps(maps));
});

test('negative: duplicate solutions slot rejected', (t) => {
  const tmp = makeTemp(t);
  const solutions = JSON.parse(fs.readFileSync(path.join(LEVELS_DIR, 'solutions.json'), 'utf8'));
  solutions[1].slot = 0;
  const bad = path.join(tmp, 'solutions.json');
  fs.writeFileSync(bad, JSON.stringify(solutions));
  assert.throws(() => buildMaps({ solutionsPath: bad }), /duplicate slot 0/);
});

test('negative: mismatched route rejected', (t) => {
  const tmp = makeTemp(t);
  const solutions = JSON.parse(fs.readFileSync(path.join(LEVELS_DIR, 'solutions.json'), 'utf8'));
  solutions[0].route = 'RRR';
  const bad = path.join(tmp, 'solutions.json');
  fs.writeFileSync(bad, JSON.stringify(solutions));
  assert.throws(() => buildMaps({ solutionsPath: bad }), /slot 0 .*route mismatch/);
});

test('negative: duplicate catalog slot rejected', (t) => {
  const tmp = makeTemp(t);
  const levelsDir = path.join(tmp, 'levels');
  copyMinimalLevels(levelsDir);
  const catalog = JSON.parse(fs.readFileSync(path.join(levelsDir, 'catalog.json'), 'utf8'));
  catalog[catalog.length - 1].slot = 0;
  fs.writeFileSync(path.join(levelsDir, 'catalog.json'), JSON.stringify(catalog));
  assert.throws(() => buildMaps({ root: levelsDir }), /duplicate (save )?slot 0/);
});

test('negative: replayLevel rejects non-winning, stationary, and boundary wrap', () => {
  const levels = catalogLevels();
  const first = levels[0];
  assert.throws(() => replayLevel(first, 'RR'), /does not win|non-winning/);

  const stationaryLevel = {
    id: 'test-stationary', name: 'Stationary', limit: 5, conductive: true,
    rows: ['@#s>', 'ssss'],
  };
  assert.throws(() => replayLevel(stationaryLevel, 'R'), /stationary/);

  const wrapLevel = {
    id: 'test-wrap', name: 'Wrap', limit: 5, conductive: true,
    rows: ['@s>', 'sss'],
  };
  assert.throws(() => replayLevel(wrapLevel, 'L'), /out-of-bounds|row-wrap/);
  assert.throws(() => replayLevel(wrapLevel, 'U'), /out-of-bounds|row-wrap/);

  // The approved route still succeeds through the same path.
  const ok = replayLevel(first, first.route);
  assert.equal(ok.steps.length, first.route.length + 1);
  assert.equal(ok.left, 2);
  assert.equal(ok.won, true);
});

test('clean dependency-set build in a fresh tree matches in-process bytes', (t) => {
  const tmp = makeTemp(t);
  const { webDir } = copyMinimalTree(tmp);
  const out = path.join(tmp, 'maps.json');
  const result = runNode([path.join(webDir, 'render.js'), '--out', out]);
  assert.equal(result.status, 0, result.stderr || result.stdout);
  const expected = serializeMaps(buildMaps());
  assert.ok(fs.readFileSync(out).equals(Buffer.from(expected)));
});

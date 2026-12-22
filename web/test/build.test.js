'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const REPO = path.resolve(__dirname, '..', '..');
const WEB = path.join(REPO, 'web');
const { buildProject } = require('../build');
const { buildMaps, serializeMaps } = require('../render');

function tmpDir(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'coreward-build-test-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return dir;
}
function makePublic(dir, omit) {
  const pub = path.join(dir, 'public');
  fs.mkdirSync(path.join(pub, 'assets'), { recursive: true });
  const files = {
    'generator.html': '<html>generator</html>',
    'generator.js': '// generator',
    'assets/coreward-cover.png': 'cover',
    'compression.html': '<html>compression</html>',
    'making.html': '<html>making</html>',
    'index.html': '<html>home</html>',
    'solutions.html': '<html>solutions</html>',
    'site.css': 'body{}',
    'player.js': '// player',
    'solutions.js': '// solutions',
    'tiles.js': '// tiles',
    'assets/x.svg': '<svg/>',
  };
  for (const [name, body] of Object.entries(files)) {
    if (omit === name) continue;
    fs.writeFileSync(path.join(pub, name), body);
  }
  if (omit !== 'coreward.chgame') fs.copyFileSync(path.join(WEB, 'public', 'coreward.chgame'), path.join(pub, 'coreward.chgame'));
  return pub;
}
function listFiles(root, base = root, out = []) {
  for (const e of fs.readdirSync(root, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
    const p = path.join(root, e.name);
    if (e.isDirectory()) listFiles(p, base, out); else out.push(path.relative(base, p));
  }
  return out;
}

test('buildProject copies only public files and replay data, clears stale out', (t) => {
  const dir = tmpDir(t);
  const pub = makePublic(dir);
  fs.writeFileSync(path.join(pub, 'player.js.map'), '{"mappings":""}'); // source map excluded
  const outDir = path.join(dir, 'out');
  fs.mkdirSync(outDir, { recursive: true });
  fs.writeFileSync(path.join(outDir, 'stale-old.html'), 'stale');
  fs.writeFileSync(path.join(outDir, 'old.zip'), 'zip');

  const result = buildProject({ repoRoot: REPO, publicDir: pub, outDir });
  assert.deepEqual(listFiles(outDir).sort(), [
    'assets/coreward-cover.png', 'assets/x.svg', 'compression.html', 'coreward.chgame',
    'generator.html', 'generator.js', 'index.html', 'making.html', 'maps.json', 'openings.json',
    'player.js', 'site.css', 'solutions.html', 'solutions.js', 'tiles.js',
  ]);
  assert.deepEqual(fs.readFileSync(path.join(outDir, 'coreward.chgame')),
    fs.readFileSync(path.join(WEB, 'public', 'coreward.chgame')));
  assert.equal(fs.readFileSync(path.join(outDir, 'maps.json'), 'utf8'), serializeMaps(buildMaps()));
  const openings = JSON.parse(fs.readFileSync(path.join(outDir, 'openings.json'), 'utf8'));
  assert.deepEqual(openings[0], buildMaps()[49]);
  // Keep the worked example in sync with the two approved solutions.
  assert.deepEqual(openings.map(({ route, steps }) => [
    route[0], route.length, steps[1].changes.length,
    steps.filter(s => s.cost).length, steps.reduce((spent, s) => spent + s.cost, 0),
  ]), [['L', 39, 5, 7, 9], ['D', 35, 10, 7, 10]]);
  assert.match(result.verifyOutput, /rev0 offset=\d+/);
});

test('buildProject maps.json byte-identical across two builds', (t) => {
  const dir = tmpDir(t);
  const pub = makePublic(dir);
  const out1 = path.join(dir, 'out1'); const out2 = path.join(dir, 'out2');
  buildProject({ repoRoot: REPO, publicDir: pub, outDir: out1 });
  buildProject({ repoRoot: REPO, publicDir: pub, outDir: out2 });
  assert.deepEqual(fs.readFileSync(path.join(out1, 'maps.json')), fs.readFileSync(path.join(out2, 'maps.json')));
});

test('buildProject fails on missing public dir without output', (t) => {
  const dir = tmpDir(t);
  const outDir = path.join(dir, 'out');
  assert.throws(() => buildProject({ repoRoot: REPO, publicDir: path.join(dir, 'nope'), outDir }), /missing public directory/);
  assert.equal(fs.existsSync(outDir), false);
});

test('buildProject fails on missing cart without partial output', (t) => {
  const dir = tmpDir(t);
  const pub = makePublic(dir, 'coreward.chgame');
  const outDir = path.join(dir, 'out');
  assert.throws(() => buildProject({ repoRoot: REPO, publicDir: pub, outDir }), /missing required public file.*coreward\.chgame/);
  assert.equal(fs.existsSync(outDir), false);
});

test('buildProject fails on missing solutions.js without partial output', (t) => {
  const dir = tmpDir(t);
  const pub = makePublic(dir, 'solutions.js');
  const outDir = path.join(dir, 'out');
  assert.throws(() => buildProject({ repoRoot: REPO, publicDir: pub, outDir }), /solutions\.js/);
  assert.equal(fs.existsSync(outDir), false);
});

test('buildProject refuses unsafe outDir', (t) => {
  const dir = tmpDir(t);
  const pub = makePublic(dir);
  assert.throws(() => buildProject({ repoRoot: REPO, publicDir: pub, outDir: REPO }), /refusing unsafe outDir/);
  assert.throws(() => buildProject({ repoRoot: REPO, publicDir: pub, outDir: pub }), /refusing unsafe outDir/);
});

test('build scripts require no sibling checkout or firmware toolchain', () => {
  for (const file of ['build.js', 'verify_cart.py']) {
    const src = fs.readFileSync(path.join(WEB, file), 'utf8');
    for (const forbidden of ['../CHGame', 'arduino-cli', 'zig', 'cargo']) {
      assert.equal(src.toLowerCase().includes(forbidden.toLowerCase()), false, `${file} must not reference ${forbidden}`);
    }
  }
  const buildSh = fs.readFileSync(path.join(WEB, 'build.sh'), 'utf8');
  assert.match(buildSh, /exec node build\.js/);
  assert.equal(buildSh.toLowerCase().includes('chgame/tools'), false);
});

'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawnSync } = require('node:child_process');

const REPO = path.resolve(__dirname, '..', '..');
const WEB = path.join(REPO, 'web');
const CART = path.join(REPO, 'CHCrystalJam/dist/coreward.chgame');
const VERIFY = path.join(WEB, 'verify_cart.py');
const REFRESH = path.join(WEB, 'refresh_cart.py');

function runVerify(cart, cwd) {
  return spawnSync('python3', [VERIFY, cart], { cwd: cwd || REPO, encoding: 'utf8' });
}
function tmpDir(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'coreward-cart-test-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return dir;
}
// Build a mutated fixture cart with python zipfile (fixture generation only;
// the test harness is node:test and the code under test is verify_cart.py).
function makeCart(dest, mode) {
  const code = `
import json, sys, zipfile
src, dest, mode = sys.argv[1], sys.argv[2], sys.argv[3]
with zipfile.ZipFile(src) as z:
    rev1 = z.read('coreward/rev1.bin'); rev0 = z.read('coreward/rev0.bin')
    info = json.loads(z.read('info.json'))
    picture = z.read(info['games'][0]['cartImage'])
game = info['games'][0]
if mode == 'missing-author':
    del info['author']
elif mode == 'blank-description':
    game['description'] = '   '
elif mode == 'wrong-picture':
    picture = b'invalid'
elif mode == 'oversize':
    rev1 += bytes(50433 - len(rev1))
elif mode == 'missing-rev0':
    game['binaries'] = [b for b in game['binaries'] if b['device'] != 'rev0']
elif mode == 'unknown-rev':
    game['binaries'] = [dict(b, device='rev2') if b['device'] == 'rev0' else b for b in game['binaries']]
elif mode == 'dup-device':
    game['binaries'] = game['binaries'] + [dict(game['binaries'][0])]
elif mode == 'wrong-id':
    game['id'] = 'not-coreward'
elif mode == 'dup-game':
    info['games'] = info['games'] + [dict(game)]
elif mode == 'zeroed-rev1':
    rev1 = bytes(len(rev1))
with zipfile.ZipFile(dest, 'w', zipfile.ZIP_DEFLATED) as z:
    if mode != 'missing-file':
        z.writestr('coreward/rev1.bin', rev1)
        z.writestr('coreward/rev0.bin', rev0)
    else:
        z.writestr('coreward/rev1.bin', rev1)
    if mode == 'gameplay-image':
        z.writestr('menu/puzzle.png', picture)
    if mode != 'missing-picture':
        z.writestr(game['cartImage'], picture)
    z.writestr('info.json', '{invalid' if mode == 'bad-json' else json.dumps(info))
`;
  const r = spawnSync('python3', ['-c', code, CART, dest, mode], { encoding: 'utf8' });
  assert.equal(r.status, 0, r.stderr);
}

test('verify_cart.py accepts shipped cart from repo root', () => {
  const r = runVerify(CART, REPO);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /rev0 offset=\d+/);
  assert.match(r.stdout, /rev1 offset=\d+/);
});

test('verify_cart.py accepts shipped cart from web cwd', () => {
  const r = runVerify('../CHCrystalJam/dist/coreward.chgame', WEB);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /pack=6589 bytes/);
});

for (const mode of ['missing-author', 'blank-description', 'gameplay-image', 'missing-picture', 'wrong-picture', 'oversize', 'missing-rev0', 'missing-file', 'wrong-id', 'zeroed-rev1', 'dup-device', 'dup-game', 'unknown-rev', 'bad-json']) {
  test(`verify_cart.py rejects ${mode} cart`, (t) => {
    const dest = path.join(tmpDir(t), 'bad.chgame');
    makeCart(dest, mode);
    const r = runVerify(dest, REPO);
    assert.notEqual(r.status, 0, `expected failure, stdout=${r.stdout}`);
    assert.match(r.stderr + r.stdout, /error/i);
  });
}

test('refresh_cart.py is deterministic and preserves manifest', (t) => {
  const dir = tmpDir(t);
  const binDir = path.join(dir, 'dist');
  // Fixture bins extracted from the shipped cart (CI input), NOT from any
  // local firmware build output, so this test works in a clean checkout.
  const extract = spawnSync('python3', ['-c',
    "import os,sys,zipfile;" +
    "z=zipfile.ZipFile(sys.argv[1]);" +
    "[os.makedirs(os.path.join(sys.argv[2],r),exist_ok=True) or " +
    "open(os.path.join(sys.argv[2],r,'CHCrystalJam.ino.bin'),'wb')" +
    ".write(z.read('coreward/'+r+'.bin')) for r in ('rev0','rev1')]",
    CART, binDir], { encoding: 'utf8' });
  assert.equal(extract.status, 0, extract.stderr);
  for (const rev of ['rev0', 'rev1']) {
    assert.ok(fs.statSync(path.join(binDir, rev, 'CHCrystalJam.ino.bin')).size > 0, `${rev} fixture extracted`);
  }
  const out1 = path.join(dir, 'a.chgame');
  const out2 = path.join(dir, 'b.chgame');
  for (const out of [out1, out2]) {
    const r = spawnSync('python3', [REFRESH, '--bin-dir', binDir, '--out', out, '--manifest-from', CART], { encoding: 'utf8' });
    assert.equal(r.status, 0, r.stderr);
  }
  assert.deepEqual(fs.readFileSync(out1), fs.readFileSync(out2));
  // Fixed timestamps + manifest preserved (checked via verify + info bytes).
  const v = runVerify(out1, REPO);
  assert.equal(v.status, 0, v.stderr);
  const info = spawnSync('python3', ['-c',
    "import json,sys,zipfile;z=zipfile.ZipFile(sys.argv[1]);" +
    "print([(i.filename,i.date_time) for i in z.infolist()]);" +
    "orig=zipfile.ZipFile(sys.argv[2]);" +
    "assert z.read('info.json')==orig.read('info.json'), 'manifest differs';" +
    "print('manifest-ok')", out1, CART], { encoding: 'utf8' });
  assert.equal(info.status, 0, info.stderr);
  assert.match(info.stdout, /manifest-ok/);
  assert.doesNotMatch(info.stdout, /202[0-9]/);
});

test('refresh_cart.py fails clearly when firmware bins missing', (t) => {
  const dir = tmpDir(t);
  const r = spawnSync('python3', [REFRESH, '--bin-dir', path.join(dir, 'nope'), '--out', path.join(dir, 'x.chgame')], { encoding: 'utf8' });
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /missing or empty firmware binary/);
  assert.equal(fs.existsSync(path.join(dir, 'x.chgame')), false);
});

test('release builds before publishing the generated cart', () => {
  const workflow = fs.readFileSync(path.join(REPO, '.github/workflows/release.yml'), 'utf8');
  const build = workflow.indexOf('uses: ./.github/actions/build-cart');
  assert.ok(build >= 0);
  for (const command of ['upload', 'create']) {
    assert.ok(workflow.indexOf(`gh release ${command} "$TAG" CHCrystalJam/dist/coreward.chgame`) > build);
  }
  assert.equal(fs.existsSync(path.join(WEB, 'public', 'coreward.chgame')), false);
});

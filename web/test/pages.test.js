'use strict';

const makingLinks = [
  'lowpoly-modler', 'CH-ATM/tree/main/CHAtm', 'CH-ATM', 'ATMlib2FX', 'ch-crystal-jam',
].map(repo => 'https://github.com/FreezingSnail/' + repo);
const releaseUrl = 'https://github.com/FreezingSnail/ch-crystal-jam/releases/latest/download/coreward.chgame';
// Pages delivery acceptance: workflow contract, clean artifact build,
// origin + nested-subpath serving, fixture-player decoding, and local
// guide acceptance. No browser, no live external emulator, no remote host:
// the only HTTP traffic is to a loopback server on an ephemeral port.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const crypto = require('node:crypto');
const fs = require('node:fs');
const http = require('node:http');
const os = require('node:os');
const path = require('node:path');

const REPO = path.resolve(__dirname, '..', '..');
const WEB = path.join(REPO, 'web');
const PUB = path.join(WEB, 'public');
const WORKFLOW = path.join(REPO, '.github', 'workflows', 'pages.yml');
const read = (p) => fs.readFileSync(p, 'utf8');
const sha256 = (buf) => crypto.createHash('sha256').update(buf).digest('hex');

const workflow = read(WORKFLOW);
const wfLines = workflow.split('\n');

// --- tiny indentation-aware extraction (no YAML dependency) ---
function jobBlock(name) {
  const start = wfLines.findIndex((l) => l === `  ${name}:`);
  assert.ok(start >= 0, `job ${name} present`);
  let end = wfLines.length;
  for (let i = start + 1; i < wfLines.length; i++) {
    if (/^  [A-Za-z0-9_-]+:\s*$/.test(wfLines[i])) { end = i; break; }
  }
  return wfLines.slice(start, end).join('\n');
}
function topBlock() {
  const jobsAt = wfLines.findIndex((l) => l === 'jobs:');
  assert.ok(jobsAt > 0, 'jobs: present');
  return wfLines.slice(0, jobsAt).join('\n');
}
function stepBlock(block, usesNeedle) {
  const lines = block.split('\n');
  const at = lines.findIndex((l) => l.includes(`uses: ${usesNeedle}`));
  assert.ok(at >= 0, `step ${usesNeedle} present`);
  let start = at;
  while (start > 0 && !/^      - name:/.test(lines[start])) start--;
  let end = lines.length;
  for (let i = at + 1; i < lines.length; i++) {
    if (/^      - name:/.test(lines[i])) { end = i; break; }
  }
  return lines.slice(start, end).join('\n');
}
function listFiles(root, base = root, out = []) {
  for (const e of fs.readdirSync(root, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
    const p = path.join(root, e.name);
    if (e.isDirectory()) listFiles(p, base, out);
    else out.push(path.relative(base, p).split(path.sep).join('/'));
  }
  return out;
}
const MAIN_GATE = "github.ref == 'refs/heads/main' && github.event_name != 'pull_request'";

test('workflow triggers, permissions, concurrency', () => {
  const top = topBlock();
  // triggers: push(main) + pull_request + workflow_dispatch
  assert.match(top, /^on:\s*$/m);
  assert.match(top, /^  push:\s*$/m);
  assert.match(top, /^    branches:\s*$/m);
  assert.match(top, /^      - main\s*$/m);
  assert.match(top, /^  pull_request:\s*$/m);
  assert.match(top, /^  workflow_dispatch:\s*$/m);
  // top-level read-only contents
  assert.match(top, /^permissions:\s*\n  contents: read\s*$/m);
  assert.doesNotMatch(top, /pages:\s*write|id-token:\s*write/);
  // serialized deployments, never cancel in progress
  assert.match(top, /^concurrency:\s*\n  group: pages\s*\n  cancel-in-progress: false\s*$/m);
});

test('workflow job permissions and main-only deployment gate', () => {
  const build = jobBlock('build');
  const deploy = jobBlock('deploy');
  // build: no Pages write credentials at all (inherits top-level contents: read)
  assert.doesNotMatch(build, /pages:\s*write|id-token:\s*write/);
  assert.doesNotMatch(build, /^\s+permissions:/m);
  // deploy: only pages + id-token writes, github-pages environment, main-only
  assert.match(deploy, /^    permissions:\s*\n      pages: write\s*\n      id-token: write\s*$/m);
  assert.doesNotMatch(deploy, /contents:/);
  assert.match(deploy, /environment:\s*\n      name: github-pages\s*\n      url: \$\{\{ steps\.deployment\.outputs\.page_url \}\}/);
  assert.ok(deploy.includes(`if: ${MAIN_GATE}`), 'deploy gated to main non-PR');
  assert.match(deploy, /needs: build/);
  // upload gated the same way, so PR/manual-on-other-branch only validate
  const upload = stepBlock(build, 'actions/upload-pages-artifact@v5');
  assert.ok(upload.includes(`if: ${MAIN_GATE}`), 'upload gated to main non-PR');
  assert.doesNotMatch(workflow, new RegExp(`^ {6}if:.*pull_request.*\n(?!.*${MAIN_GATE.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')})`, 'm'));
});

test('workflow action versions and build/validation steps', () => {
  const build = jobBlock('build');
  const deploy = jobBlock('deploy');
  const versions = [
    'actions/checkout@v7',
    'actions/setup-node@v7',
    'actions/configure-pages@v6',
    './.github/actions/build-cart',
    'actions/upload-pages-artifact@v5',
    'actions/deploy-pages@v5',
  ];
  for (const v of versions) assert.ok(workflow.includes(`uses: ${v}`), v);
  // no stale majors
  for (const stale of ['actions/checkout@v4', 'actions/checkout@v5', 'actions/checkout@v6',
    'actions/setup-node@v4', 'actions/setup-node@v5', 'actions/setup-node@v6',
    'actions/configure-pages@v4', 'actions/configure-pages@v5',
    'actions/upload-pages-artifact@v3', 'actions/upload-pages-artifact@v4',
    'actions/deploy-pages@v3', 'actions/deploy-pages@v4']) {
    assert.ok(!workflow.includes(stale), `stale ${stale} absent`);
  }
  // build steps in order: checkout -> setup-node(24) -> configure-pages -> cart -> tests -> build -> verify out -> upload
  const order = [
    'actions/checkout@v7',
    'actions/setup-node@v7',
    'actions/configure-pages@v6',
    './.github/actions/build-cart',
    'node --test web/test/*.test.js',
    'node web/build.js',
    'python3 web/verify_cart.py web/out/coreward.chgame',
    'actions/upload-pages-artifact@v5',
  ];
  let prev = -1;
  for (const needle of order) {
    const at = build.indexOf(needle);
    assert.ok(at > prev, `order: ${needle} after previous step`);
    prev = at;
  }
  const setup = stepBlock(build, 'actions/setup-node@v7');
  assert.match(setup, /node-version:\s*'24'/);
  // official Pages artifact from web/out alone; official deploy action in deploy job
  const upload = stepBlock(build, 'actions/upload-pages-artifact@v5');
  assert.match(upload, /^          path: web\/out\s*$/m);
  assert.equal((upload.match(/^\s+path:/gm) || []).length, 1, 'single artifact path');
  assert.doesNotMatch(upload, /web\/public|web\/out\/\*\*|\.\s*$/m);
  assert.equal(stepBlock(deploy, 'actions/deploy-pages@v5').includes('actions/deploy-pages@v5'), true);
  // deploy decides artifact: default github-pages artifact name, no generic upload-artifact anywhere
  assert.doesNotMatch(workflow, /uses:\s*actions\/upload-artifact@/);
  assert.doesNotMatch(workflow, /uses:\s*actions\/download-artifact@/);
});

test('Pages delegates compilation and needs no sibling checkout or live emulator', () => {
  for (const bad of ['../CHGame', 'arduino-cli', 'cargo', 'rustc', 'zig build', 'emulator',
    'play.chgame.website', 'CHGame_Emulator', 'http://', 'https://']) {
    assert.ok(!workflow.includes(bad), `absent: ${bad}`);
  }
  assert.doesNotMatch(workflow, /\bzig\b/);
  // cart verifier contract: stdlib zipfile + json in python
  const verifyPy = read(path.join(WEB, 'verify_cart.py'));
  assert.match(verifyPy, /import zipfile/);
  assert.match(verifyPy, /import json/);
  assert.match(verifyPy, /EXPECTED_REVISIONS = \{"rev0", "rev1"\}/);
  assert.match(verifyPy, /\.find\(pack\)/);
  for (const f of ['build.js', 'render.js', 'verify_cart.py']) {
    const src = read(path.join(WEB, f));
    for (const bad of ['../CHGame', 'arduino-cli', 'cargo']) {
      assert.ok(!src.toLowerCase().includes(bad.toLowerCase()), `${f} free of ${bad}`);
    }
  }
});

test('CI inputs exist in a clean checkout and need no host-only files', () => {
  const required = [
    'shared/campaign/rules.js',
    'shared/campaign/lessons.js',
    'shared/campaign/generated-campaign.js',
    'shared/campaign/export-device-pack.js',
    'CHCrystalJam/tools/levels/intake.js',
    'CHCrystalJam/tools/levels/compact.js',
    'CHCrystalJam/tools/levels/catalog.json',
    'CHCrystalJam/tools/levels/solutions.json',
    'web/build.js',
    'web/render.js',
    'web/verify_cart.py',
    'web/refresh_cart.py',
    'CHCrystalJam/docs/cart.png',
    'web/test/fixtures/player.html',
    '.github/workflows/pages.yml',
    'web/public/generator.html',
    'web/public/generator.js',
    'web/public/assets/coreward-cover.png',
    'web/public/index.html',
    'web/public/solutions.html',
    'web/public/site.css',
    'web/public/player.js',
    'web/public/solutions.js',
    'web/public/tiles.js',
    '.github/actions/build-cart/action.yml',
    'web/public/assets/driller.png',
    'web/public/assets/favicon.svg',
    'web/public/assets/starfield.svg',
  ];
  for (const rel of required) assert.ok(fs.existsSync(path.join(REPO, rel)), `input exists: ${rel}`);
  const approved = path.join(REPO, 'CHCrystalJam/tools/levels/approved');
  assert.ok(fs.statSync(approved).isDirectory(), 'approved dir exists');
  assert.ok(listFiles(approved).length > 0, 'approved dir non-empty');
  // build path must not pull host-only candidate/export-trace modules
  for (const rel of ['web/build.js', 'web/render.js', 'web/verify_cart.py',
    'CHCrystalJam/tools/levels/intake.js', 'CHCrystalJam/tools/levels/compact.js',
    'shared/campaign/export-device-pack.js']) {
    const src = read(path.join(REPO, rel));
    assert.doesNotMatch(src, /export-traces/, `${rel} free of export-traces`);
    assert.doesNotMatch(src, /require\([^)]*candidates/, `${rel} free of candidate requires`);
  }
  assert.doesNotMatch(read(path.join(WEB, 'render.js')), /host-only|export-traces/);
});

test('web tests do not depend on other ignored build outputs or host-only sibling paths', () => {
  // Needles built by concatenation so this guard does not self-match.
  const needles = [
    ['CHCrystal' + 'Jam', 'di' + 'st'].join('/'),
    ['CHCrystal' + 'Jam', 'tools/pu' + 'zzles'].join('/'),
    ['tar' + 'get', 'rel' + 'ease'].join('/'),
    ['..', 'CHG' + 'ame'].join('/'),
  ];
  // Also catch segmented path.join style references: after stripping
  // whitespace/quotes those become the comma-separated form.
  const variants = needles.flatMap((n) => [n, n.replace('/', ',')]);
  const testDir = path.join(WEB, 'test');
  const files = fs.readdirSync(testDir).filter((f) => f.endsWith('.test.js')).sort();
  assert.ok(files.includes('cart.test.js'), 'cart.test.js scanned');
  assert.ok(files.includes('pages.test.js'), 'pages.test.js scanned');
  for (const file of files) {
    const src = read(path.join(testDir, file));
    // Drop lines that merely declare forbidden-string lists (they name the
    // needles to assert absence elsewhere, e.g. workflow/build source scans).
    const scrubbed = src.split('\n')
      .filter((l) => !/for\s*\(\s*const\s+(bad|forbidden)\s+of/.test(l))
      .join('\n');
    const normalized = scrubbed.replaceAll('CHCrystalJam/dist/coreward.chgame', '').replace(/[\s'"]/g, '');
    for (const needle of variants) {
      assert.ok(!normalized.includes(needle), `${file} must not reference ${needle} (ignored/host-only path)`);
    }
  }
  // Refresh fixture derives bins from the cart built before tests in CI.
  const cartSrc = read(path.join(testDir, 'cart.test.js'));
  assert.match(cartSrc, /coreward\/rev1\.bin/);
  assert.match(cartSrc, /coreward\/rev0\.bin/);
  assert.match(cartSrc, /--bin-dir/);
  assert.match(cartSrc, /--manifest-from/);
});

test('production player URL is fixed single HTTPS value, guide needs no emulator host', () => {
  const player = require(path.join(PUB, 'player.js'));
  assert.equal(player.configuredPlayerURL, 'https://play.chgame.website/CHGame_Emulator.html');
  assert.equal(new URL(player.configuredPlayerURL).origin, 'https://play.chgame.website');
  const playerJs = read(path.join(PUB, 'player.js'));
  assert.equal(playerJs.split(player.configuredPlayerURL).length - 1, 1, 'configured URL occurs once in player.js');
  assert.doesNotMatch(playerJs, /URLSearchParams|location\.search|searchParams\.get/);
  // solutions guide has zero external/emulator references
  const solJs = read(path.join(PUB, 'solutions.js'));
  assert.doesNotMatch(solJs, /https?:\/\//);
  assert.doesNotMatch(solJs, /play\.chgame\.website|CHGame_Emulator/);
  assert.doesNotMatch(solJs, /\bfetch\s*\(\s*['"`]https?:/);
});

test('clean build + loopback serving at origin and nested prefix + fixture player', async (t) => {
  const { buildProject } = require('../build');
  const player = require(path.join(PUB, 'player.js'));
  global.window = global;
  require(path.join(REPO, 'shared', 'campaign', 'tiles.js'));
  const S = require(path.join(PUB, 'solutions.js'));

  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'coreward-pages-test-'));
  t.after(() => fs.rmSync(tmp, { recursive: true, force: true }));
  const outDir = path.join(tmp, 'out');
  const out2Dir = path.join(tmp, 'out2');
  buildProject({ outDir });
  // byte-identical maps on rebuild (deterministic)
  buildProject({ outDir: out2Dir });
  assert.deepEqual(
    fs.readFileSync(path.join(outDir, 'maps.json')),
    fs.readFileSync(path.join(out2Dir, 'maps.json')),
    'maps.json rebuild byte-identical');

  // artifact = exactly public files + replay data; no maps/zips/fixtures/runtime leftovers
  const expected = [...listFiles(PUB), 'coreward.chgame', 'maps.json', 'openings.json'].sort();
  const actual = listFiles(outDir).sort();
  assert.deepEqual(actual, expected);
  for (const rel of actual) {
    assert.ok(!rel.endsWith('.map'), `no source map: ${rel}`);
    assert.ok(!rel.endsWith('.zip'), `no zip: ${rel}`);
    assert.ok(!rel.includes('test'), `no test fixture: ${rel}`);
    for (const bad of ['core.wasm', 'emulator.js', 'bridge.c', 'export-traces'])
      assert.ok(!path.basename(rel).includes(bad), `absent ${bad}: ${rel}`);
  }
  // cart bytes preserved
  const cartPub = fs.readFileSync(path.join(REPO, 'CHCrystalJam/dist/coreward.chgame'));
  const cartOut = fs.readFileSync(path.join(outDir, 'coreward.chgame'));
  assert.equal(sha256(cartOut), sha256(cartPub));
  assert.deepEqual(cartOut, cartPub);

  const maps = JSON.parse(read(path.join(outDir, 'maps.json')));
  assert.equal(maps.length, 250);

  const fixtureHtml = read(path.join(WEB, 'test', 'fixtures', 'player.html'));
  const recorded = []; // {rawUrl, pathname, params}
  const server = http.createServer((req, res) => {
    const url = new URL(req.url, 'http://127.0.0.1');
    recorded.push({ rawUrl: req.url, pathname: url.pathname, params: url.searchParams });
    let rel = null;
    if (url.pathname === '/__fixture__/player.html') {
      res.writeHead(200, { 'content-type': 'text/html' }); res.end(fixtureHtml); return;
    }
    for (const prefix of ['/ch-crystal-jam/out/', '/out/']) {
      if (url.pathname.startsWith(prefix)) { rel = url.pathname.slice(prefix.length); break; }
    }
    if (rel === null || rel === '' ) rel = 'index.html';
    if (rel === null) { res.writeHead(404); res.end('nf'); return; }
    const file = path.join(outDir, decodeURIComponent(rel));
    if (!file.startsWith(outDir) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
      res.writeHead(404); res.end('nf'); return;
    }
    const ext = path.extname(file);
    const type = ext === '.html' ? 'text/html' : ext === '.css' ? 'text/css'
      : ext === '.js' ? 'text/javascript' : ext === '.svg' ? 'image/svg+xml'
      : ext === '.chgame' ? 'application/octet-stream' : ext === '.json' ? 'application/json' : 'text/plain';
    res.writeHead(200, { 'content-type': type });
    res.end(fs.readFileSync(file));
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  t.after(async () => { server.closeAllConnections?.(); await new Promise((r) => server.close(r)); });
  const port = server.address().port;
  const origin = `http://127.0.0.1:${port}`;
  const prefixes = ['/out', '/ch-crystal-jam/out'];

  const fetchOk = async (url) => {
    const res = await fetch(url, { headers: { connection: 'close' } });
    assert.equal(res.status, 200, `${url} -> 200 (got ${res.status})`);
    return res;
  };

  for (const prefix of prefixes) {
    const files = ['index.html', 'solutions.html', 'generator.html', 'compression.html', 'making.html', 'site.css', 'player.js', 'solutions.js', 'tiles.js',
      'generator.js', 'openings.json', 'maps.json', 'coreward.chgame', ...listFiles(path.join(outDir, 'assets')).map((a) => `assets/${a}`)];
    for (const rel of files) {
      const res = await fetchOk(`${origin}${prefix}/${rel}`);
      const body = Buffer.from(await res.arrayBuffer());
      assert.deepEqual(body, fs.readFileSync(path.join(outDir, rel)), `${prefix}/${rel} bytes match artifact`);
    }
    // relative links in all documents resolve inside this prefix
    for (const doc of ['index.html', 'solutions.html', 'generator.html', 'compression.html', 'making.html']) {
      const docUrl = `${origin}${prefix}/${doc}`;
      const html = await (await fetchOk(docUrl)).text();
      // no accidental root-relative references
      assert.doesNotMatch(html, /(?:href|src)="\/(?!\/)/, `${doc} no root-relative @ ${prefix}`);
      assert.doesNotMatch(html, /["']\/(?:assets|maps\.json|coreward\.chgame|index\.html|solutions\.html)/, `${doc} no root-absolute site path @ ${prefix}`);
      const refs = [...html.matchAll(/(?:href|src)="([^"]+)"/g)].map((m) => m[1])
        .filter((r) => r && !r.startsWith('#') && r !== 'about:blank');
      for (const ref of refs) {
        if (ref === releaseUrl || (doc === 'making.html' && makingLinks.includes(ref))) continue;
        const resolved = new URL(ref, docUrl);
        assert.equal(resolved.origin, origin, `${ref} stays local`);
        assert.ok(resolved.pathname.startsWith(`${prefix}/`), `${ref} resolves under ${prefix}: ${resolved.pathname}`);
        await fetchOk(resolved.href);
      }
    }
    // data-maps-url resolves nested and yields 250 records
    const solHtml = await (await fetchOk(`${origin}${prefix}/solutions.html`)).text();
    const m = solHtml.match(/data-maps-url="([^"]+)"/);
    assert.ok(m, 'data-maps-url present');
    const mapsUrl = new URL(m[1], `${origin}${prefix}/solutions.html`);
    assert.equal(mapsUrl.pathname, `${prefix}/maps.json`);
    const fetchedMaps = JSON.parse(await (await fetchOk(mapsUrl.href)).text());
    assert.equal(fetchedMaps.length, 250);
  }

  // no root-relative refs in JS/CSS shipped files
  for (const rel of ['site.css', 'player.js', 'solutions.js']) {
    const text = read(path.join(outDir, rel));
    assert.doesNotMatch(text, /(?:href|src)="\//, `${rel} no root-relative href/src`);
    assert.doesNotMatch(text, /url\(\s*["']?\//, `${rel} no root-relative url()`);
    assert.doesNotMatch(text, /["']\/(?:assets|maps\.json)\b/, `${rel} no root-absolute asset path`);
  }
  assert.doesNotMatch(read(path.join(PUB, 'site.css')), /url\(["']?\//);

  // fixture player: decoded rom/board for both prefixes, trailing-slash and /index.html bases
  const fixtureUrl = `${origin}/__fixture__/player.html`;
  const cases = [
    [`${origin}/out/`, `${origin}/out/coreward.chgame`],
    [`${origin}/out/index.html`, `${origin}/out/coreward.chgame`],
    [`${origin}/ch-crystal-jam/out/`, `${origin}/ch-crystal-jam/out/coreward.chgame`],
    [`${origin}/ch-crystal-jam/out/index.html`, `${origin}/ch-crystal-jam/out/coreward.chgame`],
  ];
  for (const [baseURI, expectedCart] of cases) {
    recorded.length = 0;
    const cart = player.resolveCartUrl(baseURI);
    assert.equal(cart.href, expectedCart, `resolveCartUrl(${baseURI})`);
    const url = player.buildPlayerUrl(fixtureUrl, cart.href);
    assert.ok(!url.toString().includes('%253A'), `not double-encoded: ${url}`);
    assert.ok(!url.toString().includes('%252F'), `not double-encoded slash: ${url}`);
    const res = await fetchOk(url.toString());
    const body = await res.text();
    assert.match(body, /URLSearchParams/);
    const hit = recorded.find((r) => r.pathname === '/__fixture__/player.html');
    assert.ok(hit, 'fixture received request');
    assert.equal(hit.params.get('rom'), expectedCart, 'decoded rom is absolute cart URL under correct prefix');
    assert.equal(hit.params.get('board'), 'rev1');
    assert.ok(!hit.rawUrl.includes('%253A'), 'raw query not double-encoded');
    // decoded rom actually fetches the cart on this server
    await fetchOk(hit.params.get('rom'));
  }

  // fallback links remain visible in index (direct / download / solutions)
  const indexHtml = read(path.join(PUB, 'index.html'));
  assert.match(indexHtml, /id="player-direct-link"[^>]*>Open player in new tab<\/a>/);
  assert.ok(indexHtml.includes(`href="${releaseUrl}">Download Coreward (.chgame)</a>`));
  assert.match(indexHtml, /Stuck\? View solutions/);
  assert.doesNotMatch(indexHtml, /player-direct-link"[^>]*hidden/);

  // guide acceptance on maps served from the artifact (pure exports, no emulator host)
  guideAcceptance(S, maps);
});

function guideAcceptance(S, maps) {
  const cases = [
    [1, 'Tutorial'], [8, 'Tutorial'], [9, 'Medium'], [26, 'Medium'],
    [27, 'Expert'], [49, 'Expert'], [50, 'Super Expert'], [250, 'Super Expert'],
  ];
  for (const [n, tier] of cases) {
    assert.equal(S.parseHash(`#${n}`), n, `#${n} parses`);
    const rec = S.resolvePuzzle(maps, n);
    assert.ok(rec, `puzzle ${n} resolves`);
    assert.equal(rec.slot, n - 1, `puzzle ${n} -> slot ${n - 1}`);
    assert.equal(S.primaryLabel(rec), String(n), `primary label is global number ${n}`);
    assert.equal(S.tierFor(n).name, tier, `tier boundary ${n}`);
    const init = S.reconstructBoard(rec, 0);
    const term = S.reconstructBoard(rec, rec.route.length);
    assert.equal(term.won, true, `puzzle ${n} terminal wins`);
    assert.equal(term.gemsLeft, 0);
    assert.equal(init.pos, rec.start);
    assert.equal(S.renderBoardSVG(rec, 0), S.renderBoardSVG(rec, 0), `puzzle ${n} render deterministic`);
  }
  for (const bad of ['#0', '#251', '#abc']) {
    assert.equal(S.parseHash(bad), null, `${bad} invalid -> directory`);
    assert.equal(S.resolvePuzzle(maps, S.parseHash(bad)), null);
  }
  assert.equal(S.resolvePuzzle(maps, 0), null);
  assert.equal(S.resolvePuzzle(maps, 251), null);

  // search by number and by name
  const entries = S.directoryEntries(maps);
  assert.equal(entries.length, 250);
  assert.ok(S.searchPuzzles(entries, '42').some((e) => e.number === 42), 'search by number');
  assert.ok(S.searchPuzzles(entries, 'dirt').some((e) => e.number === 1), 'search by name');
  const name1 = entries[0].name;
  assert.ok(S.searchPuzzles(entries, name1).some((e) => e.number === 1), `search by full name ${name1}`);

  // rewind / spoiler reset through guide controller
  const rec = S.resolvePuzzle(maps, 1);
  const st = S.createGuideState(rec);
  S.showFullSolution(st);
  assert.equal(st.revealed, true);
  S.playGuide(st);
  assert.equal(st.playing, true);
  S.seekGuide(st, 2);
  assert.equal(st.step, 2);
  assert.equal(st.playing, false, 'seek stops playback');
  assert.deepEqual(S.reconstructBoard(rec, st.step), S.reconstructBoard(rec, 2), 'rewind recomputes board');
  S.stepBack(st);
  assert.equal(st.step, 1);
  S.playGuide(st);
  assert.equal(st.playing, true);
  S.hideSolution(st);
  assert.deepEqual([st.step, st.revealed, st.playing], [0, false, false], 'hide resets step/route/playing');
  // navigate also resets everything
  S.showFullSolution(st); S.playGuide(st); S.seekGuide(st, 3);
  S.navigateGuide(st, S.resolvePuzzle(maps, 8));
  assert.deepEqual([st.step, st.revealed, st.playing, st.number], [0, false, false, 8], 'navigate resets');

  // keyboard/accessibility: native buttons + labelled range, shared header/footer
  const solHtml = read(path.join(PUB, 'solutions.html'));
  const indexHtml = read(path.join(PUB, 'index.html'));
  for (const id of ['show-hint', 'show-full-solution', 'hide-solution', 'step-back', 'step-next', 'play-pause', 'reset-guide']) {
    assert.match(solHtml, new RegExp(`<button id="${id}" type="button">`), `native button ${id}`);
  }
  assert.match(solHtml, /<label for="step-slider">Solution step<\/label>\s*<input id="step-slider" type="range"[^>]*aria-label="Solution step"/);
  const extract = (src, tag) => src.match(new RegExp(`<${tag}[\\s\\S]*?</${tag}>`))[0];
  assert.equal(extract(indexHtml, 'header'), extract(solHtml, 'header'), 'shared header');
  assert.equal(extract(indexHtml, 'footer'), extract(solHtml, 'footer'), 'shared footer');
}

test('Making Coreward links to the project and tools on GitHub', () => {
  const html = read(path.join(PUB, 'making.html'));
  for (const url of makingLinks) assert.ok(html.includes(`href="${url}"`), url);
});

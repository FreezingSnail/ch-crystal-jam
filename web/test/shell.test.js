'use strict';

const releaseUrl = 'https://github.com/FreezingSnail/ch-crystal-jam/releases/latest/download/coreward.chgame';
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const { spawnSync } = require('node:child_process');
const root = path.join(__dirname, '..');
const pub = path.join(root, 'public');
const read = (p) => fs.readFileSync(p, 'utf8');
const PLAYER_URL = 'https://play.chgame.website/CHGame_Emulator.html';
const indexHtml = read(path.join(pub, 'index.html'));
const articles = ['generator.html', 'compression.html', 'making.html'].map(file => read(path.join(pub, file)));
const solutionsHtml = read(path.join(pub, 'solutions.html'));
const css = read(path.join(pub, 'site.css'));
const playerJs = read(path.join(pub, 'player.js'));
const player = require(path.join(pub, 'player.js'));

function extract(html, tag) {
  const m = html.match(new RegExp(`<${tag}[\\s\\S]*?</${tag}>`));
  assert.ok(m, tag + ' present');
  return m[0];
}
function walk(dir) {
  let out = [];
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) out = out.concat(walk(p));
    else out.push(p);
  }
  return out;
}

test('semantic basics and latest release on every page', () => {
  for (const html of [indexHtml, solutionsHtml, ...articles]) {
    assert.match(html, /<!DOCTYPE html>/i);
    assert.ok(extract(html, 'footer').includes(releaseUrl));
    assert.match(html, /<html lang="en">/);
    assert.match(html, /<header[\s>]/);
    assert.match(html, /<nav[\s>]/);
    assert.match(html, /<main id="main">/);
    assert.match(html, /<footer[\s>]/);
    assert.match(html, /<h1>/);
    assert.match(html, /class="skip-link" href="#main"/);
    assert.match(html, /<meta name="viewport"/);
    assert.match(html, /<link rel="stylesheet" href="\.\/site\.css">/);
  }
});

test('shared exact header nav footer', () => {
  for (const tag of ['header', 'footer']) {
    for (const html of [solutionsHtml, ...articles]) {
      assert.equal(extract(indexHtml, tag), extract(html, tag), tag + ' identical');
      assert.ok(extract(html, tag).includes('./generator.html'));
      assert.ok(extract(html, tag).includes('./compression.html'));
      assert.ok(extract(html, tag).includes('./making.html'));
    }
  }
  const header = extract(indexHtml, 'header');
  assert.match(header, /<a href="\.\/index\.html">Play<\/a>/);
  assert.match(header, /<a href="\.\/solutions\.html">Solutions<\/a>/);
  // Play/Solutions lead nav
  assert.ok(header.indexOf('>Play<') < header.indexOf('>Solutions<'));
});

test('index player iframe and fallbacks', () => {
  assert.ok(indexHtml.includes('src="./assets/coreward-cover.png"'));
  assert.ok(read(path.join(pub, 'making.html')).includes('src="./assets/coreward-cover.png"'));
  assert.match(indexHtml, /<iframe id="game-frame"[^>]*title="Coreward game player"[^>]*allowfullscreen/);
  assert.match(indexHtml, /Click the game to use the keyboard/);
  assert.match(indexHtml, /id="player-direct-link"[^>]*target="_blank"[^>]*rel="noopener"[^>]*>Open player in new tab<\/a>/);
  assert.ok(indexHtml.includes(`href="${releaseUrl}">Download Coreward (.chgame)</a>`));
  assert.match(indexHtml, /href="\.\/solutions\.html" target="_blank" rel="noopener">Stuck\? View solutions/);
  // fallback visible: not hidden via css/js
  assert.doesNotMatch(indexHtml, /player-direct-link"[^>]*hidden|style="display:\s*none"/);
  assert.doesNotMatch(playerJs, /style\.display|\.hidden\s*=|classList\.add\(['"]hidden/);
  // controls
  for (const s of ['A or Z', 'Drill', 'S or X', 'Undo', 'Enter or Space', 'Pause menu', 'Shift', 'Zoom'])
    assert.ok(indexHtml.includes(s), s);
  assert.match(indexHtml, /Arrows[\s\S]*?Move/);
  assert.doesNotMatch(indexHtml, /saving|browser storage|survives a reload/i);
});

test('solutions shell', () => {
  assert.match(solutionsHtml, /<div id="solutions-app" data-maps-url="\.\/maps\.json">/);
  assert.match(solutionsHtml, /<script src="\.\/solutions\.js" defer><\/script>/);
  assert.match(solutionsHtml, /<noscript>[\s\S]*?JavaScript/);
  assert.doesNotMatch(solutionsHtml, /player\.js/);
  assert.doesNotMatch(solutionsHtml, /game-frame/);
});

test('config single exact URL, fixed origin, no query override', () => {
  const files = walk(pub);
  let count = 0;
  for (const f of files) {
    const c = read(f).split(PLAYER_URL).length - 1;
    count += c;
    if (c) assert.ok(f.endsWith('player.js'), 'URL only in player.js: ' + f);
  }
  assert.equal(count, 1);
  assert.match(playerJs, /const configuredPlayerURL = 'https:\/\/play\.chgame\.website\/CHGame_Emulator\.html'/);
  assert.equal(player.configuredPlayerURL, PLAYER_URL);
  assert.equal(new URL(player.configuredPlayerURL).origin, 'https://play.chgame.website');
  // no reading frame URL from query params in player.js
  assert.doesNotMatch(playerJs, /URLSearchParams|location\.search|searchParams\.get/);
  // buildPlayerUrl uses searchParams.set only
  assert.match(playerJs, /searchParams\.set\('rom', cartHref\)/);
  assert.match(playerJs, /searchParams\.set\('board', 'rev1'\)/);
});

test('no emulator runtime files in public', () => {
  const names = walk(pub).map((f) => path.basename(f));
  for (const bad of ['core.wasm', 'emulator.js', 'emulator-license.txt', 'bridge.c', 'test.js'])
    assert.ok(!names.includes(bad), bad + ' absent');
});

test('resolveCartUrl bases', () => {
  const cases = [
    ['https://example.com/', 'https://example.com/coreward.chgame'],
    ['https://example.com/index.html', 'https://example.com/coreward.chgame'],
    ['https://user.github.io/ch-crystal-jam/', 'https://user.github.io/ch-crystal-jam/coreward.chgame'],
    ['https://user.github.io/ch-crystal-jam/index.html', 'https://user.github.io/ch-crystal-jam/coreward.chgame'],
    ['https://user.github.io/ch-crystal-jam/sub/path/', 'https://user.github.io/ch-crystal-jam/sub/path/coreward.chgame'],
    ['https://custom.example/games/play/', 'https://custom.example/games/play/coreward.chgame'],
  ];
  for (const [base, expected] of cases) {
    const cart = player.resolveCartUrl(base);
    assert.ok(cart instanceof URL);
    assert.equal(cart.href, expected, base);
  }
});

test('buildPlayerUrl decoded rom, board, no double encoding', () => {
  const cart = player.resolveCartUrl('https://user.github.io/ch-crystal-jam/');
  const url = player.buildPlayerUrl(player.configuredPlayerURL, cart.href);
  assert.equal(url.origin, 'https://play.chgame.website');
  assert.equal(url.pathname, '/CHGame_Emulator.html');
  assert.equal(url.searchParams.get('rom'), cart.href);
  assert.equal(url.searchParams.get('board'), 'rev1');
  assert.ok(!url.toString().includes('%253A'), url.toString());
  assert.ok(!url.toString().includes('%252F'));
  // single building source for iframe/direct: initPlayer returns same string
});

test('initPlayer fake document captures equal src/href, fallback visible', () => {
  function fakeEl(id) {
    return { id, attrs: {}, setAttribute(k, v) { this.attrs[k] = v; this[k] = v; } };
  }
  const iframe = fakeEl('game-frame'); const link = fakeEl('player-direct-link');
  const els = { 'game-frame': iframe, 'player-direct-link': link };
  const doc = {
    baseURI: 'https://user.github.io/ch-crystal-jam/sub/index.html',
    getElementById: (id) => els[id] || null,
    querySelector: () => null,
  };
  const url = player.initPlayer(doc);
  assert.equal(iframe.src, url);
  assert.equal(link.href, url);
  assert.equal(iframe.src, link.href);
  assert.equal(link.target, '_blank');
  assert.equal(link.rel, 'noopener');
  const parsed = new URL(url);
  assert.equal(parsed.searchParams.get('rom'), 'https://user.github.io/ch-crystal-jam/sub/coreward.chgame');
  assert.equal(parsed.searchParams.get('board'), 'rev1');
  // fallback not hidden
  assert.notEqual(link.hidden, true);
  assert.ok(!(link.style && link.style.display === 'none'));
});

test('local assets exist and referenced, no external/scripts in svg', () => {
  for (const rel of ['assets/starfield.svg', 'assets/favicon.svg']) {
    const p = path.join(pub, rel);
    assert.ok(fs.existsSync(p), rel);
    const svg = read(p);
    assert.match(svg, /<svg/);
    assert.doesNotMatch(svg, /<script|href="http|https?:\/\/(?!www\.w3\.org)/);
    // xmlns w3 is identifier only; strip before external check already handled
  }
  for (const page of [indexHtml, solutionsHtml, ...articles]) assert.match(page, /class="masthead"/);
  assert.ok(css.includes('./assets/driller.png'));
  const sheet = fs.readFileSync(path.join(pub, 'assets/driller.png'));
  // PNG IHDR dimensions for nine full-resolution frames.
  assert.equal(sheet.readUInt32BE(16), 9 * 120);
  assert.equal(sheet.readUInt32BE(20), 120);
  assert.match(indexHtml, /\.\/assets\/favicon\.svg/);
  assert.match(css, /url\("\.\/assets\/starfield\.svg"\)/);
  // no external fonts/images/cdn in public html/css
  for (const f of [indexHtml, solutionsHtml, css]) {
    assert.doesNotMatch(f.replaceAll(`href="${releaseUrl}"`, ""), /https?:\/\//);
    assert.doesNotMatch(f, /@import|fonts\.googleapis|cdn\./i);
  }
});

test('css focus, responsive, player height and reduced motion', () => {
  assert.match(css, /:focus-visible/);
  assert.match(css, /@media \(max-width: 640px\)/);
  assert.match(css, /max-width:\s*100%/);
  assert.ok(css.includes('@media (prefers-reduced-motion: no-preference)'));
  assert.doesNotMatch(css, /\.player-frame\s*\{[^}]*max-height/);
  assert.match(css, /flex-direction:\s*column/);
});

test('crystal tutorial uses shipped tile sprites', () => {
  const svgPath = path.join(pub, 'assets', 'crystal-tutorial.svg');
  assert.ok(fs.existsSync(svgPath), 'tutorial asset exists');
  const svg = read(svgPath);
  assert.match(indexHtml, /id="crystal-tutorial"/);
  assert.match(indexHtml, /src="\.\/assets\/crystal-tutorial\.svg"/);
  for (const id of ['spr-rig', 'spr-s', 'spr-r', 'spr-g', 'spr-a']) {
    assert.ok(svg.includes(`<g id="${id}">`), `sprite group ${id}`);
  }
  for (const name of ['SAPPHIRE', 'RUBY', 'EMERALD', 'AMETHYST']) {
    assert.ok(svg.includes(name), `tutorial explains ${name}`);
  }
  for (const other of ['Topaz', 'Rose Quartz', 'Aquamarine']) {
    assert.ok(!svg.includes(other), `tutorial leaves ${other} unexplained`);
  }
  assert.doesNotMatch(svg, /<script|https?:\/\/(?!www\.w3\.org)/);
  const script = path.join(root, '..', 'CHCrystalJam', 'tools', 'art', 'crystal-tutorial.js');
  const check = spawnSync(process.execPath, [script, '--check'], { encoding: 'utf8' });
  assert.equal(check.status, 0, check.stderr || check.stdout);
});

test('fixture player reads decoded rom/board', () => {
  const fx = read(path.join(__dirname, 'fixtures', 'player.html'));
  assert.match(fx, /URLSearchParams/);
  assert.match(fx, /params\.get\('rom'\)/);
  assert.match(fx, /params\.get\('board'\)/);
  assert.match(fx, /id="rom"/);
  assert.match(fx, /id="board"/);
  assert.match(fx, /textContent/);
});

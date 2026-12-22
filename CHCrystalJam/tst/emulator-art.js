#!/usr/bin/env node
'use strict';

const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');

const ROOT = path.resolve(__dirname, '..');
const OUT = path.resolve(ROOT, 'build/parity');
function resolveHeadless() {
  const env = process.env.CHG_HEADLESS || process.env.HEADLESS;
  if (env) return path.resolve(ROOT, env);
  const candidates = [
    path.resolve(ROOT, '../../emulator/build/chg_headless'),
    path.resolve(ROOT, '../emulator/build/chg_headless'),
  ];
  return candidates.find((candidate) => fs.existsSync(candidate)) || candidates[0];
}
const HEADLESS = resolveHeadless();

function fatal(message) {
  console.error(`FAIL: ${message}`);
  process.exit(1);
}

function parsePpm(file) {
  const bytes = fs.readFileSync(file);
  let at = 0;
  const token = () => {
    while (at < bytes.length) {
      if (bytes[at] === 35) {
        while (at < bytes.length && bytes[at] !== 10) at++;
      } else if ([9, 10, 13, 32].includes(bytes[at])) at++;
      else break;
    }
    const start = at;
    while (at < bytes.length && ![9, 10, 13, 32].includes(bytes[at])) at++;
    return bytes.subarray(start, at).toString('ascii');
  };
  const magic = token();
  const width = Number(token());
  const height = Number(token());
  const max = Number(token());
  if (magic !== 'P6' || width !== 128 || height !== 128 || max !== 255) {
    throw new Error(`unexpected PPM header in ${file}`);
  }
  at++;
  const data = bytes.subarray(at, at + width * height * 3);
  if (data.length !== width * height * 3) throw new Error(`short PPM ${file}`);
  return data;
}

let rgba;
function setupBrowserRenderer() {
  global.window = global;
  rgba = new Uint8ClampedArray(128 * 128 * 4);
  const context = {
    createImageData: () => ({ data: new Uint8ClampedArray(128 * 128 * 4) }),
    putImageData: (image) => rgba.set(image.data),
  };
  global.document = { getElementById: () => ({ getContext: () => context }) };
  global.Puzzles = require('../../shared/campaign/rules.js');
  require('../../shared/campaign/lessons.js');
  require('../../shared/campaign/generated-campaign.js');
  require('../prototypes/expedition/pixels.js');
  require('../../shared/campaign/tiles.js');
  require('../../shared/campaign/render.js');
}

function browserFrame(board, overview, tick, aimUp = false) {
  rgba.fill(0);
  const state = global.Puzzles.create(board.mode, 0, board);
  if (aimUp) global.Puzzles.input(state, 'up');
  global.drawPuzzle(state, null, 0, tick, 100, overview);
  const ppm = Buffer.alloc(15 + 128 * 128 * 3);
  const header = Buffer.from('P6\n128 128\n255\n');
  header.copy(ppm);
  let out = header.length;
  for (let i = 0; i < rgba.length; i += 4) {
    ppm[out++] = rgba[i]; ppm[out++] = rgba[i + 1]; ppm[out++] = rgba[i + 2];
  }
  return ppm.subarray(0, out);
}

function capture(boardName, board, boardRev, presses, overview = false, seconds = 4.3) {
  const dir = path.join(OUT, boardName + (overview ? '-full-map' : ''), boardRev);
  fs.mkdirSync(dir, { recursive: true });
  const ppmPath = path.join(dir, 'emulator.ppm');
  const binary = path.join(ROOT, 'dist', boardRev, 'CHCrystalJam.ino.bin');
  if (!fs.existsSync(binary)) fatal(`missing ${binary}; build ${boardRev} first`);
  const args = [binary, String(seconds), ppmPath, '--board', boardRev];
  for (const press of presses) args.push('--press', press);
  const result = spawnSync(HEADLESS, args, { encoding: 'utf8' });
  if (result.status !== 0) fatal(`${boardName}/${boardRev} emulator failed: ${result.stderr || result.stdout}`);
  fs.writeFileSync(path.join(dir, 'emulator.log'), `${result.stdout || ''}${result.stderr || ''}`);
  const emulator = parsePpm(ppmPath);
  const browserPath = path.join(dir, 'browser.ppm');
  // Each input script enters gameplay at a different time before the 4.3s capture.
  const tick = {'super-21': 22, 'expert-1': 31, 'tutorial-1': 28, 'sapphire-seam': boardRev === 'rev0' ? 30 : 29, 'sapphire-aim': boardRev === 'rev0' ? 30 : 29}[boardName];
  const aimed = boardName === 'sapphire-aim';
  const rendered = browserFrame(board, overview, tick, aimed);
  const repeated = browserFrame(board, overview, tick, aimed);
  if (!rendered.equals(repeated)) fatal(`${boardName}: repeated browser render differs`);
  fs.writeFileSync(browserPath, rendered);
  const browser = parsePpm(browserPath);
  if (boardName === 'sapphire-aim') {
    const state = global.Puzzles.create(board.mode, 0, board);
    global.Puzzles.input(state, 'up');
    const colors = new Set();
    for (const index of global.Puzzles.target(state).hit) {
      const x = 16 + index % state.width * 12;
      const y = 21 + Math.floor(index / state.width) * 12;
      const offset = (y + 5) * 128 * 3 + (x + 5) * 3;
      const device = [...emulator.subarray(offset, offset + 3)].join(',');
      const rendered = [...browser.subarray(offset, offset + 3)].join(',');
      if ([...emulator.subarray(offset, offset + 3)].some((channel, i) =>
        Math.abs(channel - browser[offset + i]) > 12))
        fatal(`${boardName}/${boardRev}: ripple corner mismatch at gem ${index}`);
      colors.add(rendered);
    }
    if (colors.size < 2) fatal(`${boardName}/${boardRev}: bright and dim ripple corners were not both captured`);
  }
  if (boardName === 'sapphire-seam') {
    // The five shared edges of the six sapphires in Tutorial 2 stay clear.
    for (const [x,y] of [[46,69], [58,69], [64,51], [64,63], [40,75]]) {
      const offset = (128*y+x)*3;
      for (const frame of [emulator, browser]) {
        if (!frame.subarray(offset, offset+3).equals(frame.subarray(0,3)))
          fatal(`${boardName}/${boardRev}: connector at ${x},${y}`);
      }
    }
  }
  if (boardName === 'expert-1' && !overview) checkAmethysts(board, emulator, browser);
  let same = 0;
  const minX = overview ? 2 : 10, maxX = overview ? 125 : 117;
  const minY = overview ? 12 : 15, maxY = overview ? 115 : 110;
  const total = (maxX - minX + 1) * (maxY - minY + 1);
  for (let y = minY; y <= maxY; y++) for (let x = minX; x <= maxX; x++) {
    const offset = (y * 128 + x) * 3;
    if ([0, 1, 2].every((channel) => Math.abs(emulator[offset + channel] - browser[offset + channel]) <= 12)) same++;
  }
  const ratio = same / total;
  console.log(`${ratio >= 0.98 ? 'PASS' : 'FAIL'} ${boardName}/${boardRev}: ${(ratio * 100).toFixed(2)}% matching pixels`);
  if (ratio < 0.98) fatal(`${boardName}/${boardRev} pixel parity below 98%`);
}

function checkAmethysts(board, emulator, browser) {
  const state = global.Puzzles.create(board.mode, 0, board);
  const view = global.Puzzles.viewport(state);
  const amethysts = [];
  for (let row = view.y; row < Math.min(view.y + global.Puzzles.H, board.rows.length); row++) {
    for (let col = view.x; col < Math.min(view.x + global.Puzzles.W, board.rows[0].length); col++) {
      if (board.rows[row][col] === 'a') amethysts.push({ col, row });
    }
  }
  if (!amethysts.length) fatal('Expert 1 close view has no visible amethyst to verify');
  const close = (a, b, tolerance = 12) => a.every((channel, i) => Math.abs(channel - b[i]) <= tolerance);
  for (const tile of amethysts) {
    const centerX = 16 + (tile.col - view.x) * 12;
    const centerY = 21 + (tile.row - view.y) * 12;
    let orchid = false, arrow = false;
    for (let y = centerY - 4; y <= centerY + 4; y++) for (let x = centerX - 4; x <= centerX + 4; x++) {
      const offset = (y * 128 + x) * 3;
      const emu = [...emulator.subarray(offset, offset + 3)];
      const ref = [...browser.subarray(offset, offset + 3)];
      if (!close(emu, ref)) fatal(`amethyst pixel differs from browser at ${x},${y}`);
      orchid ||= close(emu, [204, 102, 255]);
      arrow ||= close(emu, [255, 255, 238]);
    }
    if (!orchid || !arrow) fatal(`amethyst at ${tile.col},${tile.row} missing orchid or white arrow pixel`);
  }
  console.log(`PASS expert-1: ${amethysts.length} visible faceted amethyst tile(s)`);
}

if (!fs.existsSync(HEADLESS)) fatal(`headless emulator not found at ${HEADLESS}`);
fs.mkdirSync(OUT, { recursive: true });
const lessons = require('../../shared/campaign/lessons.js');
const campaigns = require('../../shared/campaign/generated-campaign.js');
setupBrowserRenderer();
require('../../shared/campaign/catalog.js');
for (const boardRev of ['rev0', 'rev1']) {
  // Level 70 includes all four directional crystal sprites.
  const late = global.CorewardCatalog.bonus.find(b => b.slot === 69);
  const latePresses = ['b@0.7:0.12', 'up@1:0.12', 'up@1.3:0.12', 'up@1.45:0.12', 'a@1.6:0.12',
    'down@1.9:0.12', 'down@2.2:0.12', 'down@2.5:0.12', 'right@2.8:0.12',
    'right@3.1:0.12', 'a@3.4:0.12'];
  capture('super-21', late, boardRev, latePresses);
  capture('super-21', late, boardRev, [...latePresses, 'select@3.7:0.12'], true);
  capture('expert-1', global.CorewardHard[0], boardRev, [
    'b@0.8:0.12', 'down@1.15:0.12', 'down@1.5:0.12', 'a@1.9:0.12', 'a@3.1:0.12',
  ], false, 4.32);
  capture('tutorial-1', global.CorewardLessons[0], boardRev, [
    'b@0.8:0.12', 'a@1.5:0.12', 'a@3.1:0.12',
  ]);
  capture('sapphire-seam', global.CorewardLessons[1], boardRev, [
    'b@0.8:0.12', 'a@1.5:0.12', 'right@2.2:0.12', 'a@3.1:0.12',
  ]);
  // Capture the six-gem Sapphire Seam queue while aiming up to verify ripple timing.
  capture('sapphire-aim', global.CorewardLessons[1], boardRev, [
    'b@0.8:0.12', 'a@1.5:0.12', 'right@2.2:0.12', 'a@3.1:0.12', 'up@3.8:0.12',
  ]);
  const expertPresses = [
    'b@0.8:0.12', 'down@1.15:0.12', 'down@1.5:0.12', 'a@1.9:0.12', 'a@3.1:0.12',
    'select@3.35:0.12',
  ];
  capture('expert-1', global.CorewardHard[0], boardRev, expertPresses, true, 4.32);
  capture('tutorial-1', global.CorewardLessons[0], boardRev, [
    'b@0.8:0.12', 'a@1.5:0.12', 'a@3.1:0.12', 'select@3.35:0.12',
  ], true);
}

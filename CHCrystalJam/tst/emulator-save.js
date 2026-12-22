#!/usr/bin/env node
// Deterministic emulator checks for CHCrystalJam completion saves (CRJM v3).
// Run from CHCrystalJam after building normal rev0/rev1 dist binaries:
//   node tst/emulator-save.js
'use strict';

const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const { spawnSync } = require('child_process');

const ROOT = path.resolve(__dirname, '..');
function resolveHeadless() {
  const env = process.env.CHG_HEADLESS || process.env.HEADLESS;
  if (env) return path.resolve(ROOT, env);
  const candidates = [
    path.resolve(ROOT, '../../emulator/build/chg_headless'),
    path.resolve(ROOT, '../emulator/build/chg_headless'),
  ];
  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) return candidate;
  }
  return candidates[0];
}
const HEADLESS = resolveHeadless();
const ARDUINO_CLI = process.env.ARDUINO_CLI || 'arduino-cli';
const FIX_ROOT = path.join(ROOT, 'build', 'yxu8-emulator-save');
const EVID_ROOT = path.join(ROOT, 'build', 'yxu8-evidence');
const BOARDS = ['rev0', 'rev1'];

const PAGE_A = 0xF500;
const PAGE_B = 0xF600;
// The splash waits for input. Use A to continue, select Tutorial, then
// launch its first unsolved lesson before replaying the deterministic route.
const ROUTE_START = 1.6;
const PRESS_DUR = 0.15;
const GAP = 0.15;
const STEP = PRESS_DUR + GAP;

let failures = 0;

function report(ok, board, label, detail) {
  const suffix = detail ? ` (${detail})` : '';
  console.log(`${ok ? 'PASS' : 'FAIL'}: [${board}] ${label}${suffix}`);
  if (!ok) failures++;
}

function check(ok, board, label, detail) {
  report(!!ok, board, label, detail);
  return !!ok;
}

function fatal(message) {
  console.error(`FAIL: ${message}`);
  process.exit(1);
}

function fmt(v) {
  return Number(v.toFixed(3)).toString();
}

function sha256(buf) {
  return crypto.createHash('sha256').update(buf).digest('hex');
}

function savedCount(log) {
  return (log.match(/^saved /gm) || []).length;
}

function crc32(buf) {
  let c = 0xffffffff;
  for (const byte of buf) {
    c ^= byte;
    for (let k = 0; k < 8; k++) {
      c = ((c >>> 1) ^ (0xedb88320 & -(c & 1))) >>> 0;
    }
  }
  return (~c) >>> 0;
}

function encodeRecord({ addr, version, flag = 0, seq, payload }) {
  const page = Buffer.alloc(256);
  page.write('CRJM', 0, 'ascii');
  page[4] = version;
  page[5] = flag;
  page.writeUInt16LE(seq, 6);
  Buffer.from(payload).copy(page, 8);
  const crcAt = (8 + payload.length + 3) & ~3;
  page.writeUInt32LE(crc32(page.subarray(0, crcAt)), crcAt);
  return { addr, page };
}

function makeSav(records) {
  const sorted = [...records].sort((a, b) => a.addr - b.addr);
  const parts = [];
  for (const rec of sorted) {
    const hdr = Buffer.alloc(4);
    hdr.writeUInt32LE(rec.addr, 0);
    parts.push(hdr, rec.page);
  }
  return Buffer.concat(parts);
}

function parseSav(buf) {
  const pages = new Map();
  if (buf.length % 260 !== 0) {
    throw new Error(`bad .sav length ${buf.length}`);
  }
  for (let o = 0; o < buf.length; o += 260) {
    pages.set(buf.readUInt32LE(o), Buffer.from(buf.subarray(o + 4, o + 260)));
  }
  return pages;
}

function validateV3(page, seq, payload) {
  const problems = [];
  if (!page || page.length !== 256) return ['missing page'];
  if (page.subarray(0, 4).toString('latin1') !== 'CRJM') {
    problems.push('magic');
  }
  if (page[4] !== 3) problems.push(`version ${page[4]}`);
  if (page[5] !== 0) problems.push(`flag ${page[5]}`);
  if (page.readUInt16LE(6) !== seq) {
    problems.push(`seq ${page.readUInt16LE(6)} != ${seq}`);
  }
  const want = Buffer.alloc(32);
  Buffer.from(payload).copy(want, 0);
  if (!page.subarray(8, 40).equals(want)) {
    problems.push(`payload ${page.subarray(8, 40).toString('hex')}`);
  }
  const stored = page.readUInt32LE(40);
  const calc = crc32(page.subarray(0, 40));
  if (stored !== calc) {
    problems.push(
      `crc ${stored.toString(16)} != ${calc.toString(16)}`
    );
  }
  for (let i = 44; i < 256; i++) {
    if (page[i] !== 0) {
      problems.push(`nonzero byte at ${i}`);
      break;
    }
  }
  return problems;
}

function checkSavExact(board, label, sav, expected) {
  let pages;
  try {
    pages = parseSav(sav);
  } catch (err) {
    return check(false, board, label, err.message);
  }
  const wantAddrs = Object.keys(expected)
    .map(Number)
    .sort((a, b) => a - b);
  const gotAddrs = [...pages.keys()].sort((a, b) => a - b);
  let ok = gotAddrs.length === wantAddrs.length &&
    gotAddrs.every((a, i) => a === wantAddrs[i]);
  const details = [];
  if (!ok) {
    details.push(
      `pages [${gotAddrs.map((a) => '0x' + a.toString(16))}] != ` +
        `[${wantAddrs.map((a) => '0x' + a.toString(16))}]`
    );
  }
  for (const addr of wantAddrs) {
    const exp = expected[addr];
    const problems = validateV3(pages.get(addr), exp.seq, exp.payload);
    if (problems.length) {
      ok = false;
      details.push(`0x${addr.toString(16)}: ${problems.join(', ')}`);
    }
  }
  return check(ok, board, label, details.join('; '));
}

function parseRoutes() {
  const lines = fs
    .readFileSync(path.join(ROOT, 'tst', 'coreward_traces.txt'), 'utf8')
    .split(/\r?\n/);
  const routes = {};
  let current = null;
  for (const line of lines) {
    const t = line.trim().split(/\s+/);
    if (!t[0] || t[0][0] === '#') continue;
    if (t[0] === 'LEVEL') {
      const slot = Number(t[1]);
      if (slot === 0 || slot === 1) {
        current = routes[slot] = [];
      } else {
        current = null;
      }
      continue;
    }
    if (!current || t[0] !== 'S') continue;
    const action = t[1];
    const won = t[5] === '1';
    if (won) {
      if (['U', 'R', 'D', 'L', 'A'].includes(action)) current.push(action);
      current = null;
    } else if (['U', 'R', 'D', 'L', 'A'].includes(action)) {
      current.push(action);
    }
  }
  return routes;
}

const BTN = { U: 'up', D: 'down', L: 'left', R: 'right', A: 'a' };

function pressesFor(actions, start = ROUTE_START) {
  return actions.map((action, i) => ({
    btn: BTN[action],
    at: start + i * STEP,
    dur: PRESS_DUR,
  }));
}

function tutorialBootPresses(start = 0.8) {
  return [
    { btn: 'a', at: start, dur: PRESS_DUR }, // dismiss splash
    { btn: 'a', at: 1.1, dur: PRESS_DUR }, // Tutorial group
    { btn: 'a', at: 1.4, dur: PRESS_DUR }, // launch first lesson
  ];
}

function gameplayPresses(actions, start = ROUTE_START) {
  return [...tutorialBootPresses(), ...pressesFor(actions, start)];
}

function readPpm(file) {
  const buf = fs.readFileSync(file);
  let p = 0;
  const token = () => {
    while (p < buf.length) {
      const c = buf[p];
      if (c === 0x23) {
        while (p < buf.length && buf[p] !== 0x0a) p++;
      } else if (c === 0x20 || c === 0x0a || c === 0x0d || c === 0x09) {
        p++;
      } else {
        break;
      }
    }
    const start = p;
    while (
      p < buf.length &&
      ![0x20, 0x0a, 0x0d, 0x09].includes(buf[p])
    ) {
      p++;
    }
    return buf.subarray(start, p).toString('ascii');
  };
  const magic = token();
  const w = Number(token());
  const h = Number(token());
  const max = Number(token());
  if (magic !== 'P6' || w !== 128 || h !== 128 || max !== 255) {
    throw new Error(`bad PPM ${file}`);
  }
  p++; // single whitespace after maxval
  const data = buf.subarray(p, p + w * h * 3);
  if (data.length !== w * h * 3) throw new Error(`short PPM ${file}`);
  return { w, h, data };
}

function ppmPixel(ppm, x, y) {
  const o = (y * ppm.w + x) * 3;
  return [ppm.data[o], ppm.data[o + 1], ppm.data[o + 2]];
}

function ppmDiff(a, b) {
  let count = 0;
  let minX = 128;
  let minY = 128;
  let maxX = -1;
  let maxY = -1;
  for (let y = 0; y < 128; y++) {
    for (let x = 0; x < 128; x++) {
      const ai = (y * 128 + x) * 3;
      if (
        a.data[ai] !== b.data[ai] ||
        a.data[ai + 1] !== b.data[ai + 1] ||
        a.data[ai + 2] !== b.data[ai + 2]
      ) {
        count++;
        if (x < minX) minX = x;
        if (x > maxX) maxX = x;
        if (y < minY) minY = y;
        if (y > maxY) maxY = y;
      }
    }
  }
  return { count, minX, minY, maxX, maxY };
}

function ppmRegionDiff(a, b, bounds) {
  let count = 0;
  for (let y = bounds.minY; y <= bounds.maxY; y++) {
    for (let x = bounds.minX; x <= bounds.maxX; x++) {
      const at = (y * 128 + x) * 3;
      if (a.data[at] !== b.data[at] || a.data[at + 1] !== b.data[at + 1] ||
          a.data[at + 2] !== b.data[at + 2]) count++;
    }
  }
  return count;
}

function countRgb(ppm, rgb, bounds) {
  let count = 0;
  for (let y = bounds.minY; y <= bounds.maxY; y++) {
    for (let x = bounds.minX; x <= bounds.maxX; x++) {
      const at = (y * 128 + x) * 3;
      if (Math.abs(ppm.data[at] - rgb[0]) <= 8 &&
          Math.abs(ppm.data[at + 1] - rgb[1]) <= 8 &&
          Math.abs(ppm.data[at + 2] - rgb[2]) <= 8) count++;
    }
  }
  return count;
}

function copyEvidence(board, name, file, suffix) {
  if (!fs.existsSync(file)) return;
  const dir = path.join(EVID_ROOT, board);
  fs.mkdirSync(dir, { recursive: true });
  fs.copyFileSync(file, path.join(dir, `${name}${suffix}`));
}

function runScenario(board, name, binPath, opts = {}) {
  const dir = path.join(FIX_ROOT, board, name);
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(dir, { recursive: true });
  const gameBin = path.join(dir, 'game.bin');
  fs.copyFileSync(binPath, gameBin);
  const savPath = path.join(dir, 'game.sav');
  if (opts.sav) fs.writeFileSync(savPath, opts.sav);
  const ppmPath = path.join(dir, 'frame.ppm');
  const args = [
    gameBin,
    String(opts.seconds ?? 3),
    ppmPath,
    '--board',
    board,
    '--save',
  ];
  for (const press of opts.presses || []) {
    args.push('--press', `${press.btn}@${fmt(press.at)}:${fmt(press.dur)}`);
  }
  if (opts.memAddr) {
    args.push('--mem', opts.memAddr, String(opts.memCount || 1));
  }
  if (opts.shots) args.push('--shots', path.join(dir, 'shot'));
  const res = spawnSync(HEADLESS, args, { encoding: 'utf8' });
  const log =
    (res.stdout || '') + (res.stderr ? `\n[stderr]\n${res.stderr}` : '');
  fs.writeFileSync(path.join(dir, 'log.txt'), log);
  copyEvidence(board, name, ppmPath, '.ppm');
  copyEvidence(board, name, path.join(dir, 'log.txt'), '.log');
  if (fs.existsSync(savPath)) copyEvidence(board, name, savPath, '.sav');
  if (res.status !== 0) {
    fatal(`[${board}] ${name}: emulator exited ${res.status}: ${log}`);
  }
  return {
    dir,
    ppmPath,
    log,
    savPath,
    sav: () => (fs.existsSync(savPath) ? fs.readFileSync(savPath) : null),
    hasSav: () => fs.existsSync(savPath),
  };
}

function parseMem(log) {
  const m = log.match(/^mem\s+[0-9a-fA-F]+\s+(\d+)\s*$/m);
  return m ? Number(m[1]) : null;
}

function buildFaultFixture(board) {
  const dir = path.join(ROOT, 'build', `yxu8-fail-${board}`);
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(dir, { recursive: true });
  const buildPath = path.join(dir, 'arduino');
  const outDir = path.join(dir, 'dist');
  const fqbn = `CHGame:ch32v:${board}:opt=oslto,rtlib=nano,periph=game,usb=${process.env.USB || 'serial'}`;
  const res = spawnSync(
    ARDUINO_CLI,
    [
      'compile',
      '--fqbn',
      fqbn,
      '--build-path',
      buildPath,
      '--output-dir',
      outDir,
      '--build-property',
      'compiler.cpp.extra_flags=-DCH_TEST_SAVE_FAIL',
      'CHCrystalJam.ino',
    ],
    { cwd: ROOT, encoding: 'utf8' }
  );
  if (res.status !== 0) {
    fatal(
      `[${board}] fault fixture build failed: ${res.stdout || ''}\n${
        res.stderr || ''
      }`
    );
  }
  const bin = path.join(outDir, 'CHCrystalJam.ino.bin');
  const mapPath = path.join(outDir, 'CHCrystalJam.ino.map');
  const map = fs.readFileSync(mapPath, 'utf8');
  const lines = map.split(/\r?\n/);
  const ramAddr = (text) => {
    const m = text.match(/0x([0-9a-fA-F]{8,16})/);
    if (!m) return null;
    const h = m[1].slice(-8).toLowerCase();
    return h.startsWith('2000') ? h : null;
  };
  let addr = null;
  for (let i = 0; i < lines.length && addr === null; i++) {
    if (!lines[i].includes('saveAttemptCount')) continue;
    addr = ramAddr(lines[i]);
    if (addr) break;
    for (let j = i + 1; j < Math.min(i + 3, lines.length); j++) {
      addr = ramAddr(lines[j]);
      if (addr) break;
    }
  }
  if (!addr) fatal(`[${board}] saveAttemptCount not found in fault map`);
  return { bin, mapPath, addr };
}

function run(board) {
  const distBin = path.join(ROOT, 'dist', board, 'CHCrystalJam.ino.bin');
  const distMap = path.join(ROOT, 'dist', board, 'CHCrystalJam.ino.map');
  const baselinePath = path.join(ROOT, 'tst', `frame-${board}.sha256`);
  if (!fs.existsSync(distBin)) {
    fatal(`missing ${distBin}; run make build BOARD=${board} first`);
  }
  if (!fs.existsSync(distMap)) {
    fatal(`missing ${distMap}; run make build BOARD=${board} first`);
  }
  const baselineHash = fs.readFileSync(baselinePath, 'utf8').trim();

  const routes = parseRoutes();
  check(
    routes[0] && routes[0].join('') === 'RARARAR',
    board,
    'derived slot0 route from coreward_traces.txt',
    routes[0] ? routes[0].join('') : 'missing'
  );
  check(
    routes[1] && routes[1].join('') === 'UAURRUUR',
    board,
    'derived slot1 route from coreward_traces.txt',
    routes[1] ? routes[1].join('') : 'missing'
  );
  if (!routes[0] || routes[0].join('') !== 'RARARAR') {
    fatal(`[${board}] unexpected slot0 route`);
  }
  if (!routes[1] || routes[1].join('') !== 'UAURRUUR') {
    fatal(`[${board}] unexpected slot1 route`);
  }

  // 1. Fresh boot with --save: no write, default frame unchanged.
  const fresh = runScenario(board, 'fresh-default', distBin, { seconds: 3 });
  const freshHash = sha256(fs.readFileSync(fresh.ppmPath));
  check(savedCount(fresh.log) === 0, board, 'fresh boot has no saved output');
  check(!fresh.hasSav(), board, 'fresh boot writes no .sav');
  check(
    freshHash === baselineHash,
    board,
    'fresh boot frame matches default baseline',
    freshHash
  );

  // Synthetic valid CRJM v3 saves exercise both splash completion states.
  const allSlots = Buffer.alloc(32, 0xff);
  allSlots[31] = 0x03;
  const oneUnfinished = Buffer.from(allSlots);
  oneUnfinished[31] = 0x01;
  const completeSplashSave = makeSav([
    encodeRecord({addr: PAGE_B, version: 3, seq: 1, payload: allSlots}),
  ]);
  const unfinishedSplashSave = makeSav([
    encodeRecord({addr: PAGE_B, version: 3, seq: 1, payload: oneUnfinished}),
  ]);
  const completeSplash = runScenario(board, 'gold-complete-splash', distBin, {
    seconds: 4, sav: completeSplashSave,
  });
  const unfinishedSplash = runScenario(board, 'unfinished-splash', distBin, {
    seconds: 4, sav: unfinishedSplashSave,
  });
  check(savedCount(completeSplash.log) === 0 && completeSplash.sav()?.equals(completeSplashSave),
    board, '250-slot synthetic save remains unchanged at gold splash');
  check(savedCount(unfinishedSplash.log) === 0 && unfinishedSplash.sav()?.equals(unfinishedSplashSave),
    board, '249-slot synthetic save remains unchanged at unfinished splash');
  const logo = {minX: 24, minY: 15, maxX: 103, maxY: 78};
  const completeFrame = readPpm(completeSplash.ppmPath);
  const unfinishedFrame = readPpm(unfinishedSplash.ppmPath);
  const goldCount = countRgb(completeFrame, [255, 221, 34], logo);
  const unfinishedGold = countRgb(unfinishedFrame, [255, 221, 34], logo);
  check(goldCount > unfinishedGold, board, 'all-250 splash has more gold logo pixels',
    `${goldCount} vs ${unfinishedGold}`);

  // 2. Win slot0 with --save: single valid v3 record on page B, seq 1.
  const win0 = runScenario(board, 'win-slot0', distBin, {
    seconds: 4.4,
    presses: gameplayPresses(routes[0]),
  });
  check(savedCount(win0.log) === 1, board, 'slot0 win reports saved once');
  const savStep2 = win0.sav();
  check(!!savStep2, board, 'slot0 win writes .sav');
  if (savStep2) {
    checkSavExact(board, 'slot0 .sav page 0xF600 seq1 payload slot0', savStep2, {
      [PAGE_B]: { seq: 1, payload: [0x01] },
    });
  }
  // 2b. Both a three-cut optimum and a valid four-cut detour save slot 0,
  //     while the win title alone distinguishes PERFECT from SOLVED.
  const perfectClear = runScenario(board, 'perfect-clear-slot0', distBin, {
    seconds: 5.4,
    presses: [
      { btn: 'a', at: 0.8, dur: 0.12 },
      { btn: 'a', at: 1.2, dur: 0.12 },
      { btn: 'a', at: 1.6, dur: 0.12 },
      { btn: 'a', at: 3.0, dur: 0.12 },
      { btn: 'a', at: 3.4, dur: 0.12 },
      { btn: 'a', at: 3.8, dur: 0.12 },
      { btn: 'right', at: 4.4, dur: 0.12 },
    ],
  });
  const solvedDetour = runScenario(board, 'solved-detour-slot0', distBin, {
    seconds: 5.4,
    presses: [
      { btn: 'a', at: 0.8, dur: 0.12 },
      { btn: 'a', at: 1.2, dur: 0.12 },
      { btn: 'a', at: 1.6, dur: 0.12 },
      { btn: 'left', at: 2.0, dur: 0.12 },
      { btn: 'a', at: 2.3, dur: 0.12 },
      { btn: 'right', at: 2.65, dur: 0.12 },
      { btn: 'a', at: 3.0, dur: 0.12 },
      { btn: 'a', at: 3.4, dur: 0.12 },
      { btn: 'a', at: 3.8, dur: 0.12 },
      { btn: 'right', at: 4.4, dur: 0.12 },
    ],
  });
  check(savedCount(perfectClear.log) === 1, board, 'Perfect Clear route saves once');
  check(savedCount(solvedDetour.log) === 1, board, 'valid detour route saves once');
  for (const [name, scenario] of [['Perfect Clear', perfectClear], ['valid detour', solvedDetour]]) {
    const saved = scenario.sav();
    check(!!saved, board, `${name} writes save data`);
    if (saved) checkSavExact(board, `${name} writes valid slot0 save`, saved, {
      [PAGE_B]: { seq: 1, payload: [0x01] },
    });
  }
  const perfectFrame = readPpm(perfectClear.ppmPath);
  const detourFrame = readPpm(solvedDetour.ppmPath);
  const titleDiff = ppmRegionDiff(perfectFrame, detourFrame,
    { minX: 22, minY: 46, maxX: 106, maxY: 61 });
  check(titleDiff > 0, board, 'PERFECT and SOLVED titles differ in title region', `${titleDiff} px`);
  const win0Ppm = readPpm(win0.ppmPath);
  const freshPpm = readPpm(fresh.ppmPath);
  check(
    ppmDiff(win0Ppm, freshPpm).count > 0,
    board,
    'slot0 win frame differs from fresh boot'
  );

  // Dismiss the splash and launch the first unsolved tutorial on both boots.
  const firstLesson = { seconds: 3, presses: tutorialBootPresses() };
  const freshLesson = runScenario(board, 'fresh-slot0', distBin, firstLesson);
  const freshLessonPpm = readPpm(freshLesson.ppmPath);
  const reboot1 = runScenario(board, 'reboot-slot1', distBin, {
    ...firstLesson,
    sav: savStep2,
  });
  const reboot1Hash = sha256(fs.readFileSync(reboot1.ppmPath));
  check(savedCount(reboot1.log) === 0, board, 'reboot has no saved output');
  check(
    reboot1.hasSav() && reboot1.sav().equals(savStep2),
    board,
    'reboot leaves .sav bytes unchanged'
  );
  check(
    reboot1Hash !== sha256(fs.readFileSync(freshLesson.ppmPath)),
    board,
    'reboot frame differs from fresh lesson (starts slot1)',
    reboot1Hash
  );
  const reboot1Ppm = readPpm(reboot1.ppmPath);
  check(
    ppmDiff(reboot1Ppm, freshLessonPpm).count > 0,
    board,
    'reboot frame visibly differs from fresh lesson'
  );

  const oldPayload = Buffer.alloc(16);
  oldPayload[0] = 1;
  oldPayload[15] = 128;
  const oldSave = makeSav([encodeRecord({addr: PAGE_B, version: 2, seq: 1, payload: oldPayload})]);
  const ignored = runScenario(board, 'ignore-v2', distBin, {
    seconds: 3, sav: oldSave,
  });
  check(savedCount(ignored.log) === 0 && ignored.hasSav() && ignored.sav().equals(oldSave),
    board, 'v2 save is untouched at boot');
  const freshWin = runScenario(board, 'fresh-after-v2', distBin, {
    seconds: 4.4, sav: oldSave, presses: gameplayPresses(routes[0]),
  });
  check(savedCount(freshWin.log) === 1, board, 'v2 starts at slot zero');
  check(freshWin.hasSav() && freshWin.sav().equals(savStep2), board,
    'first win after v2 matches a fresh save without old slot 127');

  // 4. Reboot from slot1 save and win slot1: second record seq 2 on page A.
  const win1 = runScenario(board, 'win-slot1', distBin, {
    seconds: 4.4,
    sav: savStep2,
    presses: gameplayPresses(routes[1]),
  });
  check(savedCount(win1.log) === 1, board, 'slot1 win reports saved once');
  const savStep4 = win1.sav();
  check(!!savStep4, board, 'slot1 win writes .sav');
  const expectedBoth = {
    [PAGE_A]: { seq: 2, payload: [0x03] },
    [PAGE_B]: { seq: 1, payload: [0x01] },
  };
  if (savStep4) {
    checkSavExact(
      board,
      'slot1 .sav pages 0xF500 seq2 + 0xF600 seq1 valid',
      savStep4,
      expectedBoth
    );
  }

  // 5. Corrupt newest page: fallback to older valid page, no write.
  let corruptSav = null;
  if (savStep4) {
    const pages = parseSav(savStep4);
    const badA = Buffer.from(pages.get(PAGE_A));
    badA[8] ^= 0x80; // break payload while leaving stale CRC
    corruptSav = makeSav([
      { addr: PAGE_A, page: badA },
      { addr: PAGE_B, page: pages.get(PAGE_B) },
    ]);
  }
  const fallback = runScenario(board, 'fallback-corrupt', distBin, {
    ...firstLesson,
    sav: corruptSav,
  });
  const fallbackHash = sha256(fs.readFileSync(fallback.ppmPath));
  check(savedCount(fallback.log) === 0, board, 'fallback has no saved output');
  check(
    fallback.hasSav() && fallback.sav().equals(corruptSav),
    board,
    'fallback leaves corrupted .sav bytes unchanged'
  );
  check(
    fallbackHash === reboot1Hash,
    board,
    'fallback frame equals slot1 reboot frame',
    fallbackHash
  );

  // 5b. Replay slot1 after fallback writes fresh valid seq2 to page A.
  const recovery = runScenario(board, 'recovery-slot1', distBin, {
    seconds: 4.4,
    sav: corruptSav,
    presses: gameplayPresses(routes[1]),
  });
  check(savedCount(recovery.log) === 1, board, 'recovery reports saved once');
  const savRecovery = recovery.sav();
  if (savRecovery) {
    checkSavExact(
      board,
      'recovery writes fresh valid seq2 .sav',
      savRecovery,
      expectedBoth
    );
  } else {
    check(false, board, 'recovery writes fresh valid seq2 .sav', 'no .sav');
  }

  // 6. Ignore Spark v1 (and incompatible v4) records.
  const v1Sav = makeSav([
    encodeRecord({
      addr: PAGE_B,
      version: 1,
      seq: 1,
      payload: [0x01, 0x00],
    }),
  ]);
  const ignV1 = runScenario(board, 'ignore-v1', distBin, {
    seconds: 3,
    sav: v1Sav,
  });
  const ignV1Hash = sha256(fs.readFileSync(ignV1.ppmPath));
  check(
    savedCount(ignV1.log) === 0 &&
      ignV1.hasSav() &&
      ignV1.sav().equals(v1Sav),
    board,
    'Spark v1 record ignored and .sav unchanged',
    savedCount(ignV1.log) === 0 ? '' : 'saved output'
  );
  check(
    ignV1Hash === baselineHash,
    board,
    'Spark v1 boot frame matches fresh default baseline',
    ignV1Hash
  );

  const v4Sav = makeSav([
    encodeRecord({
      addr: PAGE_B,
      version: 4,
      seq: 1,
      payload: [0x01, 0x00, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    }),
  ]);
  const ignV4 = runScenario(board, 'ignore-v4', distBin, {
    seconds: 3,
    sav: v4Sav,
  });
  const ignV4Hash = sha256(fs.readFileSync(ignV4.ppmPath));
  check(
    savedCount(ignV4.log) === 0 &&
      ignV4.hasSav() &&
      ignV4.sav().equals(v4Sav),
    board,
    'incompatible v4 record ignored and .sav unchanged'
  );
  check(
    ignV4Hash === baselineHash,
    board,
    'v4 boot frame matches fresh default baseline',
    ignV4Hash
  );

  // 7. No repeated write: solve slot1, menu to slot0 replay, undo.
  const replayThru = [
    ...tutorialBootPresses(), ...pressesFor(routes[1], ROUTE_START),
    { btn: 'start', at: 4.0, dur: PRESS_DUR },
    { btn: 'down', at: 4.5, dur: PRESS_DUR },
    { btn: 'down', at: 4.8, dur: PRESS_DUR },
    { btn: 'a', at: 5.1, dur: PRESS_DUR },
    { btn: 'a', at: 5.4, dur: PRESS_DUR },
    { btn: 'left', at: 5.7, dur: PRESS_DUR },
    { btn: 'left', at: 6.0, dur: PRESS_DUR },
    { btn: 'a', at: 6.3, dur: PRESS_DUR },
    ...pressesFor(routes[0], 6.6),
    { btn: 'b', at: 8.7, dur: PRESS_DUR },
  ];
  const noReplay = runScenario(board, 'no-replay-write', distBin, {
    seconds: 9,
    sav: savStep2,
    presses: replayThru,
  });
  check(
    replayThru.length <= 64,
    board,
    'replay scenario press count <= 64',
    String(replayThru.length)
  );
  check(
    savedCount(noReplay.log) === 1,
    board,
    'replay scenario saved only slot1 first win',
    `saved=${savedCount(noReplay.log)}`
  );
  const savNoReplay = noReplay.sav();
  check(
    !!savNoReplay && !!savStep4 && savNoReplay.equals(savStep4),
    board,
    'replay/menu/undo leaves .sav pages and seq unchanged'
  );

  // 8. Fault injection: one attempt, RAM progress retained, UNSAVED shown,
  //    selector shows completion, no .sav, no retries on repeated win.
  const normalMap = fs.readFileSync(distMap, 'utf8');
  check(
    !normalMap.includes('saveAttemptCount'),
    board,
    'normal map excludes CH_TEST_SAVE_FAIL counter'
  );
  const fault = buildFaultFixture(board);
  const faultMap = fs.readFileSync(fault.mapPath, 'utf8');
  check(
    faultMap.includes('saveAttemptCount'),
    board,
    'fault fixture map includes attempt counter',
    `0x${fault.addr}`
  );

  const faultWin = runScenario(board, 'fault-win', fault.bin, {
    seconds: 4.4,
    presses: gameplayPresses(routes[0]),
    memAddr: fault.addr,
  });
  const attemptsWin = parseMem(faultWin.log);
  check(savedCount(faultWin.log) === 0, board, 'fault win has no saved output');
  check(!faultWin.hasSav(), board, 'fault win writes no .sav');
  check(
    attemptsWin === 1,
    board,
    'fault win counter exactly 1',
    String(attemptsWin)
  );
  const faultWinPpm = readPpm(faultWin.ppmPath);
  const badgeDiff = ppmDiff(faultWinPpm, win0Ppm);
  check(
    badgeDiff.count > 0,
    board,
    'fault win frame differs from normal saved win (UNSAVED visible)',
    `${badgeDiff.count} px`
  );
  check(
    badgeDiff.count > 0 &&
      badgeDiff.minX >= 95 &&
      badgeDiff.maxX <= 125 &&
      badgeDiff.minY >= 116 &&
      badgeDiff.maxY <= 124,
    board,
    'UNSAVED indicator diff confined to badge region',
    `x=${badgeDiff.minX}..${badgeDiff.maxX} y=${badgeDiff.minY}..${badgeDiff.maxY}`
  );

  const faultAll = [
    ...tutorialBootPresses(), ...pressesFor(routes[0], ROUTE_START),
    { btn: 'start', at: 4.0, dur: PRESS_DUR },
    { btn: 'down', at: 4.5, dur: PRESS_DUR },
    { btn: 'down', at: 4.8, dur: PRESS_DUR },
    { btn: 'a', at: 5.1, dur: PRESS_DUR },
    { btn: 'a', at: 5.4, dur: PRESS_DUR },
    { btn: 'left', at: 5.7, dur: PRESS_DUR },
    // Capture the selector at t=6 before A starts redrawing the board.
    { btn: 'a', at: 6.2, dur: PRESS_DUR },
    ...pressesFor(routes[0], 6.5),
  ];
  const faultReplay = runScenario(board, 'fault-selector-replay', fault.bin, {
    seconds: 9,
    presses: faultAll,
    memAddr: fault.addr,
    shots: true,
  });
  const attemptsReplay = parseMem(faultReplay.log);
  check(
    savedCount(faultReplay.log) === 0 && !faultReplay.hasSav(),
    board,
    'fault replay still writes no .sav and no saved output'
  );
  check(
    attemptsReplay === 1,
    board,
    'fault replay/new win attempts remain exactly 1',
    String(attemptsReplay)
  );
  const selectorShotPath = path.join(faultReplay.dir, 'shot_006.ppm');
  const hasSelectorShot = fs.existsSync(selectorShotPath);
  check(hasSelectorShot, board, 'fault selector frame captured at t=6');
  if (hasSelectorShot) {
    copyEvidence(board, 'fault-selector-replay', selectorShotPath, '-0006.ppm');
    const selPpm = readPpm(selectorShotPath);
    const bar = ppmPixel(selPpm, 20, 24);
    check(
      bar[1] > 150 && bar[1] > bar[0] + 80 && bar[1] > bar[2] + 40,
      board,
      'selector after failure still shows completion mark',
      `rgb=${bar.join(',')}`
    );
    let redPixels = 0;
    for (let y = 116; y <= 124; y++) {
      for (let x = 95; x <= 125; x++) {
        const c = ppmPixel(selPpm, x, y);
        if (c[0] > 150 && c[0] > c[1] + 80 && c[0] > c[2] + 80) {
          redPixels++;
        }
      }
    }
    check(
      redPixels > 5,
      board,
      'selector after failure shows UNSAVED indicator',
      `${redPixels} red px`
    );
  }
  check(
    faultAll.length <= 64,
    board,
    'fault replay scenario press count <= 64',
    String(faultAll.length)
  );
}

function main() {
  if (!fs.existsSync(HEADLESS)) {
    fatal(
      `headless emulator not found at ${HEADLESS}; build emulator/ or set CHG_HEADLESS`
    );
  }
  fs.rmSync(FIX_ROOT, { recursive: true, force: true });
  fs.rmSync(EVID_ROOT, { recursive: true, force: true });
  fs.mkdirSync(FIX_ROOT, { recursive: true });
  fs.mkdirSync(EVID_ROOT, { recursive: true });
  for (const board of BOARDS) run(board);
  console.log(
    `${failures ? 'FAIL' : 'PASS'}: emulator save checks ` +
      `(${failures} failures)`
  );
  process.exit(failures ? 1 : 0);
}

main();

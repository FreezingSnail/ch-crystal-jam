"use strict";

// End-to-end Story/Bonus delivery: solver-generated Bonus candidate and
// authored Story witness through isolated intake, browser catalog and device
// pack export, including reorder stability and rejected-candidate isolation.

const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const vm = require("node:vm");
const { spawnSync } = require("node:child_process");

const ROOT = path.resolve(__dirname, "..", "..", "CHCrystalJam");
const LEVELS = path.join(ROOT, "tools", "levels");
const PUZZLES = path.join(ROOT, "tools", "puzzles");
const intake = require("../../CHCrystalJam/tools/levels/intake.js");
const { buildDeviceArtifacts, encodeRecord } = require("./export-device-pack.js");
const { buildCatalogArtifact } = require("./export-catalog.js");
const state = require("./catalog-state.js");
const G = require("./rules.js");

function puzzlesBinary() {
  const override = process.env.COREWARD_PUZZLES_BIN;
  if (override) return override;
  const bin = path.join(PUZZLES, "target", "release", "puzzles");
  if (!fs.existsSync(bin)) {
    const build = spawnSync("cargo", ["build", "--locked", "--release", "--bin", "puzzles"], {
      cwd: PUZZLES,
      encoding: "utf8",
      maxBuffer: 16 * 1024 * 1024,
    });
    assert.equal(build.status, 0, build.stderr || build.stdout);
  }
  return bin;
}

function snapshot(dir, prefix = "") {
  const out = {};
  if (!fs.existsSync(dir)) return out;
  for (const name of fs.readdirSync(dir).sort()) {
    const full = path.join(dir, name);
    const rel = prefix ? prefix + "/" + name : name;
    const stat = fs.statSync(full);
    if (stat.isDirectory()) Object.assign(out, snapshot(full, rel));
    else out[rel] = fs.readFileSync(full).toString("hex");
  }
  return out;
}

function tempRoot(t) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "coreward-e2e-root-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  fs.writeFileSync(
    path.join(root, "catalog.json"),
    JSON.stringify(JSON.parse(fs.readFileSync(path.join(LEVELS, "catalog.json"), "utf8")).filter(e => e.slot < 42)),
  );
  return root;
}

function clone(value) {
  return JSON.parse(JSON.stringify(value));
}

function replayBrowser(level) {
  const s = G.create(level.mode || 0, 0, level);
  const keys = { U: "up", R: "right", D: "down", L: "left" };
  for (const ch of level.route) {
    const prev = s.pos;
    G.input(s, keys[ch]);
    if (s.pos === prev) G.input(s, "a");
  }
  return s;
}

test("generated Bonus and authored Story deliver through intake to browser and device exports", t => {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "coreward-e2e-out-"));
  t.after(() => fs.rmSync(tmp, { recursive: true, force: true }));
  const bin = puzzlesBinary();
  const generated = spawnSync(
    bin,
    [
      "bonus", "--seed", "42", "--width", "30", "--height", "30",
      "--budget", "12", "--attempts", "4", "--search-cap", "60000",
      "--out", tmp,
    ],
    { cwd: PUZZLES, encoding: "utf8", maxBuffer: 16 * 1024 * 1024 },
  );
  assert.equal(generated.status, 0, generated.stderr || generated.stdout);
  const bonusFile = path.join(tmp, "bonus-42-1.json");
  assert.ok(fs.existsSync(bonusFile));
  const bonus = JSON.parse(fs.readFileSync(bonusFile, "utf8"));
  assert.equal(bonus.proof.status, "proven_win");
  assert.equal(bonus.proof.capped, false);

  const root = tempRoot(t);
  const baseline = buildDeviceArtifacts(root);
  const originalCatalog = fs.readFileSync(path.join(root, "catalog.json"), "utf8");
  const story = { name: "E2E Story witness", rows: ["@s>"], limit: 1, conductive: true, route: "RR" };

  const storyStaged = intake.stageCandidate("story-e2e", story, root);
  assert.equal(storyStaged.entry.slot, 42);
  assert.ok(storyStaged.staged.endsWith(path.join("staging", "story-e2e.json")));
  assert.equal(fs.readFileSync(path.join(root, "catalog.json"), "utf8"), originalCatalog);
  const storySelected = intake.selectCandidate("story-e2e", undefined, root);
  assert.equal(storySelected.slot, 42);

  const bonusReviewed = intake.reviewCandidate("bonus-e2e", bonus, root);
  assert.equal(bonusReviewed.entry.slot, 43);
  assert.equal(bonusReviewed.energySpent, 12);
  const bonusSelected = intake.selectCandidate("bonus-e2e", bonus, root);
  assert.equal(bonusSelected.slot, 43);
  assert.equal(fs.readFileSync(path.join(root, "approved", "bonus-e2e.json"), "utf8"), JSON.stringify(bonus, null, 2) + "\n");

  const published = intake.catalog(null, root);
  assert.deepEqual(published.story.map(l => l.slot), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 42]);
  assert.deepEqual(published.bonus.map(l => l.slot), [...Array.from({ length: 30 }, (_, i) => 12 + i), 43]);
  assert.equal(published.story.at(-1).id, "story-e2e");
  assert.equal(published.bonus.at(-1).id, "bonus-e2e");

  // Browser routes replay for both new fixtures.
  assert.equal(replayBrowser(story).won, true);
  const bonusState = replayBrowser(bonus);
  assert.equal(bonusState.won, true);
  assert.equal(bonusState.left, 0);

  // Baseline and fixture device exports are deterministic and preserve the
  // original 42 records and stable physical slots.
  const first = buildDeviceArtifacts(root);
  const second = buildDeviceArtifacts(root);
  assert.equal(first.binary.equals(second.binary), true);
  assert.equal(first.header, second.header);
  assert.equal(first.expected, second.expected);
  assert.equal(first.levels.length, 44);
  for (let slot = 0; slot < 42; slot++) {
    assert.ok(encodeRecord(baseline.levels[slot]).equals(encodeRecord(first.levels[slot])), "record " + slot);
  }
  assert.deepEqual(first.levels[42].rows, story.rows);
  assert.deepEqual(first.levels[43].rows, bonus.rows);
  assert.deepEqual(first.storySlots, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 42]);
  assert.deepEqual(first.bonusSlots, [...Array.from({ length: 30 }, (_, i) => 12 + i), 43]);
  assert.equal(first.labels[42], 3);
  assert.equal(first.labelNumbers[42], 1);
  assert.equal(first.labels[43], 4);
  assert.equal(first.labelNumbers[43], 1);
  assert.deepEqual(first.labels.slice(0, 42), baseline.labels);
  assert.deepEqual(first.labelNumbers.slice(0, 42), baseline.labelNumbers);
  assert.equal(baseline.binary.length, 1150);

  const catalogFirst = buildCatalogArtifact(root);
  const catalogSecond = buildCatalogArtifact(root);
  assert.equal(catalogFirst.text, catalogSecond.text);
  assert.deepEqual(catalogFirst.story.map(l => l.slot), published.story.map(l => l.slot));
  assert.deepEqual(catalogFirst.bonus.map(l => l.slot), published.bonus.map(l => l.slot));

  // Reordering presentation arrays keeps physical slots, pack bytes and
  // completion bits unchanged.
  const reorderedRoot = tempRoot(t);
  fs.mkdirSync(path.join(reorderedRoot, "approved"));
  for (const id of ["story-e2e", "bonus-e2e"]) {
    fs.copyFileSync(
      path.join(root, "approved", id + ".json"),
      path.join(reorderedRoot, "approved", id + ".json"),
    );
  }
  const entries = JSON.parse(fs.readFileSync(path.join(root, "catalog.json"), "utf8"));
  fs.writeFileSync(
    path.join(reorderedRoot, "catalog.json"),
    JSON.stringify([...entries].reverse(), null, 2) + "\n",
  );
  const reordered = buildDeviceArtifacts(reorderedRoot);
  assert.ok(reordered.binary.equals(first.binary), "reorder must not change pack bytes");
  assert.deepEqual(reordered.labels, first.labels, "reorder must not change slot labels");
  assert.deepEqual(reordered.labelNumbers, first.labelNumbers, "reorder must not change slot label numbers");
  assert.deepEqual(reordered.storySlots, [...first.storySlots].reverse());
  assert.deepEqual(reordered.bonusSlots, [...first.bonusSlots].reverse());
  assert.ok(reordered.header.includes("STORY_SLOTS[STORY_COUNT] = { 42, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0 }"));
  const reorderedCatalog = buildCatalogArtifact(reorderedRoot);
  assert.deepEqual(reorderedCatalog.story.map(l => l.slot), [...published.story.map(l => l.slot)].reverse());
  assert.deepEqual(reorderedCatalog.bonus.map(l => l.slot), [...published.bonus.map(l => l.slot)].reverse());

  const bits = state.parse(state.EMPTY);
  state.setSolved(bits, 42, true);
  state.setSolved(bits, 43, true);
  const encoded = state.encode(bits);
  assert.equal(encoded, "00".repeat(5) + "0c" + "00".repeat(26));
  assert.equal(state.collectionDone(bits, reorderedCatalog.story), 1);
  assert.equal(state.collectionDone(bits, reorderedCatalog.bonus), 1);
  const storyBits = state.parse(state.EMPTY);
  for (const level of reorderedCatalog.story) state.setSolved(storyBits, level.slot, true);
  assert.equal(state.collectionComplete(storyBits, reorderedCatalog.story), true);
  assert.equal(state.collectionComplete(storyBits, reorderedCatalog.bonus), false);
  assert.equal(state.nextUnsolved(storyBits, reorderedCatalog.story, 42), null);
  assert.notEqual(state.nextUnsolved(storyBits, reorderedCatalog.bonus, 42), null);

  // Stale proof and capped generation never publish or change accepted state.
  const accepted = snapshot(root);
  const stale = clone(bonus);
  stale.proof.min += 1;
  assert.throws(() => intake.reviewCandidate("bonus-stale", stale, root));
  assert.throws(() => intake.selectCandidate("bonus-stale", stale, root));
  assert.deepEqual(snapshot(root), accepted);

  const capped = spawnSync(
    bin,
    [
      "bonus", "--seed", "42", "--width", "30", "--height", "30",
      "--budget", "12", "--attempts", "2", "--search-cap", "1",
      "--out", path.join(tmp, "capped"),
    ],
    { cwd: PUZZLES, encoding: "utf8", maxBuffer: 16 * 1024 * 1024 },
  );
  assert.notEqual(capped.status, 0);
  assert.ok(!fs.existsSync(path.join(tmp, "capped")));

  // Unlisted files are never exported.
  fs.mkdirSync(path.join(root, "staging"), { recursive: true });
  fs.writeFileSync(path.join(root, "staging", "story-unlisted.json"), JSON.stringify(story));
  fs.writeFileSync(path.join(root, "approved", "story-unlisted.json"), JSON.stringify(story));
  const listedAgain = buildDeviceArtifacts(root);
  assert.equal(listedAgain.binary.equals(first.binary), true);
  assert.ok(!listedAgain.levels.some(l => l.name === "E2E Story witness" && l.slot !== 42));
  const builtCatalog = intake.catalog(null, root);
  assert.ok(![...builtCatalog.story, ...builtCatalog.bonus].some(l => l.id === "story-unlisted"));
});

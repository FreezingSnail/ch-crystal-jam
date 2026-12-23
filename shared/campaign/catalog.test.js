"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const vm = require("node:vm");
const { spawnSync } = require("node:child_process");

const { catalog, check } = require("../../CHCrystalJam/tools/levels/intake.js");
const {
  buildDeviceArtifacts,
  encodeRecord,
} = require("./export-device-pack.js");
const { buildCatalogArtifact } = require("./export-catalog.js");
const state = require("./catalog-state.js");

const ROOT = path.resolve(__dirname, "..", "..", "CHCrystalJam", "tools", "levels");
const CATALOG_JS = path.join(__dirname, "catalog.js");

function loadCatalogJs(file = CATALOG_JS) {
  const context = vm.createContext({});
  vm.runInContext(fs.readFileSync(file, "utf8"), context, { filename: file });
  return JSON.parse(JSON.stringify(context.CorewardCatalog));
}

function snapshotDir(dir, prefix = "") {
  const out = {};
  if (!fs.existsSync(dir)) return out;
  for (const name of fs.readdirSync(dir).sort()) {
    const full = path.join(dir, name);
    const rel = prefix ? prefix + "/" + name : name;
    const stat = fs.statSync(full);
    if (stat.isDirectory()) Object.assign(out, snapshotDir(full, rel));
    else out[rel] = fs.readFileSync(full).toString("hex");
  }
  return out;
}

function headerArray(header, name) {
  const match = header.match(
    new RegExp(`constexpr uint8_t ${name}\\[[^\\]]*\\] = \\{([^}]*)\\};`),
  );
  assert.ok(match, "missing header array " + name);
  return match[1]
    .split(",")
    .map((part) => part.trim())
    .filter(Boolean)
    .map(Number);
}

test("browser catalog.js matches the baseline common catalog", () => {
  const raw = catalog(null, ROOT);
  const exported = loadCatalogJs();
  const expected = {
    story: raw.story.map((level) => ({ ...level, collection: "story" })),
    bonus: raw.bonus.map((level) => ({ ...level, collection: "bonus" })),
  };
  assert.deepEqual(exported, expected);
  assert.deepEqual(
    [exported.story.length, exported.bonus.length],
    [12, 238],
  );
  assert.deepEqual(
    [...exported.story, ...exported.bonus].map((level) => level.slot),
    Array.from({ length: 250 }, (_, index) => index),
  );
  assert.deepEqual(
    exported.story.map((level) => level.profile),
    Array(12).fill("Lesson"),
  );
  assert.deepEqual(
    exported.bonus.slice(0, 14).map((level) => level.profile),
    Array(14).fill("Medium"),
  );
  assert.deepEqual(
    exported.bonus.slice(14, 37).map((level) => level.profile),
    Array(23).fill("Expert"),
  );
  assert.equal(exported.bonus.slice(37).filter(b => b.profile === "Super Expert").length, 201);
  const medium = exported.bonus.slice(0, 14);
  assert.deepEqual(medium.map(b => new Set(b.rows.join("").match(/[srga]/g)).size),
    [2,2,2,2, 2,2,2,2, 3,3,3,3, 3,3]);
  assert.deepEqual(medium.slice(0, 8).map(b => b.minimum), [5,5,6,6,7,7,7,7]);
  assert.ok(medium.slice(0, 8).every(b => b.limit === b.minimum + 2));
  for (const [index, level] of exported.story.entries()) {
    assert.equal(level.lesson, raw.story[index].lesson);
    assert.ok(typeof level.lesson === "string" && level.lesson.length > 0);
    assert.equal(level.hint, raw.story[index].hint);
    assert.equal(level.insight, raw.story[index].insight);
  }
  const built = buildCatalogArtifact();
  assert.equal(fs.readFileSync(CATALOG_JS, "utf8"), built.text);
});

test("catalog-state stores stable 250-slot bits independently of presentation order", () => {
  const exported = loadCatalogJs();
  const story = [...exported.story].reverse();
  const bonus = [...exported.bonus].reverse();
  assert.deepEqual(
    story.map((level) => level.slot),
    [11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0],
  );

  const bits = state.parse(state.EMPTY);
  assert.equal(state.encode(bits), state.EMPTY);
  for (const slot of [0, 2, 5]) {
    assert.equal(state.setSolved(bits, slot), true);
    assert.equal(state.setSolved(bits, slot), false);
    assert.equal(state.isSolved(bits, slot), true);
  }
  assert.equal(state.collectionDone(bits, story), 3);
  assert.equal(state.collectionDone(bits, bonus), 0);
  assert.equal(state.collectionComplete(bits, story), false);
  for (const slot of [12, 13]) assert.equal(state.setSolved(bits, slot), true);
  assert.equal(state.collectionDone(bits, story), 3);
  assert.equal(state.collectionDone(bits, bonus), 2);
  assert.equal(state.collectionComplete(bits, bonus), false);

  // Reordered presentation still advances within its own collection order.
  const nextFromFive = state.nextUnsolved(bits, story, 5);
  assert.equal(nextFromFive.slot, 4);
  assert.ok(story.includes(nextFromFive));
  const wrapped = state.nextUnsolved(bits, story, 0);
  assert.equal(wrapped.slot, 11);
  assert.ok(story.includes(wrapped));

  // Completing every Story slot leaves Bonus untouched and nextUnsolved stays
  // inside the Story collection.
  const storyOnly = state.parse(state.EMPTY);
  for (const level of story) state.setSolved(storyOnly, level.slot, true);
  assert.equal(state.collectionDone(storyOnly, story), 12);
  assert.equal(state.collectionDone(storyOnly, exported.story), 12);
  assert.equal(state.collectionDone(storyOnly, bonus), 0);
  assert.equal(state.nextUnsolved(storyOnly, story, 5), null);
  assert.equal(state.collectionComplete(storyOnly, story), true);
  assert.equal(state.collectionComplete(storyOnly, bonus), false);

  // Hex is 32 bytes in order, bit i%8 of byte floor(i/8).
  const hexBits = state.parse(state.EMPTY);
  state.setSolved(hexBits, 0, true);
  assert.equal(state.encode(hexBits), "01" + "00".repeat(31));
  state.setSolved(hexBits, 0, false);
  state.setSolved(hexBits, 8, true);
  assert.equal(state.encode(hexBits), "0001" + "00".repeat(30));
  state.setSolved(hexBits, 8, false);
  state.setSolved(hexBits, 127, true);
  assert.equal(state.encode(hexBits), "00".repeat(15) + "80" + "00".repeat(16));

  // Eight little-endian uint32 words map to the same bytes/layout.
  const words = Array(8).fill(0);
  assert.equal(state.setSolved(words, 0, true), true);
  assert.deepEqual(words, [1, 0, 0, 0, 0, 0, 0, 0]);
  assert.equal(state.setSolved(words, 32, true), true);
  assert.equal(state.setSolved(words, 63, true), true);
  assert.deepEqual(words, [1, 0x80000001, 0, 0, 0, 0, 0, 0]);
  const wordHex = "0100000001000080" + "00".repeat(24);
  assert.equal(state.encode(words), wordHex);
  assert.equal(state.encode(state.fromWords(words)), wordHex);
  assert.deepEqual(state.toWords(wordHex), words);
  assert.deepEqual(state.decodeWords(wordHex), words);
  assert.equal(state.encodeWords(words), wordHex);
  assert.throws(() => state.parse("01"+"00".repeat(15)));
  assert.throws(() => state.fromWords([1,0,0,0]));
  const current = state.parse(wordHex);
  assert.ok(state.isSolved(current,0));
  assert.ok(state.setSolved(current,249));
  assert.ok(state.isSolved(state.parse(state.encode(current)),249));
  const fullCatalog = Array.from({ length: 250 }, (_, slot) => ({ slot }));
  const last = fullCatalog[249];
  const navigationBits = state.parse(state.EMPTY);
  state.setSolved(navigationBits, 248);
  const selectNext = state.nextUnsolved(navigationBits, fullCatalog, 248);
  assert.equal(selectNext.slot, 249);
  assert.equal(state.setSolved(navigationBits, selectNext.slot), true);
  assert.equal(state.collectionDone(navigationBits, fullCatalog), 2);
  assert.equal(state.nextUnsolved(navigationBits, fullCatalog, 249).slot, 0);
  assert.equal(state.encode(state.parse(state.encode(current))), state.encode(current));
  assert.equal(last.slot, 249);
  assert.throws(()=>state.setSolved(current,250));
  assert.throws(() => state.parse("abc"));
  assert.throws(() => state.setSolved(state.EMPTY, 0, true), /mutable/);
});

test("device and catalog exporters preserve slots with Story and Bonus fixtures", () => {
  const baselineEntries = JSON.parse(
    fs.readFileSync(path.join(ROOT, "catalog.json"), "utf8"),
  ).filter(entry => entry.slot < 42);
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "coreward-export-"));
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "coreward-export-out-"));
  try {
    const storyFixture = {
      name: "Fixture Story",
      rows: ["@s>"],
      limit: 1,
      conductive: true,
      route: "RR",
    };
    const bonusFixture = {
      name: "Fixture Bonus",
      rows: ["@s.>"],
      limit: 1,
      conductive: true,
      route: "RRR",
      seed: 7,
      attempt: 1,
    };
    const storyEntry = {
      id: "story-042",
      slot: 42,
      digest: check(storyFixture, "story").digest,
    };
    const bonusEntry = {
      id: "bonus-043",
      slot: 43,
      digest: check(bonusFixture, "bonus").digest,
    };
    fs.mkdirSync(path.join(root, "approved"));
    fs.writeFileSync(
      path.join(root, "approved", storyEntry.id + ".json"),
      JSON.stringify(storyFixture, null, 2) + "\n",
    );
    fs.writeFileSync(
      path.join(root, "approved", bonusEntry.id + ".json"),
      JSON.stringify(bonusFixture, null, 2) + "\n",
    );
    // Presentation order is deliberately reversed and fixtures come first;
    // physical save slots stay 42 and 43.
    fs.writeFileSync(
      path.join(root, "catalog.json"),
      JSON.stringify(
        [bonusEntry, storyEntry, ...[...baselineEntries].reverse()],
        null,
        2,
      ) + "\n",
    );

    const before = snapshotDir(root);
    const published = catalog(null, root);
    fs.writeFileSync(path.join(tmp, "catalog.json"), JSON.stringify(baselineEntries));
    const baseline = buildDeviceArtifacts(tmp);
    const artifacts = buildDeviceArtifacts(root);
    const catalogArtifact = buildCatalogArtifact(root);

    assert.equal(artifacts.levels.length, 44);
    assert.deepEqual(artifacts.storySlots, published.story.map((l) => l.slot));
    assert.deepEqual(artifacts.bonusSlots, published.bonus.map((l) => l.slot));
    assert.deepEqual(
      artifacts.storySlots,
      [42, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0],
    );
    assert.deepEqual(
      artifacts.bonusSlots,
      [43, 41, 40, 39, 38, 37, 36, 35, 34, 33, 32, 31, 30, 29, 28, 27, 26,
        25, 24, 23, 22, 21, 20, 19, 18, 17, 16, 15, 14, 13, 12],
    );
    assert.match(
      artifacts.header,
      /constexpr uint16_t PACK_LEVEL_COUNT = 44;/,
    );
    assert.match(artifacts.header, /constexpr uint16_t STORY_COUNT = 13;/);
    assert.match(artifacts.header, /constexpr uint16_t BONUS_COUNT = 31;/);
    assert.deepEqual(
      headerArray(artifacts.header, "STORY_SLOTS"),
      artifacts.storySlots,
    );
    assert.deepEqual(
      headerArray(artifacts.header, "BONUS_SLOTS"),
      artifacts.bonusSlots,
    );
    assert.deepEqual(headerArray(artifacts.header, "SLOT_LABEL"), artifacts.labels);
    assert.deepEqual(
      headerArray(artifacts.header, "SLOT_LABEL_NUMBER"),
      artifacts.labelNumbers,
    );
    assert.deepEqual(
      headerArray(artifacts.header, "PERFECT_CLEAR_SPARE_PACKED"),
      artifacts.sparePacked,
    );
    assert.equal(artifacts.spares.length, artifacts.levels.length);
    for (let slot = 0; slot < artifacts.spares.length; slot++) {
      const packed = artifacts.sparePacked[slot >> 2];
      assert.equal((packed >> ((slot & 3) * 2)) & 3, artifacts.spares[slot]);
    }

    // The original 42 records and labels are byte-for-byte and value-for-value
    // unchanged.
    for (let slot = 0; slot < 42; slot++) {
      const original = encodeRecord(baseline.levels[slot]);
      const fixture = encodeRecord(artifacts.levels[slot]);
      assert.ok(original.equals(fixture), "record changed at slot " + slot);
    }
    assert.deepEqual(artifacts.labels.slice(0, 42), baseline.labels);
    assert.deepEqual(
      artifacts.labelNumbers.slice(0, 42),
      baseline.labelNumbers,
    );
    assert.equal(baseline.binary.length, 1150);
    assert.deepEqual(baseline.storySlots, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
    assert.deepEqual(
      baseline.bonusSlots,
      Array.from({ length: 30 }, (_, index) => index + 12),
    );

    // Added slots encode their own fixture rows and are labelled/numbered by
    // collection in ascending physical slot order.
    assert.deepEqual(artifacts.levels[42].rows, storyFixture.rows);
    assert.deepEqual(artifacts.levels[43].rows, bonusFixture.rows);
    assert.equal(artifacts.labels[42], 3);
    assert.equal(artifacts.labelNumbers[42], 1);
    assert.equal(artifacts.labels[43], 4);
    assert.equal(artifacts.labelNumbers[43], 1);
    assert.equal(encodeRecord(artifacts.levels[42]).length, 9);
    assert.equal(encodeRecord(artifacts.levels[43]).length, 9);

    assert.deepEqual([...artifacts.binary.subarray(0,2)], [0xc2,44]);
    let offset=2;
    for(const level of artifacts.levels) {
      const record=encodeRecord(level);
      assert.ok(record.equals(artifacts.binary.subarray(offset,offset+record.length)));
      offset+=record.length;
    }
    assert.equal(offset,artifacts.binary.length);
    assert.ok(artifacts.expected.startsWith(baseline.expected));
    const expectedLines = artifacts.expected.trimEnd().split("\n");
    assert.equal(expectedLines.length, 45);
    assert.equal(expectedLines[43], "42 3 1 1 0 .s>");
    assert.equal(expectedLines[44], "43 4 1 1 0 .s.>");
    for (const line of expectedLines.slice(1)) {
      const [slot, width, height, energy, start, tiles] = line.split(" ");
      assert.ok(/^\d+$/.test(slot));
      assert.equal(tiles.length, Number(width) * Number(height));
      assert.ok(Number(start) >= 0 && Number(start) < tiles.length);
      assert.ok(Number(energy) >= 1 && Number(energy) <= 254);
    }

    // Browser catalog artifact keeps presentation order and physical slots.
    assert.deepEqual(
      catalogArtifact.story.map((level) => level.slot),
      published.story.map((level) => level.slot),
    );
    assert.deepEqual(
      catalogArtifact.bonus.map((level) => level.slot),
      published.bonus.map((level) => level.slot),
    );
    assert.equal(catalogArtifact.story[0].slot, 42);
    assert.equal(catalogArtifact.story[0].collection, "story");
    assert.equal(catalogArtifact.story[0].profile, "Story");
    assert.equal(catalogArtifact.bonus[0].slot, 43);
    assert.equal(catalogArtifact.bonus[0].collection, "bonus");
    assert.equal(catalogArtifact.bonus[0].profile, "Bonus");
    assert.equal(
      catalogArtifact.story.find((level) => level.slot === 0).profile,
      "Lesson",
    );
    assert.equal(
      catalogArtifact.bonus.find((level) => level.slot === 12).profile,
      "Medium",
    );
    assert.equal(
      catalogArtifact.bonus.find((level) => level.slot === 26).profile,
      "Expert",
    );
    const evaluated = JSON.parse(JSON.stringify((() => {
      const context = vm.createContext({});
      vm.runInContext(catalogArtifact.text, context);
      return context.CorewardCatalog;
    })()));
    assert.deepEqual(evaluated, catalogArtifact.artifact);

    // CLI options write only to the explicit temp destinations.
    const cliHeader = path.join(tmp, "levels_data.hpp");
    const cliExpected = path.join(tmp, "levels_expected.txt");
    const cliCatalog = path.join(tmp, "catalog.js");
    const packRun = spawnSync(
      process.execPath,
      [
        path.join(__dirname, "export-device-pack.js"),
        "--root", root,
        "--header", cliHeader,
        "--expected", cliExpected,
      ],
      { encoding: "utf8" },
    );
    assert.equal(packRun.status, 0, packRun.stderr);
    assert.equal(fs.readFileSync(cliHeader, "utf8"), artifacts.header);
    assert.equal(fs.readFileSync(cliExpected, "utf8"), artifacts.expected);
    const catalogRun = spawnSync(
      process.execPath,
      [
        path.join(__dirname, "export-catalog.js"),
        "--root", root,
        "--out", cliCatalog,
      ],
      { encoding: "utf8" },
    );
    assert.equal(catalogRun.status, 0, catalogRun.stderr);
    assert.equal(fs.readFileSync(cliCatalog, "utf8"), catalogArtifact.text);

    // The source catalog and approved directory are strictly read-only.
    assert.deepEqual(snapshotDir(root), before);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});

test("device exporter rejects non-contiguous save slots", () => {
  const baselineEntries = JSON.parse(
    fs.readFileSync(path.join(ROOT, "catalog.json"), "utf8"),
  ).filter(entry => entry.slot < 42);
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "coreward-gap-"));
  try {
    const level = {
      name: "Gap Story",
      rows: ["@s>"],
      limit: 1,
      conductive: true,
      route: "RR",
    };
    const entry = {
      id: "story-gap",
      slot: 43,
      digest: check(level, "story").digest,
    };
    fs.mkdirSync(path.join(root, "approved"));
    fs.writeFileSync(
      path.join(root, "approved", entry.id + ".json"),
      JSON.stringify(level),
    );
    fs.writeFileSync(
      path.join(root, "catalog.json"),
      JSON.stringify([...baselineEntries, entry]),
    );
    assert.throws(
      () => buildDeviceArtifacts(root),
      /contiguous|missing slot 42/i,
    );
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

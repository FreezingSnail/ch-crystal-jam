"use strict";

// Deterministic host exporter for the synthetic stress-fixture pack
// (tst/stress_pack.hpp). Not part of the shipping campaign and never read
// by normal firmware builds: the sketch includes it only under
// CH_STRESS_PACK.
//
// Fixtures (device pack format v1, all hand-authored rows):
//   slot 0: 30x30 mixed terrain. Start at (col 15, row 14), exit at
//           (col 16, row 15). A sapphire seam runs across row 15 cols 8..15
//           and 17..22 (the exit splits it), bridged by sapphires on row 16
//           cols 15..17 and by row 14 cols 16..17 (so the initial right-aim
//           preview already shows the full offscreen chain). Ruby sits left
//           of the seam at (7,15); emerald sits right at (23,15) and fires a
//           downward ray through col 23 rows 16..28 (bedrock stops it at row
//           29). A cut down from the start clears the full seam plus
//           ruby/emerald effects, many cells of which lie outside the 12x9
//           close viewport. Route Down, A, Right spends 1 of 12 energy,
//           clears every gem and walks onto the exit.
//   slot 1: 30x30 dirt stress board (energy 254). Start (1,1), sapphire (2,1),
//           a free tunnel down column 1 to exit (1,29), and 755 dirt cells in
//           columns 2..28 for a simple raster-snake diagnostic to spend 254
//           paid cuts. Also solvable: cut right into the gem, walk left, then
//           down the tunnel to the exit.
//   slot 2: 60x15 long-axis board (900 cells). Start (40,7), exit (39,7),
//           and a sapphire seam across row 7 cols 41..59 so the initial
//           right-aim preview extends beyond both the close viewport and the
//           scrolled overview viewport. At overview scale 4 the 60-wide board
//           scrolls horizontally around the rig while the 15-row axis fits.
//           Solvable with A, Left, Left (one cut plus two walks).
//
// Rerun with: node shared/campaign/export-stress-fixture.js
// Output is deterministic: same explicit rows -> same header bytes.

const fs = require("node:fs");
const path = require("node:path");

const HERE = __dirname;
const PROJECT = path.resolve(HERE, "..", "..", "CHCrystalJam");
const HEADER_PATH = path.join(PROJECT, "tst", "stress_pack.hpp");
const MAX_CELLS = 900;

const TILE_IDS = {
  "@": 0,
  ">": 1,
  "d": 2,
  "#": 3,
  "s": 4,
  "r": 5,
  "g": 6,
  "a": 7,
  ".": 8,
};
const ALLOWED_TILES = /^[+o@>d#srga.]*$/;

const FILLER = "#d+o.d..oo++dd..o+oo+d..oo+dd#";

function buildSlot0() {
  const rows = [];
  rows.push("#".repeat(30));
  for (let r = 1; r <= 13; r++) {
    // Vary the filler across rows while keeping it gem/start/exit free.
    const variant = r % 2 === 0 ? FILLER : "#+o+d..oo++dd..o+oo+d..oo+dd.#";
    rows.push(variant);
  }
  rows.push("#+o+d..oo++dd..@ss+d..oo++dd.#"); // row 14, start col 15, seam bridge cols 16-17
  rows.push("#+o.d+drssssssss>ssssssgo+d..#"); // row 15, seam/exit
  rows.push("#d+o.d..oo+dd..ssso++ddd..o+d#"); // row 16, bridge + ray
  const ray = "do+.";
  for (let r = 17; r <= 28; r++) {
    const base = FILLER.split("");
    base[23] = ray[r % 4];
    rows.push(base.join(""));
  }
  rows.push("#".repeat(30));
  return { name: "slot0-30x30-seam", energy: 12, rows };
}

function buildSlot1() {
  const rows = [];
  rows.push("#".repeat(30));
  rows.push("#@s" + "d".repeat(26) + "#"); // row 1: start col 1, gem col 2
  for (let r = 2; r <= 28; r++) rows.push("#." + "d".repeat(27) + "#");
  rows.push("#>" + "#".repeat(28)); // row 29: exit under col 1 tunnel
  return { name: "slot1-30x30-dirt254", energy: 254, rows };
}

function buildSlot2() {
  const inner =
    "+o+d..oo++dd..o+oo+d..oo+dd..+o+d..oo++dd..o+oo+d..oo+dd..";
  const base = "#" + inner + "#";
  const rows = [];
  rows.push("#".repeat(60));
  for (let r = 1; r <= 13; r++) {
    if (r === 7) {
      const mid = base.split("");
      mid[39] = ">";
      mid[40] = "@";
      for (let x = 41; x <= 59; x++) mid[x] = "s";
      rows.push(mid.join(""));
    } else {
      // Slightly vary rows by swapping two terrain symbols deterministically.
      const row = base.split("");
      if (r % 2 === 0) {
        row[5] = row[5] === "." ? "d" : ".";
        row[54] = row[54] === "." ? "o" : ".";
      }
      rows.push(row.join(""));
    }
  }
  rows.push("#".repeat(60));
  return { name: "slot2-60x15-long", energy: 10, rows };
}

function validate(level, slot) {
  const { rows, energy } = level;
  const height = rows.length;
  const width = rows[0].length;
  if (width < 1 || width > 255 || height < 1 || height > 255) {
    throw new Error(`${level.name}: dimensions out of range`);
  }
  if (width * height > MAX_CELLS) {
    throw new Error(`${level.name}: exceeds ${MAX_CELLS} cells`);
  }
  if (energy < 1 || energy > 254) {
    throw new Error(`${level.name}: energy out of range`);
  }
  for (let y = 0; y < height; y++) {
    if (rows[y].length !== width) {
      throw new Error(`${level.name}: row ${y} width ${rows[y].length} != ${width}`);
    }
    if (!ALLOWED_TILES.test(rows[y])) {
      throw new Error(`${level.name}: unsupported tile in row ${y}`);
    }
  }
  const cells = rows.join("");
  const starts = [...cells].filter((c) => c === "@").length;
  const exits = [...cells].filter((c) => c === ">").length;
  if (starts !== 1) throw new Error(`${level.name}: start count ${starts}`);
  if (exits !== 1) throw new Error(`${level.name}: exit count ${exits}`);
  if (!/[srga]/.test(cells)) throw new Error(`${level.name}: no gems`);
  return { slot, name: level.name, width, height, energy, rows };
}

class BitWriter {
  constructor() {
    this.bytes = [];
    this.current = 0;
    this.used = 0;
  }
  write(value, bits) {
    for (let i = bits - 1; i >= 0; i--) {
      this.current = (this.current << 1) | ((value >> i) & 1);
      this.used++;
      if (this.used === 8) {
        this.bytes.push(this.current);
        this.current = 0;
        this.used = 0;
      }
    }
  }
  finish() {
    if (this.used !== 0) {
      this.bytes.push((this.current << (8 - this.used)) & 0xff);
      this.current = 0;
      this.used = 0;
    }
    return this.bytes;
  }
}

function encodeRecord(level) {
  const writer = new BitWriter();
  for (let y = 0; y < level.height; y++) {
    const row = level.rows[y];
    for (let x = 0; x < level.width; x++) {
      const c = row[x];
      if (c === "+") {
        writer.write(0, 1);
      } else if (c === "o") {
        writer.write(0b10, 2);
      } else {
        const id = TILE_IDS[c];
        if (id === undefined || id > 8) {
          throw new Error(`Unsupported tile ${JSON.stringify(c)}`);
        }
        writer.write(0b11, 2);
        writer.write(id, 5);
      }
    }
  }
  return Buffer.from([level.width, level.height, level.energy, ...writer.finish()]);
}

function buildPack(levels) {
  const records = levels.map(encodeRecord);
  const offsets = [0];
  let area = 0;
  for (const record of records) {
    area += record.length;
    if (area > 0xffff) throw new Error("record area exceeds 16-bit offsets");
    offsets.push(area);
  }
  const pack = Buffer.alloc(offsets.length * 2 + area);
  for (let i = 0; i < offsets.length; i++) {
    pack.writeUInt16LE(offsets[i], i * 2);
  }
  let cursor = offsets.length * 2;
  for (const record of records) {
    record.copy(pack, cursor);
    cursor += record.length;
  }
  return pack;
}

function renderHeader(pack, levels) {
  const lines = [];
  lines.push(
    "// Generated by shared/campaign/export-stress-fixture.js. Do not edit by hand.",
  );
  lines.push("// Synthetic stress fixtures for CH_STRESS_PACK test builds only; not shipped.");
  lines.push("#pragma once");
  lines.push("#include <cstdint>");
  lines.push("");
  lines.push("namespace stress_pack {");
  lines.push("constexpr uint8_t PACK_VERSION = 1;");
  lines.push(`constexpr uint16_t PACK_LEVEL_COUNT = ${levels.length};`);
  lines.push(`constexpr uint16_t PACK_SIZE = ${pack.length};`);
  lines.push("");
  lines.push("// Fixture rows (hand-authored; see exporter for full comments):");
  for (const level of levels) {
    lines.push(
      `// ${level.name}: ${level.width}x${level.height} energy=${level.energy}`,
    );
    for (const row of level.rows) lines.push(`//   ${row}`);
  }
  lines.push("constexpr uint8_t PACK[PACK_SIZE] = {");
  for (let i = 0; i < pack.length; i += 16) {
    const chunk = [];
    for (let j = i; j < Math.min(i + 16, pack.length); j++) {
      chunk.push(`0x${pack[j].toString(16).padStart(2, "0")}`);
    }
    const trailing = i + 16 < pack.length ? "," : "";
    lines.push(`    ${chunk.join(", ")}${trailing}`);
  }
  lines.push("};");
  lines.push("} // namespace stress_pack");
  lines.push("");
  return lines.join("\n");
}

function main() {
  const levels = [buildSlot0(), buildSlot1(), buildSlot2()].map(validate);
  const pack = buildPack(levels);
  const header = renderHeader(pack, levels);
  fs.writeFileSync(HEADER_PATH, header, "utf8");
  process.stdout.write(
    `wrote ${path.relative(PROJECT, HEADER_PATH)} (${pack.length} bytes, ${levels.length} fixtures, offsets ${levels
      .map((l) => `${l.width}x${l.height}`)
      .join(", ")})\n`,
  );
}

try {
  main();
} catch (error) {
  process.stderr.write(`export-stress-fixture: ${error.message}\n`);
  process.exitCode = 1;
}

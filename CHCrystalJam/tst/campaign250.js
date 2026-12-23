// Exercise a full campaign without publishing fixtures or changing production builds.
"use strict";
const fs = require("node:fs");
const path = require("node:path");
const {execFileSync, spawnSync} = require("node:child_process");
const assert = require("node:assert/strict");
const {catalog, check} = require("../tools/levels/intake");
const {buildDeviceArtifacts, buildPack} = require("../../shared/campaign/export-device-pack");


const root = path.resolve(__dirname, "..");
const out = path.join(root, "build/campaign250");
const sketch = path.join(out, "CHCrystalJam");
for (const file of ["src", "Makefile", "CHCrystalJam.ino", "tst/size-check.sh"])
  fs.cpSync(path.join(root, file), path.join(sketch, file), {recursive: true});

const {story, bonus, packBytes} = catalog();
const levels = [...story, ...bonus].sort((a,b) => a.slot - b.slot);
const device = buildDeviceArtifacts();
assert.equal(levels.length, 250);
assert.equal(packBytes, device.binary.length);
assert.equal(fs.readFileSync(path.join(sketch, "src/levels_data.hpp"), "utf8"), device.header);
assert.equal(fs.readFileSync(path.join(__dirname, "levels_expected.txt"), "utf8"), device.expected);

for (const level of levels) {
  if (level.minimum !== undefined) assert.equal(level.energySpent, level.minimum, `${level.name} approved route spend`);
  const spare = device.spares[level.slot];
  assert.ok(spare <= 2, `${level.name} must have verified Perfect Clear metadata`);
  if (level.minimum !== undefined) assert.equal(spare, level.limit - level.minimum);
}
const spareCounts = [0, 0, 0];
for (const spare of device.spares) {
  assert.ok(spareCounts[spare] !== undefined, "spare is in the verified packed range");
  spareCounts[spare]++;
}
assert.deepEqual(spareCounts, [69, 161, 20]);

let exact = 0;
for (const [slot, b] of levels.entries()) {
  assert.equal(b.slot, slot);
  const width = b.rows[0].length;
  const height = b.rows.length;
  assert.ok(width * 4 <= 124 && height * 4 <= 104,
    `production slot ${slot + 1} (${width}x${height}) exceeds overview fit (${124 / 4}x${104 / 4})`);
  const cells = b.rows.join("");
  const number = slot + 1;
  if (number < 50) {
    assert.doesNotMatch(cells, /[tqw]/);
    continue;
  }
  assert.match(cells, number < 60 ? /t/ : number < 70 ? /q/ : number < 80 ? /w/ : /[tqw]/);
  if (number < 60) assert.doesNotMatch(cells, /[qw]/);
  if (number < 70) assert.doesNotMatch(cells, /w/);
  assert.match(cells, /[srga]/);
  assert.ok(b.alternate && b.alternate !== b.route);
  assert.equal(b.energySpent, b.minimum);
  assert.ok(b.limit === b.minimum || b.limit === b.minimum + 1);
  if (b.limit === b.minimum) ++exact;
  check({...b, route: b.alternate}, "bonus");
}
assert.ok(exact > 0 && exact < 201);
// A separate maximum-area record exercises both bytes of the extended length.
const large = buildPack([{rows: ("@tqw" + "#".repeat(895) + ">").match(/.{30}/g), limit: 254}]);
const input = levels.map(b => [b.rows[0].length, b.rows.length, b.energy ?? b.limit,
  b.rows.join(""), b.route || "-", b.alternate || "-"].join(" ")).join("\n") + "\n" + Array.from(large).join(" ");
// Check every route against both the general fixture decoder and the
// smaller device build that relies on the generated pack's bounds.
for (const flags of [[], ["-DCH_BUILTIN_ONLY"]]) {
  execFileSync(process.env.CXX || "c++", ["-std=c++17", "-O2", ...flags, "-I" + sketch + "/src",
    path.join(__dirname, "campaign250.cpp"), "-o", out + "/test"]);
  execFileSync(out + "/test", [], {input, stdio: ["pipe", "inherit", "inherit"]});
}
console.log("250 slots verified,", packBytes, "pack bytes,", exact, "exact-energy Super Expert boards");
if (process.argv.includes("--verify-perfect-clear")) {
  const solver = path.join(root, "tools/puzzles/target/release/puzzles");
  if (!fs.existsSync(solver)) {
    const build = spawnSync("cargo", ["build", "--locked", "--release", "--bin", "puzzles"], {
      cwd: path.join(root, "tools/puzzles"), encoding: "utf8", maxBuffer: 16 * 1024 * 1024,
    });
    if (build.status !== 0) throw Error(build.stderr || build.stdout || "could not build exact puzzle solver");
  }
  const registry = JSON.parse(fs.readFileSync(path.join(root, "tools/levels/perfect-clear-optima.json"), "utf8"));
  const proven = new Map(registry.optima.map(item => [item.slot, item]));
  for (const board of levels.filter(level => level.slot >= 12 && level.slot < 49)) {
    const evidence = proven.get(board.slot);
    assert.ok(evidence, `${board.name} has checked-in solver evidence`);
    assert.equal(evidence.id, board.id);
    assert.equal(evidence.digest, board.digest);
    const result = spawnSync(solver, ["solve", "--limit", "20000000"], {
      input: board.rows.join("\n") + "\n", encoding: "utf8", maxBuffer: 4 * 1024 * 1024,
    });
    if (result.status !== 0) throw Error(`${board.name}: exact solver failed: ${result.stderr || result.stdout}`);
    const match = result.stdout.match(/^minimum_energy=(\d+)$/m);
    assert.ok(match, `${board.name} exact solver produced minimum energy`);
    assert.equal(Number(match[1]), evidence.minimum, `${board.name} exact minimum`);
  }
  console.log("37 Medium and Expert optima rechecked by the exact solver");
}
if (process.argv.includes("--firmware")) {
  for (const board of ["rev0", "rev1"])
    execFileSync("make", ["size", "BOARD=" + board], {cwd: sketch, stdio: "inherit"});
}

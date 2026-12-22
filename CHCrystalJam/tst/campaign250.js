// Exercise a full campaign without publishing fixtures or changing production builds.
"use strict";
const fs = require("node:fs");
const path = require("node:path");
const {execFileSync} = require("node:child_process");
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

let exact = 0;
for (const [slot, b] of levels.entries()) {
  assert.equal(b.slot, slot);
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
execFileSync(process.env.CXX || "c++", ["-std=c++17", "-O2", "-I" + sketch + "/src",
  path.join(__dirname, "campaign250.cpp"), "-o", out + "/test"]);
execFileSync(out + "/test", [], {input, stdio: ["pipe", "inherit", "inherit"]});
console.log("250 slots verified,", packBytes, "pack bytes,", exact, "exact-energy Super Expert boards");
if (process.argv.includes("--firmware")) {
  for (const board of ["rev0", "rev1"])
    execFileSync("make", ["size", "BOARD=" + board], {cwd: sketch, stdio: "inherit"});
}

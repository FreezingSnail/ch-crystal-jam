"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

test("all packed handheld tiles match the campaign sprites", () => {
    const window = {};
    vm.runInNewContext(fs.readFileSync(path.join(__dirname, "tiles.js"), "utf8"), {window});
    const {frames, crust, first, turn} = window.CorewardTiles;
    const header = fs.readFileSync(path.join(__dirname, "../../CHCrystalJam/src/tiles.hpp"), "utf8");
    const dataFor = name => header.split(name+"[")[1].split("= {")[1].split("};")[0];
    const table = name => dataFor(name).split(",").map(Number);
    const rows = name => [...dataFor(name).matchAll(/\{([\d,]+)\}/g)]
        .map(row => row[1].split(",").map(Number));
    const shapes = rows("tileFrames"), palettes = rows("tilePalette");
    const starts = table("tileFirst"), map = table("tileMap");
    assert.deepEqual(table("gemTurn"), [...turn]);
    assert.deepEqual([...new Set(turn)], Array.from({length:12}, (_,i)=>i));
    assert.equal(map.length, 7 + 7*12);
    assert.equal(frames.length, map.length + 1);
    assert.ok(shapes.length < map.length, "repeated shapes should share storage");
    assert.equal(new Set(shapes.map(row=>row.join(","))).size, shapes.length);
    const hex = c => ".123456789ABCDEF"[c];
    const keys = " >d#srga +otqw";
    for (const key of "d#+o>srgatqw") {
        const id = keys.indexOf(key), start = starts[id];
        assert.equal(first[key], start);
        const palette = palettes[id];
        assert.equal(palette.length, 4);
        const count = key === ">" ? 3 : start >= 7 ? 12 : 1;
        for (let i = start; i < start + count; i++) {
            const data = shapes[map[i]];
            assert.equal(data.length, 31);
            const pixels = data.flatMap(b => [0,2,4,6].map(shift => palette[(b >> shift) & 3]));
            assert.equal(data.at(-1) >> 2, 0, "unused bits must be zero");
            assert.equal(pixels.slice(0, 121).map(hex).join(""), frames[i]);
        }
    }
    const rigBytes = header.match(/rigPixels\[\] = \{([\d,]+)\}/)[1].split(",").map(Number);
    assert.equal(rigBytes.length, 61);
    const rigPixels = rigBytes.flatMap(b => [b & 15, b >> 4]);
    assert.equal(rigPixels.pop(), 0);
    const rig = frames.at(-1);
    assert.equal(rigPixels.map(hex).join(""), rig);
    assert.equal(new Set(frames.slice(4, 7)).size, 3, "portal rotation");
    for (const key of "srgatqw") {
        const spin = frames.slice(first[key], first[key]+12);
        const area = frame => frame.replaceAll(".", "").length;
        for (let i=0; i<12; i++)
            assert.notEqual(spin[i], spin[(i+1)%12], key+" consecutive angles");
        assert.ok(area(spin[0]) > area(spin[3]) && area(spin[6]) > area(spin[9]),
            key+" front and back wider than side views");
    }
    for (const i of [first.a, first.a+6])
        assert.equal(frames[i].slice(5*11+6, 5*11+9), "FFF", "clockwise amethyst arrow");
    assert.equal(rig[5*11], "F", "auger tip must align with the aim row");
    assert.ok(rig.includes("E") && rig.includes("A"), "yellow canopy and cyan visor");
    assert.equal(crust.length, 12);
    assert.ok(crust.every(ring => ring.length === 20));
});

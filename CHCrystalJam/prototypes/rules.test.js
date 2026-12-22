"use strict";
/* Permanent host tests for the Crystal Jam prototype rules.
 * Run: node --test prototypes/rules.test.js
 */
const test = require("node:test");
const assert = require("node:assert/strict");
const CJR = require("./rules.js");

const interior = 4 * CJR.COLS + 4;

// Background with no equal-colour neighbours (2r + c mod 4 differs on every
// hex edge), so any planted cluster is the only match on the board.
function pattern() {
    return Array.from({ length: CJR.N }, (_, i) => (CJR.rowOf(i) * 2 + CJR.colOf(i)) % CJR.COLORS);
}

function plantOneGroup() {
    for (let v = 0; v < CJR.vertCells.length; v++) {
        const cells = CJR.vertCells[v];
        if (cells.length !== 3) continue;
        const banned = new Set();
        for (const i of cells) {
            for (const j of CJR.neighbors[i]) {
                if (cells.indexOf(j) < 0) banned.add(pattern()[j]);
            }
        }
        for (let color = 0; color < CJR.COLORS; color++) {
            if (banned.has(color)) continue;
            const state = CJR.newGame(1);
            const colors = pattern();
            for (const i of cells) colors[i] = color;
            CJR.debug.setColors(state, colors);
            const groups = CJR.findGroups(state);
            if (groups.length === 1 && groups[0].size === 3) {
                return { state, cells: cells.slice(), color, vertex: v };
            }
        }
    }
    throw new Error("no isolated plantable vertex found");
}

test("geometry: neighbours are symmetric and interior cells have six", () => {
    for (let i = 0; i < CJR.N; i++) {
        for (const j of CJR.neighbors[i]) {
            assert.ok(CJR.neighbors[j].includes(i), `neighbour ${i}->${j} not symmetric`);
            const d = Math.hypot(CJR.cellX(i) - CJR.cellX(j), CJR.cellY(i) - CJR.cellY(j));
            assert.ok(d < 1.75 * CJR.R);
        }
    }
    for (let r = 1; r < CJR.ROWS - 1; r++) {
        for (let c = 1; c < CJR.COLS - 1; c++) {
            assert.equal(CJR.neighbors[r * CJR.COLS + c].length, 6);
        }
    }
    assert.ok(CJR.neighbors[0].length < 6);
});

test("ring-6: ring group is six cells; border pivots are invalid", () => {
    const state = CJR.newGame(1);
    assert.equal(CJR.ringOrder[interior].length, 6);
    assert.ok(CJR.groupValid(state, CJR.ringOrder[interior]));
    assert.ok(CJR.ringOrder[0].length < 6);
    assert.equal(CJR.groupValid(state, CJR.ringOrder[0]), false);
});

test("triad-3: three cells meet at interior vertices and are pairwise adjacent", () => {
    const state = CJR.newGame(1);
    state.mode = CJR.MODE_TRIAD;
    let interiorVertices = 0;
    for (let v = 0; v < CJR.vertCells.length; v++) {
        const cells = CJR.vertCells[v];
        if (cells.length === 3) {
            interiorVertices++;
            for (const i of cells) {
                for (const j of cells) {
                    if (i === j) continue;
                    assert.ok(CJR.neighbors[i].includes(j), "triad cells are not adjacent");
                }
            }
        } else {
            assert.ok(cells.length < 3);
        }
    }
    assert.ok(interiorVertices > 20);
    state.cursorVert = CJR.vertCells.findIndex((cells) => cells.length === 3);
    assert.ok(CJR.groupValid(state, CJR.vertCells[state.cursorVert]));
});

test("rotation cycles colours one step in the requested direction", () => {
    const state = CJR.newGame(1);
    CJR.debug.setColors(state, pattern());
    state.mode = CJR.MODE_RING;
    state.cursorCell = interior;
    const group = CJR.ringOrder[interior];
    const before = group.map((i) => state.colors[i]);
    assert.ok(CJR.rotate(state, 1));
    const after = group.map((i) => state.colors[i]);
    for (let k = 0; k < group.length; k++) {
        assert.equal(after[(k + 1) % group.length], before[k]);
    }
    assert.ok(CJR.rotate(state, -1));
    for (let k = 0; k < group.length; k++) {
        assert.equal(state.colors[group[k]], before[k]);
    }
});

test("rotation is rejected at border pivots, not by the jam gauge", () => {
    const state = CJR.newGame(1);
    state.cursorCell = 0;
    assert.equal(CJR.rotate(state, 1), false);
    assert.ok(state.reject > 0);

    state.mode = CJR.MODE_TRIAD;
    state.cursorVert = CJR.vertCells.findIndex((cells) => cells.length === 2);
    assert.ok(state.cursorVert >= 0);
    assert.equal(CJR.rotate(state, 1), false);

    state.mode = CJR.MODE_RING;
    state.cursorCell = interior;
    state.jam = 4;
    assert.equal(CJR.rotate(state, 1), true);
});

test("connected same-colour groups of three or more are found", () => {
    const planted = plantOneGroup();
    const groups = CJR.findGroups(planted.state);
    assert.equal(groups.length, 1);
    assert.equal(groups[0].size, 3);
    assert.deepEqual(groups[0].cells.slice().sort(), planted.cells.slice().sort());
});

test("new boards start with no free clusters", () => {
    for (let seed = 1; seed <= 50; seed++) {
        assert.equal(CJR.findGroups(CJR.newGame(seed)).length, 0, "seed " + seed);
    }
});

test("pop clears the crossed column group, settles, refills and scores", () => {
    const planted = plantOneGroup();
    const state = planted.state;
    const column = CJR.colOf(planted.cells[0]);
    const popped = CJR.debug.popColumn(state, column);
    assert.equal(popped, 3);
    assert.equal(state.sweepClears, 3);
    assert.ok(state.score > 0);
    assert.equal(state.effects.length, 3);
    let holes = 0;
    for (let i = 0; i < CJR.N; i++) {
        if (state.colors[i] < 0) holes++;
    }
    assert.equal(holes, 3, "popped cells stay empty until the sweep ends");
    CJR.debug.settle(state);
    for (let i = 0; i < CJR.N; i++) {
        assert.ok(state.colors[i] >= 0 && state.colors[i] < CJR.COLORS);
    }
});

test("sweep pops only when the line reaches the column", () => {
    const planted = plantOneGroup();
    const state = planted.state;
    const column = CJR.colOf(planted.cells[0]);
    state.sweepPause = 0;
    state.sweepDir = 1;
    state.sweepDur = 100;
    state.sweepT = 0;
    CJR.tick(state, {});
    assert.equal(state.sweepClears, 0);

    state.sweepT = CJR.sweepTC(column) - 1e-6;
    state.sweepDur = 0.01;
    CJR.tick(state, {});
    assert.equal(state.score > 0, true);
    assert.equal(state.sweeps, 1);
});

test("jam gauge fills on thin sweeps, empties on big clears, and jams at the cap", () => {
    const state = CJR.newGame(7);
    assert.equal(state.jam, 0);
    for (let k = 0; k < CJR.JAM_MAX - 1; k++) CJR.debug.endSweep(state);
    assert.equal(state.jam, CJR.JAM_MAX - 1);
    assert.equal(state.over, false);
    CJR.debug.endSweep(state);
    assert.equal(state.jam, CJR.JAM_MAX);
    assert.equal(state.over, true);

    const melt = CJR.newGame(8);
    melt.jam = 5;
    melt.sweepClears = melt.push;
    CJR.debug.endSweep(melt);
    assert.equal(melt.jam, 4);

    const floor = CJR.newGame(9);
    floor.jam = 0;
    floor.sweepClears = floor.push;
    CJR.debug.endSweep(floor);
    assert.equal(floor.jam, 0);
});

test("switch between the two rotation models at the cursor", () => {
    const state = CJR.newGame(1);
    state.cursorCell = interior;
    CJR.toggleMode(state);
    assert.equal(state.mode, CJR.MODE_TRIAD);
    assert.ok(CJR.vertCells[state.cursorVert].length === 3);
    assert.ok(CJR.vertCells[state.cursorVert].includes(interior));
    CJR.toggleMode(state);
    assert.equal(state.mode, CJR.MODE_RING);
    assert.ok(CJR.vertCells.some((cells) => cells.includes(state.cursorCell)));
});

test("cursor movement stays on the board and moves", () => {
    const state = CJR.newGame(1);
    state.cursorCell = interior;
    const before = state.cursorCell;
    assert.ok(CJR.debug.moveCursor(state, 1, 0));
    assert.notEqual(state.cursorCell, before);
    assert.equal(CJR.debug.moveCursor(state, 99, 0), false);
    assert.equal(CJR.debug.moveCursor(state, 0, 99), false);

    state.mode = CJR.MODE_TRIAD;
    state.cursorVert = CJR.vertCells.findIndex((cells) => cells.length === 3);
    const beforeVert = state.cursorVert;
    assert.ok(CJR.debug.moveCursor(state, 0, -1) || CJR.debug.moveCursor(state, 0, 1));
    assert.notEqual(state.cursorVert, beforeVert);
});

test("a run is deterministic for a seed and input script", () => {
    function run(seed) {
        const state = CJR.newGame(seed);
        const input = {};
        for (let t = 0; t < 900; t++) {
            input.left = t % 37 < 4;
            input.right = t % 53 < 3;
            input.up = t % 29 < 2;
            input.down = t % 41 < 2;
            input.a = t % 17 === 0;
            input.b = t % 23 === 0;
            input.select = t % 211 === 0;
            input.start = t % 1000 === 0;
            CJR.tick(state, input);
        }
        return CJR.stateHash(state);
    }
    assert.equal(run(12345), run(12345));
    assert.notEqual(run(12345), run(54321));
});

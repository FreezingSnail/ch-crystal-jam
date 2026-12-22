"use strict";
/* Permanent host tests for the Coreward prototype rules.
 * Run: node --test prototypes/mine/rules.test.js
 */
const test = require("node:test");
const assert = require("node:assert/strict");
const CORE = require("./rules.js");

function input(partial) {
    return Object.assign({
        a: false, b: false, select: false, start: false,
        up: false, down: false, left: false, right: false,
    }, partial || {});
}

function hold(state, ticks, partial) {
    for (let i = 0; i < ticks; i++) CORE.tick(state, input(partial));
}

function tap(state, partial) {
    CORE.tick(state, input(partial));
}

function release(state) {
    CORE.tick(state, input());
}

function enterDrill(state) {
    state.shards = state.shards || 0;
    tap(state, { a: true });
    release(state);
    assert.equal(state.mode, "drill");
}

function rockInRing(state, ring) {
    for (let c = 0; c < CORE.CELLS; c++) {
        if (state.ring[c] === ring && state.kind[c] === CORE.KIND_ROCK && !state.shaft[c]) return c;
    }
    throw new Error("no rock in ring " + ring);
}

// Clear a neighbour for free so tests can reach an arbitrary cell.
function expose(state, c) {
    const nb = CORE.neighbors(state, c);
    const candidates = [nb.left, nb.right, nb.out, nb.inn];
    for (const n of candidates) {
        if (n >= 0 && n !== c && !state.cleared[n]) {
            CORE.debug.clearCell(state, n, false);
            return n;
        }
    }
    throw new Error("no uncleared neighbour to expose cell " + c);
}

function ticksToClear(state, c) {
    return Math.ceil(state.hp[c] / CORE.drillPower(state));
}

test("world shape and starting state", () => {
    const s = CORE.newGame(1234);
    assert.equal(s.cells, CORE.SECTORS.reduce((a, b) => a + b, 0));
    assert.equal(s.cells, 798);
    assert.equal(s.mode, "map");
    assert.equal(s.heading, "in");
    assert.equal(s.shards, 0);
    assert.equal(s.drill, 0);
    assert.equal(s.cursor, CORE.OFFSET[0]);
    assert.equal(s.shaft[s.cursor], 1);
    assert.equal(s.cleared[s.cursor], 1);

    for (let j = 0; j < CORE.SECTORS[0]; j++) {
        assert.equal(s.revealed[CORE.OFFSET[0] + j], 1);
    }
    let hidden = 0;
    for (let c = CORE.SECTORS[0]; c < CORE.CELLS; c++) if (!s.revealed[c]) hidden++;
    assert.ok(hidden > 600, "most of the interior starts hidden");
});

test("map movement respects fog and rim wrapping", () => {
    const s = CORE.newGame(5);
    const start = s.cursor;

    CORE.stepMap(s, "left");
    assert.equal(s.cursor, CORE.OFFSET[0] + CORE.SECTORS[0] - 1);
    CORE.stepMap(s, "right");
    assert.equal(s.cursor, start);

    const nb = CORE.neighbors(s, start);
    CORE.stepMap(s, "inn");
    assert.equal(s.cursor, nb.inn);

    let probe = -1;
    for (let j = 0; j < CORE.SECTORS[0]; j++) {
        const c = CORE.OFFSET[0] + j;
        const n = CORE.neighbors(s, c);
        if (n.inn >= 0 && !s.revealed[n.inn]) { probe = c; break; }
    }
    assert.ok(probe >= 0);
    s.cursor = probe;
    assert.equal(CORE.stepMap(s, "inn"), false);
    assert.equal(s.cursor, probe);
});

test("A enters the drill scene at a cleared cell; B leaves it", () => {
    const s = CORE.newGame(2);
    enterDrill(s);
    assert.equal(s.heading, "in");
    assert.equal(s.cursor, CORE.OFFSET[0]);

    tap(s, { b: true });
    release(s);
    assert.equal(s.mode, "map");
});

test("A on an uncleared rim cell opens a shaft and enters the drill", () => {
    const s = CORE.newGame(44);
    let rim = -1;
    for (let j = 1; j < CORE.SECTORS[0]; j++) {
        const c = CORE.OFFSET[0] + j;
        if (!s.cleared[c] && s.kind[c] === CORE.KIND_ROCK) { rim = c; break; }
    }
    assert.ok(rim >= 0);
    s.cursor = rim;
    s.shards = 5000;
    const cost = CORE.shaftCost(s, rim);
    const before = s.shards;

    tap(s, { a: true });
    release(s);
    assert.equal(s.mode, "drill");
    assert.equal(s.shaft[rim], 1);
    assert.equal(s.cleared[rim], 1);
    assert.equal(s.shards, before - cost + s.value[rim]);
});

test("drilling works in any of the four directions", () => {
    const s = CORE.newGame(9);
    enterDrill(s);
    const start = s.cursor;
    const nb = CORE.neighbors(s, start);

    // Down (inward) is tier-locked at drill 0; buy tier 1.
    s.shards = 1000;
    assert.equal(CORE.buy(s, 0), true);

    // Drill cw: target is the right neighbour in the same ring.
    tap(s, { right: true });
    release(s);
    assert.equal(s.heading, "cw");
    assert.equal(CORE.headingNeighbor(s, "cw"), nb.right);
    const cw = nb.right;
    hold(s, ticksToClear(s, cw) + 4, { a: true });
    assert.equal(s.cleared[cw], 1);
    assert.equal(s.cursor, cw, "vehicle advances into the drilled cell");

    // Drill back ccw into the starting shaft (already clear): hold A walks.
    tap(s, { left: true });
    release(s);
    assert.equal(s.heading, "ccw");
    hold(s, 8, { a: true });
    assert.equal(s.cursor, start, "walk through cleared cells");

    // Drill inward from the start now that tier 1 is owned.
    tap(s, { down: true });
    release(s);
    assert.equal(s.heading, "in");
    const inn = CORE.neighbors(s, start).inn;
    hold(s, ticksToClear(s, inn) + 4, { a: true });
    assert.equal(s.cleared[inn], 1);
    assert.equal(s.cursor, inn);

    // Outward points back to the cleared start.
    tap(s, { up: true });
    release(s);
    assert.equal(s.heading, "out");
    assert.equal(CORE.headingNeighbor(s, "out"), start);
});

test("ring depth is gated by drill tier", () => {
    const s = CORE.newGame(6);
    enterDrill(s);
    const inn = CORE.neighbors(s, s.cursor).inn;
    assert.equal(s.ring[inn], 1);
    assert.equal(s.revealed[inn], 1);
    assert.equal(CORE.canDrill(s, inn), false);

    tap(s, { down: true });
    release(s);
    hold(s, 20, { a: true });
    assert.equal(s.progress[inn], 0);

    s.shards = 1000;
    assert.equal(CORE.buy(s, 0), true);
    assert.equal(CORE.canDrill(s, inn), true);
    hold(s, 20, { a: true });
    assert.ok(s.progress[inn] > 0);
});

test("deeper cells are richer and harder; pockets beat rock", () => {
    const s = CORE.newGame(2026);
    assert.equal(CORE.RINGS, 14);
    for (let r = 0; r < CORE.RINGS - 1; r++) {
        assert.ok(
            CORE.debug.hpFor(CORE.KIND_ROCK, r + 1) > CORE.debug.hpFor(CORE.KIND_ROCK, r),
            "rock hp scales with ring"
        );
        assert.ok(
            CORE.debug.hpFor(CORE.KIND_POCKET, r) > CORE.debug.hpFor(CORE.KIND_ROCK, r),
            "pocket harder than rock"
        );
        assert.ok(
            CORE.debug.valueFor(CORE.KIND_POCKET, r, 100) > CORE.debug.valueFor(CORE.KIND_ROCK, r, 100),
            "pocket richer than rock"
        );
    }
    assert.ok(
        CORE.debug.valueFor(CORE.KIND_LODE, 4, 100) > CORE.debug.valueFor(CORE.KIND_POCKET, 4, 100),
        "lode beats pocket"
    );
});

test("province richness: poor start, one lode per ring", () => {
    const s = CORE.newGame(31);
    assert.equal(s.mult[0], 100);
    assert.equal(new Set(s.mult).size, CORE.PROVINCES);

    const lodes = new Array(CORE.RINGS).fill(0);
    for (let c = 0; c < CORE.CELLS; c++) {
        if (s.kind[c] === CORE.KIND_LODE) lodes[s.ring[c]]++;
    }
    for (let r = 0; r < CORE.RINGS; r++) assert.equal(lodes[r], 1, "one lode in ring " + r);
    for (let c = 0; c < CORE.CELLS; c++) {
        if (s.kind[c] === CORE.KIND_LODE && s.ring[c] === 0) {
            assert.equal(s.province[c], 0, "surface lode is in the starting province");
        }
    }
});

test("shafts cost by province, clear the cell, and reject poor players", () => {
    const s = CORE.newGame(44);
    let cell = -1;
    for (let j = 1; j < CORE.SECTORS[0]; j++) {
        const c = CORE.OFFSET[0] + j;
        if (!s.cleared[c] && s.kind[c] === CORE.KIND_ROCK) { cell = c; break; }
    }
    s.cursor = cell;
    const cost = CORE.shaftCost(s, cell);
    assert.equal(cost, Math.floor((CORE.SHAFT_BASE * s.mult[s.province[cell]]) / 100));

    s.shards = 0;
    assert.equal(CORE.openShaft(s), false);
    assert.equal(s.cleared[cell], 0);

    s.shards = 5000;
    const before = s.shards;
    assert.equal(CORE.openShaft(s), true);
    assert.equal(s.cleared[cell], 1);
    assert.equal(s.shaft[cell], 1);
    assert.equal(s.shards, before - cost + s.value[cell]);
    assert.equal(CORE.openShaft(s), false);
});

test("drill upgrades cost shards and increase power", () => {
    const s = CORE.newGame(8);
    s.shards = 1000;
    const before = CORE.drillPower(s);
    assert.equal(CORE.buy(s, 0), true);
    assert.equal(s.drill, 1);
    assert.equal(s.shards, 1000 - CORE.DRILL_COST[0]);
    assert.ok(CORE.drillPower(s) > before);
    assert.equal(CORE.drillCost(s), CORE.DRILL_COST[1]);
});

test("refinery multiplies awards by 25% per level", () => {
    const s = CORE.newGame(11);
    s.shards = 5000;
    assert.equal(CORE.buy(s, 1), true);
    assert.equal(s.refinery, 1);
    assert.equal(s.shards, 4800);

    let cell = -1;
    for (let j = 1; j < CORE.SECTORS[0]; j++) {
        const c = CORE.OFFSET[0] + j;
        if (!s.cleared[c] && s.kind[c] === CORE.KIND_ROCK) { cell = c; break; }
    }
    assert.ok(cell >= 0);
    s.cursor = cell;
    const cost = CORE.shaftCost(s, cell);
    const value = s.value[cell];
    const before = s.shards;
    assert.equal(CORE.openShaft(s), true);
    assert.equal(s.shards, before - cost + Math.floor((value * 125) / 100));
    assert.equal(s.shards - before, Math.floor((value * 125) / 100) - cost);
});

test("START toggles the shop and freezes drilling", () => {
    const s = CORE.newGame(12);
    enterDrill(s);
    tap(s, { right: true });
    release(s);
    const target = CORE.headingNeighbor(s, "cw");

    tap(s, { start: true });
    assert.equal(s.shopOpen, true);
    hold(s, 30, { a: true });
    assert.equal(s.progress[target], 0, "A buys in the shop, never drills");
    tap(s, { start: true });
    assert.equal(s.shopOpen, false);
    hold(s, 10, { a: true });
    assert.ok(s.progress[target] > 0);
});

test("same seed is deterministic, different seeds differ", () => {
    const a = CORE.newGame(0xbeef);
    const b = CORE.newGame(0xbeef);
    const c = CORE.newGame(0xbeef + 1);
    assert.deepEqual(Array.from(a.kind.slice(0, 64)), Array.from(b.kind.slice(0, 64)));
    assert.deepEqual(Array.from(a.hp), Array.from(b.hp));
    assert.deepEqual(Array.from(a.value), Array.from(b.value));
    let differs = false;
    for (let i = 0; i < CORE.CELLS; i++) if (a.kind[i] !== c.kind[i] || a.value[i] !== c.value[i]) differs = true;
    assert.equal(differs, true);
});

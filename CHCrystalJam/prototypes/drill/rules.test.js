"use strict";
/* Permanent host tests for the Coreward drilling slice.
 * Run: node --test prototypes/drill/rules.test.js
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

function holdUntil(state, partial, reached, maxTicks = 4 * CORE.TICK_RATE) {
    for (let i = 0; i < maxTicks && !reached(); i++) tap(state, partial);
    assert.ok(reached(), "held input reached its target");
}

function place(state, c, r) {
    const p = CORE.tileCenter(c, r);
    state.x = p.x;
    state.y = p.y;
    state.vx = 0;
    state.vy = 0;
    CORE.debug.updateDepth(state);
}

function emptyCell(state, c, r) {
    CORE.debug.clearTile(state, { c, r });
    assert.equal(CORE.tileKind(state, c, r), CORE.EMPTY);
}

test("new game starts at a surface tile centre with a cleared cell", () => {
    const s = CORE.newGame(1);
    const p = CORE.tileCenter(CORE.START_COL, CORE.START_ROW);
    assert.equal(s.x, p.x);
    assert.equal(s.y, p.y);
    assert.equal(s.aim, "down");
    assert.equal(s.row, CORE.START_ROW);
    assert.equal(s.col, CORE.START_COL);
    assert.equal(s.shards, 0);
    assert.equal(s.drilled, 0);
    assert.equal(s.won, false);
    assert.equal(CORE.tileKind(s, CORE.START_COL, CORE.START_ROW), CORE.EMPTY);
    for (let r = 1; r <= 3; r++) {
        assert.equal(CORE.tileKind(s, CORE.START_COL, r), CORE.DIRT);
    }
    assert.equal(CORE.tileKind(s, -1, 0), CORE.BEDROCK);
    assert.equal(CORE.tileKind(s, CORE.COLS, 0), CORE.BEDROCK);
});

test("world generation is deterministic and contains every tile kind", () => {
    const a = CORE.newGame(0xabc);
    const b = CORE.newGame(0xabc);
    const c = CORE.newGame(0xabd);
    const seen = new Set();
    let differs = false;
    for (let r = 0; r < 80; r++) {
        for (let col = 0; col < CORE.COLS; col++) {
            const ka = CORE.tileKind(a, col, r);
            assert.equal(ka, CORE.tileKind(b, col, r));
            if (CORE.tileKind(c, col, r) !== ka) differs = true;
            seen.add(ka);
        }
    }
    assert.equal(differs, true);
    for (const kind of [CORE.DIRT, CORE.ROCK, CORE.POCKET, CORE.LODE, CORE.BEDROCK, CORE.BREAKER, CORE.LOOSE]) {
        assert.ok(seen.has(kind), "generated kind " + CORE.KIND_NAMES[kind]);
    }
});

test("hold A breaks the aimed tile; movement then enters it", () => {
    const s = CORE.newGame(7);
    const target = CORE.aimTile(s);
    assert.equal(target.c, CORE.START_COL);
    assert.equal(target.r, 1);
    assert.equal(CORE.tileKind(s, target.c, target.r), CORE.DIRT);
    const hp = CORE.tileHp(CORE.DIRT, target.r);

    hold(s, hp, { a: true });
    assert.equal(CORE.tileKind(s, target.c, target.r), CORE.EMPTY);
    assert.equal(s.row, 0, "drilling does not snap the vehicle to a tile");

    hold(s, 12, { down: true });
    assert.ok(s.y > CORE.tileCenter(0, 0).y + CORE.TILE);
    assert.equal(s.row, 1);
});

test("releasing A keeps partial drill progress", () => {
    const s = CORE.newGame(3);
    const target = CORE.aimTile(s);
    const key = CORE.debug.keyOf(target.c, target.r);
    hold(s, 6, { a: true });
    const progress = s.progress.get(key);
    assert.ok(progress > 0);
    hold(s, 20);
    assert.equal(s.progress.get(key), progress);
});

test("holding drill through an off-center turn clears both tiles blocking the hull", () => {
    for (const rightTicks of [8, 11]) {
        const s = CORE.newGame(1);
        const seam = (CORE.START_COL + 1) * CORE.TILE;
        hold(s, rightTicks, { a: true, right: true });
        hold(s, 95, { a: true, down: true });

        assert.ok(s.x - CORE.HALF < seam && s.x + CORE.HALF > seam);
        assert.equal(CORE.tileKind(s, CORE.START_COL, 1), CORE.EMPTY);
        assert.equal(CORE.tileKind(s, CORE.START_COL + 1, 1), CORE.EMPTY);
        assert.ok(s.row >= 1, "vehicle entered the widened tunnel");
    }
});

test("movement is continuous and not snapped to tile centres", () => {
    const s = CORE.newGame(4);
    for (let c = s.col + 1; c <= s.col + 4; c++) emptyCell(s, c, s.row);
    hold(s, 20); // Settle on the floor before driving across the tunnel.
    const startX = s.x;
    const startY = s.y;
    hold(s, 10, { right: true });
    assert.ok(s.x > startX + 2, "vehicle moved");
    const offGrid = Math.abs(s.x - 6) % CORE.TILE;
    assert.ok(offGrid > 0.25 && offGrid < CORE.TILE - 0.25, "position is between tile centres");
    assert.equal(s.y, startY);
});

test("solid tiles stop the vehicle without drilling", () => {
    const s = CORE.newGame(5);
    const startX = s.x;
    hold(s, 40, { right: true });
    const wall = (s.col + 1) * CORE.TILE;
    assert.ok(s.x > startX, "closed the gap to the wall");
    assert.ok(s.x + CORE.HALF <= wall + 0.01, "no overlap with the solid tile");
    assert.equal(CORE.tileKind(s, s.col + 1, s.row), CORE.DIRT);
});

test("the vehicle cannot fly above the surface", () => {
    const s = CORE.newGame(6);
    hold(s, 40, { up: true });
    assert.ok(s.y >= CORE.HALF - 0.01);
    assert.equal(s.row, 0);
});

test("gravity drops the rig and records the explored route around a bend", () => {
    const s = CORE.newGame(1);
    const c = CORE.START_COL + 1;
    for (let r = 0; r <= 2; r++) emptyCell(s, c, r);
    const goal = CORE.tileCenter(c, 0).x;
    holdUntil(s, { right: true }, () => s.x >= goal - 0.75);
    holdUntil(s, {}, () => s.row === 2);
    for (let r = 0; r <= 2; r++) assert.ok(s.explored.has(CORE.debug.keyOf(c, r)));
    assert.equal(s.shaft.size, 1);
    holdUntil(s, { up: true }, () => s.row === 0);
    assert.equal(s.maxDepth, 2);
    assert.equal(s.launch.r, 0);
});

test("drilling works up, down, left and right", () => {
    const s = CORE.newGame(11);

    // Down into forced dirt.
    s.aim = "down";
    hold(s, CORE.tileHp(CORE.DIRT, 1), { a: true });
    assert.equal(CORE.tileKind(s, CORE.START_COL, 1), CORE.EMPTY);

    // Up into the cleared start cell is empty; line up under another dirt tile.
    emptyCell(s, CORE.START_COL + 1, 0);
    place(s, CORE.START_COL + 1, 1);
    s.aim = "up";
    hold(s, CORE.tileHp(CORE.DIRT, 0), { a: true });
    assert.equal(CORE.tileKind(s, CORE.START_COL + 1, 0), CORE.EMPTY);

    // Right into surface dirt.
    emptyCell(s, CORE.START_COL + 2, 0);
    place(s, CORE.START_COL + 2, 0);
    s.aim = "right";
    hold(s, CORE.tileHp(CORE.DIRT, 0), { a: true });
    assert.equal(CORE.tileKind(s, CORE.START_COL + 3, 0), CORE.EMPTY);

    // Left into surface dirt.
    emptyCell(s, CORE.START_COL + 4, 0);
    place(s, CORE.START_COL + 4, 0);
    s.aim = "left";
    hold(s, CORE.tileHp(CORE.DIRT, 0), { a: true });
    assert.equal(CORE.tileKind(s, CORE.START_COL + 3, 0), CORE.EMPTY);
});

test("bedrock cannot be drilled", () => {
    const s = CORE.newGame(8);
    let site = null;
    for (let r = 8; r < 60 && !site; r++) {
        for (let c = 1; c < CORE.COLS - 1; c++) {
            if (CORE.tileKind(s, c, r) !== CORE.BEDROCK) continue;
            if (CORE.tileKind(s, c - 1, r) === CORE.BEDROCK) continue;
            site = { c, r };
            break;
        }
    }
    assert.ok(site);
    emptyCell(s, site.c - 1, site.r);
    place(s, site.c - 1, site.r);
    s.aim = "right";
    const key = CORE.debug.keyOf(site.c, site.r);
    hold(s, 30, { a: true });
    assert.equal(CORE.tileKind(s, site.c, site.r), CORE.BEDROCK);
    assert.equal(s.progress.has(key), false);
});

test("pockets and lodes pay; depth raises value and HP", () => {
    assert.equal(CORE.tileValue(CORE.DIRT, 0), 0);
    assert.ok(CORE.tileValue(CORE.POCKET, 20) > 0);
    assert.ok(CORE.tileValue(CORE.LODE, 20) > CORE.tileValue(CORE.POCKET, 20));
    assert.ok(CORE.tileValue(CORE.POCKET, 80) > CORE.tileValue(CORE.POCKET, 10));
    assert.ok(CORE.tileHp(CORE.DIRT, CORE.WIN_DEPTH) > CORE.tileHp(CORE.DIRT, 10));
    assert.ok(CORE.tileHp(CORE.POCKET, 20) > CORE.tileHp(CORE.DIRT, 20));
    assert.ok(CORE.tileHp(CORE.LODE, 20) > CORE.tileHp(CORE.POCKET, 20));
});

test("ore tiles occupy cargo and keep their payout until sold", () => {
    const s = CORE.newGame(10);
    let ore = null;
    for (let r = 1; r < 60 && !ore; r++) {
        for (let c = 1; c < CORE.COLS - 1; c++) {
            const kind = CORE.tileKind(s, c, r);
            if (kind !== CORE.POCKET && kind !== CORE.LODE) continue;
            if (CORE.tileKind(s, c - 1, r) === CORE.BEDROCK) continue;
            ore = { c, r, kind };
            break;
        }
    }
    assert.ok(ore);
    emptyCell(s, ore.c - 1, ore.r);
    place(s, ore.c - 1, ore.r);
    s.aim = "right";
    const value = CORE.tileValue(ore.kind, ore.r);
    const hp = CORE.tileHp(ore.kind, ore.r);
    hold(s, hp, { a: true });
    assert.equal(CORE.tileKind(s, ore.c, ore.r), CORE.EMPTY);
    assert.equal(s.shards, 0);
    assert.equal(s.cargo, 1);
    assert.equal(s.cargoValue, value);
    assert.equal(s.ore, 1);
});

test("continuous drilling builds a chain and multiplies crystal value", () => {
    const s = CORE.newGame(123);
    holdUntil(s, { a: true, down: true }, () => s.ore === 2);
    assert.equal(s.streak, 6);
    assert.equal(s.lastBreak.kind, CORE.POCKET);
    assert.equal(s.lastBreak.tick, s.tick);
    assert.equal(s.cargoValue, CORE.tileValue(CORE.POCKET, 4) + CORE.tileValue(CORE.POCKET, 6) * 2);
    assert.equal(CORE.streakMultiplier(30), 4);
});

test("a breaker resets the chain only when destroyed and grants no payout", () => {
    const s = CORE.newGame(7);
    const c = CORE.START_COL;
    const r = 7;
    const down = { a: true, down: true };
    assert.equal(CORE.tileKind(s, c, r), CORE.BREAKER);
    holdUntil(s, down, () => CORE.progressRatio(s, c, r) > 0);
    hold(s, CORE.tileHp(CORE.BREAKER, r) - 2, down);
    assert.equal(s.streak, 6);
    assert.equal(CORE.tileKind(s, c, r), CORE.BREAKER);

    tap(s, down);
    assert.equal(CORE.tileKind(s, c, r), CORE.EMPTY);
    assert.equal(s.lastBreak.kind, CORE.BREAKER);
    assert.equal(s.streak, 0);
    assert.equal(s.streakUntil, 0);
    assert.equal(s.shards, 0);
    assert.equal(s.cargo, 0);
    assert.equal(s.message.text, "CHAIN BROKEN");
    holdUntil(s, down, () => s.streak > 0);
    assert.equal(s.streak, 1);
});

test("drilling a detour around a breaker keeps the crystal multiplier", () => {
    const s = CORE.newGame(7);
    const c = CORE.START_COL;
    const down = { a: true, down: true };
    holdUntil(s, down, () => CORE.progressRatio(s, c, 7) > 0);
    const goal = CORE.tileCenter(c + 1, 6).x;
    holdUntil(s, { a: true, right: true }, () => s.x >= goal - 0.75);
    hold(s, 6);
    holdUntil(s, down, () => s.ore === 1);

    assert.equal(CORE.tileKind(s, c, 7), CORE.BREAKER);
    assert.equal(s.lastBreak.c, c + 1);
    assert.equal(s.streak, 11);
    assert.equal(s.cargoValue, CORE.tileValue(CORE.POCKET, s.lastBreak.r) * 3);
});

test("a slow cut can expire the chain while the drill is still running", () => {
    const s = CORE.newGame(10);
    const c = CORE.START_COL;
    const r = 27;
    const down = { a: true, down: true };
    assert.equal(CORE.tileKind(s, c, r), CORE.LODE);
    holdUntil(s, down, () => CORE.progressRatio(s, c, r) > 0, 10 * CORE.TICK_RATE);
    assert.equal(CORE.streakMultiplier(s.streak), 4);
    assert.equal(s.streakUntil, s.lastBreak.tick + CORE.STREAK_GRACE);
    const before = s.cargoValue;

    hold(s, s.streakUntil - s.tick - 1, down);
    assert.equal(CORE.streakMultiplier(s.streak), 4);
    const progress = CORE.progressRatio(s, c, r);
    tap(s, down);
    assert.equal(s.streak, 0);
    assert.equal(s.drilling, true);
    assert.ok(CORE.progressRatio(s, c, r) > progress);

    holdUntil(s, down, () => CORE.tileKind(s, c, r) === CORE.EMPTY);
    assert.equal(s.streak, 1);
    assert.equal(s.cargoValue - before, CORE.tileValue(CORE.LODE, r));
});

test("the chain grace period passes only during active play", () => {
    const s = CORE.newGame(7);
    hold(s, CORE.tileHp(CORE.DIRT, 1), { a: true });
    assert.equal(s.streak, 1);
    tap(s, { start: true });
    hold(s, 2 * CORE.STREAK_GRACE);
    assert.equal(s.streak, 1);
    tap(s, { start: true });
    hold(s, CORE.STREAK_GRACE - 2);
    assert.equal(s.streak, 1);
    release(s);
    assert.equal(s.streak, 0);
});

test("START pauses and freezes drilling", () => {
    const s = CORE.newGame(12);
    const target = CORE.aimTile(s);
    tap(s, { start: true });
    assert.equal(s.paused, true);
    hold(s, 20, { a: true });
    assert.equal(s.progress.has(CORE.debug.keyOf(target.c, target.r)), false);
    tap(s, { start: true });
    assert.equal(s.paused, false);
    hold(s, 5, { a: true });
    assert.ok(s.progress.get(CORE.debug.keyOf(target.c, target.r)) > 0);
});

test("a full hold stops ore cuts, then selling and buying cargo opens the next trip", () => {
    const s = CORE.newGame(10);
    const down = { a: true, down: true };
    holdUntil(s, down, () => s.message.text === "CARGO FULL", 25 * CORE.TICK_RATE);
    const target = CORE.aimTile(s);
    const kind = CORE.tileKind(s, target.c, target.r);
    assert.equal(s.cargo, 6);
    assert.equal(s.shards, 0);
    assert.ok(CORE.tileValue(kind, target.r) > 0);
    hold(s, CORE.tileHp(kind, target.r), down);
    assert.equal(CORE.tileKind(s, target.c, target.r), kind);
    assert.equal(CORE.progressRatio(s, target.c, target.r), 0);

    const value = s.cargoValue;
    tap(s, { b: true });
    assert.equal(s.docked, false);
    assert.equal(s.cargoValue, value);
    holdUntil(s, { up: true }, () => s.row === CORE.START_ROW, 60 * CORE.TICK_RATE);
    tap(s, { b: true });
    assert.equal(s.docked, true);
    assert.equal(s.shards, value);
    assert.equal(s.cargo, 0);
    assert.equal(s.cargoValue, 0);
    const price = CORE.shopOptions(s)[1].cost;
    tap(s, { down: true });
    hold(s, 4, { a: true });
    assert.equal(s.cargoCapacity, 9);
    assert.equal(s.shards, value - price);
    const drop = s.launch;
    tap(s, { b: true });
    assert.equal(s.docked, false);
    assert.equal(s.row, CORE.START_ROW);
    assert.equal(s.row, drop.r);
    assert.equal(s.col, drop.c);
    assert.equal(CORE.tileKind(s, CORE.START_COL, target.r - 1), CORE.EMPTY);
    holdUntil(s, down, () => s.cargo === 1, 15 * CORE.TICK_RATE);
    assert.equal(s.ore, 7);
    assert.equal(CORE.tileKind(s, target.c, target.r), CORE.EMPTY);
});

test("buying wall grip lets a falling rig hold on to a side wall", () => {
    const s = CORE.newGame(1);
    s.shards = CORE.shopOptions(s)[2].cost;
    tap(s, { b: true });
    tap(s, { down: true });
    release(s);
    tap(s, { down: true });
    tap(s, { a: true });
    assert.equal(s.wallGrip, true);
    assert.equal(s.shards, 0);
    tap(s, { b: true });
    emptyCell(s, CORE.START_COL, 1);
    emptyCell(s, CORE.START_COL, 2);

    holdUntil(s, { right: true }, () => s.gripping);
    const y = s.y;
    hold(s, 24, { right: true });
    assert.equal(s.y, y);
    holdUntil(s, {}, () => s.row === 2);
    assert.equal(s.gripping, false);
});

test("the dock charges for a drill upgrade and the next cut takes fewer ticks", () => {
    const s = CORE.newGame(1);
    tap(s, { b: true });
    tap(s, { up: true });
    release(s);
    tap(s, { up: true });
    tap(s, { a: true });
    assert.equal(s.drillPower, 1);
    const price = CORE.shopOptions(s)[3].cost;
    s.shards = price;
    release(s);
    tap(s, { a: true });
    assert.equal(s.drillPower, 2);
    assert.equal(s.shards, 0);
    tap(s, { b: true });
    hold(s, Math.ceil(CORE.tileHp(CORE.DIRT, 1) / 2), { a: true });
    assert.equal(CORE.tileKind(s, CORE.START_COL, 1), CORE.EMPTY);
});

test("paid extensions build the shaft one explored section at a time", () => {
    const s = CORE.newGame(10);
    const down = { a: true, down: true };
    const c = CORE.START_COL;
    const step = CORE.SHAFT_STEP;
    holdUntil(s, down, () => s.row === 2 * step + 3, 12 * CORE.TICK_RATE);
    assert.equal(s.launch.r, 0);
    assert.equal(s.lifts.size, 0);
    assert.equal(s.shaft.size, 1);
    assert.ok(s.explored.has(CORE.debug.keyOf(c, 2 * step)));

    holdUntil(s, { up: true }, () => s.row === CORE.START_ROW, 60 * CORE.TICK_RATE);
    tap(s, { b: true });
    const bank = s.shards;
    tap(s, { up: true });
    const first = CORE.shopOptions(s)[s.dockChoice];
    hold(s, 3, { a: true });
    assert.deepEqual(s.launch, { c, r: step });
    assert.equal(s.shards, bank - first.cost);
    assert.equal(s.shaft.size, step + 1);

    release(s);
    const second = CORE.shopOptions(s)[s.dockChoice];
    tap(s, { a: true });
    assert.deepEqual(s.launch, { c, r: 2 * step });
    assert.equal(s.shards, bank - first.cost - second.cost);
    assert.equal(s.shaft.size, 2 * step + 1);
    assert.deepEqual([...s.lifts.keys()], [step, 2 * step]);
    assert.equal(s.shaft.has(CORE.debug.keyOf(c, 2 * step + 1)), false);

    release(s);
    tap(s, { a: true });
    assert.equal(s.message.text, "REACH 30M FIRST");
    assert.equal(s.shards, bank - first.cost - second.cost);
    tap(s, { b: true });
    assert.equal(s.row, 2 * step);
});

test("a shaft extension follows a surveyed bend through cleared cells", () => {
    const s = CORE.newGame(1);
    const c = CORE.START_COL + 1;
    const step = CORE.SHAFT_STEP;
    for (let r = 0; r <= step; r++) emptyCell(s, c, r);
    const goal = CORE.tileCenter(c, 0).x;
    holdUntil(s, { right: true }, () => s.x >= goal - 0.75);
    holdUntil(s, {}, () => s.row === step);
    s.shards = CORE.shopOptions(s)[4].cost;
    holdUntil(s, { up: true }, () => s.row === CORE.START_ROW, 60 * CORE.TICK_RATE);
    holdUntil(s, { left: true, up: true }, () => s.col === CORE.START_COL);
    tap(s, { b: true });
    tap(s, { up: true });
    tap(s, { a: true });
    assert.deepEqual(s.launch, { c, r: step });
    assert.equal(s.lifts.get(step), c);
    for (let r = 0; r <= step; r++) assert.ok(s.shaft.has(CORE.debug.keyOf(c, r)));
    assert.equal(s.shaft.has(CORE.debug.keyOf(CORE.START_COL, 1)), false);
});

test("underground lift does not sell cargo or open the shop", () => {
    const s = CORE.newGame(10);
    emptyCell(s, CORE.START_COL, 1);
    place(s, CORE.START_COL, 1);
    s.lifts.set(1, CORE.START_COL);
    s.cargo = 1;
    s.cargoValue = 50;
    tap(s, { b: true });
    hold(s, 10, { select: true });
    assert.equal(s.docked, false);
    assert.equal(s.cargoValue, 50);
    assert.equal(s.shards, 0);
    holdUntil(s, { up: true }, () => s.row === CORE.START_ROW);
    tap(s, { b: true });
    assert.equal(s.docked, true);
    assert.equal(s.cargoValue, 0);
    assert.equal(s.shards, 50);
});

test("removing support warns before loose rock falls and stuns the rig", () => {
    const s = CORE.newGame(7);
    const c = 22;
    const r = 16;
    emptyCell(s, c + 1, r + 1);
    place(s, c + 1, r + 1);
    s.aim = "left";
    const key = CORE.debug.keyOf(c, r);
    assert.equal(CORE.tileKind(s, c, r), CORE.LOOSE);
    holdUntil(s, { a: true }, () => s.looseWarnings.has(key));
    const warning = s.looseWarnings.get(key);
    holdUntil(s, { left: true }, () => s.col === c);
    hold(s, warning.dropAt - s.tick - 1);
    assert.equal(CORE.tileKind(s, c, r), CORE.LOOSE);
    assert.equal(s.streak, 1);
    holdUntil(s, {}, () => s.stunnedUntil > s.tick);
    assert.equal(CORE.tileKind(s, c, r), CORE.EMPTY);
    assert.equal(s.looseWarnings.size, 0);
    assert.equal(s.streak, 0);
    assert.equal(s.message.text, "ROCK HIT");
});

test("reaching the target depth wins and START replays the same mine", () => {
    const s = CORE.newGame(13);
    emptyCell(s, CORE.START_COL, CORE.WIN_DEPTH - 1);
    place(s, CORE.START_COL, CORE.WIN_DEPTH - 1);
    emptyCell(s, CORE.START_COL, CORE.WIN_DEPTH);
    hold(s, 20, { down: true });
    assert.equal(s.won, true);
    assert.ok(s.row >= CORE.WIN_DEPTH);
    hold(s, 2, { start: true });
    assert.equal(s.seed, 13);
    assert.equal(s.won, false);
    assert.equal(s.paused, false);
    assert.equal(s.row, CORE.START_ROW);
    assert.equal(s.shards, 0);
    assert.equal(s.streak, 0);
    assert.equal(s.lastBreak, null);
});

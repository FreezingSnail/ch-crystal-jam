/* Coreward prototype rules (v2).
 *
 * Pure logic: no DOM, no timers. Deterministic given a seed and one input
 * object per tick. Mirrors the shape the firmware rules will take.
 *
 * World: a large 2D disc sliced into 14 polar rings. Sector counts shrink
 * inward so cells stay roughly square. Six angular provinces carry a
 * richness multiplier. The disc is larger than the screen: the map camera
 * follows the cursor and never shows the whole world at once.
 *
 * Two scenes:
 *   map    move the cursor over revealed cells; A enters the drill scene.
 *          On an uncleared rim cell, A opens a shaft first if affordable.
 *   drill  the vehicle is pinned at the top of the screen facing down; the
 *          world rotates so radial-inward is screen-down. D-pad changes the
 *          drill direction (in / out / cw / ccw). Hold A to drill ahead.
 *          B returns to the map.
 *
 * Cell kinds:
 *   0 rock    cheap, fast
 *   1 pocket  crystal pocket: much more shards, much harder
 *   2 lode    one per ring: jackpot
 */
(function (root, factory) {
    const api = factory();
    if (typeof module === "object" && module.exports) module.exports = api;
    root.CORE = api;
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
    "use strict";

    const TICK_RATE = 60;

    // Polar grid. Every sector count divides by PROVINCES, so province
    // boundaries land on cell boundaries in every ring.
    const PROVINCES = 6;
    const RINGS = 14;
    const SECTORS = [96, 90, 84, 78, 72, 66, 60, 54, 48, 42, 36, 30, 24, 18];
    const PROVINCE_NAMES = ["GLASS", "IRON", "EMBER", "JADE", "AZURE", "VOID"];

    const OFFSET = [];
    let CELLS = 0;
    for (const n of SECTORS) {
        OFFSET.push(CELLS);
        CELLS += n;
    }

    // World geometry in world units. The renderer scales and rotates it.
    const DISC_R = 320;
    const CORE_R = 40;
    const BAND = (DISC_R - CORE_R) / RINGS;

    const KIND_ROCK = 0;
    const KIND_POCKET = 1;
    const KIND_LODE = 2;

    // Index balances: value 1.8x/ring, HP 1.6x/ring, drill power 1.5x/level.
    // A ring-r cell needs drill tier r. Tier cost grows 2.6x.
    const RING_HP_SCALE = [];
    const VALUE_SCALE = [];
    for (let r = 0; r < RINGS; r++) {
        RING_HP_SCALE.push(Math.round(100 * Math.pow(1.6, r)));
        VALUE_SCALE.push(Math.round(100 * Math.pow(1.8, r)));
    }
    const POWER = [];
    for (let l = 0; l <= RINGS; l++) POWER.push(Math.round(10 * Math.pow(1.5, l)));
    const DRILL_COST = [];
    for (let l = 0; l < RINGS; l++) DRILL_COST.push(Math.round(150 * Math.pow(2.6, l)));
    const REFINE_COST = [200, 800, 3200, 12800, 51200];
    const REFINE_STEP = 25;

    const SHAFT_BASE = 90;
    const ROCK_HP = 840;
    const POCKET_HP = 3600;
    const LODE_HP = 7200;
    const ROCK_VALUE = 10;
    const POCKET_VALUE = 120;
    const LODE_VALUE = 480;

    const MOVE_DELAY = 9;
    const MOVE_REPEAT = 4;
    const DRILL_WALK = 5;
    const MESSAGE_TICKS = 110;

    const HEADINGS = ["in", "out", "cw", "ccw"];

    function xorshift(seed) {
        let s = (seed >>> 0) || 1;
        return function () {
            s ^= s << 13;
            s >>>= 0;
            s ^= s >>> 17;
            s ^= s << 5;
            s >>>= 0;
            return s >>> 0;
        };
    }

    function provinceOf(ring, sector) {
        return Math.floor(sector / (SECTORS[ring] / PROVINCES));
    }

    function indexOfRingSector(ring, sector) {
        return OFFSET[ring] + sector;
    }

    function hpFor(kind, ring) {
        const base = kind === KIND_LODE ? LODE_HP : kind === KIND_POCKET ? POCKET_HP : ROCK_HP;
        return Math.round((base * RING_HP_SCALE[ring]) / 100);
    }

    function valueFor(kind, ring, province) {
        const base = kind === KIND_LODE ? LODE_VALUE : kind === KIND_POCKET ? POCKET_VALUE : ROCK_VALUE;
        return Math.floor((base * VALUE_SCALE[ring] * province) / 10000);
    }

    function buildWorld(seed) {
        const rng = xorshift(seed);
        const ring = new Uint8Array(CELLS);
        const sector = new Uint8Array(CELLS);
        const province = new Uint8Array(CELLS);
        const kind = new Uint8Array(CELLS);

        for (let r = 0; r < RINGS; r++) {
            for (let j = 0; j < SECTORS[r]; j++) {
                const c = indexOfRingSector(r, j);
                ring[c] = r;
                sector[c] = j;
                province[c] = provinceOf(r, j);
                kind[c] = rng() % 6 === 0 ? KIND_POCKET : KIND_ROCK;
            }
        }

        // Province richness: the starting province is poor, the rest are
        // shuffled. Survey on the rim shows the multiplier before committing.
        const rest = [130, 170, 220, 270, 320];
        for (let i = rest.length - 1; i > 0; i--) {
            const j = rng() % (i + 1);
            const t = rest[i];
            rest[i] = rest[j];
            rest[j] = t;
        }
        const mult = [100].concat(rest);

        // One lode per ring. The surface lode is always in the starting
        // province so the first session can find the jackpot.
        const startCell = indexOfRingSector(0, 0);
        for (let r = 0; r < RINGS; r++) {
            const p = r === 0 ? 0 : rng() % PROVINCES;
            const per = SECTORS[r] / PROVINCES;
            let sec = p * per + (rng() % per);
            let c = indexOfRingSector(r, sec);
            if (c === startCell) {
                sec = (sec + 1) % SECTORS[r];
                c = indexOfRingSector(r, sec);
            }
            kind[c] = KIND_LODE;
        }
        kind[startCell] = KIND_ROCK;

        const hp = new Uint32Array(CELLS);
        const value = new Uint32Array(CELLS);
        for (let c = 0; c < CELLS; c++) {
            hp[c] = hpFor(kind[c], ring[c]);
            value[c] = valueFor(kind[c], ring[c], mult[province[c]]);
        }

        return { ring, sector, province, kind, hp, value, mult, startCell };
    }

    function newGame(seed) {
        const world = buildWorld(seed >>> 0);
        const state = {
            seed: seed >>> 0,
            tick: 0,
            shards: 0,
            drill: 0,
            refinery: 0,
            cells: CELLS,
            ring: world.ring,
            sector: world.sector,
            province: world.province,
            kind: world.kind,
            hp: world.hp,
            value: world.value,
            mult: world.mult,

            cleared: new Uint8Array(CELLS),
            revealed: new Uint8Array(CELLS),
            progress: new Uint32Array(CELLS),
            shaft: new Uint8Array(CELLS),

            cursor: world.startCell,
            clearedCount: 0,
            deepestRing: 0,
            mode: "map",
            heading: "in",
            walkTimer: 0,
            message: { text: "A DRILL", until: MESSAGE_TICKS * 2 },
            shopOpen: false,
            shopSel: 0,
            won: false,

            prev: emptyInput(),
            repeat: { left: 0, right: 0, up: 0, down: 0 },
        };

        // Surface survey: the whole rim is visible.
        for (let j = 0; j < SECTORS[0]; j++) state.revealed[indexOfRingSector(0, j)] = 1;

        // Starting shaft: cleared for free.
        const start = world.startCell;
        state.shaft[start] = 1;
        clearCell(state, start, false);
        state.cursor = start;
        state.message = { text: "A DRILL  B SHAFT", until: state.tick + MESSAGE_TICKS * 2 };
        return state;
    }

    function emptyInput() {
        return {
            a: false, b: false, select: false, start: false,
            up: false, down: false, left: false, right: false,
        };
    }

    function neighbors(state, c) {
        const r = state.ring[c];
        const j = state.sector[c];
        const n = SECTORS[r];
        const left = indexOfRingSector(r, (j + n - 1) % n);
        const right = indexOfRingSector(r, (j + 1) % n);

        let out = -1;
        if (r > 0) {
            const on = SECTORS[r - 1];
            const os = Math.min(on - 1, Math.floor(((j + 0.5) * on) / n));
            out = indexOfRingSector(r - 1, os);
        }

        let inn = -1;
        if (r < RINGS - 1) {
            const nn = SECTORS[r + 1];
            const ns = Math.min(nn - 1, Math.floor(((j + 0.5) * nn) / n));
            inn = indexOfRingSector(r + 1, ns);
        }
        return { left, right, out, inn };
    }

    function headingNeighbor(state, heading) {
        const nb = neighbors(state, state.cursor);
        if (heading === "in") return nb.inn;
        if (heading === "out") return nb.out;
        if (heading === "cw") return nb.right;
        return nb.left;
    }

    function maybeReveal(state, c) {
        if (c >= 0) state.revealed[c] = 1;
    }

    function revealNeighbors(state, c) {
        const nb = neighbors(state, c);
        maybeReveal(state, nb.left);
        maybeReveal(state, nb.right);
        maybeReveal(state, nb.out);
        maybeReveal(state, nb.inn);
    }

    function clearCell(state, c, award) {
        if (state.cleared[c]) return 0;
        state.cleared[c] = 1;
        state.clearedCount++;
        state.progress[c] = state.hp[c];
        if (state.ring[c] > state.deepestRing) state.deepestRing = state.ring[c];
        if (state.clearedCount === state.cells) {
            state.won = true;
            state.message = { text: "MOTHER CRYSTAL", until: state.tick + MESSAGE_TICKS };
        }
        let gained = 0;
        if (award) {
            gained = Math.floor((state.value[c] * (100 + REFINE_STEP * state.refinery)) / 100);
            state.shards += gained;
            if (state.kind[c] === KIND_LODE) {
                state.message = { text: "LODE +" + gained, until: state.tick + MESSAGE_TICKS };
            } else if (state.kind[c] === KIND_POCKET) {
                state.message = { text: "POCKET +" + gained, until: state.tick + MESSAGE_TICKS };
            }
        }
        revealNeighbors(state, c);
        return gained;
    }

    function canDrill(state, c) {
        return (
            c >= 0 &&
            state.revealed[c] === 1 &&
            state.cleared[c] === 0 &&
            state.drill >= state.ring[c]
        );
    }

    function drillPower(state) {
        return POWER[state.drill];
    }

    function drillCost(state) {
        return state.drill < DRILL_COST.length ? DRILL_COST[state.drill] : -1;
    }

    function refineCost(state) {
        return state.refinery < REFINE_COST.length ? REFINE_COST[state.refinery] : -1;
    }

    function shaftCost(state, c) {
        return Math.floor((SHAFT_BASE * state.mult[state.province[c]]) / 100);
    }

    function canOpenShaft(state, c) {
        return (
            c >= 0 &&
            state.ring[c] === 0 &&
            state.revealed[c] === 1 &&
            state.cleared[c] === 0 &&
            state.shaft[c] === 0
        );
    }

    function openShaft(state) {
        const c = state.cursor;
        if (state.ring[c] !== 0) {
            state.message = { text: "SHAFTS ON THE RIM", until: state.tick + MESSAGE_TICKS };
            return false;
        }
        if (state.shaft[c]) return false;
        if (!canOpenShaft(state, c)) {
            state.message = { text: "ALREADY CLEARED", until: state.tick + MESSAGE_TICKS };
            return false;
        }
        const cost = shaftCost(state, c);
        if (state.shards < cost) {
            state.message = { text: "NEED " + cost, until: state.tick + MESSAGE_TICKS };
            return false;
        }
        state.shards -= cost;
        state.shaft[c] = 1;
        clearCell(state, c, true);
        state.message = {
            text: "SHAFT " + PROVINCE_NAMES[state.province[c]] + " " + state.mult[state.province[c]] / 100 + "X",
            until: state.tick + MESSAGE_TICKS,
        };
        return true;
    }

    function buy(state, which) {
        if (which === 0) {
            const cost = drillCost(state);
            if (cost < 0) {
                state.message = { text: "DRILL MAXED", until: state.tick + MESSAGE_TICKS };
                return false;
            }
            if (state.shards < cost) {
                state.message = { text: "NEED " + cost, until: state.tick + MESSAGE_TICKS };
                return false;
            }
            state.shards -= cost;
            state.drill++;
            state.message = { text: "DRILL " + (state.drill + 1), until: state.tick + MESSAGE_TICKS };
            return true;
        }
        const cost = refineCost(state);
        if (cost < 0) {
            state.message = { text: "REFINERY MAXED", until: state.tick + MESSAGE_TICKS };
            return false;
        }
        if (state.shards < cost) {
            state.message = { text: "NEED " + cost, until: state.tick + MESSAGE_TICKS };
            return false;
        }
        state.shards -= cost;
        state.refinery++;
        state.message = { text: "YIELD +" + REFINE_STEP + "%", until: state.tick + MESSAGE_TICKS };
        return true;
    }

    function enterDrill(state) {
        const c = state.cursor;
        if (!state.revealed[c]) {
            state.message = { text: "MOVE TO FRONTIER", until: state.tick + MESSAGE_TICKS };
            return false;
        }
        if (!state.cleared[c]) {
            if (canOpenShaft(state, c)) {
                if (!openShaft(state)) return false;
            } else {
                state.message = { text: "CLEAR OR SHAFT FIRST", until: state.tick + MESSAGE_TICKS };
                return false;
            }
        }
        state.mode = "drill";
        state.heading = "in";
        state.walkTimer = 0;
        state.message = { text: "DPAD TURN  A DIG", until: state.tick + MESSAGE_TICKS };
        return true;
    }

    function exitDrill(state) {
        if (state.mode !== "drill") return false;
        state.mode = "map";
        state.walkTimer = 0;
        state.message = { text: "A DRILL", until: state.tick + MESSAGE_TICKS };
        return true;
    }

    function stepMap(state, dir) {
        const c = state.cursor;
        const nb = neighbors(state, c);
        const target = nb[dir];
        if (target < 0 || !state.revealed[target]) return false;
        state.cursor = target;
        return true;
    }

    function heldMove(state, input, dir) {
        if (!input[dir]) {
            state.repeat[dir] = 0;
            return;
        }
        if (state.repeat[dir] > 0) {
            state.repeat[dir]--;
            if (state.repeat[dir] === 0) {
                stepMap(state, dir);
                state.repeat[dir] = MOVE_REPEAT;
            }
            return;
        }
        stepMap(state, dir);
        state.repeat[dir] = MOVE_DELAY;
    }

    function tick(state, input) {
        input = input || emptyInput();
        state.tick++;

        if (state.message.until <= state.tick) state.message.text = "";

        const edge = (key) => !!input[key] && !state.prev[key];

        if (edge("start")) {
            state.shopOpen = !state.shopOpen;
            if (state.shopOpen) state.shopSel = 0;
            state.repeat = { left: 0, right: 0, up: 0, down: 0 };
        } else if (state.shopOpen) {
            if (edge("up")) state.shopSel = (state.shopSel + 1) % 2;
            if (edge("down")) state.shopSel = (state.shopSel + 1) % 2;
            if (edge("a")) buy(state, state.shopSel);
        } else if (state.mode === "map") {
            if (edge("a")) enterDrill(state);
            if (edge("select")) enterDrill(state);
            if (edge("b")) openShaft(state);
            heldMove(state, input, "left");
            heldMove(state, input, "right");
            heldMove(state, input, "up");
            heldMove(state, input, "down");
            if (state.mode !== "map") state.repeat = { left: 0, right: 0, up: 0, down: 0 };
        } else {
            // Drill scene: the d-pad turns the rig; the world rotates so the
            // chosen heading is always screen-down.
            if (edge("b") || edge("select")) {
                exitDrill(state);
            } else {
                if (edge("up")) state.heading = "out";
                if (edge("down")) state.heading = "in";
                if (edge("left")) state.heading = "ccw";
                if (edge("right")) state.heading = "cw";

                const target = headingNeighbor(state, state.heading);
                if (input.a) {
                    if (target >= 0 && state.cleared[target]) {
                        state.walkTimer++;
                        if (state.walkTimer >= DRILL_WALK) {
                            state.cursor = target;
                            state.walkTimer = 0;
                        }
                    } else if (target >= 0 && canDrill(state, target)) {
                        state.walkTimer = 0;
                        state.progress[target] += drillPower(state);
                        if (state.progress[target] >= state.hp[target]) {
                            state.progress[target] = state.hp[target];
                            clearCell(state, target, true);
                            state.cursor = target;
                        }
                    } else {
                        state.walkTimer = 0;
                    }
                } else {
                    state.walkTimer = 0;
                }
            }
        }

        state.prev = {
            a: !!input.a, b: !!input.b, select: !!input.select, start: !!input.start,
            up: !!input.up, down: !!input.down, left: !!input.left, right: !!input.right,
        };
    }

    function cellGeom(state, c) {
        const r = state.ring[c];
        const j = state.sector[c];
        const n = SECTORS[r];
        const stepA = (Math.PI * 2) / n;
        const a0 = j * stepA;
        const a1 = (j + 1) * stepA;
        const r0 = CORE_R + (RINGS - 1 - r) * BAND;
        const r1 = r0 + BAND;
        const ac = (a0 + a1) / 2;
        const rc = (r0 + r1) / 2;
        return {
            a0, a1, r0, r1,
            cx: Math.cos(ac) * rc,
            cy: Math.sin(ac) * rc,
            angle: ac,
            mid: rc,
        };
    }

    function headingAngle(state, c, heading) {
        const g = cellGeom(state, c);
        if (heading === "in") return g.angle + Math.PI;
        if (heading === "out") return g.angle;
        if (heading === "cw") return g.angle + Math.PI / 2;
        return g.angle - Math.PI / 2;
    }

    function provinceName(state, c) {
        return PROVINCE_NAMES[state.province[c]];
    }

    function progressRatio(state, c) {
        const hp = state.hp[c];
        return hp > 0 ? Math.min(1, state.progress[c] / hp) : 0;
    }

    return {
        TICK_RATE,
        PROVINCES,
        RINGS,
        SECTORS,
        CELLS,
        OFFSET,
        DISC_R,
        CORE_R,
        BAND,
        KIND_ROCK,
        KIND_POCKET,
        KIND_LODE,
        POWER,
        DRILL_COST,
        REFINE_COST,
        REFINE_STEP,
        SHAFT_BASE,
        PROVINCE_NAMES,
        HEADINGS,
        newGame,
        tick,
        neighbors,
        headingNeighbor,
        headingAngle,
        cellGeom,
        provinceName,
        progressRatio,
        drillPower,
        drillCost,
        refineCost,
        shaftCost,
        canOpenShaft,
        canDrill,
        openShaft,
        enterDrill,
        exitDrill,
        buy,
        stepMap,
        debug: {
            clearCell,
            revealNeighbors,
            indexOfRingSector,
            hpFor,
            valueFor,
        },
    };
});

/* CH Crystal Jam prototype rules.
 *
 * Pure logic: no DOM, no timers. Deterministic given a seed and one input
 * object per tick. Mirrors the shape the firmware rules will take.
 *
 * Board: 9 columns x 8 rows of flat-top hexes, 4 crystal colours.
 * Modes: ring-6 (Hexic star around a hex) and triad-3 (three crystals around
 * a vertex). A resonance line sweeps across the board; clusters only pop when
 * the line crosses their column. A jam gauge fills when a sweep underperforms
 * and empties on a big clear; a full gauge ends the run.
 */
(function (root, factory) {
    const api = factory();
    if (typeof module === "object" && module.exports) module.exports = api;
    root.CJR = api;
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
    "use strict";

    const TICK_RATE = 60;
    const COLS = 9;
    const ROWS = 8;
    const N = COLS * ROWS;
    const COLORS = 5;

    // Flat-top hex layout: 16 px across, ~13.86 px tall.
    const R = 8;
    const HEX_H = Math.sqrt(3) * R;
    const DX = 1.5 * R;
    const X0 = 16;
    const Y0 = 9;
    const BOARD_LEFT = X0 - R;
    const BOARD_RIGHT = X0 + (COLS - 1) * DX + R;
    const BOARD_W = BOARD_RIGHT - BOARD_LEFT;

    const MODE_RING = "ring";
    const MODE_TRIAD = "triad";

    const NEED_CLEAR = 8;
    const JAM_MAX = 8;
    const BASE_SWEEP = 4.0;
    const MIN_SWEEP = 1.8;
    const LEVEL_SWEEPS = 3;
    const WARMUP_TICKS = 150;
    const SWEEP_PAUSE = 30;
    const REPEAT_DELAY = 8;
    const REPEAT_STEP = 4;
    const EFFECT_TICKS = 12;

    const DIRS = [
        ["left", -1, 0],
        ["right", 1, 0],
        ["up", 0, -1],
        ["down", 0, 1],
    ];
    const KEYS = ["left", "right", "up", "down", "a", "b", "select", "start"];

    const colOf = (i) => i % COLS;
    const rowOf = (i) => (i / COLS) | 0;
    const cellX = (i) => X0 + colOf(i) * DX;
    const cellY = (i) => Y0 + rowOf(i) * HEX_H + (colOf(i) & 1) * HEX_H / 2;

    function angleAround(cx, cy, x, y) {
        return Math.atan2(y - cy, x - cx);
    }

    // Neighbours by geometry: every hex neighbour centre is sqrt(3)*R away.
    const neighbors = [];
    for (let i = 0; i < N; i++) neighbors.push([]);
    for (let i = 0; i < N; i++) {
        for (let j = i + 1; j < N; j++) {
            const dx = cellX(j) - cellX(i);
            const dy = cellY(j) - cellY(i);
            if (Math.hypot(dx, dy) < 1.75 * R) {
                neighbors[i].push(j);
                neighbors[j].push(i);
            }
        }
    }
    const ringOrder = neighbors.map((list, i) =>
        list.slice().sort((a, b) => angleAround(cellX(i), cellY(i), cellX(a), cellY(a)) -
            angleAround(cellX(i), cellY(i), cellX(b), cellY(b)))
    );

    // Unique vertices; 3 cells meet at an interior vertex.
    const vertCells = [];
    const vertX = [];
    const vertY = [];
    const vertByKey = new Map();
    for (let i = 0; i < N; i++) {
        for (let k = 0; k < 6; k++) {
            const a = (Math.PI / 3) * k;
            const x = cellX(i) + R * Math.cos(a);
            const y = cellY(i) + R * Math.sin(a);
            const key = Math.round(x * 100) + ":" + Math.round(y * 100);
            let v = vertByKey.get(key);
            if (v === undefined) {
                v = vertCells.length;
                vertByKey.set(key, v);
                vertCells.push([]);
                vertX.push(x);
                vertY.push(y);
            }
            if (vertCells[v].indexOf(i) < 0) vertCells[v].push(i);
        }
    }
    for (let v = 0; v < vertCells.length; v++) {
        const c = vertCells[v];
        const sx = vertX[v];
        const sy = vertY[v];
        c.sort((a, b) => angleAround(sx, sy, cellX(a), cellY(a)) -
            angleAround(sx, sy, cellX(b), cellY(b)));
    }
    const vertNb = vertCells.map((_, v) => {
        const list = [];
        for (let w = 0; w < vertCells.length; w++) {
            if (w === v) continue;
            if (Math.hypot(vertX[w] - vertX[v], vertY[w] - vertY[v]) < 1.05 * R) list.push(w);
        }
        return list;
    });

    function mulberry32(a) {
        a = a >>> 0;
        return function () {
            a = (a + 0x6D2B79F5) | 0;
            let t = Math.imul(a ^ (a >>> 15), 1 | a);
            t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
            return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
        };
    }

    function levelFor(sweeps) {
        return 1 + Math.floor(sweeps / LEVEL_SWEEPS);
    }
    function sweepDuration(level) {
        return Math.max(MIN_SWEEP, BASE_SWEEP - 0.2 * (level - 1));
    }

    // Would putting `color` on cell `idx` complete a group of three or more?
    // Leaves the colour written, so callers can use it as the trial value.
    function groupWouldReach(state, idx, color) {
        state.colors[idx] = color;
        const seen = new Set([idx]);
        const stack = [idx];
        let size = 1;
        while (stack.length) {
            const x = stack.pop();
            const nb = neighbors[x];
            for (let k = 0; k < nb.length; k++) {
                const y = nb[k];
                if (!seen.has(y) && state.colors[y] === color) {
                    seen.add(y);
                    stack.push(y);
                    size++;
                    if (size >= 3) return size;
                }
            }
        }
        return size;
    }

    // Pick a colour for a new crystal that does not complete a cluster on its
    // own. Falls back to the random first choice when every colour would.
    function safeColor(state, idx) {
        const first = (state.rng() * COLORS) | 0;
        for (let k = 0; k < COLORS; k++) {
            const color = (first + k) % COLORS;
            if (groupWouldReach(state, idx, color) < 3) {
                state.colors[idx] = color;
                return true;
            }
        }
        state.colors[idx] = first;
        return false;
    }

    function generateBoard(state) {
        const order = [];
        for (let i = 0; i < N; i++) order.push(i);
        for (let attempt = 0; attempt < 60; attempt++) {
            for (let i = 0; i < N; i++) state.colors[i] = -1;
            for (let i = N - 1; i > 0; i--) {
                const j = (state.rng() * (i + 1)) | 0;
                const t = order[i];
                order[i] = order[j];
                order[j] = t;
            }
            let ok = true;
            for (let k = 0; k < N; k++) {
                if (!safeColor(state, order[k])) {
                    ok = false;
                    break;
                }
            }
            if (ok) return;
        }
        for (let i = 0; i < N; i++) {
            if (state.colors[i] < 0) state.colors[i] = (state.rng() * COLORS) | 0;
        }
    }

    function newGame(seed) {
        seed = (seed >>> 0) || 1;
        const rng = mulberry32(seed);
        const colors = new Int8Array(N);
        const state = {
            seed,
            rng,
            colors,
            jam: 0,
            score: 0,
            sweeps: 0,
            level: 1,
            need: NEED_CLEAR,
            push: NEED_CLEAR * 2,
            sweepT: 0,
            sweepDir: 1,
            sweepPause: WARMUP_TICKS,
            sweepDur: BASE_SWEEP,
            sweepClears: 0,
            sweepCombo: 0,
            mode: MODE_RING,
            cursorCell: 4 * COLS + 4,
            cursorVert: 0,
            repeatKey: null,
            repeatTimer: 0,
            reject: 0,
            effects: [],
            prevInput: {},
            ticks: 0,
            over: false,
            paused: false,
        };
        generateBoard(state);
        return state;
    }

    function currentGroup(state) {
        if (state.mode === MODE_RING) return ringOrder[state.cursorCell].slice();
        return vertCells[state.cursorVert].slice();
    }

    function groupValid(state, group) {
        const want = state.mode === MODE_RING ? 6 : 3;
        return group.length === want;
    }

    // Rotate cell colours by one step around the anchor. dir +1 is clockwise
    // on screen (indices are sorted by atan2 with y down).
    function rotate(state, dir) {
        if (state.over) return false;
        const group = currentGroup(state);
        if (!groupValid(state, group)) {
            state.reject = 8;
            return false;
        }
        const n = group.length;
        const colors = group.map((i) => state.colors[i]);
        for (let k = 0; k < n; k++) {
            state.colors[group[(k + dir + n) % n]] = colors[k];
        }
        return true;
    }

    function findGroups(state) {
        const seen = new Uint8Array(N);
        const groups = [];
        for (let i = 0; i < N; i++) {
            if (seen[i] || state.colors[i] < 0) continue;
            const color = state.colors[i];
            const stack = [i];
            const cells = [];
            seen[i] = 1;
            while (stack.length) {
                const x = stack.pop();
                cells.push(x);
                const nb = neighbors[x];
                for (let k = 0; k < nb.length; k++) {
                    const y = nb[k];
                    if (!seen[y] && state.colors[y] === color) {
                        seen[y] = 1;
                        stack.push(y);
                    }
                }
            }
            if (cells.length >= 3) groups.push({ cells, color, size: cells.length });
        }
        return groups;
    }

    // Compact each column downwards and refill the holes with new crystals.
    function settle(state) {
        for (let c = 0; c < COLS; c++) {
            let write = ROWS - 1;
            for (let r = ROWS - 1; r >= 0; r--) {
                const i = r * COLS + c;
                if (state.colors[i] < 0) continue;
                const j = write * COLS + c;
                if (i !== j) {
                    state.colors[j] = state.colors[i];
                    state.colors[i] = -1;
                }
                write--;
            }
            while (write >= 0) {
                safeColor(state, write * COLS + c);
                write--;
            }
        }
    }

    function popColumn(state, col) {
        const groups = findGroups(state);
        let popped = 0;
        for (let g = 0; g < groups.length; g++) {
            const group = groups[g];
            let touches = false;
            for (let k = 0; k < group.cells.length; k++) {
                if (colOf(group.cells[k]) === col) {
                    touches = true;
                    break;
                }
            }
            if (!touches) continue;

            state.sweepCombo++;
            state.score += 10 * group.size * group.size * state.sweepCombo;
            for (let k = 0; k < group.cells.length; k++) {
                const i = group.cells[k];
                state.effects.push({ x: cellX(i), y: cellY(i), t: EFFECT_TICKS, color: state.colors[i] });
                state.colors[i] = -1;
                popped++;
            }
        }
        if (popped > 0) {
            state.sweepClears += popped;
        }
        return popped;
    }

    function sweepTC(col) {
        return (cellX(col) - BOARD_LEFT) / BOARD_W;
    }

    function endSweep(state) {
        settle(state);
        const clears = state.sweepClears;
        if (clears >= state.push) {
            state.jam = Math.max(0, state.jam - 1);
        } else if (clears < state.need) {
            state.jam += 1;
            if (state.jam >= JAM_MAX) {
                state.jam = JAM_MAX;
                state.over = true;
            }
        }
        state.sweeps++;
        state.level = levelFor(state.sweeps);
        state.sweepDur = sweepDuration(state.level);
        state.need = Math.min(26, NEED_CLEAR + 2 * (state.level - 1));
        state.push = state.need * 2;
        state.sweepClears = 0;
        state.sweepCombo = 0;
        state.sweepPause = SWEEP_PAUSE;
        state.sweepDir *= -1;
        state.sweepT = state.sweepDir > 0 ? 0 : 1;
    }

    function updateSweep(state) {
        if (state.sweepPause > 0) {
            state.sweepPause--;
            return;
        }
        const prev = state.sweepT;
        const step = 1 / (state.sweepDur * TICK_RATE);
        const next = prev + state.sweepDir * step;

        if (state.sweepDir > 0) {
            for (let c = 0; c < COLS; c++) {
                const tc = sweepTC(c);
                if (prev < tc && next >= tc) popColumn(state, c);
            }
        } else {
            for (let c = COLS - 1; c >= 0; c--) {
                const tc = sweepTC(c);
                if (prev > tc && next <= tc) popColumn(state, c);
            }
        }

        if ((state.sweepDir > 0 && next >= 1) || (state.sweepDir < 0 && next <= 0)) {
            endSweep(state);
        } else {
            state.sweepT = next;
        }
    }

    function moveCursor(state, dx, dy) {
        if (state.mode === MODE_RING) {
            const c = colOf(state.cursorCell) + dx;
            const r = rowOf(state.cursorCell) + dy;
            if (c < 0 || c >= COLS || r < 0 || r >= ROWS) return false;
            state.cursorCell = r * COLS + c;
            return true;
        }
        const v = state.cursorVert;
        let best = -1;
        let bestDot = -2;
        const nbs = vertNb[v];
        for (let k = 0; k < nbs.length; k++) {
            const w = nbs[k];
            const len = Math.hypot(vertX[w] - vertX[v], vertY[w] - vertY[v]);
            if (len < 1e-6) continue;
            const dot = ((vertX[w] - vertX[v]) * dx + (vertY[w] - vertY[v]) * dy) / len;
            if (dot > bestDot + 1e-9) {
                bestDot = dot;
                best = w;
            }
        }
        if (best >= 0 && bestDot > 0.2) {
            state.cursorVert = best;
            return true;
        }
        return false;
    }

    function toggleMode(state) {
        if (state.mode === MODE_RING) {
            const cell = state.cursorCell;
            let best = -1;
            let bestCells = -1;
            let bestY = Infinity;
            let bestX = Infinity;
            for (let v = 0; v < vertCells.length; v++) {
                if (vertCells[v].indexOf(cell) < 0) continue;
                const count = vertCells[v].length;
                if (count > bestCells ||
                    (count === bestCells && (vertY[v] < bestY - 1e-6 ||
                        (Math.abs(vertY[v] - bestY) < 1e-6 && vertX[v] < bestX)))) {
                    best = v;
                    bestCells = count;
                    bestY = vertY[v];
                    bestX = vertX[v];
                }
            }
            state.cursorVert = best >= 0 ? best : 0;
            state.mode = MODE_TRIAD;
        } else {
            const cells = vertCells[state.cursorVert];
            let best = cells[0];
            let bestD = Infinity;
            for (let k = 0; k < cells.length; k++) {
                const i = cells[k];
                const d = Math.hypot(cellX(i) - 64, cellY(i) - 64);
                if (d < bestD - 1e-9) {
                    bestD = d;
                    best = i;
                }
            }
            state.cursorCell = best;
            state.mode = MODE_RING;
        }
    }

    function decayEffects(state) {
        if (state.effects.length === 0) return;
        const keep = [];
        for (let k = 0; k < state.effects.length; k++) {
            const e = state.effects[k];
            e.t--;
            if (e.t > 0) keep.push(e);
        }
        state.effects = keep;
    }

    function tick(state, rawInput) {
        const input = {};
        for (let k = 0; k < KEYS.length; k++) {
            const key = KEYS[k];
            input[key] = !!(rawInput && rawInput[key]);
        }
        const edge = (key) => input[key] && !state.prevInput[key];

        state.ticks++;

        if (state.over) {
            if (edge("a") || edge("start")) {
                const fresh = newGame(state.seed);
                fresh.ticks = state.ticks;
                Object.assign(state, fresh);
            }
            state.prevInput = input;
            decayEffects(state);
            return state;
        }

        if (edge("start")) state.paused = !state.paused;

        if (!state.paused) {
            if (edge("select")) toggleMode(state);

            let moved = null;
            for (let k = 0; k < DIRS.length; k++) {
                const d = DIRS[k];
                if (edge(d[0])) {
                    moveCursor(state, d[1], d[2]);
                    moved = d[0];
                    break;
                }
            }
            if (moved) {
                state.repeatKey = moved;
                state.repeatTimer = REPEAT_DELAY;
            } else if (state.repeatKey && input[state.repeatKey]) {
                state.repeatTimer--;
                if (state.repeatTimer <= 0) {
                    for (let k = 0; k < DIRS.length; k++) {
                        if (DIRS[k][0] === state.repeatKey) {
                            moveCursor(state, DIRS[k][1], DIRS[k][2]);
                            break;
                        }
                    }
                    state.repeatTimer = REPEAT_STEP;
                }
            } else {
                state.repeatKey = null;
            }

            if (edge("a")) rotate(state, 1);
            if (edge("b")) rotate(state, -1);

            updateSweep(state);
        }

        if (state.reject > 0) state.reject--;
        decayEffects(state);
        state.prevInput = input;
        return state;
    }

    // FNV-1a over the parts of the state that matter for determinism checks.
    function stateHash(state) {
        let h = 2166136261 >>> 0;
        const mix = (v) => {
            h ^= v & 255;
            h = Math.imul(h, 16777619) >>> 0;
        };
        for (let i = 0; i < N; i++) mix(state.colors[i] + 1);
        mix(state.jam);
        mix(state.score & 255);
        mix((state.score >>> 8) & 255);
        mix((state.score >>> 16) & 255);
        mix((state.score >>> 24) & 255);
        mix(state.sweeps);
        mix(state.level);
        mix(state.sweepDir > 0 ? 1 : 2);
        mix(state.sweepPause & 255);
        mix(Math.round(state.sweepT * 1000) & 255);
        mix(state.mode === MODE_RING ? 1 : 2);
        mix(state.cursorCell);
        mix(state.cursorVert & 255);
        mix(state.over ? 1 : 0);
        return h >>> 0;
    }

    function setColors(state, values) {
        for (let i = 0; i < N; i++) state.colors[i] = values[i] === undefined ? 0 : values[i];
        state.effects.length = 0;
        state.sweepClears = 0;
        state.sweepCombo = 0;
    }

    return {
        TICK_RATE,
        COLS,
        ROWS,
        N,
        COLORS,
        MODE_RING,
        MODE_TRIAD,
        R,
        HEX_H,
        DX,
        X0,
        Y0,
        BOARD_LEFT,
        BOARD_RIGHT,
        BOARD_W,
        NEED_CLEAR,
        JAM_MAX,
        BASE_SWEEP,
        MIN_SWEEP,
        SWEEP_PAUSE,
        EFFECT_TICKS,
        newGame,
        tick,
        cellX,
        cellY,
        colOf,
        rowOf,
        neighbors,
        ringOrder,
        vertCells,
        vertX,
        vertY,
        vertNb,
        currentGroup,
        groupValid,
        toggleMode,
        rotate,
        findGroups,
        sweepTC,
        stateHash,
        debug: {
            popColumn,
            settle,
            endSweep,
            updateSweep,
            moveCursor,
            setColors,
            findGroups,
            stateHash,
        },
    };
});

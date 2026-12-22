/* Coreward drilling slice: free-moving vehicle over a tile mine.
 *
 * Motherload / Mr. Driller shape, continuous movement: the vehicle is a small
 * box with velocity and AABB collision, not locked to tile centres. Tiles are
 * still a grid; hold A to drill the tile the vehicle is aiming at, then drive
 * through the opened tunnel.
 *
 * Controls:
 *   d-pad / WASD   move; the last pressed direction is the drill aim
 *   A (hold)       drill the aimed tile
 *   B              enter the surface dock
 *   SELECT         build an auto-drill
 *   START          pause / resume, or replay after reaching the core
 */
(function (root, factory) {
    const api = factory();
    if (typeof module === "object" && module.exports) module.exports = api;
    root.CORE = api;
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
    "use strict";

    const TICK_RATE = 60;

    const COLS = 40;
    const TILE = 24;
    const START_COL = 20;
    const START_ROW = 0;
    const SHOP_COL = START_COL + 2;
    const WIN_DEPTH = 750;
    const STREAK_GRACE = 48;
    const BREAK_FRAMES = 12;
    const SHAFT_STEP = 10;
    const AUTO_DRILL_COST = 100;
    const AUTO_DRILL_INTERVAL = 6 * TICK_RATE;
    const SELECT_TAP_TICKS = 12;
    const LOOSE_WARNING = 36;

    const EMPTY = 0;
    const DIRT = 1;
    const ROCK = 2;
    const POCKET = 3;
    const LODE = 4;
    const BEDROCK = 5;
    const BREAKER = 6;
    const LOOSE = 7;
    const KIND_NAMES = ["EMPTY", "DIRT", "ROCK", "POCKET", "LODE", "BEDROCK", "BREAKER", "LOOSE ROCK"];

    const HALF = 8;            // vehicle half-width in world pixels
    const REACH = HALF + 7;    // aim point from the vehicle centre
    const SPEED = 3.4;         // max pixels per tick
    const ACCEL = 0.7;         // velocity lerp toward input
    const GRAVITY = 0.36;
    const CLIMB = 1.7;
    const MOVE_STEP = 0.5;     // collision substep
    const HULL_EPSILON = 0.0001;
    const MESSAGE_TICKS = 100;

    const AIM_VEC = {
        up: { x: 0, y: -1 },
        down: { x: 0, y: 1 },
        left: { x: -1, y: 0 },
        right: { x: 1, y: 0 },
    };
    const DIRS = ["up", "down", "left", "right"];

    function keyOf(c, r) {
        return c + "," + r;
    }

    function hash(seed, c, r) {
        let h = (seed ^ 0x9e3779b9) >>> 0;
        h = Math.imul(h ^ (c * 0x85ebca6b), 0x27d4eb2d) >>> 0;
        h = Math.imul(h ^ (r * 0x9e3779b1), 0x165667b1) >>> 0;
        h ^= h >>> 15;
        h = Math.imul(h, 0x2c1b3c6d) >>> 0;
        h ^= h >>> 12;
        return h >>> 0;
    }

    function baseKind(seed, c, r) {
        if (r < 0) return EMPTY;
        if (c < 0 || c >= COLS) return BEDROCK;
        if (r === 0) return DIRT;
        if (c === START_COL && r <= 3) return DIRT;

        const h = hash(seed, c, r);
        if (r > 6 && h % 83 === 0) return BEDROCK;
        if (r > 12 && h % 307 === 0) return LODE;
        if (h % 13 === 0) return POCKET;
        if (r > 6 && h % 15 === 0) return BREAKER;
        if (r >= 16 && h % 35 === 0) return LOOSE;
        if (h % 5 === 0) return ROCK;
        return DIRT;
    }

    function tileKind(state, c, r) {
        if (c < 0 || c >= COLS) return BEDROCK;
        if (r < 0) return EMPTY;
        if (state.cleared.has(keyOf(c, r))) return EMPTY;
        return baseKind(state.seed, c, r);
    }

    function solidKind(kind) {
        return kind !== EMPTY;
    }

    function tileHp(kind, row) {
        if (kind === EMPTY) return 0;
        if (kind === BEDROCK) return Infinity;
        const base = kind === DIRT ? 7 : kind === POCKET ? 32 : kind === LODE ? 70 : 18;
        const depth = Math.max(0, row);
        // Make early upgrades matter while keeping late-game growth steady.
        const earlyIncrease = 2 * depth / (depth + 25);
        return base * (1 + earlyIncrease + depth / 100);
    }

    function tileValue(kind, row) {
        if (kind === POCKET) return 12 + row;
        if (kind === LODE) return 120 + row * 5;
        return 0;
    }

    function streakMultiplier(streak) {
        return Math.min(4, 1 + Math.floor(streak / 5));
    }

    function tileCenter(c, r) {
        return { x: c * TILE + TILE / 2, y: r * TILE + TILE / 2 };
    }

    function newGame(seed) {
        seed = seed >>> 0;
        const p = tileCenter(START_COL, START_ROW);
        const state = {
            seed,
            tick: 0,
            x: p.x,
            y: p.y,
            vx: 0,
            vy: 0,
            aim: "down",
            col: START_COL,
            row: START_ROW,
            shards: 0,
            cargo: 0,
            cargoValue: 0,
            cargoCapacity: 6,
            wallGrip: false,
            gripping: false,
            drillPower: 1,
            docked: false,
            dockChoice: 0,
            launch: { c: START_COL, r: START_ROW },
            shaft: new Set([keyOf(START_COL, START_ROW)]),
            explored: new Set([keyOf(START_COL, START_ROW)]),
            lifts: new Map(),
            selectTap: null,
            autoDrills: new Map(),
            looseWarnings: new Map(),
            falling: [],
            stunnedUntil: 0,
            ore: 0,
            drilled: 0,
            streak: 0,
            streakUntil: 0,
            drilling: false,
            lastBreak: null,
            maxDepth: 0,
            won: false,
            paused: false,
            cleared: new Set([keyOf(START_COL, START_ROW)]),
            progress: new Map(),
            message: { text: "HOLD A DRILL", until: MESSAGE_TICKS * 2 },
            prev: emptyInput(),
        };
        return state;
    }

    function emptyInput() {
        return {
            a: false, b: false, select: false, start: false,
            up: false, down: false, left: false, right: false,
        };
    }

    function snapshot(input) {
        return {
            a: !!input.a, b: !!input.b, select: !!input.select, start: !!input.start,
            up: !!input.up, down: !!input.down, left: !!input.left, right: !!input.right,
        };
    }

    function collides(state, x, y) {
        const c0 = Math.floor((x - HALF) / TILE);
        const c1 = Math.floor((x + HALF - HULL_EPSILON) / TILE);
        const r0 = Math.floor((y - HALF) / TILE);
        const r1 = Math.floor((y + HALF - HULL_EPSILON) / TILE);
        if (y - HALF < -3 * TILE) return true;
        for (let r = r0; r <= r1; r++) {
            for (let c = c0; c <= c1; c++) {
                if (solidKind(tileKind(state, c, r))) return true;
            }
        }
        return false;
    }

    function moveAxis(state, dx, dy) {
        const dist = Math.abs(dx || dy);
        const steps = Math.max(1, Math.ceil(dist / MOVE_STEP));
        const sx = dx / steps;
        const sy = dy / steps;
        for (let i = 0; i < steps; i++) {
            if (collides(state, state.x + sx, state.y + sy)) {
                if (dx) state.vx = 0;
                if (dy) state.vy = 0;
                return;
            }
            state.x += sx;
            state.y += sy;
        }
    }

    function aimTile(state) {
        const v = AIM_VEC[state.aim];
        const px = state.x + v.x * REACH;
        const py = state.y + v.y * REACH;
        const target = { c: Math.floor(px / TILE), r: Math.floor(py / TILE) };
        if (tileKind(state, target.c, target.r) !== EMPTY) return target;

        // A hull narrower than a tile can straddle one seam across the drill's path.
        // If the center path is clear, drill the tile that can still catch the hull.
        const cross = v.x ? state.y : state.x;
        const center = v.x ? target.r : target.c;
        const first = Math.floor((cross - HALF) / TILE);
        const last = Math.floor((cross + HALF - HULL_EPSILON) / TILE);
        const neighbor = center === first ? last : first;
        if (neighbor === center) return target;

        const side = v.x ? { c: target.c, r: neighbor } : { c: neighbor, r: target.r };
        return tileKind(state, side.c, side.r) !== EMPTY ? side : target;
    }

    function setMessage(state, text) {
        state.message = { text, until: state.tick + MESSAGE_TICKS };
    }

    function resetChain(state) {
        state.streak = 0;
        state.streakUntil = 0;
    }

    function bankCargo(state) {
        const value = state.cargoValue;
        state.shards += value;
        state.cargo = 0;
        state.cargoValue = 0;
        return value;
    }

    function shopOptions(state) {
        const shaftDepth = state.launch.r + SHAFT_STEP;
        return [
            { name: "DROP IN", cost: 0 },
            { name: "CARGO " + (state.cargoCapacity + 3), cost: state.cargoCapacity * 14 },
            { name: "WALL GRIP", cost: state.wallGrip ? null : 100 },
            { name: "DRILL " + (state.drillPower + 1), cost: 150 * state.drillPower ** 2 },
            {
                name: "SHAFT " + shaftDepth + "M",
                cost: 30 + state.launch.r * 2,
                available: shaftDepth <= state.maxDepth,
                shaftDepth,
            },
        ];
    }

    function buildShaft(state, depth) {
        const start = { ...state.launch, key: keyOf(state.launch.c, state.launch.r), from: null };
        const queue = [start];
        const seen = new Set([start.key]);
        for (let i = 0; i < queue.length; i++) {
            const node = queue[i];
            if (node.r === depth) {
                for (let cell = node; cell && !state.shaft.has(cell.key); cell = cell.from) {
                    state.shaft.add(cell.key);
                }
                state.launch = { c: node.c, r: depth };
                state.lifts.set(depth, node.c);
                return true;
            }
            for (const dir of DIRS) {
                const c = node.c + AIM_VEC[dir].x;
                const r = node.r + AIM_VEC[dir].y;
                const key = keyOf(c, r);
                if (!state.explored.has(key) || seen.has(key)) continue;
                seen.add(key);
                queue.push({ c, r, key, from: node });
            }
        }
        return false;
    }

    function launch(state) {
        const p = tileCenter(state.launch.c, state.launch.r);
        state.x = p.x;
        state.y = p.y;
        state.vx = 0;
        state.vy = 0;
        state.aim = "down";
        state.gripping = false;
        state.stunnedUntil = 0;
        state.docked = false;
        updateDepth(state);
        setMessage(state, "HOLD A DRILL");
    }

    function tickDock(state, edge) {
        const options = shopOptions(state);
        if (edge("up")) state.dockChoice = (state.dockChoice + options.length - 1) % options.length;
        if (edge("down")) state.dockChoice = (state.dockChoice + 1) % options.length;
        if (edge("b") || (edge("a") && state.dockChoice === 0)) {
            launch(state);
            return;
        }
        if (!edge("a")) return;
        const option = options[state.dockChoice];
        if (option.cost === null || state.shards < option.cost) return;
        if (option.available === false) {
            setMessage(state, "REACH " + option.shaftDepth + "M FIRST");
            return;
        }
        if (option.shaftDepth !== undefined) {
            if (!buildShaft(state, option.shaftDepth)) return;
            setMessage(state, "SHAFT " + option.shaftDepth + "M BUILT");
        }
        state.shards -= option.cost;
        if (state.dockChoice === 1) state.cargoCapacity += 3;
        if (state.dockChoice === 2) state.wallGrip = true;
        if (state.dockChoice === 3) state.drillPower++;
    }

    function nearbyLift(state) {
        for (let r = state.row - 1; r <= state.row + 1; r++) {
            if (state.lifts.get(r) === state.col) return r;
        }
        return null;
    }

    function autoDrillSite(state, c = state.col, r = state.row) {
        const key = keyOf(c, r);
        return state.cleared.has(key) && !state.autoDrills.has(key)
            && tileValue(baseKind(state.seed, c, r), r) > 0;
    }

    function fieldAction(state, held, pressed) {
        if (held) {
            if (pressed) state.selectTap = { c: state.col, r: state.row, tick: state.tick };
            return;
        }
        const tap = state.selectTap;
        state.selectTap = null;
        if (!tap || state.tick - tap.tick > SELECT_TAP_TICKS) return;
        const { c, r } = tap;
        const key = keyOf(c, r);
        if (state.autoDrills.has(key)) return;
        if (!autoDrillSite(state, c, r)) {
            setMessage(state, "FIND MINED ORE");
        } else if (state.shards < AUTO_DRILL_COST) {
            setMessage(state, "AUTO DRILL " + AUTO_DRILL_COST);
        } else {
            state.shards -= AUTO_DRILL_COST;
            state.autoDrills.set(key, {
                rate: 3 + Math.floor(r / 40),
                nextPayout: state.tick + AUTO_DRILL_INTERVAL,
            });
            setMessage(state, "AUTO DRILL ON");
        }
    }

    function warnLooseRock(state, c, r) {
        if (tileKind(state, c, r) !== LOOSE) return;
        state.looseWarnings.set(keyOf(c, r), { c, r, dropAt: state.tick + LOOSE_WARNING });
    }

    function tickLooseRocks(state) {
        for (const [key, rock] of state.looseWarnings) {
            if (state.tick < rock.dropAt) continue;
            state.looseWarnings.delete(key);
            state.cleared.add(key);
            state.progress.delete(key);
            state.falling.push({ c: rock.c, y: rock.r * TILE });
            warnLooseRock(state, rock.c, rock.r - 1);
        }
        for (let i = state.falling.length - 1; i >= 0; i--) {
            const rock = state.falling[i];
            const x = rock.c * TILE;
            const y = rock.y + 6;
            if (state.x + HALF > x && state.x - HALF < x + TILE
                && state.y + HALF > rock.y && state.y - HALF < y + TILE) {
                resetChain(state);
                state.stunnedUntil = state.tick + 24;
                setMessage(state, "ROCK HIT");
                state.falling.splice(i, 1);
            } else if (tileKind(state, rock.c, Math.floor((y + TILE - HULL_EPSILON) / TILE)) !== EMPTY) {
                state.falling.splice(i, 1);
            } else {
                rock.y = y;
            }
        }
    }

    function clearTile(state, target, multiplier = 1) {
        const kind = tileKind(state, target.c, target.r);
        if (kind === EMPTY || kind === BEDROCK) return 0;
        const key = keyOf(target.c, target.r);
        state.cleared.add(key);
        state.progress.delete(key);
        state.looseWarnings.delete(key);
        warnLooseRock(state, target.c, target.r - 1);
        state.drilled++;
        const gained = tileValue(kind, target.r) * multiplier;
        if (gained > 0) {
            state.cargo++;
            state.cargoValue += gained;
            state.ore++;
            setMessage(state, (kind === LODE ? "LODE +" : "POCKET +") + gained);
        }
        return gained;
    }

    function updateDepth(state) {
        const row = Math.max(0, Math.floor(state.y / TILE));
        const col = Math.max(0, Math.min(COLS - 1, Math.floor(state.x / TILE)));
        if (col !== state.col && row !== state.row && tileKind(state, col, state.row) === EMPTY) {
            // Horizontal movement comes first when a tick crosses two seams.
            state.explored.add(keyOf(col, state.row));
        }
        if (col !== state.col || row !== state.row) state.explored.add(keyOf(col, row));
        state.row = row;
        state.col = col;
        state.maxDepth = Math.max(state.maxDepth, row);
        if (row >= WIN_DEPTH && !state.won) {
            state.won = true;
            setMessage(state, "CORE SAMPLE");
        }
    }

    function tick(state, input) {
        input = input || emptyInput();
        const previous = state.prev;
        const edge = (k) => !!input[k] && !previous[k];

        if (state.won) {
            if (edge("start")) Object.assign(state, newGame(state.seed));
            state.prev = snapshot(input);
            return;
        }
        if (edge("start")) state.paused = !state.paused;
        if (state.paused) {
            state.prev = snapshot(input);
            return;
        }
        state.prev = snapshot(input);
        if (state.docked) {
            tickDock(state, edge);
            return;
        }
        if (edge("b")) {
            if (state.y >= 0 || state.col !== SHOP_COL) {
                setMessage(state, "RETURN TO SURFACE DOCK");
            } else {
                const value = bankCargo(state);
                state.docked = true;
                state.dockChoice = 0;
                state.drilling = false;
                state.selectTap = null;
                resetChain(state);
                setMessage(state, "SOLD +" + value);
                return;
            }
        }

        state.tick++;
        state.drilling = false;
        if (state.message.until <= state.tick) state.message.text = "";
        if (state.streak > 0 && state.streakUntil <= state.tick) {
            resetChain(state);
            setMessage(state, "CHAIN EXPIRED");
        }

        if (DIRS.includes(input.aim)) {
            state.aim = input.aim;
        } else {
            for (const dir of DIRS) {
                if (edge(dir)) state.aim = dir;
            }
        }

        const stunned = state.tick < state.stunnedUntil;
        const ax = stunned ? 0 : (input.right ? 1 : 0) - (input.left ? 1 : 0);
        const climbing = !stunned && input.up && !input.down;
        state.vx += (ax * SPEED - state.vx) * ACCEL;
        if (Math.abs(state.vx) < 0.01) state.vx = 0;
        moveAxis(state, state.vx, 0);

        state.gripping = state.wallGrip && ax !== 0 && !climbing && !input.down
            && collides(state, state.x + ax * MOVE_STEP, state.y);
        if (state.gripping) state.vy = 0;
        else if (climbing) state.vy += (-CLIMB - state.vy) * ACCEL;
        else state.vy = Math.min(SPEED, state.vy + GRAVITY * (input.down ? 2 : 1));
        moveAxis(state, 0, state.vy);

        if (input.a && !stunned) {
            const target = aimTile(state);
            const kind = tileKind(state, target.c, target.r);
            if (kind === BEDROCK) {
                if (edge("a")) setMessage(state, "BEDROCK");
            } else if (tileValue(kind, target.r) > 0 && state.cargo >= state.cargoCapacity) {
                if (state.message.text !== "CARGO FULL") setMessage(state, "CARGO FULL");
            } else if (kind !== EMPTY) {
                state.drilling = true;
                const key = keyOf(target.c, target.r);
                const hp = tileHp(kind, target.r);
                const progress = (state.progress.get(key) || 0) + state.drillPower;
                if (progress >= hp) {
                    if (kind === BREAKER) {
                        if (state.streak > 0) setMessage(state, "CHAIN BROKEN");
                        resetChain(state);
                    } else {
                        state.streak++;
                        state.streakUntil = state.tick + STREAK_GRACE;
                    }
                    state.lastBreak = { c: target.c, r: target.r, kind, tick: state.tick };
                    clearTile(state, target, streakMultiplier(state.streak));
                } else {
                    state.progress.set(key, progress);
                }
            }
        }

        updateDepth(state);
        if (!state.won) {
            if (input.select || previous.select) fieldAction(state, input.select, edge("select"));
            tickLooseRocks(state);
            for (const drill of state.autoDrills.values()) {
                if (state.tick < drill.nextPayout) continue;
                state.shards += drill.rate;
                drill.nextPayout += AUTO_DRILL_INTERVAL;
            }
        }
    }

    function progressRatio(state, c, r) {
        const kind = tileKind(state, c, r);
        const hp = tileHp(kind, r);
        if (!hp || hp === Infinity) return 0;
        return Math.min(1, (state.progress.get(keyOf(c, r)) || 0) / hp);
    }

    return {
        TICK_RATE,
        COLS,
        TILE,
        START_COL,
        START_ROW,
        SHOP_COL,
        WIN_DEPTH,
        STREAK_GRACE,
        BREAK_FRAMES,
        SHAFT_STEP,
        AUTO_DRILL_COST,
        AUTO_DRILL_INTERVAL,
        HALF,
        REACH,
        EMPTY,
        DIRT,
        ROCK,
        POCKET,
        LODE,
        BEDROCK,
        BREAKER,
        LOOSE,
        KIND_NAMES,
        DIRS,
        newGame,
        tick,
        aimTile,
        tileKind,
        tileHp,
        tileValue,
        streakMultiplier,
        tileCenter,
        progressRatio,
        shopOptions,
        nearbyLift,
        autoDrillSite,
        debug: {
            clearTile,
            updateDepth,
            keyOf,
            collides,
        },
    };
});

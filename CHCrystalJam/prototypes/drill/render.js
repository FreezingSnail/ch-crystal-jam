/* Coreward drilling slice renderer.
 *
 * 128x128 indexed framebuffer, 16-colour RGB444 palette, no antialiasing.
 * Tile mine scrolls under a vehicle pinned near the top of the screen.
 */
(function () {
    "use strict";
    const CORE = globalThis.CORE;

    const W = 128;
    const H = 128;
    const AX = 64;
    const AY = 40;
    const ART_TILE = CORE.TILE / 2;

    const PALETTE = [
        "#111122", // 0  void / tunnel
        "#222233", // 1  HUD panel / tunnel dots
        "#333355", // 2  bedrock / grid
        "#225566", // 3  dirt dark
        "#226677", // 4  dirt light
        "#449999", // 5  dirt speckle
        "#00cccc", // 6  crystal cyan
        "#99ffff", // 7  crystal light
        "#ffcc00", // 8  pocket gold
        "#ffee88", // 9  pocket facet
        "#ff66cc", // 10 lode magenta
        "#ffccff", // 11 lode facet
        "#44ff88", // 12 shards / target
        "#ccddff", // 13 UI text / vehicle
        "#664488", // 14 rock
        "#ffffff", // 15 vehicle edge / cursor
    ];
    const PALETTE_ROLES = [
        "void", "HUD panel", "bedrock", "dirt dark", "dirt light",
        "dirt speckle", "crystal", "crystal light", "pocket", "pocket facet / breaker",
        "lode", "lode facet", "shards", "UI text", "rock", "vehicle edge",
    ];

    const FONT = {
        "0": ["111", "101", "101", "101", "111"],
        "1": ["010", "110", "010", "010", "111"],
        "2": ["111", "001", "111", "100", "111"],
        "3": ["111", "001", "111", "001", "111"],
        "4": ["101", "101", "111", "001", "001"],
        "5": ["111", "100", "111", "001", "111"],
        "6": ["111", "100", "111", "101", "111"],
        "7": ["111", "001", "001", "001", "001"],
        "8": ["111", "101", "111", "101", "111"],
        "9": ["111", "101", "111", "001", "111"],
        A: ["010", "101", "111", "101", "101"],
        B: ["110", "101", "110", "101", "110"],
        C: ["011", "100", "100", "100", "011"],
        D: ["110", "101", "101", "101", "110"],
        E: ["111", "100", "110", "100", "111"],
        F: ["111", "100", "110", "100", "100"],
        G: ["011", "100", "101", "101", "011"],
        H: ["101", "101", "111", "101", "101"],
        I: ["111", "010", "010", "010", "111"],
        J: ["001", "001", "001", "101", "010"],
        K: ["101", "101", "110", "101", "101"],
        L: ["100", "100", "100", "100", "111"],
        M: ["10001", "11011", "10101", "10001", "10001"],
        N: ["101", "111", "111", "111", "101"],
        O: ["010", "101", "101", "101", "010"],
        P: ["110", "101", "110", "100", "100"],
        Q: ["011", "101", "101", "110", "011"],
        R: ["110", "101", "110", "101", "101"],
        S: ["011", "100", "010", "001", "110"],
        T: ["111", "010", "010", "010", "010"],
        U: ["101", "101", "101", "101", "111"],
        V: ["101", "101", "101", "101", "010"],
        W: ["10001", "10001", "10101", "11011", "10001"],
        X: ["101", "101", "010", "101", "101"],
        Y: ["101", "101", "010", "010", "010"],
        Z: ["111", "001", "010", "100", "111"],
        " ": ["000", "000", "000", "000", "000"],
        "/": ["001", "001", "010", "100", "100"],
        ":": ["000", "010", "000", "010", "000"],
        "-": ["000", "000", "111", "000", "000"],
        ".": ["000", "000", "000", "000", "010"],
        "!": ["010", "010", "010", "000", "010"],
        "?": ["110", "001", "010", "000", "010"],
        "+": ["000", "010", "111", "010", "000"],
        "%": ["101", "001", "010", "100", "101"],
        "=": ["000", "111", "000", "111", "000"],
    };

    const fb = new Uint8Array(W * H);
    let ctx = null;
    let image = null;
    const rgb = PALETTE.map((hex) => [
        parseInt(hex.slice(1, 3), 16),
        parseInt(hex.slice(3, 5), 16),
        parseInt(hex.slice(5, 7), 16),
    ]);

    function init(canvas) {
        ctx = canvas.getContext("2d", { alpha: false });
        ctx.imageSmoothingEnabled = false;
        image = ctx.createImageData(W, H);
        for (let i = 0; i < W * H; i++) image.data[i * 4 + 3] = 255;
    }

    function px(x, y, c) {
        x = Math.round(x);
        y = Math.round(y);
        if (x < 0 || y < 0 || x >= W || y >= H) return;
        fb[y * W + x] = c;
    }

    function rectFill(x, y, w, h, c) {
        x = Math.round(x);
        y = Math.round(y);
        const x0 = Math.max(0, x);
        const y0 = Math.max(0, y);
        const x1 = Math.min(W, x + w);
        const y1 = Math.min(H, y + h);
        for (let yy = y0; yy < y1; yy++) {
            for (let xx = x0; xx < x1; xx++) fb[yy * W + xx] = c;
        }
    }

    function rectOutline(x, y, w, h, c) {
        hline(x, y, w, c);
        hline(x, y + h - 1, w, c);
        vline(x, y, h, c);
        vline(x + w - 1, y, h, c);
    }

    function hline(x, y, w, c) {
        for (let i = 0; i < w; i++) px(x + i, y, c);
    }

    function vline(x, y, h, c) {
        for (let i = 0; i < h; i++) px(x, y + i, c);
    }

    function line(x0, y0, x1, y1, c) {
        x0 = Math.round(x0);
        y0 = Math.round(y0);
        x1 = Math.round(x1);
        y1 = Math.round(y1);
        const dx = Math.abs(x1 - x0);
        const dy = -Math.abs(y1 - y0);
        const sx = x0 < x1 ? 1 : -1;
        const sy = y0 < y1 ? 1 : -1;
        let err = dx + dy;
        for (;;) {
            px(x0, y0, c);
            if (x0 === x1 && y0 === y1) break;
            const e2 = 2 * err;
            if (e2 >= dy) { err += dy; x0 += sx; }
            if (e2 <= dx) { err += dx; y0 += sy; }
        }
    }

    function textWidth(str, scale) {
        scale = scale || 1;
        let w = 0;
        for (let i = 0; i < str.length; i++) {
            const glyph = FONT[str[i]] || FONT[" "];
            w += glyph[0].length + 1;
        }
        return (w - 1) * scale;
    }

    function text(x, y, str, c, scale) {
        scale = scale || 1;
        let cx = x;
        for (let i = 0; i < str.length; i++) {
            const glyph = FONT[str[i]] || FONT[" "];
            const gw = glyph[0].length;
            for (let row = 0; row < 5; row++) {
                const bits = glyph[row];
                for (let col = 0; bits && col < gw; col++) {
                    if (bits[col] === "1") {
                        for (let sy = 0; sy < scale; sy++) {
                            for (let sx = 0; sx < scale; sx++) {
                                px(cx + col * scale + sx, y + row * scale + sy, c);
                            }
                        }
                    }
                }
            }
            cx += (gw + 1) * scale;
        }
    }

    function textRight(xRight, y, str, c, scale) {
        text(xRight - textWidth(str, scale), y, str, c, scale);
    }

    function tileOrigin(state, c, r) {
        return {
            x: AX + c * ART_TILE - state.x / 2,
            y: AY + r * ART_TILE - state.y / 2,
        };
    }

    function speck(x, y, n) {
        // Three deterministic 1px flecks inside an 11px tile.
        const fx = [3, 7, 5][n % 3];
        const fy = [2, 6, 8][n % 3];
        px(x + fx, y + fy, 5);
        px(x + ((fx + 4) % 9) + 1, y + ((fy + 3) % 9) + 1, 3);
    }

    function drawGem(x, y, r, body, facet) {
        // Filled diamond without antialiasing.
        for (let dy = -r; dy <= r; dy++) {
            const w = r - Math.abs(dy);
            hline(x - w, y + dy, w * 2 + 1, body);
        }
        px(x, y - r, facet);
        px(x + r, y, facet);
        px(x, y + r, facet);
        px(x - r, y, facet);
    }

    function drawLooseRock(x, y, color) {
        rectFill(x, y, ART_TILE - 1, ART_TILE - 1, 14);
        line(x + 2, y + 3, x + 5, y + 6, color);
        line(x + 5, y + 6, x + 8, y + 3, color);
        hline(x + 4, y + 8, 3, color);
    }

    function drawShaft(state, c, r, x, y) {
        const shaft = state.shaft;
        const keyOf = CORE.debug.keyOf;
        if (!shaft.has(keyOf(c, r))) return;
        rectFill(x + 4, y + 4, 3, 3, 3);
        if (shaft.has(keyOf(c, r - 1))) rectFill(x + 4, y, 3, 5, 3);
        if (shaft.has(keyOf(c, r + 1))) rectFill(x + 4, y + 6, 3, 6, 3);
        if (shaft.has(keyOf(c - 1, r))) rectFill(x, y + 4, 5, 3, 3);
        if (shaft.has(keyOf(c + 1, r))) rectFill(x + 6, y + 4, 6, 3, 3);
        if (c === state.launch.c && r === state.launch.r) hline(x + 2, y + 9, 7, 6);
    }

    function drawTile(state, c, r, kind) {
        const o = tileOrigin(state, c, r);
        if (o.x > W || o.y > 108 || o.x + ART_TILE < 0 || o.y + ART_TILE < 0) return;
        const x = o.x;
        const y = o.y;
        const size = ART_TILE - 1;

        if (kind === CORE.EMPTY) {
            const key = CORE.debug.keyOf(c, r);
            drawShaft(state, c, r, x, y);
            if (state.lifts.get(r) === c) {
                vline(x + 1, y + 1, 10, 6);
                vline(x + 9, y + 1, 10, 6);
                hline(x + 1, y + 9, 9, 7);
                line(x + 3, y + 5, x + 5, y + 3, 7);
                line(x + 5, y + 3, x + 7, y + 5, 7);
            } else if (state.autoDrills.has(key)) {
                rectFill(x + 1, y + 7, 9, 4, 14);
                vline(x + 5, y + 3, 6, 7);
                px(x + 3 + state.tick % 5, y + 2, 9);
            } else if (CORE.autoDrillSite(state, c, r)) {
                px(x + 3, y + 7, 9);
                px(x + 6, y + 6, 8);
                px(x + 7, y + 8, 9);
            } else if (r >= 0 && state.cleared.has(key)) {
                px(x + 2, y + 3, 1);
                px(x + 7, y + 7, 1);
            }
            return;
        }

        if (kind === CORE.LOOSE) {
            const warning = state.looseWarnings.has(CORE.debug.keyOf(c, r));
            const shake = warning && state.tick % 4 < 2 ? 1 : 0;
            drawLooseRock(x + shake, y, warning ? 9 : 10);
            return;
        }

        if (kind === CORE.BEDROCK) {
            rectFill(x, y, size, size, 2);
            for (let i = 1; i < size; i += 4) {
                line(x + i, y + 1, x + 1, y + i, 0);
            }
            return;
        }

        if (kind === CORE.ROCK || kind === CORE.BREAKER) {
            rectFill(x, y, size, size, 14);
            if (kind === CORE.BREAKER) {
                line(x + 2, y + 2, x + 8, y + 8, 9);
                line(x + 2, y + 8, x + 8, y + 2, 9);
            } else {
                px(x + 2, y + 2, 2);
                px(x + 8, y + 5, 2);
                px(x + 4, y + 8, 3);
            }
            return;
        }

        const alt = (c + r) & 1;
        rectFill(x, y, size, size, alt ? 3 : 4);
        speck(x, y, c * 7 + r * 3);

        if (kind === CORE.POCKET) {
            drawGem(x + 5, y + 5, 3, 8, 9);
        } else if (kind === CORE.LODE) {
            drawGem(x + 5, y + 5, 4, 10, 11);
        }
    }

    function drawWorld(state) {
        const halfC = Math.ceil(64 / ART_TILE) + 2;
        const halfR = Math.ceil(108 / ART_TILE) + 2;
        for (let dr = -halfR; dr <= halfR; dr++) {
            for (let dc = -halfC; dc <= halfC; dc++) {
                const c = state.col + dc;
                const r = state.row + dr;
                if (c < 0 || c >= CORE.COLS) continue;
                drawTile(state, c, r, CORE.tileKind(state, c, r));
            }
        }
        const shop = tileOrigin(state, CORE.SHOP_COL, -1);
        rectFill(shop.x - 3, shop.y - 9, 18, 20, 2);
        rectOutline(shop.x - 3, shop.y - 9, 18, 20, 6);
        hline(shop.x - 4, shop.y - 10, 20, 8);
        text(shop.x - 2, shop.y - 7, "SHOP", 7);
        rectFill(shop.x + 3, shop.y + 1, 6, 9, 3);
        px(shop.x + 7, shop.y + 5, 8);
        for (const rock of state.falling) {
            drawLooseRock(AX + rock.c * ART_TILE - state.x / 2, AY + (rock.y - state.y) / 2, 9);
        }
    }

    function drawTarget(state) {
        const t = CORE.aimTile(state);
        const kind = CORE.tileKind(state, t.c, t.r);
        if (kind === CORE.EMPTY) return;
        const o = tileOrigin(state, t.c, t.r);
        const color = kind === CORE.BEDROCK ? 2 : kind === CORE.BREAKER ? 9 : state.drilling ? 15 : 12;
        rectOutline(o.x, o.y, ART_TILE, ART_TILE, color);
        const ratio = CORE.progressRatio(state, t.c, t.r);
        if (ratio > 0) {
            const w = ART_TILE - 3;
            hline(o.x + 1, o.y + ART_TILE - 3, w, 2);
            hline(o.x + 1, o.y + ART_TILE - 3, Math.max(1, Math.round(w * ratio)), 12);
        }
    }

    function drawBreak(state) {
        const burst = state.lastBreak;
        if (!burst) return;
        const age = state.tick - burst.tick;
        if (age >= CORE.BREAK_FRAMES) return;
        const o = tileOrigin(state, burst.c, burst.r);
        const color = burst.kind === CORE.LODE ? 10 : burst.kind === CORE.POCKET ? 8
            : burst.kind === CORE.BREAKER ? 9 : burst.kind === CORE.ROCK ? 14 : 5;
        const x = o.x + 5;
        const y = o.y + 5;
        const radius = 3 + age * 0.6;
        px(x - radius, y - radius * 0.6, color);
        px(x + radius * 0.7, y - radius, 15);
        px(x + radius, y + radius * 0.4, color);
        px(x - radius * 0.6, y + radius, 15);
        if (age < 3) rectOutline(o.x + 1, o.y + 1, 9, 9, 15);
    }

    function drawVehicle(state) {
        const x = AX;
        const y = AY;
        rectFill(x - 4, y - 4, 8, 8, 13);
        const edgeColor = state.tick < state.stunnedUntil ? 10 : state.gripping ? 7 : 15;
        rectOutline(x - 4, y - 4, 8, 8, edgeColor);
        rectFill(x - 1, y - 2, 3, 3, 6);

        const d = { up: [0, -1], down: [0, 1], left: [-1, 0], right: [1, 0] }[state.aim];
        const bx = x + d[0] * 7;
        const by = y + d[1] * 7;
        const tipColor = state.drilling ? 8 : 15;
        line(x + d[0] * 4, y + d[1] * 4, bx, by, tipColor);
        px(bx + d[1], by + d[0], tipColor);
        px(bx - d[1], by - d[0], tipColor);
        if (state.drilling) {
            const spark = state.tick % 2 === 0 ? 2 : -2;
            px(bx + d[0] * 2 + d[1] * spark, by + d[1] * 2 + d[0] * spark, 9);
        }
    }

    function kindLabel(kind) {
        return CORE.KIND_NAMES[kind] || "?";
    }

    function minimapRevealed(state, col, row) {
        // Keep cells near visited tunnels visible after the rig moves away.
        const groundRow = Math.max(0, row);
        for (let dr = -2; dr <= 2; dr++) {
            for (let dc = -2; dc <= 2; dc++) {
                if (state.explored.has(CORE.debug.keyOf(col + dc, groundRow + dr))) return true;
            }
        }
        return false;
    }

    function drawMinimap(state) {
        const x = 2;
        const y = 2;
        const centerRow = Math.floor(state.y / CORE.TILE);
        rectFill(x, y, 28, 28, 0);
        rectOutline(x, y, 28, 28, 6);
        for (let dy = -6; dy <= 6; dy++) {
            const row = centerRow + dy;
            for (let dx = -6; dx <= 6; dx++) {
                const col = state.col + dx;
                if (col < 0 || col >= CORE.COLS) continue;
                const mapX = x + 1 + (dx + 6) * 2;
                const mapY = y + 1 + (dy + 6) * 2;
                if (!minimapRevealed(state, col, row)) {
                    rectFill(mapX, mapY, 2, 2, 1);
                    continue;
                }
                const kind = CORE.tileKind(state, col, row);
                let color = kind === CORE.EMPTY ? 0
                    : kind === CORE.DIRT ? ((col + row) & 1 ? 3 : 4)
                    : kind === CORE.POCKET ? 8
                    : kind === CORE.LODE ? 10
                    : kind === CORE.BEDROCK ? 2 : 14;
                if (row === -1 && col === CORE.SHOP_COL) color = 8;
                if (state.lifts.get(row) === col) color = 6;
                if (color) rectFill(mapX, mapY, 2, 2, color);
                if (kind === CORE.BREAKER) px(mapX, mapY, 9);
            }
        }
        rectFill(x + 13, y + 13, 2, 2, 15);
    }

    function drawHud(state) {
        rectFill(0, 108, W, 20, 1);
        hline(0, 108, W, 2);

        text(2, 109, state.row + "/" + CORE.WIN_DEPTH + "M", 7);
        const full = state.cargo >= state.cargoCapacity;
        textRight(W - 2, 109, "CARGO " + state.cargo + "/" + state.cargoCapacity, full ? 9 : 12);

        if (state.streak > 0) {
            text(2, 115, "CHAIN " + state.streak + "  X" + CORE.streakMultiplier(state.streak), 9);
            const remaining = (state.streakUntil - state.tick) / CORE.STREAK_GRACE;
            rectFill(96, 116, 30, 2, 2);
            rectFill(96, 116, Math.ceil(30 * remaining), 2, 8);
        }

        const t = CORE.aimTile(state);
        const kind = CORE.tileKind(state, t.c, t.r);
        let hint;
        let hintColor = 13;
        if (state.y < 0 && state.col === CORE.SHOP_COL) {
            hint = "B SURFACE SHOP AND SELL";
            hintColor = 7;
        } else if (full && CORE.tileValue(kind, t.r) > 0) {
            hint = "CARGO FULL  GO TO SHOP";
            hintColor = 9;
        } else if (CORE.autoDrillSite(state) && !state.drilling) {
            hint = "SELECT AUTO DRILL " + CORE.AUTO_DRILL_COST;
        } else if (kind === CORE.BREAKER) {
            hint = "BREAKER  RESETS CHAIN";
            hintColor = 9;
        } else if (state.message.text && state.message.until > state.tick) {
            hint = state.message.text;
            if (hint === "CHAIN BROKEN" || hint === "CHAIN EXPIRED" || hint === "ROCK HIT") hintColor = 9;
        } else if (kind === CORE.BEDROCK) {
            hint = "BEDROCK  TURN";
        } else if (kind === CORE.EMPTY) {
            hint = "UP TO SURFACE SHOP";
        } else {
            const value = CORE.tileValue(kind, t.r);
            hint = "HOLD A " + kindLabel(kind) + (value > 0 ? " " + value : "");
        }
        text(2, 121, hint, hintColor);
    }

    function drawDock(state) {
        rectFill(7, 12, 114, 92, 1);
        rectOutline(7, 12, 114, 92, 6);
        text(13, 19, "SHOP / DROP OFF", 7);
        textRight(115, 19, "BANK " + state.shards, 12);
        text(13, 28, state.message.text, 9);
        textRight(115, 28, state.launch.r + "/" + state.maxDepth + "M", 7);
        const options = CORE.shopOptions(state);
        for (let i = 0; i < options.length; i++) {
            const option = options[i];
            const y = 39 + 11 * i;
            if (i === state.dockChoice) rectFill(10, y - 2, 108, 9, 2);
            const color = option.available !== false && option.cost !== null && option.cost <= state.shards ? 13 : 5;
            text(14, y, option.name, color);
            const price = option.available === false ? "DIG FIRST"
                : option.cost === null ? "OWNED" : option.cost || state.launch.r + "M";
            textRight(114, y, String(price), color);
        }
        text(13, 91, "UP/DOWN  A PICK  B DROP", 13);
    }

    function drawPaused() {
        rectFill(14, 48, 100, 24, 1);
        rectOutline(14, 48, 100, 24, 6);
        text(52, 54, "PAUSED", 7);
        text(26, 63, "START TO RESUME", 13);
    }

    function drawWin(state) {
        rectFill(10, 38, 108, 44, 1);
        rectOutline(10, 38, 108, 44, 6);
        const score = "SHARDS " + state.shards;
        text(Math.round((W - textWidth("CORE SAMPLE")) / 2), 46, "CORE SAMPLE", 7);
        text(Math.round((W - textWidth(score)) / 2), 57, score, 12);
        text(Math.round((W - textWidth("START TO REPLAY")) / 2), 68, "START TO REPLAY", 13);
    }

    function blit() {
        const data = image.data;
        for (let i = 0; i < W * H; i++) {
            const c = rgb[fb[i]];
            data[i * 4] = c[0];
            data[i * 4 + 1] = c[1];
            data[i * 4 + 2] = c[2];
        }
        ctx.putImageData(image, 0, 0);
    }

    function draw(state) {
        fb.fill(0);
        drawWorld(state);
        drawBreak(state);
        drawTarget(state);
        drawVehicle(state);
        // The terrain art is authored at half scale; enlarge the world while
        // keeping the HUD and menus at their original readable resolution.
        const world = fb.slice();
        for (let y = 0; y < 108; y++) {
            for (let x = 0; x < W; x++) {
                const sx = Math.floor(AX + (x - AX) / 2);
                const sy = Math.floor(AY + (y - AY) / 2);
                fb[y * W + x] = world[sy * W + sx];
            }
        }
        if (state.docked) drawDock(state);
        else {
            drawMinimap(state);
            drawHud(state);
        }
        if (state.paused) drawPaused();
        if (state.won) drawWin(state);
        blit();
    }

    function drawBlockSample(canvas, kind) {
        const sample = CORE.newGame(1);
        sample.x = AX * 2;
        sample.y = AY * 2;
        sample.cleared.add(CORE.debug.keyOf(0, 0));
        fb.fill(0);
        drawTile(sample, 0, 0, kind);
        const context = canvas.getContext("2d");
        const pixels = context.createImageData(ART_TILE, ART_TILE);
        for (let y = 0; y < ART_TILE; y++) {
            for (let x = 0; x < ART_TILE; x++) {
                const offset = (y * ART_TILE + x) * 4;
                const color = rgb[fb[y * W + x]];
                pixels.data.set([color[0], color[1], color[2], 255], offset);
            }
        }
        context.putImageData(pixels, 0, 0);
    }

    globalThis.CORERender = {
        init,
        draw,
        drawBlockSample,
        PALETTE,
        PALETTE_ROLES,
    };
})();

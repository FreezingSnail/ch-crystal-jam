/* Coreward prototype renderer (v2).
 *
 * Models the device framebuffer exactly: a 128x128 byte array of palette
 * indices, blitted once per frame. No antialiasing, blending or browser
 * fonts inside the screen area. Palette entries are RGB444 (multiples of 17
 * per channel), matching the template's GFX_12BPP mode.
 *
 * The world is larger than the screen. Map view pans with the cursor; drill
 * view pins the vehicle at the top and rotates the world so the inward
 * direction is screen-down. Moving around the disc visibly rotates it.
 */
(function () {
    "use strict";
    const CORE = globalThis.CORE;

    const W = 128;
    const H = 128;

    const PALETTE = [
        "#111122", // 0  void / fog background
        "#222233", // 1  HUD panel / fog dots
        "#333355", // 2  ring lines / grid
        "#665544", // 3  rock dark
        "#886655", // 4  rock light
        "#bb9977", // 5  rock highlight / walkable target
        "#00cccc", // 6  crystal cyan
        "#99ffff", // 7  crystal light
        "#ffcc00", // 8  pocket gold
        "#ffee88", // 9  pocket facet
        "#ff66cc", // 10 lode magenta
        "#ffccff", // 11 lode facet
        "#44ff88", // 12 shards / drill target
        "#ccddff", // 13 UI text / vehicle body
        "#332244", // 14 cleared floor
        "#ffffff", // 15 cursor / vehicle edge
    ];
    const PALETTE_ROLES = [
        "void", "HUD panel", "ring lines", "rock dark", "rock light",
        "rock highlight", "crystal", "crystal light", "pocket", "pocket facet",
        "lode", "lode facet", "shards", "UI text", "cleared floor", "cursor",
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

    function circle(cx, cy, r, c) {
        cx = Math.round(cx);
        cy = Math.round(cy);
        r = Math.round(r);
        if (r < 1) {
            px(cx, cy, c);
            return;
        }
        let x = r;
        let y = 0;
        let err = 1 - r;
        while (x >= y) {
            px(cx + x, cy + y, c);
            px(cx + y, cy + x, c);
            px(cx - y, cy + x, c);
            px(cx - x, cy + y, c);
            px(cx - x, cy - y, c);
            px(cx - y, cy - x, c);
            px(cx + y, cy - x, c);
            px(cx + x, cy - y, c);
            y++;
            if (err < 0) {
                err += 2 * y + 1;
            } else {
                x--;
                err += 2 * (y - x) + 1;
            }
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

    function fillPoly(points, c) {
        let minY = Infinity;
        let maxY = -Infinity;
        let minX = Infinity;
        let maxX = -Infinity;
        for (const p of points) {
            minY = Math.min(minY, p[1]);
            maxY = Math.max(maxY, p[1]);
            minX = Math.min(minX, p[0]);
            maxX = Math.max(maxX, p[0]);
        }
        if (maxX < 0 || minX >= W || maxY < 0 || minY >= H) return;
        const y0 = Math.max(0, Math.floor(minY));
        const y1 = Math.min(H - 1, Math.ceil(maxY));
        const xs = [];
        for (let y = y0; y <= y1; y++) {
            const sy = y + 0.5;
            xs.length = 0;
            for (let i = 0; i < points.length; i++) {
                const a = points[i];
                const b = points[(i + 1) % points.length];
                if ((a[1] <= sy && b[1] > sy) || (b[1] <= sy && a[1] > sy)) {
                    xs.push(a[0] + ((sy - a[1]) * (b[0] - a[0])) / (b[1] - a[1]));
                }
            }
            if (xs.length < 2) continue;
            xs.sort((a, b) => a - b);
            for (let i = 0; i + 1 < xs.length; i += 2) {
                const start = Math.max(0, Math.ceil(xs[i] - 0.5));
                const end = Math.min(W - 1, Math.floor(xs[i + 1] - 0.5));
                for (let x = start; x <= end; x++) fb[y * W + x] = c;
            }
        }
    }

    function polyOutline(points, c) {
        for (let i = 0; i < points.length; i++) {
            const a = points[i];
            const b = points[(i + 1) % points.length];
            line(a[0], a[1], b[0], b[1], c);
        }
    }

    // Map: pan with the cursor, north-up. Drill: pin the vehicle near the
    // top and rotate the world so radial-inward points down.
    function viewOf(state) {
        const g = CORE.cellGeom(state, state.cursor);
        if (state.mode === "drill") {
            return {
                mode: "drill",
                z: 1.35,
                camX: g.cx,
                camY: g.cy,
                rot: -g.angle - Math.PI / 2,
                ax: 64,
                ay: 30,
            };
        }
        // Bias the camera toward the disc centre so a rim cursor still shows
        // some of the world ahead of it.
        const len = Math.hypot(g.cx, g.cy) || 1;
        const shift = Math.min(70, len * 0.28);
        return {
            mode: "map",
            z: 0.5,
            camX: g.cx - (g.cx / len) * shift,
            camY: g.cy - (g.cy / len) * shift,
            rot: 0,
            ax: 64,
            ay: 58,
        };
    }

    function transform(view) {
        const cos = Math.cos(view.rot);
        const sin = Math.sin(view.rot);
        return function (x, y) {
            const dx = x - view.camX;
            const dy = y - view.camY;
            return [
                view.ax + (dx * cos - dy * sin) * view.z,
                view.ay + (dx * sin + dy * cos) * view.z,
            ];
        };
    }

    function cellPoints(state, tx, c) {
        const g = CORE.cellGeom(state, c);
        // Slight overlap so neighbouring quads do not leave void seams.
        const padR = 0.6;
        const padA = padR / Math.max(1, g.mid);
        const a0 = g.a0 - padA;
        const a1 = g.a1 + padA;
        const r0 = g.r0 - padR;
        const r1 = g.r1 + padR;
        const cos0 = Math.cos(a0);
        const sin0 = Math.sin(a0);
        const cos1 = Math.cos(a1);
        const sin1 = Math.sin(a1);
        return [
            tx(cos0 * r0, sin0 * r0),
            tx(cos1 * r0, sin1 * r0),
            tx(cos1 * r1, sin1 * r1),
            tx(cos0 * r1, sin0 * r1),
        ];
    }

    function diamond(x, y, r, body, facet) {
        const pts = [
            [x, y - r], [x + r, y], [x, y + r], [x - r, y],
        ];
        fillPoly(pts, body);
        if (r > 1) {
            const ir = r - 1;
            px(x, y - ir, facet);
            px(x + ir, y, facet);
            px(x, y + ir, facet);
            px(x - ir, y, facet);
        }
    }

    function drawWorldOutline(state, view, tx) {
        if (view.mode !== "map") return;
        for (let i = 0; i <= CORE.RINGS; i++) {
            const r = (CORE.CORE_R + i * CORE.BAND) * view.z;
            const [sx, sy] = tx(0, 0);
            if (sx + r < 0 || sx - r > W || sy + r < 0 || sy - r > H) continue;
            circle(sx, sy, r, 2);
        }
    }

    function drawProvinceSpokes(state, view, tx) {
        if (view.mode !== "map") return;
        for (let p = 0; p < CORE.PROVINCES; p++) {
            const a = (p * Math.PI * 2) / CORE.PROVINCES;
            const ca = Math.cos(a);
            const sa = Math.sin(a);
            for (let r = CORE.CORE_R + 4; r < CORE.DISC_R; r += 14) {
                const [x0, y0] = tx(ca * r, sa * r);
                const [x1, y1] = tx(ca * (r + 6), sa * (r + 6));
                line(x0, y0, x1, y1, 2);
            }
        }
        const [sx, sy] = tx(0, 0);
        circle(sx, sy, CORE.DISC_R * view.z, 2);
    }

    function drawCore(state, view, tx) {
        const [sx, sy] = tx(0, 0);
        const r = CORE.CORE_R * view.z;
        if (sx + r < 0 || sx - r > W || sy + r < 0 || sy - r > H) return;
        circle(sx, sy, r, 2);
        const pulse = Math.max(2, (3 + ((state.tick >> 4) & 1)) * Math.max(0.7, view.z));
        diamond(sx, sy, pulse, 6, 7);
    }

    function drawCells(state, view, tx) {
        for (let c = 0; c < state.cells; c++) {
            if (!state.revealed[c]) continue;
            const pts = cellPoints(state, tx, c);
            if (state.cleared[c]) {
                fillPoly(pts, 14);
                polyOutline(pts, 2);
                if (state.shaft[c]) {
                    const g = CORE.cellGeom(state, c);
                    const [sx, sy] = tx(g.cx, g.cy);
                    line(sx - 1, sy - 1, sx - 1, sy + 1, 5);
                    line(sx + 1, sy - 1, sx + 1, sy + 1, 5);
                    px(sx, sy, 5);
                }
            } else {
                fillPoly(pts, state.ring[c] % 2 === 0 ? 3 : 4);
                polyOutline(pts, 2);
                const g = CORE.cellGeom(state, c);
                const [sx, sy] = tx(g.cx, g.cy);
                if (state.kind[c] === CORE.KIND_LODE) {
                    diamond(sx, sy, Math.max(2, Math.round(3 * view.z)), 10, 11);
                } else if (state.kind[c] === CORE.KIND_POCKET) {
                    diamond(sx, sy, Math.max(1, Math.round(2 * view.z)), 8, 9);
                }
                const ratio = CORE.progressRatio(state, c);
                if (ratio > 0) {
                    const w = Math.max(3, Math.round(7 * view.z));
                    const x0 = Math.round(sx - w / 2);
                    const y0 = Math.round(sy + 2 * view.z);
                    hline(x0, y0, w, 2);
                    hline(x0, y0, Math.max(1, Math.round(w * ratio)), 12);
                }
            }
        }
    }

    function drawCursorAndTarget(state, view, tx) {
        if (view.mode === "map") {
            polyOutline(cellPoints(state, tx, state.cursor), 15);
            return;
        }
        // Current cell under the vehicle, then the cell the drill faces.
        polyOutline(cellPoints(state, tx, state.cursor), 5);
        const target = CORE.headingNeighbor(state, state.heading);
        if (target >= 0) {
            const color = state.cleared[target] ? 5 : CORE.canDrill(state, target) ? 12 : 2;
            polyOutline(cellPoints(state, tx, target), color);
        }
    }

    function drawVehicle(state, view, tx) {
        if (view.mode === "map") {
            const g = CORE.cellGeom(state, state.cursor);
            const [x, y] = tx(g.cx, g.cy);
            rectFill(x - 2, y - 2, 5, 5, 13);
            rectOutline(x - 3, y - 3, 7, 7, 15);
            px(x, y, 15);
            return;
        }
        const x = view.ax;
        const y = view.ay;
        rectFill(x - 4, y - 8, 9, 10, 13);
        rectOutline(x - 5, y - 9, 11, 12, 15);
        rectFill(x - 2, y - 6, 5, 3, 6);
        // Drill bit: the vehicle always faces screen-down.
        fillPoly([[x - 3, y + 2], [x + 3, y + 2], [x, y + 8]], 15);
    }

    function kindName(kind) {
        return kind === CORE.KIND_LODE ? "LODE" : kind === CORE.KIND_POCKET ? "POCKET" : "ROCK";
    }

    function drawHud(state) {
        rectFill(0, 108, W, 20, 1);
        hline(0, 108, W, 2);

        const left = "SHARDS " + state.shards;
        const right = "D" + (state.drill + 1) + " V" + (100 + CORE.REFINE_STEP * state.refinery) + "%";
        text(2, 109, left, 12);
        textRight(W - 2, 109, right, 13);

        const c = state.cursor;
        const prov = CORE.provinceName(state, c);
        const mult = (state.mult[state.province[c]] / 100).toFixed(1);
        const mode = state.mode === "drill" ? " " + state.heading.toUpperCase() : "";
        text(2, 115, prov + " " + mult + "X" + mode, 13);
        textRight(W - 2, 115, "CLR " + state.clearedCount, 13);

        let hint;
        if (state.message.text && state.message.until > state.tick) {
            hint = state.message.text;
        } else if (state.mode === "map") {
            if (state.cleared[c]) {
                hint = "A DRILL";
            } else if (CORE.canOpenShaft(state, c)) {
                hint = "A SHAFT+GO " + CORE.shaftCost(state, c);
            } else {
                hint = "MOVE TO FRONTIER";
            }
        } else {
            const target = CORE.headingNeighbor(state, state.heading);
            if (target < 0) {
                hint = "CORE AHEAD  B MAP";
            } else if (state.cleared[target]) {
                hint = "HOLD A ADVANCE";
            } else if (state.ring[target] > state.drill) {
                hint = "NEED DRILL " + state.ring[target] + "  DPAD TURN";
            } else {
                hint = "HOLD A " + kindName(state.kind[target]) + " " + state.value[target];
            }
        }
        text(2, 121, hint, 13);
    }

    function drawShop(state) {
        rectFill(9, 14, 110, 88, 1);
        rectOutline(9, 14, 110, 88, 6);
        text(43, 19, "SHOP", 7);
        text(14, 29, "S " + state.shards, 12);

        const rows = [
            { label: "DRILL", level: state.drill + 1, cost: CORE.drillCost(state) },
            { label: "REFINE", level: state.refinery, cost: CORE.refineCost(state) },
        ];
        for (let i = 0; i < rows.length; i++) {
            const y = 42 + i * 10;
            const selected = state.shopSel === i;
            const color = selected ? 12 : 13;
            text(14, y, (selected ? ">" : " ") + rows[i].label + " " + rows[i].level, color);
            textRight(114, y, rows[i].cost < 0 ? "MAX" : "C " + rows[i].cost, color);
        }

        text(14, 66, "DRILL=SPEED", 13);
        text(14, 74, "REFINE=VALUE", 13);
        text(14, 86, "A BUY   START CLOSE", 6);
    }

    function drawWin(state) {
        rectFill(10, 40, 108, 40, 1);
        rectOutline(10, 40, 108, 40, 6);
        text(Math.round((W - textWidth("MOTHER CRYSTAL")) / 2), 48, "MOTHER CRYSTAL", 7);
        text(Math.round((W - textWidth("WORLD CLEARED")) / 2), 58, "WORLD CLEARED", 12);
        text(Math.round((W - textWidth("PROTOTYPE END")) / 2), 68, "PROTOTYPE END", 13);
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
        const view = viewOf(state);
        const tx = transform(view);

        if (view.mode === "map") {
            drawWorldOutline(state, view, tx);
            drawCells(state, view, tx);
            drawProvinceSpokes(state, view, tx);
        } else {
            drawCells(state, view, tx);
        }
        drawCore(state, view, tx);
        drawCursorAndTarget(state, view, tx);
        drawVehicle(state, view, tx);
        drawHud(state);
        if (state.shopOpen) drawShop(state);
        if (state.won) drawWin(state);
        blit();
    }

    globalThis.CORERender = {
        init,
        draw,
        PALETTE,
        PALETTE_ROLES,
    };
})();

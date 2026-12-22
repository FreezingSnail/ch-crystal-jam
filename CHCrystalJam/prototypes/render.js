/* CH Crystal Jam prototype renderer.
 *
 * Models the device framebuffer exactly: a 128x128 byte array of palette
 * indices, blitted once per frame. No antialiasing, blending or browser
 * fonts inside the screen area. Palette entries are RGB444 (multiples of 17
 * per channel), matching the template's GFX_12BPP mode.
 */
(function () {
    "use strict";
    const CJR = globalThis.CJR;

    const W = 128;
    const H = 128;

    // 16 shared palette entries. Slots 0-5 environment/UI, 6-13 crystals
    // (body + facet pairs), 14 danger, 15 black.
    const PALETTE = [
        "#111133", // 0  background
        "#222244", // 1  HUD panel
        "#333366", // 2  hex outline / sweep trail
        "#7788aa", // 3  ice dark
        "#ccddff", // 4  ice light / HUD text
        "#ffffff", // 5  sweep line / pop flash
        "#00cccc", // 6  cyan body
        "#99ffff", // 7  cyan facet
        "#dd0099", // 8  magenta body
        "#ff99dd", // 9  magenta facet
        "#ddaa00", // 10 amber body
        "#ffee88", // 11 amber facet
        "#22cc44", // 12 green body
        "#99ff99", // 13 green facet
        "#6633ff", // 14 violet body
        "#bbaaff", // 15 violet facet
    ];
    const PALETTE_ROLES = [
        "background",
        "HUD panel",
        "hex outline",
        "ice dark",
        "ice light / HUD",
        "sweep / flash",
        "cyan body",
        "cyan facet",
        "magenta body",
        "magenta facet",
        "amber body",
        "amber facet",
        "green body",
        "green facet",
        "violet body",
        "violet facet",
    ];

    const BODY = [6, 8, 10, 12, 14];
    const FACET = [7, 9, 11, 13, 15];

    // Distinct facet silhouettes so colour is never the only cue.
    const GLYPHS = [
        [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1]],
        [[-2, 0], [-1, 0], [0, 0], [1, 0], [2, 0]],
        [[0, -2], [0, -1], [0, 0], [0, 1], [0, 2]],
        [[-2, -2], [-1, -1], [0, 0], [1, 1], [2, 2], [-2, 2], [-1, 1], [1, -1], [2, -2]],
        [[-1, -1], [0, -1], [1, -1], [-1, 0], [1, 0], [-1, 1], [0, 1], [1, 1]],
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
        ctx = canvas.getContext("2d");
        image = ctx.createImageData(W, H);
        for (let i = 0; i < W * H; i++) {
            const c = rgb[PALETTE.length - 1];
            image.data[i * 4] = c[0];
            image.data[i * 4 + 1] = c[1];
            image.data[i * 4 + 2] = c[2];
            image.data[i * 4 + 3] = 255;
        }
    }

    function px(x, y, idx) {
        x |= 0;
        y |= 0;
        if (x < 0 || x >= W || y < 0 || y >= H) return;
        fb[y * W + x] = idx;
    }

    function rectFill(x, y, w, h, idx) {
        for (let yy = y; yy < y + h; yy++) {
            for (let xx = x; xx < x + w; xx++) px(xx, yy, idx);
        }
    }

    function hline(x, y, w, idx) {
        for (let xx = x; xx < x + w; xx++) px(xx, y, idx);
    }

    function text(x, y, str, idx, scale) {
        scale = scale || 1;
        let cx = x;
        for (let k = 0; k < str.length; k++) {
            const glyph = FONT[str[k]] || FONT[str[k].toUpperCase()] || FONT[" "];
            const w = glyph[0].length;
            for (let row = 0; row < 5; row++) {
                const bits = glyph[row];
                for (let col = 0; col < w; col++) {
                    if (bits[col] === "1") {
                        rectFill(cx + col * scale, y + row * scale, scale, scale, idx);
                    }
                }
            }
            cx += (w + 1) * scale;
        }
    }

    function textWidth(str, scale) {
        let w = 0;
        for (let k = 0; k < str.length; k++) {
            const glyph = FONT[str[k]] || FONT[str[k].toUpperCase()] || FONT[" "];
            w += glyph[0].length + 1;
        }
        return (w - 1) * (scale || 1);
    }

    function inHex(x, y, cx, cy, rad) {
        const dx = Math.abs(x + 0.5 - cx);
        const dy = Math.abs(y + 0.5 - cy);
        return dx + dy / Math.sqrt(3) <= rad;
    }

    function drawCell(cx, cy, color) {
        if (color < 0) return;
        const body = BODY[color];
        const facet = FACET[color];
        const x0 = Math.floor(cx - CJR.R) - 1;
        const x1 = Math.ceil(cx + CJR.R) + 1;
        const y0 = Math.floor(cy - CJR.HEX_H / 2) - 1;
        const y1 = Math.ceil(cy + CJR.HEX_H / 2) + 1;
        for (let y = y0; y <= y1; y++) {
            for (let x = x0; x <= x1; x++) {
                const dx = x + 0.5 - cx;
                const dy = y + 0.5 - cy;
                const d = Math.abs(dx) + Math.abs(dy) / Math.sqrt(3);
                if (d > CJR.R) continue;
                px(x, y, d > CJR.R - 1.3 ? 2 : body);
            }
        }
        const glyph = GLYPHS[color];
        const gx = Math.round(cx);
        const gy = Math.round(cy);
        for (let k = 0; k < glyph.length; k++) {
            px(gx + glyph[k][0], gy + glyph[k][1], facet);
        }
    }

    function outlineCell(cx, cy, idx) {
        const x0 = Math.floor(cx - CJR.R) - 1;
        const x1 = Math.ceil(cx + CJR.R) + 1;
        const y0 = Math.floor(cy - CJR.HEX_H / 2) - 1;
        const y1 = Math.ceil(cy + CJR.HEX_H / 2) + 1;
        for (let y = y0; y <= y1; y++) {
            for (let x = x0; x <= x1; x++) {
                const dx = x + 0.5 - cx;
                const dy = y + 0.5 - cy;
                const d = Math.abs(dx) + Math.abs(dy) / Math.sqrt(3);
                if (d > CJR.R || d <= CJR.R - 1.3) continue;
                px(x, y, idx);
            }
        }
    }

    function drawBoard(state) {
        for (let r = 0; r < CJR.ROWS; r++) {
            for (let c = 0; c < CJR.COLS; c++) {
                const i = r * CJR.COLS + c;
                drawCell(CJR.cellX(i), CJR.cellY(i), state.colors[i]);
            }
        }
    }

    function drawSweep(state) {
        const x = Math.round(CJR.BOARD_LEFT + state.sweepT * CJR.BOARD_W);
        for (let y = 2; y <= 120; y++) {
            px(x, y, 5);
            if ((y + state.ticks * 3) % 12 < 3) px(x - 1, y, 7);
            px(x - 2, y, 2);
        }
    }

    function drawCursor(state) {
        const group = CJR.currentGroup(state);
        const valid = CJR.groupValid(state, group);
        const idx = valid ? 4 : (((state.ticks >> 2) & 1) ? 5 : 3);
        for (let k = 0; k < group.length; k++) {
            outlineCell(CJR.cellX(group[k]), CJR.cellY(group[k]), idx);
        }
        if (state.mode === CJR.MODE_TRIAD) {
            const v = state.cursorVert;
            const vx = Math.round(CJR.vertX[v]);
            const vy = Math.round(CJR.vertY[v]);
            px(vx, vy - 2, 5);
            px(vx + 1, vy - 1, 5);
            px(vx + 2, vy, 5);
            px(vx + 1, vy + 1, 5);
            px(vx, vy + 2, 5);
            px(vx - 1, vy + 1, 5);
            px(vx - 2, vy, 5);
            px(vx - 1, vy - 1, 5);
        } else {
            const i = state.cursorCell;
            const cx = Math.round(CJR.cellX(i));
            const cy = Math.round(CJR.cellY(i));
            px(cx, cy, idx);
            px(cx - 1, cy, idx);
            px(cx + 1, cy, idx);
            px(cx, cy - 1, idx);
            px(cx, cy + 1, idx);
        }
    }

    function drawEffects(state) {
        for (let k = 0; k < state.effects.length; k++) {
            const e = state.effects[k];
            const r = 1 + Math.floor((CJR.EFFECT_TICKS - e.t) / 4);
            const ex = Math.round(e.x);
            const ey = Math.round(e.y);
            for (let d = -r; d <= r; d++) {
                px(ex + d, ey, 5);
                px(ex, ey + d, 5);
            }
        }
    }

    function drawHud(state) {
        rectFill(0, 120, W, 8, 1);
        hline(0, 120, W, 2);
        const score = String(Math.min(state.score, 999999)).padStart(6, "0");
        text(2, 122, score, 4);
        text(28, 122, "L" + state.level, 4);
        text(44, 122, state.mode === CJR.MODE_RING ? "R" : "T", 4);
        const clearIdx = state.sweepClears >= state.need ? 13 : (state.sweepClears > 0 ? 4 : 3);
        text(52, 122, state.sweepClears + "/" + state.need, clearIdx);
        for (let r = 0; r < CJR.JAM_MAX; r++) {
            const filled = r < state.jam;
            let idx = filled ? 4 : 2;
            if (filled && state.jam >= CJR.JAM_MAX - 2 && ((state.ticks >> 3) & 1)) idx = 5;
            rectFill(98 + r * 3, 122, 2, 3, idx);
        }
    }

    function overlay(title, subtitle) {
        rectFill(12, 46, 104, 34, 1);
        hline(12, 46, 104, 5);
        hline(12, 79, 104, 5);
        for (let y = 46; y <= 79; y++) {
            px(12, y, 5);
            px(115, y, 5);
        }
        text(Math.round((W - textWidth(title, 2)) / 2), 52, title, 5, 2);
        text(Math.round((W - textWidth(subtitle, 1)) / 2), 68, subtitle, 4);
    }

    function draw(state) {
        fb.fill(0);
        drawBoard(state);
        drawSweep(state);
        drawCursor(state);
        drawEffects(state);
        drawHud(state);
        if (state.paused) overlay("PAUSE", "START RESUME");
        if (state.over) overlay("JAMMED", "A NEW RUN");
        const data = image.data;
        for (let i = 0; i < W * H; i++) {
            const c = rgb[fb[i]];
            data[i * 4] = c[0];
            data[i * 4 + 1] = c[1];
            data[i * 4 + 2] = c[2];
            data[i * 4 + 3] = 255;
        }
        ctx.putImageData(image, 0, 0);
    }

    globalThis.CJRender = {
        init,
        draw,
        PALETTE,
        PALETTE_ROLES,
    };
})();

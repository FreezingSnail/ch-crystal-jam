/* CH Crystal Jam prototype shell: fixed-step loop, keyboard mapping, page UI. */
(function () {
    "use strict";
    const CJR = globalThis.CJR;
    const CJRender = globalThis.CJRender;

    const TICK_MS = 1000 / CJR.TICK_RATE;

    const screen = document.getElementById("screen");
    const stats = document.getElementById("stats");
    const seedLabel = document.getElementById("seed");
    const modeLabel = document.getElementById("mode");
    const paletteList = document.getElementById("palette");
    const newSeedButton = document.getElementById("new-seed");

    const params = new URLSearchParams(location.search);
    const seedParam = params.get("seed");
    const seed = seedParam !== null ? (parseInt(seedParam, 10) >>> 0) : ((Math.random() * 0x100000000) >>> 0);

    let state = CJR.newGame(seed);

    // Prototype tester helpers: deterministic pre-run and mode selection.
    if (params.get("mode") === "triad") CJR.toggleMode(state);
    const preTicks = Math.min(36000, Math.max(0, parseInt(params.get("t"), 10) || 0));
    for (let i = 0; i < preTicks; i++) CJR.tick(state, {});

    CJRender.init(screen);
    seedLabel.textContent = String(state.seed);
    modeLabel.textContent = state.mode === CJR.MODE_RING ? "RING-6" : "TRIAD-3";

    const held = {
        left: false, right: false, up: false, down: false,
        a: false, b: false, select: false, start: false,
    };
    const KEYMAP = {
        ArrowLeft: "left",
        ArrowRight: "right",
        ArrowUp: "up",
        ArrowDown: "down",
        z: "a",
        Z: "a",
        x: "b",
        X: "b",
        Shift: "select",
        Enter: "start",
    };

    function setHeld(key, value) {
        if (!(key in held)) return false;
        held[key] = value;
        return true;
    }

    window.addEventListener("keydown", (event) => {
        const action = KEYMAP[event.key];
        if (!action) return;
        event.preventDefault();
        if (event.repeat) return;
        setHeld(action, true);
    }, { passive: false });

    window.addEventListener("keyup", (event) => {
        const action = KEYMAP[event.key];
        if (!action) return;
        event.preventDefault();
        setHeld(action, false);
    }, { passive: false });

    window.addEventListener("blur", () => {
        for (const key of Object.keys(held)) held[key] = false;
    });

    newSeedButton.addEventListener("click", () => {
        const next = (Math.random() * 0x100000000) >>> 0;
        location.search = "?seed=" + next;
    });

    for (let i = 0; i < CJRender.PALETTE.length; i++) {
        const swatch = document.createElement("div");
        swatch.className = "swatch";
        swatch.title = CJRender.PALETTE_ROLES[i];
        const chip = document.createElement("span");
        chip.className = "chip";
        chip.style.background = CJRender.PALETTE[i];
        const label = document.createElement("span");
        label.className = "swatch-label";
        label.textContent = String(i).padStart(2, "0") + " " + CJRender.PALETTE_ROLES[i];
        swatch.append(chip, label);
        paletteList.append(swatch);
    }

    let last = performance.now();
    let acc = 0;
    let uiTick = 0;

    function updateStats() {
        stats.textContent =
            "score " + state.score +
            " | level " + state.level +
            " | clears " + state.sweepClears + "/" + state.need +
            " | sweeps " + state.sweeps +
            " | jam " + state.jam + "/" + CJR.JAM_MAX;
    }

    function frame(now) {
        let dt = now - last;
        last = now;
        if (dt > 250) dt = 250;
        acc += dt;

        let steps = 0;
        while (acc >= TICK_MS && steps < 6) {
            CJR.tick(state, held);
            acc -= TICK_MS;
            steps++;
        }

        CJRender.draw(state);

        if (++uiTick % 6 === 0) {
            updateStats();
            modeLabel.textContent = state.mode === CJR.MODE_RING ? "RING-6" : "TRIAD-3";
        }

        requestAnimationFrame(frame);
    }

    updateStats();
    requestAnimationFrame(frame);
})();

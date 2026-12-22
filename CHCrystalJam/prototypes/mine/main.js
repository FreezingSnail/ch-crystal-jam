/* Coreward prototype shell: fixed-step loop, keyboard mapping, page UI. */
(function () {
    "use strict";
    const CORE = globalThis.CORE;
    const RENDER = globalThis.CORERender;

    const TICK_MS = 1000 / CORE.TICK_RATE;

    const screen = document.getElementById("screen");
    const seedLabel = document.getElementById("seed");
    const stats = document.getElementById("stats");
    const paletteList = document.getElementById("palette");
    const newSeedButton = document.getElementById("new-seed");

    const params = new URLSearchParams(location.search);
    const seedParam = params.get("seed");
    const seed = seedParam !== null ? (parseInt(seedParam, 10) >>> 0) : ((Math.random() * 0x100000000) >>> 0);

    let state = CORE.newGame(seed);

    // Prototype tester helpers: deterministic pre-run and starting view.
    const preTicks = Math.min(36000, Math.max(0, parseInt(params.get("t"), 10) || 0));
    for (let i = 0; i < preTicks; i++) CORE.tick(state, {});
    if (params.get("scene") === "drill") {
        state.mode = "drill";
        state.heading = "in";
    }

    RENDER.init(screen);
    seedLabel.textContent = String(state.seed);

    for (let i = 0; i < RENDER.PALETTE.length; i++) {
        const swatch = document.createElement("span");
        swatch.className = "swatch";
        const chip = document.createElement("span");
        chip.className = "chip";
        chip.style.background = RENDER.PALETTE[i];
        const label = document.createElement("span");
        label.textContent = i + " " + RENDER.PALETTE_ROLES[i];
        swatch.appendChild(chip);
        swatch.appendChild(label);
        paletteList.appendChild(swatch);
    }

    const held = {
        left: false, right: false, up: false, down: false,
        a: false, b: false, select: false, start: false,
    };
    const KEYMAP = {
        arrowleft: "left",
        arrowright: "right",
        arrowup: "up",
        arrowdown: "down",
        w: "up",
        s: "down",
        a: "left",
        d: "right",
        z: "a",
        x: "b",
        shift: "select",
        enter: "start",
    };

    window.addEventListener("keydown", (event) => {
        const action = KEYMAP[event.key.toLowerCase()];
        if (!action) return;
        event.preventDefault();
        if (event.repeat) return;
        held[action] = true;
    }, { passive: false });

    window.addEventListener("keyup", (event) => {
        const action = KEYMAP[event.key.toLowerCase()];
        if (!action) return;
        event.preventDefault();
        held[action] = false;
    }, { passive: false });

    window.addEventListener("blur", () => {
        for (const key of Object.keys(held)) held[key] = false;
    });

    newSeedButton.addEventListener("click", () => {
        const next = (Math.random() * 0x100000000) >>> 0;
        const url = new URL(location.href);
        url.searchParams.set("seed", String(next));
        location.href = url.toString();
    });

    let last = performance.now();
    let acc = 0;
    let frameCount = 0;

    function updatePage() {
        const secs = Math.floor(state.tick / CORE.TICK_RATE);
        const clock = String(Math.floor(secs / 60)).padStart(2, "0") + ":" + String(secs % 60).padStart(2, "0");
        stats.textContent =
            clock + " · shards " + state.shards +
            " · drill tier " + (state.drill + 1) +
            " · refinery " + state.refinery +
            " · cleared " + state.clearedCount + "/" + state.cells +
            " · " + (state.mode === "drill" ? "drill " + state.heading : "map");
        if (state.shopOpen) {
            stats.textContent += " · SHOP";
        }
    }

    function frame(now) {
        const dt = Math.min(250, now - last);
        last = now;
        acc += dt;
        let steps = 0;
        while (acc >= TICK_MS && steps < 8) {
            CORE.tick(state, held);
            acc -= TICK_MS;
            steps++;
        }
        RENDER.draw(state);
        if ((frameCount++ & 7) === 0) updatePage();
        requestAnimationFrame(frame);
    }

    updatePage();
    requestAnimationFrame(frame);
})();

/* Coreward drilling slice shell: fixed-step loop, keyboard mapping, page UI. */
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

    // Tester helpers: deterministic pre-run with no input, or holding A+down.
    const preTicks = Math.min(36000, Math.max(0, parseInt(params.get("t"), 10) || 0));
    for (let i = 0; i < preTicks; i++) CORE.tick(state, {});
    const preDrill = Math.min(36000, Math.max(0, parseInt(params.get("drill"), 10) || 0));
    for (let i = 0; i < preDrill; i++) CORE.tick(state, { a: true, down: true });

    RENDER.init(screen);
    seedLabel.textContent = String(state.seed);

    const blocks = [
        [CORE.EMPTY, "Empty tunnel", "Open space the rig can travel through."],
        [CORE.DIRT, "Dirt", "Quick to drill; no crystal payout."],
        [CORE.ROCK, "Rock", "Takes longer to drill than dirt."],
        [CORE.POCKET, "Crystal pocket", "Adds one crystal to cargo when drilled."],
        [CORE.LODE, "Crystal lode", "Rare, tougher crystal with a larger payout."],
        [CORE.BEDROCK, "Bedrock", "Cannot be drilled; find another route."],
        [CORE.BREAKER, "Chain breaker", "Resets your chain when broken."],
        [CORE.LOOSE, "Loose rock", "Shakes and falls when its support is removed."],
    ];
    const catalog = document.getElementById("block-catalog");
    for (const [kind, name, description] of blocks) {
        const entry = document.createElement("div");
        entry.className = "block-entry";
        const sample = document.createElement("canvas");
        sample.width = sample.height = CORE.TILE / 2;
        sample.setAttribute("aria-hidden", "true");
        RENDER.drawBlockSample(sample, kind);
        const details = document.createElement("div");
        const title = document.createElement("strong");
        title.textContent = name;
        const text = document.createElement("div");
        text.textContent = description;
        details.append(title, text);
        entry.append(sample, details);
        catalog.appendChild(entry);
    }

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
        a: false, b: false, select: false, start: false, aim: null,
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
        c: "select",
        enter: "start",
    };

    window.addEventListener("keydown", (event) => {
        const rect = screen.getBoundingClientRect();
        if (event.defaultPrevented || rect.bottom <= 0 || rect.top >= window.innerHeight || event.target.matches("a,select,input,button")) return;
        const action = KEYMAP[event.key.toLowerCase()];
        if (!action) return;
        event.preventDefault();
        if (event.repeat) return;
        held[action] = true;
        if (CORE.DIRS.includes(action)) held.aim = action;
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
        stats.textContent =
            (state.docked ? "DOCK" : "depth " + state.row + "/" + CORE.WIN_DEPTH + " m") +
            " · cargo " + state.cargo + "/" + state.cargoCapacity +
            " (" + state.cargoValue + " shards)" +
            " · bank " + state.shards +
            " · shaft " + state.launch.r + " m" +
            " · explored " + state.maxDepth + " m" +
            (state.autoDrills.size > 0 ? " · auto-drills " + state.autoDrills.size : "") +
            (state.streak > 0 ? " · chain " + state.streak + " ×" + CORE.streakMultiplier(state.streak) : "") +
            (state.paused ? " · PAUSED" : "") +
            (state.won ? " · CORE SAMPLE" : "");
    }

    function frame(now) {
        const dt = Math.min(250, now - last);
        last = now;
        acc += dt;
        let steps = 0;
        while (acc >= TICK_MS && steps < 8) {
            CORE.tick(state, held);
            held.aim = null;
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

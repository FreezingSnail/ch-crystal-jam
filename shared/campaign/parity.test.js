"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { execFileSync } = require("node:child_process");
const G = require("./rules.js");
require("./reactions.js");

const root = path.resolve(__dirname, "..", "..", "CHCrystalJam");
const fixturePath = path.join(root, "tools", "puzzles", "tests", "data", "parity_cases.txt");
const puzzlesCwd = path.join(root, "tools", "puzzles");
const keys = { U: "up", R: "right", D: "down", L: "left" };
const tileSymbols = new Set([..."srgado+tqw"]);
const LAB_NAMES = {
    topaz_fan: "Topaz fan",
    aqua_split: "Aqua split",
    rose_windows: "Rose windows",
    prism_relay: "Prism relay",
};
const ORIGINAL_FIXTURE_NAMES = new Set([
    "width1_tunnel_ruby_amethyst",
    "width2_amethyst_fifo_turn",
    "field_30x30_index_899_tunnel",
    "field_90x10_full_row_tunnel",
]);

function parseCases() {
    const out = [];
    for (const line of fs.readFileSync(fixturePath, "utf8").split("\n")) {
        if (!line || line.startsWith("#")) continue;
        const fields = line.split("\t");
        assert.equal(fields.length, 7, line);
        const steps = fields[4].split(";").filter(Boolean).map(raw => {
            const p = raw.split(":");
            assert.equal(p.length, 8, raw);
            return {
                letter: p[0],
                action: p[1],
                from: Number(p[2]),
                to: Number(p[3]),
                cost: Number(p[4]),
                energy_before: Number(p[5]),
                energy_after: Number(p[6]),
                cleared: p[7] ? p[7].split(",").map(Number) : [],
            };
        });
        out.push({
            name: fields[0],
            budget: Number(fields[1]),
            min_energy: Number(fields[2]),
            route: fields[3],
            steps,
            cleared: fields[5] ? fields[5].split(",").map(Number) : [],
            rows: fields[6].split("/"),
        });
    }
    return out;
}

function rustBinary() {
    execFileSync("cargo", ["build", "--locked", "--release", "--bin", "puzzles"], {
        cwd: puzzlesCwd,
        stdio: "ignore",
    });
    return path.join(puzzlesCwd, "target", "release", "puzzles");
}

function clearedCells(level, board) {
    const original = level.rows.join("");
    const cleared = [];
    for (let i = 0; i < original.length; i++) {
        if (tileSymbols.has(original[i]) && board[i] === ".") cleared.push(i);
    }
    return cleared;
}

function replayBrowser(level) {
    const state = G.create(0, 0, {
        name: level.name,
        rows: level.rows,
        limit: level.budget,
        conductive: true,
    });
    const steps = [];
    for (const c of level.route) {
        const prev = state.pos;
        const before = state.left;
        G.input(state, keys[c]);
        let action = "walk";
        let cost = 0;
        let cleared = [];
        if (state.pos === prev) {
            const target = G.target(state);
            assert.ok(target && target.i >= 0, `${level.name} target ${c}`);
            action = "cut";
            cost = target.cost;
            cleared = [...new Set([target.i, ...target.hit])].sort((a, b) => a - b);
            G.input(state, "a");
        }
        steps.push({
            letter: c,
            action,
            from: prev,
            to: state.pos,
            cost,
            energy_before: before,
            energy_after: state.left,
            cleared,
        });
    }
    assert.equal(state.won, true, `${level.name} browser replay must win`);
    assert.equal(level.route.length, steps.length);
    return { state, steps };
}

function rustReplay(binary, level, tempDir) {
    const browser = replayBrowser(level);
    const changed = clearedCells(level, browser.state.board);
    const original = level.rows.join("");
    const crystals = [...original].filter(c => "srgatqw".includes(c)).length;
    const file = path.join(tempDir, `${level.name}.txt`);
    const content = [
        `name=${level.name}`,
        "region=0",
        "level=0",
        `budget=${level.budget}`,
        `spent=${level.budget - browser.state.left}`,
        `route=${level.route}`,
        `changed=${changed.join(",")}`,
        `crystal_count=${crystals}`,
        "rows=",
        ...level.rows,
        "",
    ].join("\n");
    fs.writeFileSync(file, content);
    const output = execFileSync(binary, ["replay", file, "--trace"], {
        cwd: puzzlesCwd,
        encoding: "utf8",
    });
    const lines = output.trim().split("\n");
    const fields = Object.fromEntries(lines.filter(l => /^\w+=/.test(l)).map(l => {
        const i = l.indexOf("=");
        return [l.slice(0, i), l.slice(i + 1)];
    }));
    const steps = lines.filter(l => l.startsWith("trace ")).map(line => {
        const m = /^trace (\d+) (\w) (walk|cut) from=(\d+) to=(\d+) cost=(\d+) energy=(\d+)->(\d+) cleared=(.*)$/.exec(line);
        assert.ok(m, line);
        return {
            letter: m[2],
            action: m[3],
            from: Number(m[4]),
            to: Number(m[5]),
            cost: Number(m[6]),
            energy_before: Number(m[7]),
            energy_after: Number(m[8]),
            cleared: m[9] ? m[9].split(",").map(Number) : [],
        };
    });
    return { fields, steps };
}

const binary = rustBinary();
const tempDir = fs.mkdtempSync(path.join(os.tmpdir(), "coreward-parity-"));
process.on("exit", () => fs.rmSync(tempDir, { recursive: true, force: true }));

for (const level of parseCases()) {
    test(`${level.name} matches browser and Rust traces and search`, () => {
        const browser = replayBrowser(level);
        assert.deepEqual(browser.steps, level.steps, `${level.name} browser trace`);
        assert.deepEqual(
            clearedCells(level, browser.state.board),
            level.cleared,
            `${level.name} browser cleared`,
        );

        const rust = rustReplay(binary, level, tempDir);
        assert.equal(
            Number(rust.fields.spent),
            level.budget - browser.state.left,
            `${level.name} Rust spent`,
        );
        assert.equal(rust.fields.won, "true", `${level.name} Rust won`);
        assert.deepEqual(rust.steps, level.steps, `${level.name} Rust trace`);

        const solved = execFileSync(binary, ["solve"], {
            cwd: puzzlesCwd,
            encoding: "utf8",
            input: `${level.rows.join("\n")}\n`,
        });
        const solvedFields = Object.fromEntries(solved.trim().split("\n").map(l => {
            const i = l.indexOf("=");
            return [l.slice(0, i), l.slice(i + 1)];
        }));
        assert.equal(solvedFields.result, "solved", `${level.name} Rust search`);
        assert.equal(
            Number(solvedFields.minimum_energy),
            level.min_energy,
            `${level.name} Rust minimum`,
        );
    });
}

test("lab fixtures match the canonical reactions.js lab boards", () => {
    const canonical = globalThis.CorewardReactions;
    assert.ok(Array.isArray(canonical), "reactions.js exposes CorewardReactions");
    const specialLabs = canonical.filter(b => /[tqw]/.test(b.gems));
    assert.deepEqual(
        specialLabs.map(b => b.name).sort(),
        Object.values(LAB_NAMES).sort(),
        "canonical reactions.js special-gem labs are exactly the four required labs",
    );

    const cases = parseCases();
    for (const [fixtureName, sourceName] of Object.entries(LAB_NAMES)) {
        const source = canonical.find(b => b.name === sourceName);
        assert.ok(source, `canonical lab ${sourceName} exists`);
        const fixture = cases.find(c => c.name === fixtureName);
        assert.ok(fixture, `fixture ${fixtureName} exists`);
        assert.deepEqual(fixture.rows, source.rows, `${fixtureName} rows drift`);
        assert.equal(fixture.route, source.route, `${fixtureName} route drift`);
        assert.equal(fixture.budget, source.limit, `${fixtureName} budget drift`);
    }

    const labFixtureNames = cases
        .map(c => c.name)
        .filter(name => !ORIGINAL_FIXTURE_NAMES.has(name));
    assert.deepEqual(
        [...labFixtureNames].sort(),
        Object.keys(LAB_NAMES).sort(),
        "fixture lab cases are exactly the four canonical labs, each once",
    );
    assert.equal(cases.length, 8, "four original fixtures plus four lab fixtures");
});

test("Prism relay openings: direct right wastes energy, indirect up saves one", () => {
    const board = globalThis.CorewardReactions.find(b => b.name === "Prism relay");
    assert.ok(board, "Prism relay exists");

    const direct = G.create(board.mode, 0, board);
    G.input(direct, "right");
    assert.equal(G.target(direct).cost, 2);
    G.input(direct, "a");
    assert.equal(direct.left, 0, "direct right spends both energy");
    assert.equal(G.count(direct), 0, "direct right clears every gem");
    assert.equal(direct.board[12], "d", "direct right leaves the exit dirt intact");
    assert.equal(direct.won, false, "direct right cannot reach the exit");

    const indirect = G.create(board.mode, 0, board);
    G.input(indirect, "up");
    assert.equal(G.target(indirect).cost, 1);
    G.input(indirect, "a");
    assert.equal(indirect.left, 1, "indirect up leaves one energy");
    assert.equal(G.count(indirect), 0, "indirect up clears every gem");
    assert.equal(indirect.board[12], "d", "indirect up leaves the exit dirt intact");
    assert.equal(indirect.won, false, "indirect up still needs the dirt cut");

    const canonical = G.create(board.mode, 0, board);
    for (const step of board.route) {
        const prev = canonical.pos;
        G.input(canonical, keys[step]);
        if (canonical.pos === prev) G.input(canonical, "a");
    }
    assert.equal(canonical.won, true, "canonical Prism relay route wins");
    assert.equal(canonical.left, 0, "canonical Prism relay route spends the full budget");
});

"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const G = require("./rules.js");
require("./lessons.js");

const directions = { U: "up", R: "right", D: "down", L: "left" };

function canWin(state, budget, cache = new Set()) {
    const key = budget + ":" + state.pos + ":" + state.board.join("");
    if (cache.has(key)) return false;
    cache.add(key);

    const reachable = new Set([state.pos]);
    const queue = [state.pos];
    for (let n = 0; n < queue.length; n++) {
        for (const direction of [-state.width, state.width, -1, 1]) {
            const cell = G.next(queue[n], direction, state.width, state.height);
            if (cell >= 0 && [".", ">"].includes(state.board[cell]) && !reachable.has(cell)) {
                reachable.add(cell);
                queue.push(cell);
            }
        }
    }
    if (!G.count(state) && [...reachable].some(cell => state.board[cell] === ">")) return true;

    for (const pos of reachable) {
        for (const aim of [-state.width, state.width, -1, 1]) {
            const target = G.next(pos, aim, state.width, state.height);
            if (target < 0 || [".", ">"].includes(state.board[target])) continue;
            const price = G.terrain[state.board[target]][1];
            if (price > budget) continue;

            const board = state.board.slice();
            board[target] = ".";
            for (const cell of G.target({ ...state, pos, aim }).hit) board[cell] = ".";
            if (canWin({ ...state, pos: target, board }, budget - price, cache)) return true;
        }
    }
    return false;
}

for (const board of globalThis.CorewardLessons) {
    test(board.name + " lesson route and minimum", () => {
        assert.ok(board.rows.length <= 8 && board.rows[0].length <= 10);
        assert.ok(board.rows.every(row => row.length === board.rows[0].length));
        assert.deepEqual(new Set(board.rows.join("").split("").filter(G.gem)), new Set(board.gems));

        const initial = G.create(board.mode, 0, board);
        G.input(initial, "a");
        assert.ok(G.count(initial) > 0, "default strike must leave a decision");

        const state = G.create(board.mode, 0, board);
        for (const direction of board.route) {
            const previous = state.pos;
            G.input(state, directions[direction]);
            if (state.pos === previous) G.input(state, "a");
        }
        assert.equal(G.count(state), 0);
        assert.equal(state.won, true);
        assert.equal(state.left, board.limit - board.minimum);

        assert.equal(canWin(G.create(board.mode, 0, board), board.minimum), true, "authored minimum must work");
        assert.equal(canWin(G.create(board.mode, 0, board), board.minimum - 1), false, "a cheaper plan exists");
    });
}

// Count gems, not dirt, in each preview and make sure the cut matches.
function play(board, route) {
    const state = G.create(board.mode, 0, board);
    const clears = [];
    for (const dir of route) {
        const previous = state.pos;
        G.input(state, directions[dir]);
        if (state.pos !== previous) continue;
        const before = G.count(state);
        const preview = G.target(state).hit.filter(i => G.gem(state.board[i])).length;
        G.input(state, "a");
        assert.notEqual(state.pos, previous, board.name + " blocked");
        assert.equal(before - G.count(state), preview);
        if (preview) clears.push(preview);
    }
    assert.ok(state.won, board.name);
    return { clears, spent: board.limit - state.left };
}

test("each opening offers a different first strike and a recoverable alternative", () => {
    const opening = globalThis.CorewardLessons.slice(0, 4);
    assert.deepEqual(opening.map(b => b.gems), ["s", "r", "g", "a"]);
    const choices = [
        // Perfect gem clears, alternate route, alternate gem clears, energy spent
        [[2, 4], "RULDRRR", [4, 2], 3],
        [[2, 1], "DLRURDLLD", [1, 2], 3],
        [[2], "RUUDDRR", [1, 1], 4],
        [[7], "RRRLLLULL", [2, 2, 3], 4],
    ];
    for (const [index, board] of opening.entries()) {
        const [clears, alternate, otherClears, spent] = choices[index];
        assert.ok(board.rows.length <= 4 && board.rows[0].length <= 7);
        assert.ok(board.route.length >= 2 && board.route.length <= 5);
        assert.equal(board.minimum, 2);
        assert.notEqual(board.route[0], alternate[0]);
        assert.deepEqual(play(board, board.route), { clears, spent: 2 });
        assert.deepEqual(play(board, alternate), { clears: otherClears, spent });

        // A single press in the default direction must leave a decision.
        const state = G.create(board.mode, 0, board);
        const gems = G.count(state);
        G.input(state, "a");
        assert.ok(G.count(state) > 0 && G.count(state) < gems, board.name);
    }
});

test("early Medium pairs can be tackled as separate groups", () => {
    for (const board of globalThis.CorewardPractice.slice(0, 4)) {
        const { clears, spent } = play(board, board.route);
        assert.ok(clears.length >= 2, board.name);
        assert.equal(spent, board.minimum);
    }
});

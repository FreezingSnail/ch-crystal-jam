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
        for (const direction of Object.values(G.dirs)) {
            const cell = G.next(queue[n], direction, state.width, state.height);
            if (cell >= 0 && [".", ">"].includes(state.board[cell]) && !reachable.has(cell)) {
                reachable.add(cell);
                queue.push(cell);
            }
        }
    }
    if (!G.count(state) && [...reachable].some(cell => state.board[cell] === ">")) return true;

    for (const pos of reachable) {
        for (const aim of Object.values(G.dirs)) {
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
        assert.equal(board.rows.length, 8);
        assert.ok(board.rows.every(row => row.length === 9));
        assert.deepEqual(new Set(board.rows.join("").split("").filter(G.gem)), new Set(board.gems));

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

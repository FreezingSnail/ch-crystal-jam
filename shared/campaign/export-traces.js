"use strict";

// Deterministic host exporter for Coreward replay traces.
// Reads the reviewed browser sources only (rules.js + lessons.js +
// generated-campaign.js). Never runs generation, build-campaign or network.

const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

const HERE = __dirname;
const PROJECT = path.resolve(HERE, "..", "..", "CHCrystalJam");
const TRACE_PATH = path.join(PROJECT, "tst", "coreward_traces.txt");

const EXPECTED_COUNTS = [
  ["CorewardLessons", 12],
  ["CorewardPractice", 8],
  ["CorewardMedium", 6],
  ["CorewardHard", 16],
];
const EXPECTED_TOTAL = 42;

function fail(message) {
  throw new Error(message);
}

function loadBrowser() {
  const context = vm.createContext({});
  for (const file of ["rules.js", "lessons.js", "generated-campaign.js"]) {
    const filename = path.join(HERE, file);
    const source = fs.readFileSync(filename, "utf8");
    vm.runInContext(source, context, { filename: file });
  }
  const G = context.Puzzles;
  if (!G || typeof G.create !== "function" || typeof G.input !== "function") {
    fail("rules.js did not expose the puzzle API");
  }
  return { G, context };
}

function dirKey(ch) {
  switch (ch) {
    case "U":
      return "up";
    case "R":
      return "right";
    case "D":
      return "down";
    case "L":
      return "left";
    default:
      fail(`bad direction character ${JSON.stringify(ch)}`);
  }
}

function aimCode(state) {
  const aim = state.aim;
  const w = state.width;
  if (w <= 1) fail(`width ${w} makes aim ambiguous`);
  if (aim === -w) return 0; // UP
  if (aim === 1) return 1; // RIGHT
  if (aim === w) return 2; // DOWN
  if (aim === -1) return 3; // LEFT
  fail(`unknown aim offset ${aim} for width ${w}`);
}

function messageCode(message) {
  if (message === "" || message === undefined) return [0, 0];
  if (message === "BEDROCK") return [1, 0];
  if (message === "COLLECT ALL GEMS") return [3, 0];
  if (message === "NO CUTS TO UNDO") return [4, 0];
  const need = /^NEED (\d+) ENERGY/.exec(message);
  if (need) return [2, Number(need[1])];
  fail(`unmapped browser message ${JSON.stringify(message)}`);
}

function stateFields(state) {
  const aim = aimCode(state);
  const [msg, msgArg] = messageCode(state.message);
  const won = state.won ? 1 : 0;
  const cuts = Array.isArray(state.history) ? state.history.length : 0;
  return [
    state.pos,
    aim,
    state.left,
    won,
    msg,
    msgArg,
    cuts,
    state.board.join(""),
  ].join(" ");
}

function initialLine(state) {
  return `I ${stateFields(state)}`;
}

function stepLine(action, state) {
  return `S ${action} ${stateFields(state)}`;
}

function validateLevel(level, slot, label) {
  if (!level || !Array.isArray(level.rows) || level.rows.length === 0) {
    fail(`${label}: missing rows`);
  }
  const width = level.rows[0].length;
  const height = level.rows.length;
  if (width < 2 || width > 255 || height < 1 || height > 255) {
    fail(`${label}: bad dimensions ${width}x${height}`);
  }
  if (level.rows.some((row) => row.length !== width)) {
    fail(`${label}: non-rectangular rows`);
  }
  if (width * height > 900) fail(`${label}: over 900 cells`);
  if (!Number.isInteger(level.limit) || level.limit < 1 || level.limit > 254) {
    fail(`${label}: bad limit ${level.limit}`);
  }
  if (level.conductive !== true) {
    fail(`${label}: only conductive excavation rules are supported`);
  }
  if (typeof level.route !== "string" || level.route.length === 0) {
    fail(`${label}: missing route`);
  }
  return { slot, width, height, level };
}

function traceRoute(G, slot, level, out) {
  const state = G.create(level.mode, 0, level);
  if (state.width !== level.rows[0].length ||
      state.height !== level.rows.length) {
    fail(`slot ${slot}: create dimensions mismatch`);
  }
  if (state.left !== level.limit) fail(`slot ${slot}: create energy mismatch`);
  out.push(`LEVEL ${slot} ${state.width} ${state.height} ${state.left}`);
  out.push(`BOARD ${level.rows.join("")}`);
  out.push(initialLine(state));
  let steps = 0;
  for (const ch of level.route) {
    const prev = state.pos;
    G.input(state, dirKey(ch));
    out.push(stepLine(ch, state));
    steps++;
    if (state.pos === prev) {
      G.input(state, "a");
      out.push(stepLine("A", state));
      steps++;
    }
  }
  if (!state.won) fail(`slot ${slot}: route did not win`);
  if (G.count(state) !== 0) fail(`slot ${slot}: gems remain after route`);
  const board = state.board.join("");
  if (/[srga]/.test(board)) fail(`slot ${slot}: gem tile remains on board`);
  let undos = 0;
  while (state.history.length > 0) {
    G.input(state, "b");
    out.push(stepLine("B", state));
    steps++;
    undos++;
  }
  return { steps, undos };
}

function traceSynthetic(G, name, def, out) {
  const rows = def.rows;
  const width = rows[0].length;
  const height = rows.length;
  if (width <= 1) fail(`synthetic ${name}: width must exceed 1`);
  if (rows.some((row) => row.length !== width)) {
    fail(`synthetic ${name}: non-rectangular rows`);
  }
  const joined = rows.join("");
  if (joined.length !== width * height) {
    fail(`synthetic ${name}: bad cell count`);
  }
  if (!Number.isInteger(def.limit) || def.limit < 1 || def.limit > 254) {
    fail(`synthetic ${name}: bad limit ${def.limit}`);
  }
  const state = G.create(0, 0, {
    rows,
    limit: def.limit,
    conductive: true,
  });
  out.push(`SYNTH ${name} ${width} ${height} ${def.limit}`);
  out.push(`BOARD ${joined}`);
  out.push(initialLine(state));
  let steps = 0;
  for (const ch of def.actions) {
    const key =
      ch === "A"
        ? "a"
        : ch === "B"
          ? "b"
          : ch === "S"
            ? "start"
            : dirKey(ch);
    G.input(state, key);
    out.push(stepLine(ch, state));
    steps++;
  }
  if (typeof def.verify === "function") def.verify(state, G);
  return steps;
}

function syntheticScenarios() {
  const bedrockRows = [
    "####>",
    "#..a#",
    "#@r.#",
    "#..gs",
    "#####",
  ];
  const rubyEdgeRows = [
    ">####",
    "####s",
    "r@##s",
    "..###",
    "#####",
  ];
  const boundaryRows = [];
  for (let y = 0; y < 15; y++) boundaryRows.push("#".repeat(16));
  boundaryRows.push(">" + "#".repeat(15)); // row15: exit at index 240
  boundaryRows.push("s" + ".".repeat(14) + "@"); // row16: 256 gem, 271 start
  const board900Rows = [];
  board900Rows.push("@" + "s".repeat(29));
  board900Rows.push(">" + "s".repeat(29));
  for (let y = 2; y < 30; y++) board900Rows.push("s".repeat(30));

  return [
    {
      name: "free_walk_zero_energy",
      rows: ["@dss..>"],
      limit: 2,
      actions: "RARARRRR",
      verify(state, G) {
        if (!state.won) fail("free_walk_zero_energy did not win");
        if (state.left !== 0) fail("free_walk_zero_energy energy not zero");
        if (G.count(state) !== 0) fail("free_walk_zero_energy gems remain");
      },
    },
    {
      name: "bedrock",
      rows: ["s@#>"],
      limit: 1,
      actions: "UARALARA",
      verify(state) {
        if (state.won) fail("bedrock unexpectedly won");
        if (state.history.length !== 1) fail("bedrock strike history count");
        if (state.message !== "BEDROCK") fail("bedrock message");
      },
    },
    {
      name: "unaffordable",
      rows: ["s@o>"],
      limit: 1,
      actions: "RALAA",
      verify(state) {
        if (state.history.length !== 1) fail("unaffordable cut history count");
        if (state.left !== 0) fail("unaffordable cut energy");
      },
    },
    {
      name: "first_pulse_direction",
      rows: bedrockRows,
      limit: 5,
      actions: "RA",
      verify(state, G) {
        if (state.board[19] !== ".") fail("first pulse missed sapphire"); // row3 col4
        if (G.count(state) !== 0) fail("first pulse gems remain");
      },
    },
    {
      name: "ruby_edge_wrap",
      rows: rubyEdgeRows,
      limit: 3,
      actions: "LA",
      verify(state) {
        if (state.board[9] !== "s") fail("ruby wrap cleared row1 col4 decoy");
        if (state.board[14] !== "s") fail("ruby wrap cleared row2 col4 decoy");
        if (state.board[10] !== ".") fail("ruby edge target not cleared");
        if (state.history.length !== 1) fail("ruby edge history");
      },
    },
    {
      name: "boundary_255_256",
      rows: boundaryRows,
      limit: 1,
      actions: "UA" + "L".repeat(15) + "A" + "LA" + "U",
      verify(state, G) {
        if (!state.won) fail("boundary_255_256 did not win");
        if (state.left !== 0) fail("boundary_255_256 energy not zero");
        if (state.board[255] !== "#") fail("boundary index 255 changed");
        if (state.board[256] !== ".") fail("boundary index 256 not cleared");
        if (G.count(state) !== 0) fail("boundary_255_256 gems remain");
      },
    },
    {
      name: "board_900",
      rows: board900Rows,
      limit: 1,
      actions: "RADL",
      verify(state, G) {
        if (!state.won) fail("board_900 did not win");
        if (state.left !== 0) fail("board_900 energy not zero");
        if (state.board[899] !== ".") fail("board_900 index 899 not cleared");
        if (G.count(state) !== 0) fail("board_900 gems remain");
      },
    },
    {
      name: "undo_branch",
      rows: ["@ds>"],
      limit: 2,
      actions: "RARARBABBB",
      verify(state, G) {
        if (state.history.length !== 0) fail("undo_branch history not empty");
        if (state.message !== "NO CUTS TO UNDO") fail("undo_branch message");
        if (state.won) fail("undo_branch unexpectedly won");
        if (state.pos !== 0 || state.aim !== 1 || state.left !== 2) {
          fail("undo_branch did not restore initial rig/energy");
        }
        if (G.count(state) !== 1) fail("undo_branch gem count");
        if (state.board.join("") !== ".ds>") fail("undo_branch board");
      },
    },
    {
      name: "retry_restart",
      rows: ["@ds>"],
      limit: 2,
      actions: "RASRA",
      verify(state) {
        if (state.history.length !== 1) fail("retry_restart history count");
        if (state.pos !== 1 || state.aim !== 1 || state.left !== 1) {
          fail("retry_restart branch state");
        }
        if (state.board.join("") !== "..s>") fail("retry_restart board");
      },
    },
    {
      name: "rejected_no_history",
      rows: ["s@o>"],
      limit: 1,
      actions: "RAB",
      verify(state) {
        if (state.history.length !== 0) fail("rejected strike history count");
        if (state.message !== "NO CUTS TO UNDO") {
          fail("rejected strike undo message");
        }
        if (state.pos !== 1 || state.aim !== 1 || state.left !== 1) {
          fail("rejected strike state changed");
        }
        if (state.board.join("") !== "s.o>") fail("rejected strike board");
      },
    },
  ];
}

function renderTraces() {
  const { G, context } = loadBrowser();
  const levels = [];
  let slot = 0;
  for (const [name, expectedCount] of EXPECTED_COUNTS) {
    const collection = context[name];
    if (!Array.isArray(collection)) fail(`missing ${name}`);
    if (collection.length !== expectedCount) {
      fail(`${name}: expected ${expectedCount}, got ${collection.length}`);
    }
    for (let i = 0; i < collection.length; i++) {
      levels.push(validateLevel(collection[i], slot, `${name}[${i}]`));
      slot++;
    }
  }
  if (levels.length !== EXPECTED_TOTAL) {
    fail(`expected ${EXPECTED_TOTAL} levels, got ${levels.length}`);
  }

  const out = [];
  out.push("# coreward traces v1");
  out.push("# Tokens are whitespace separated; lines starting with '#' are comments.");
  out.push("# LEVEL <slot> <width> <height> <energy> selects a builtin pack slot.");
  out.push("# SYNTH <name> <width> <height> <energy> defines a synthetic level.");
  out.push("# BOARD <cells> is the source grid row-major with '@' marking the start.");
  out.push("# I <pos> <aim> <energy> <won> <msg> <msgArg> <cuts> <board> is the loaded state.");
  out.push("# S <action> ... is the state after one input, same fields as I after action.");
  out.push("# action: U/R/D/L direction, A strike, B undo, S restart; aim code: 0=U 1=R 2=D 3=L.");
  out.push("# won: 0/1; msg: 0 none 1 bedrock 2 need-energy 3 collect-all 4 no-cuts.");
  out.push("# msgArg: missing energy cost for msg 2, otherwise 0; cuts: paid cut count.");
  out.push("# board: one symbol per cell row-major, start cell already '.'.");
  out.push("# Each winning LEVEL route unwinds with B steps until its history is empty.");

  let routeSteps = 0;
  let undoSteps = 0;
  for (const entry of levels) {
    const traced = traceRoute(G, entry.slot, entry.level, out);
    routeSteps += traced.steps;
    undoSteps += traced.undos;
  }
  const synths = syntheticScenarios();
  let synthSteps = 0;
  for (const def of synths) synthSteps += traceSynthetic(G, def.name, def, out);

  return {
    text: out.join("\n") + "\n",
    levels: levels.length,
    routeSteps,
    undoSteps,
    synths: synths.length,
    synthSteps,
  };
}

function main() {
  const rendered = renderTraces();
  fs.writeFileSync(TRACE_PATH, rendered.text, "utf8");
  process.stdout.write(
    `wrote ${path.relative(PROJECT, TRACE_PATH)} (${rendered.levels} levels, ` +
      `${rendered.routeSteps} route steps, ${rendered.undoSteps} undo steps, ` +
      `${rendered.synths} synthetics, ${rendered.synthSteps} synthetic steps)\n`,
  );
}

try {
  main();
} catch (error) {
  process.stderr.write(`export-traces: ${error.message}\n`);
  process.exitCode = 1;
}

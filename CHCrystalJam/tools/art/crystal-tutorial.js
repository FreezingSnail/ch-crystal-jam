"use strict";

// Build the crystal tutorial illustration from the shipped game sprites.
// Usage: node CHCrystalJam/tools/art/crystal-tutorial.js [--check]

const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");

const ROOT = path.resolve(__dirname, "..", "..", "..");
const TILES_PATH = path.join(ROOT, "web", "public", "tiles.js");
const OUT_PATH = path.join(ROOT, "web", "public", "assets", "crystal-tutorial.svg");

// Same RGB444 palette used by web/public/solutions.js and pack-tiles.py.
const PALETTE = [
  "#012", "#123", "#235", "#458", "#758", "#4D9", "#A25", "#F46",
  "#C6F", "#16C", "#2CF", "#BFF", "#9AC", "#F93", "#FD5", "#FFE",
];

const context = { window: {} };
vm.runInNewContext(fs.readFileSync(TILES_PATH, "utf8"), context);
const TILES = context.window.CorewardTiles;

function sprite(tile) {
  const frameIndex = tile === "rig"
    ? TILES.frames.length - 1
    : TILES.first[tile];
  const frame = TILES.frames[frameIndex];
  if (!frame || frame.length !== 121) throw Error("missing tile frame: " + tile);
  const paths = new Map();
  for (let y = 0; y < 11; y++) {
    for (let x = 0; x < 11;) {
      const ch = frame[y * 11 + x];
      if (ch === ".") { x++; continue; }
      let run = 1;
      while (x + run < 11 && frame[y * 11 + x + run] === ch) run++;
      const index = ch >= "A" ? ch.charCodeAt(0) - 65 + 10 : Number(ch);
      const list = paths.get(index) || [];
      // The shipped rig profile faces left; mirror it to face the target gem.
      const startX = tile === "rig" ? 11 - x - run : x;
      list.push("M" + startX + " " + y + "h" + run + "v1h-" + run + "z");
      paths.set(index, list);
      x += run;
    }
  }
  return [...paths].map(([index, commands]) =>
    '<path fill="' + PALETTE[index] + '" d="' + commands.join("") + '"/>'
  ).join("");
}

const CELL = 48;
const SPRITE_SCALE = 4;
const SPRITE_INSET = 1 * SPRITE_SCALE;
const LEFT_X = 78;
const RIGHT_X = 442;
const TOP_BOARD_Y = 114;
const BOTTOM_BOARD_Y = 416;

function use(tile) {
  return '<g id="spr-' + tile + '">' + sprite(tile) + "</g>";
}

function board(x, y, cols, rows, tiles) {
  const width = cols * CELL;
  const height = rows * CELL;
  let out = '<rect x="' + (x - 2) + '" y="' + (y - 2) + '" width="' +
    (width + 4) + '" height="' + (height + 4) +
    '" fill="#012" stroke="#458" stroke-width="2"/>';
  for (const [col, row, tile] of tiles) {
    out += '<use href="#spr-' + tile + '" transform="translate(' +
      (x + col * CELL + SPRITE_INSET) + ' ' +
      (y + row * CELL + SPRITE_INSET) + ') scale(' + SPRITE_SCALE + ')"/>';
  }
  return out;
}

function panelText(x, y, title, color, line) {
  return (
    '<text x="' + (x + 18) + '" y="' + (y + 27) + '" fill="' + color +
    '" font-size="17" font-weight="bold" letter-spacing="1">' + title + "</text>\n" +
    '<text x="' + (x + 18) + '" y="' + (y + 47) +
    '" fill="#F4F6FF" font-size="12.5">' + line + "</text>\n"
  );
}

function arrow(x, y) {
  return (
    '<path d="M34 ' + y + 'H54" stroke="#FD5" stroke-width="4"/>' +
    '<path d="M52 ' + (y - 8) + 'L68 ' + y + 'L52 ' + (y + 8) + 'Z" fill="#FD5"/>'
  );
}

let svg = "";
svg += '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 760 660" width="760" height="660" shape-rendering="crispEdges" role="img" aria-labelledby="title desc">\n';
svg += '<title id="title">Crystal basics: Sapphire, Ruby, Emerald and Amethyst</title>\n';
svg += '<desc id="desc">Four tutorial crystals drawn with the game tile sprites. Sapphire clears edge-linked seams while diagonal sapphires stay put. Ruby clears a 3 by 3 square. Emerald fires a straight ray in the strike direction. Amethyst turns a beam 90 degrees clockwise.</desc>\n';
svg += "<defs>" + use("rig") + use("s") + use("r") + use("g") + use("a") + "</defs>\n";
svg += '<rect width="760" height="660" fill="#08081a"/>\n';
svg += '<rect x="1" y="1" width="758" height="658" fill="none" stroke="#458" stroke-width="2"/>\n';
svg += '<g font-family="Verdana, Geneva, Tahoma, sans-serif">\n';
svg += '<text x="24" y="36" fill="#FD5" font-size="22" font-weight="bold" letter-spacing="2">CRYSTAL BASICS</text>\n';

// Panel frames, two rows of two.
for (const y of [52, 354]) {
  for (const x of [24, 388]) {
    svg += '<rect x="' + x + '" y="' + y + '" width="348" height="286" fill="#12122E" stroke="#458" stroke-width="2"/>\n';
  }
}

// Sapphire (top left)
svg += panelText(24, 52, "SAPPHIRE", "#2CF",
  "Edge-linked seams clear together.");
svg += board(LEFT_X, TOP_BOARD_Y, 5, 4, [
  [0, 2, "rig"],
  [1, 1, "s"], [2, 1, "s"],
  [1, 2, "s"], [1, 3, "s"],
  [3, 2, "s"], // diagonal to (2, 1) and outside the seam
]);
svg += '<g transform="translate(' + LEFT_X + ' ' + TOP_BOARD_Y + ')">' +
  '<path d="M48 48H144V96H96V192H48Z" fill="#FD5" fill-opacity="0.12" stroke="#FD5" stroke-width="3"/>' +
  arrow(0, 120) + "</g>\n";

// Ruby (top right)
svg += panelText(388, 52, "RUBY", "#F46",
  "Clears a 3×3 blast around itself.");
svg += board(RIGHT_X, TOP_BOARD_Y, 5, 4, [
  [0, 2, "rig"],
  [1, 2, "r"],
  [2, 1, "s"], // diagonal to the ruby, inside the 3x3 blast
]);
svg += '<g transform="translate(' + RIGHT_X + ' ' + TOP_BOARD_Y + ')">' +
  '<rect x="1.5" y="49.5" width="141" height="141" fill="#FD5" fill-opacity="0.10" stroke="#FD5" stroke-width="3"/>' +
  arrow(0, 120) +
  '<text x="168" y="126" fill="#FD5" font-size="15" font-weight="bold" text-anchor="middle">3×3</text>' +
  "</g>\n";

// Emerald (bottom left)
svg += panelText(24, 354, "EMERALD", "#4D9",
  "Fires a straight ray in the strike direction.");
svg += board(LEFT_X, BOTTOM_BOARD_Y, 5, 4, [
  [0, 2, "rig"],
  [1, 2, "g"],
  [4, 2, "s"],
]);
svg += '<g transform="translate(' + LEFT_X + ' ' + BOTTOM_BOARD_Y + ')">' +
  '<path d="M30 120H186" stroke="#FD5" stroke-width="4"/>' +
  '<path d="M184 112L202 120L184 128Z" fill="#FD5"/>' +
  "</g>\n";

// Amethyst (bottom right)
svg += panelText(388, 354, "AMETHYST", "#C6F",
  "Turns a beam 90° clockwise.");
svg += board(RIGHT_X, BOTTOM_BOARD_Y, 5, 4, [
  [0, 1, "rig"],
  [1, 1, "a"],
  [1, 3, "s"],
]);
svg += '<g transform="translate(' + RIGHT_X + ' ' + BOTTOM_BOARD_Y + ')">' +
  '<path d="M28 72H72V150" fill="none" stroke="#FD5" stroke-width="4"/>' +
  '<path d="M64 148L72 164L80 148Z" fill="#FD5"/>' +
  '<text x="120" y="78" fill="#FD5" font-size="15" font-weight="bold" text-anchor="middle">90°</text>' +
  "</g>\n";

svg += "</g>\n</svg>\n";

if (process.argv.includes("--check")) {
  const current = fs.existsSync(OUT_PATH) ? fs.readFileSync(OUT_PATH, "utf8") : "";
  if (current !== svg) {
    console.error("crystal-tutorial.svg is out of date; run node CHCrystalJam/tools/art/crystal-tutorial.js");
    process.exitCode = 1;
  } else {
    console.log("crystal-tutorial.svg matches generated output");
  }
} else {
  fs.writeFileSync(OUT_PATH, svg);
  console.log("wrote " + path.relative(ROOT, OUT_PATH) + " (" + Buffer.byteLength(svg) + " bytes)");
}

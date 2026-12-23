"use strict";
// Pages build: clear web/out, copy web/public and the generated cart, verify cart, write replay data.
// No sibling checkout, firmware toolchain, or network required.
const fs = require("node:fs");
const path = require("node:path");
const { spawnSync } = require("node:child_process");
const render = require("./render");

const WEB_DIR = __dirname;
const REPO_ROOT = path.resolve(WEB_DIR, "..");
const REQUIRED_PUBLIC = [
  "index.html",
  "solutions.html",
  "generator.html",
  "generator.js",
  "assets/coreward-cover.png",
  "compression.html",
  "making.html",
  "site.css",
  "player.js",
  "solutions.js",
  "tiles.js",
  "assets",
];

function fail(message) {
  throw new Error(message);
}

function isWithin(child, parent) {
  const rel = path.relative(parent, child);
  return rel === "" || (!rel.startsWith(".." + path.sep) && !path.isAbsolute(rel));
}

function assertSafeOutDir(repoRoot, publicDir, outDir) {
  const resolved = path.resolve(outDir);
  const unsafe = [
    path.resolve(repoRoot),
    path.resolve(publicDir),
    path.resolve(WEB_DIR),
    path.parse(resolved).root,
  ];
  if (unsafe.includes(resolved) || (resolved === path.resolve(repoRoot, "web") )) {
    fail(`build: refusing unsafe outDir: ${resolved}`);
  }
  if (isWithin(path.resolve(publicDir), resolved) && resolved !== path.resolve(publicDir)) {
    // outDir containing publicDir would be cleared before copy; refuse unless outDir is sibling-ish default.
    // Default web/out does not contain web/public.
    fail(`build: refusing unsafe outDir (contains publicDir): ${resolved}`);
  }
  return resolved;
}

function listPublicFiles(publicDir) {
  const results = [];
  function walk(dir, relBase) {
    const entries = fs.readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name));
    for (const entry of entries) {
      const rel = relBase ? `${relBase}/${entry.name}` : entry.name;
      if (entry.name.endsWith(".map")) continue;
      if (entry.isDirectory()) walk(path.join(dir, entry.name), rel);
      else if (entry.isFile()) results.push({ src: path.join(dir, entry.name), rel });
      else fail(`build: unsupported entry in public/: ${rel}`);
    }
  }
  walk(publicDir, "");
  return results;
}

function verifyCart(repoRoot, cartPath, options = {}) {
  const script = options.verifyScript || path.join(WEB_DIR, "verify_cart.py");
  if (!fs.existsSync(script)) fail(`build: cart verifier not found: ${script}`);
  const result = spawnSync("python3", [script, cartPath], {
    cwd: options.verifyCwd || repoRoot,
    encoding: "utf8",
  });
  if (result.error) fail(`build: failed to run cart verifier: ${result.error.message}`);
  if (result.status !== 0) {
    const detail = (result.stderr || result.stdout || "").trim();
    fail(`build: cart verification failed for ${cartPath}${detail ? `: ${detail}` : ""}`);
  }
  return (result.stdout || "").trim();
}

function buildProject(options = {}) {
  const repoRoot = path.resolve(options.repoRoot || REPO_ROOT);
  const publicDir = path.resolve(options.publicDir || path.join(WEB_DIR, "public"));
  const outDir = assertSafeOutDir(repoRoot, publicDir, options.outDir || path.join(WEB_DIR, "out"));

  if (!fs.existsSync(publicDir) || !fs.statSync(publicDir).isDirectory()) {
    fail(`build: missing public directory: ${publicDir}`);
  }
  // Validate required inputs before touching outDir, so failures leave no partial output.
  const missing = REQUIRED_PUBLIC.filter((name) => !fs.existsSync(path.join(publicDir, name)));
  if (missing.length) {
    fail(`build: missing required public file(s): ${missing.join(", ")} (in ${publicDir})`);
  }
  if (!fs.statSync(path.join(publicDir, "assets")).isDirectory()) {
    fail("build: required public entry 'assets' must be a directory");
  }
  const cart = options.cartPath || path.join(repoRoot, "CHCrystalJam/dist/coreward.chgame");
  if (!fs.existsSync(cart) || !fs.statSync(cart).isFile()) {
    fail("build: missing coreward.chgame, run make -C CHCrystalJam release-cart");
  }

  const files = listPublicFiles(publicDir);

  // Start from empty generated out/.
  fs.rmSync(outDir, { recursive: true, force: true });
  fs.mkdirSync(outDir, { recursive: true });

  try {
    for (const { src, rel } of files) {
      const dest = path.join(outDir, rel);
      fs.mkdirSync(path.dirname(dest), { recursive: true });
      fs.copyFileSync(src, dest);
    }
    const cartOut = path.join(outDir, "coreward.chgame");
    fs.copyFileSync(cart, cartOut);
    const verifyOut = verifyCart(repoRoot, cartOut, options);
    const mapsPath = path.join(outDir, "maps.json");
    const writeMaps = options.writeMaps || render.writeMaps;
    const maps = writeMaps(mapsPath, options.mapsOptions || {});
    // Puzzle 50's alternate route is only shown on the generator page.
    const primary = maps.find(map => map.id === "bonus-050");
    const example = require("../CHCrystalJam/tools/levels/approved/bonus-050.json");
    // The approved board carries the conductive chain rules omitted from maps.json.
    const { steps } = render.replayLevel(example, example.alternate);
    const openings = [primary, { ...primary, route: example.alternate, steps }];
    fs.writeFileSync(path.join(outDir, "openings.json"), JSON.stringify(openings));
    return { outDir, publicDir, repoRoot, files: files.map((f) => f.rel), mapsPath, cartPath: cartOut, verifyOutput: verifyOut };
  } catch (err) {
    // Remove partial output on failure.
    fs.rmSync(outDir, { recursive: true, force: true });
    throw err;
  }
}

if (require.main === module) {
  try {
    const result = buildProject({});
    process.stdout.write(`build: wrote ${result.files.length} public files + maps.json and openings.json to ${result.outDir}\n`);
    if (result.verifyOutput) process.stdout.write(`${result.verifyOutput}\n`);
  } catch (err) {
    process.stderr.write(`${err && err.message ? err.message : String(err)}\n`);
    process.exitCode = 1;
  }
}

module.exports = { buildProject, verifyCart, REQUIRED_PUBLIC, WEB_DIR, REPO_ROOT };

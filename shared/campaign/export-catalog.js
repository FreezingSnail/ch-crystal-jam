"use strict";

// Deterministic host exporter for the browser-side Coreward catalog.
// Reads the common reviewed catalog and approved level sources only;
// never publishes, generates, or uses the network.

const fs = require("node:fs");
const path = require("node:path");

const HERE = __dirname;
const PROJECT = path.resolve(HERE, "..", "..", "CHCrystalJam");
const DEFAULT_ROOT = path.resolve(PROJECT, "tools", "levels");
const DEFAULT_OUT = path.join(HERE, "catalog.js");

const { catalog } = require("../../CHCrystalJam/tools/levels/intake.js");

function buildCatalog(root = DEFAULT_ROOT) {
  const published = catalog(null, root);
  if (!Array.isArray(published.story) || !Array.isArray(published.bonus)) {
    throw new Error("Catalog is missing story or bonus collections");
  }
  const decorate = (entry, collection) => {
    const result = { ...entry, collection };
    if (result.profile === undefined) {
      result.profile = collection === "story" ? "Story" : "Bonus";
    }
    return result;
  };
  return {
    story: published.story.map((entry) => decorate(entry, "story")),
    bonus: published.bonus.map((entry) => decorate(entry, "bonus")),
  };
}

function renderCatalog(artifact) {
  return (
    "globalThis.CorewardCatalog = " +
    JSON.stringify(artifact, null, 2) +
    ";\n"
  );
}

function buildCatalogArtifact(root = DEFAULT_ROOT) {
  const artifact = buildCatalog(root);
  const text = renderCatalog(artifact);
  return {
    ...artifact,
    artifact,
    catalog: artifact,
    text,
    source: text,
  };
}

const USAGE =
  "Usage: node export-catalog.js [--root DIR] [--out PATH]";

function parseArgs(argv) {
  let root = DEFAULT_ROOT;
  let out = DEFAULT_OUT;
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === "--root") {
      if (i + 1 >= argv.length) throw Error("--root requires a directory");
      root = path.resolve(argv[++i]);
    } else if (arg.startsWith("--root=")) {
      root = arg.slice("--root=".length);
      if (!root) throw Error("--root requires a directory");
      root = path.resolve(root);
    } else if (arg === "--out") {
      if (i + 1 >= argv.length) throw Error("--out requires a path");
      out = path.resolve(argv[++i]);
    } else if (arg.startsWith("--out=")) {
      out = arg.slice("--out=".length);
      if (!out) throw Error("--out requires a path");
      out = path.resolve(out);
    } else {
      throw Error(`Unknown option ${arg}\n${USAGE}`);
    }
  }
  return { root, out };
}

function main() {
  const { root, out } = parseArgs(process.argv.slice(2));
  const artifact = buildCatalogArtifact(root);
  fs.writeFileSync(out, artifact.text, "utf8");
  process.stdout.write(
    `wrote ${path.relative(PROJECT, out)} (${artifact.story.length} story, ${artifact.bonus.length} bonus)\n`,
  );
}

if (require.main === module) {
  try {
    main();
  } catch (error) {
    process.stderr.write(`export-catalog: ${error.message}\n`);
    process.exitCode = 1;
  }
}

module.exports = {
  DEFAULT_ROOT,
  DEFAULT_OUT,
  buildCatalog,
  renderCatalog,
  buildCatalogArtifact,
  parseArgs,
};

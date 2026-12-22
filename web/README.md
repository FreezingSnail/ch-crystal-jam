# Coreward web site

Generates the GitHub Pages site (`web/out/`) from `web/public/` plus a
deterministic `maps.json`. No sibling checkout, firmware toolchain, or
network access is required for the Pages build.

## Build (Pages / CI)

From the repository root:

    node web/build.js

or from `web/`:

    node build.js
    ./build.sh

The build starts from an empty `web/out/`, copies only files under
`web/public/` (excluding source maps), verifies the shipped cart, and
writes `maps.json` and both puzzle 50 replays in `openings.json`. It fails on missing required public files
(`index.html`, `solutions.html`, `generator.html`, `generator.js`,
`compression.html`, `making.html`, `site.css`, `player.js`,
`solutions.js`, `assets/`, `coreward.chgame`).

## Tests

    node --test web/test/*.test.js

This runs the cart verifier tests and the build tests, including
negative cases with temporary fixture carts/directories.

## Releases

Pushing a `v*` tag runs `.github/workflows/release.yml`, verifies
`web/public/coreward.chgame`, and attaches it to the GitHub release as
`coreward.chgame`. That cart contains both Rev0 and Rev1 builds. The Pages
site serves the same file for the hosted emulator; GitHub release asset
responses do not include CORS headers, so the emulator cannot fetch them
directly from the release URL.

## Verify the shipped cart

    python3 web/verify_cart.py web/public/coreward.chgame

`web/verify_cart.py` uses only the Python standard library (`zipfile`,
`json`) plus `node` to generate the expected device pack in memory from
`shared/campaign/export-device-pack.js`. It requires the
`coreward` game with both `rev0` and `rev1` binaries and checks that
both contain the expected pack bytes (searched by content). Each binary
must fit below the save pages (50,432 bytes maximum). The refresh script
embeds two opaque 128 × 128 pictures. The verifier compares each with
its checked-in source.

| Visual menu | Manifest field | Source |
| --- | --- | --- |
| Game listing | `games[0].cartImage` | [Coreward box art](../CHCrystalJam/docs/cart.png) |
| Cartridge splash | `menu.cover` | [Super Expert 21](cart-image.png) |

Open [the cover scene](../CHCrystalJam/tools/art/coreward-cover.lowpoly)
in Lowpoly Modeler and render the saved Coreward box art camera at
128 × 128 with dithered lighting on and antialiasing off.
Save the RGBA PNG to `CHCrystalJam/tools/art/cover-render.png`.
The [512 × 512 preview](public/assets/coreward-cover.png) uses the same camera.

Run the palette packer with Node 22.15+ and `fast-png`. To use the
dependency from a local Lowpoly Modeler checkout, run from the repo root.

    NODE_PATH="$PWD/../../lowpoly-modler/node_modules" node CHCrystalJam/tools/art/cart.mjs

To recapture the puzzle after a firmware build, run from the repo root
with the sibling emulator and CHGame tools installed.

    node CHCrystalJam/tst/emulator-art.js
    python3 ../CHGame/tools/chgame.py picture CHCrystalJam/build/parity/super-21/rev1/emulator.ppm --out web/cart-image.png

Then refresh and verify the cart as described below.

## Refresh the cart from firmware builds (local only)

    make -C CHCrystalJam cart

Reads `CHCrystalJam/dist/rev0/CHCrystalJam.ino.bin` and
`CHCrystalJam/dist/rev1/CHCrystalJam.ino.bin`, preserves the current
dual-board manifest in `web/public/coreward.chgame` when valid, and
writes a deterministic ZIP (fixed 1980-01-01 timestamps, stable entry
order) atomically. It fails if the dist binaries are missing.
Options: `--bin-dir DIR`, `--out PATH`, `--manifest-from PATH`
(see `python3 web/refresh_cart.py --help`).

As a separate local release check (requires a sibling CHGame checkout;
not used by CI or the Pages build):

    python3 ../CHGame/tools/chgame.py cart verify web/public/coreward.chgame

## Player configuration

The upstream-hosted player URL is configured in exactly one place in
the public site code under `web/public/` (see `player.js` there). It is
deliberately not recorded in this README or in the build scripts.

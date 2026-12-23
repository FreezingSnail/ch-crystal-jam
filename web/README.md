# Coreward web site

## Build locally

Install Arduino CLI 1.2.0 and CHGame boards 0.4.1 using the commands in
[the build action](../.github/actions/build-cart/action.yml). From the repository root run

    make -C CHCrystalJam release-cart
    node web/build.js

The first command compiles both boards, checks their size limits and verifies
the generated cart in `CHCrystalJam/dist/`. Rebuild it after firmware changes.
The site build copies the cart and public assets into `web/out/`, verifies
the copy and generates `maps.json` and `openings.json`.

## Tests after building the cart

    node --test web/test/*.test.js

This runs the cart verifier tests and the build tests, including
negative cases with temporary fixture carts/directories.

## Releases

Pushing a `v*` tag builds both boards from the tagged source, tests the site
and publishes [coreward.chgame](https://github.com/FreezingSnail/ch-crystal-jam/releases/latest/download/coreward.chgame)
as a GitHub release asset. Pages runs the same build on its own checkout.
The hosted emulator loads that copy because GitHub release downloads lack
the CORS headers needed by the browser. Download links use the latest release.

## Verify the shipped cart

    python3 web/verify_cart.py CHCrystalJam/dist/coreward.chgame

`web/verify_cart.py` uses only the Python standard library (`zipfile`,
`json`) plus `node` to generate the expected device pack in memory from
`shared/campaign/export-device-pack.js`. It requires the
`coreward` game with both `rev0` and `rev1` binaries and checks that
both contain the expected pack bytes (searched by content). Each binary
must fit below the save pages (50,432 bytes maximum). The refresh script
embeds only the [Coreward box art](../CHCrystalJam/docs/cart.png) as
`games[0].cartImage` and removes the old gameplay splash. The verifier
checks the art against its source and requires an author and description
on both the cart and the game for jam submission.

Open [the cover scene](../CHCrystalJam/tools/art/coreward-cover.lowpoly)
in Lowpoly Modeler and render the saved Coreward box art camera at
128 × 128 with dithered lighting on and antialiasing off.
Save the RGBA PNG to `CHCrystalJam/tools/art/cover-render.png`.
The [512 × 512 preview](public/assets/coreward-cover.png) uses the same camera.

Run the palette packer with Node 22.15+ and `fast-png`. To use the
dependency from a local Lowpoly Modeler checkout, run from the repo root.

    NODE_PATH="$PWD/../../lowpoly-modler/node_modules" node CHCrystalJam/tools/art/cart.mjs

Then refresh and verify the cart as described below.

## Refresh the cart from firmware builds (local only)

    make -C CHCrystalJam cart

Reads `CHCrystalJam/dist/rev0/CHCrystalJam.ino.bin` and
`CHCrystalJam/dist/rev1/CHCrystalJam.ino.bin`, generates a fresh
manifest with jam credits and
writes a deterministic ZIP (fixed 1980-01-01 timestamps, stable entry
order) atomically. It fails if the dist binaries are missing.
Options: `--bin-dir DIR`, `--out PATH`, `--manifest-from PATH`
(see `python3 web/refresh_cart.py --help`).

As a separate local release check (requires a sibling CHGame checkout;
not used by CI or the Pages build):

    python3 ../CHGame/tools/chgame.py cart verify CHCrystalJam/dist/coreward.chgame

## Player configuration

The upstream-hosted player URL is configured in exactly one place in
the public site code under `web/public/` (see `player.js` there). It is
deliberately not recorded in this README or in the build scripts.

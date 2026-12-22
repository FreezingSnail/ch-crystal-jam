# Coreward web release handoff

## Scope and status

The agreed product is a 90s HTML game site on GitHub Pages. Play the real Coreward cartridge inside an upstream-hosted CHGame emulator on the homepage. Give stuck players a separate directory of all 250 campaign solutions, generated deterministically from approved data. Keep game rules, puzzle assignments and firmware unchanged. The hosted player is the current choice. Do not compile, vendor, proxy or download an emulator during the Pages build.

This is a design handoff. Beads epic `ch-crystal-jam-frf` tracks implementation. Run `bd prime` and inspect the epic and children before claiming work. A, B and C can start independently. D consumes B and C. E integrates A and D. The artifact contract below lets deployment tests begin with a fixture while the real player URL is being established.

The user confirmed an upstream player exists. The exact HTTPS player URL has not been recorded or tested here. The [upstream repository](https://github.com/joyrider3774/chgame_emulator) and its [documentation](https://joyrider3774.github.io/chgame_emulator/) describe the interface. Neither landing page is the player. Obtain the direct player address from the maintainer's live game links or the user before finalizing the embed. Keep the URL in one reviewed configuration value.

The current branch is main. At handoff, git remote -v was empty and the CHCrystalJam and web directories were untracked. Local success therefore does not establish that a checkout can build. Confirm the intended repository and Pages source before release. Respect the repository limits on commits, pushes and Dolt sync. Leave unrelated working tree changes alone.

## A. Shipping inputs and output · frf.1

The earlier experiment left files in web/. The ZIP predates the UI and is incomplete. Do not publish it. The bridge.c, compile.sh, site/core.wasm, site/emulator.js, site/emulator-license.txt and test.js files belong to the superseded local emulator experiment. Retire these together when implementing. Replace build.sh, which currently packages local dist binaries and requires sibling CHGame tools. Preserve render.js as the trace prototype. Its output is data only.

Proposed layout, relative to repository root

    web/public/index.html
    web/public/solutions.html
    web/public/site.css
    web/public/player.js
    web/public/solutions.js
    web/public/assets/
    web/public/coreward.chgame
    web/render.js
    web/build.js
    web/test/
    web/out/                   generated Pages root
    .github/workflows/pages.yml

Use the current verified web/site/coreward.chgame as the first release input. It passed the sibling CHGame cart verifier. SHA-256 at handoff was
`01ca86cdcf0fdad45b2a2bfbe9bd4d72113c5b295b0d78e2c4a500d09f2ca525`.
Move the approved cart into public/ during implementation. Keep the cartridge as a versioned asset. Document a local refresh command that preserves the current dual-board manifest and stable ZIP metadata. Rebuild from CHCrystalJam/dist/rev{0,1}/CHCrystalJam.ino.bin only when releasing firmware. Run the sibling verifier locally from repo root with `python3 ../CHGame/tools/chgame.py cart verify web/public/coreward.chgame`.

In CI, use Python's zipfile and json to read info.json and resolve each declared game binary. Require the coreward game and both revisions. Generate the expected pack in memory using buildDeviceArtifacts(DEFAULT_ROOT).binary from shared/campaign/export-device-pack.js. Check that both binaries contain these bytes. The current 6,589-byte pack was found at offsets 39,300 and 39,352 in Rev0 and Rev1 respectively. Search by content because offsets change. This guards against stale boards. Firmware behavior still needs a play test.

Proposed command `node web/build.js` starts from an empty generated out/ directory, copies only public assets, verifies the cart and writes maps.json. Fail on missing inputs. Do not copy the repository root, local build outputs, saves, test fixtures or source maps. Ignore out/ and optional distribution ZIPs. No sibling checkout, Arduino SDK or Zig is required for Pages.

## B. Deterministic data · frf.2

Use CHCrystalJam/tools/levels/intake.js catalog() and combine story and bonus in permanent slot order. Include catalog.json, approved/*.json, compact.js, solutions.json and the trusted modules loaded by intake.js in the checkout. These include shared/campaign/rules.js, lessons.js and generated-campaign.js. Check the dependency set with a clean build. Avoid the old 42-board export-traces.js and host-only candidate collections.

For each slot 0 through 249 require a unique matching approved route in solutions.json, valid UDLR characters, rectangular rows, one start and one exit. Use the same create(0, 0, level) and input calls as intake.check. Keep initial rows unchanged. For each direction, apply the corresponding arrow once. Only if position is unchanged, apply A once. Reject stationary results, a premature win, out-of-bounds moves, row wraps, negative energy or a final state without a win. Record actual energy deltas and all board mutations, including remote crystal reactions. Never infer a drill purely from the original tile.

Retain a stable array indexed by slot. Proposed record shape

    {slot, id, name, rows, limit, start, route, steps}
    steps[k] = {pos, cost, changes: [[cellIndex, newTile], ...]}

Use row-major indices, zero-based cells, and ascending change indices. Treat @ as tunnel under the rig. Step zero has the original energy and rig position. At step k apply the first k deltas and subtract their costs. Direction for move k is route[k-1]. Keep ordered JSON keys and omit timestamps. A full rebuild twice must produce byte-identical maps.json.

Tests should corrupt an input copy to exercise duplicate slots, mismatched routes and non-winning paths. Reconstruct every intermediate board and compare it with live rule state. Puzzle 1, Dirt First, follows RRRR with costs 1, 1, 1, 0 and two energy remaining. Use at least one multi-cell reaction and one reversal as regression fixtures. The existing prototype replayed all 250 wins. It has no browser renderer yet.

## C. Homepage and shared presentation · frf.3

Use semantic HTML with a centered, compact 90s game homepage. Suggested art direction is a tiled dark star field, original pixel crystal masthead, beveled panels, cyan underlined links and gold headings. Keep the emulator prominent above the fold. Use local art, readable high-contrast text, visible focus and restrained decoration. Share the same header, navigation and footer on both pages. Avoid flashing elements. At narrow widths stack panels and keep the frame and map within the viewport.

Lead with Play and Solutions links. Beside the frame offer Open player in new tab, Download Coreward and a conspicuous Stuck? View solutions link. Open the guide from Play in another tab with a clear label and noopener so the game stays loaded. Explain that completion is saved by the upstream emulator when browser storage permits. Do not promise that a current attempt survives reloads or that embedded and standalone storage are shared.

Build the URL once, for both the iframe and direct link

    const cart = new URL('./coreward.chgame', document.baseURI)
    const player = new URL(configuredPlayerURL)
    player.searchParams.set('rom', cart.href)
    player.searchParams.set('board', 'rev1')

Resolve against the published document so the repository prefix and custom domains work. Keep the upstream origin fixed. Do not read an arbitrary frame URL from query parameters. Upstream web/shell.html uses URLSearchParams and fetch. A relative rom would resolve on the emulator host. Avoid double encoding. Give the iframe a title, allow fullscreen and user-initiated audio. Check upstream layout before choosing its dimensions. Keep fallback links visible even after iframe load, since cross-origin load events cannot establish successful boot.

The local upstream shell maps arrows to movement, X to A for drilling, Z to B for undo, Enter to START for the pause menu, and right Shift to SELECT for zoom. Confirm the hosted version and show a click-to-focus instruction. Verify any touch controls on the hosted player before advertising them. Parent JavaScript cannot send keys into a cross-origin frame without an upstream messaging API. Keep standalone play available for browser restrictions.

## D. Solutions and map rendering · frf.4

Use solutions.html#42 for global puzzle 42. Firmware src/ui.hpp partitions slots at 0, 8, 26 and 49. src/render.hpp shows selectedSlot + 1. Use that global number as the primary label even when stored names include a tier-local code.

| Tier | Public numbers | Count |
|---|---|---|
| Tutorial | 1–8 | 8 |
| Medium | 9–26 | 18 |
| Expert | 27–49 | 23 |
| Super Expert | 50–250 | 201 |

Provide a compact tier directory, number/name search, previous and next puzzle, and a stable hash for direct links. Handle invalid hashes with the directory. On navigation stop playback, reset the step and hide the route. Support browser back and forward. Keep all 250 links reachable without rendering 250 canvases.

Render one selected map using a shared tile renderer and a separate route layer, either SVG with a viewBox or pixel-aligned canvas. The same rows and step index must produce the same geometry. Translate index i to column i % width and row floor(i / width). Match firmware terrain and gem silhouettes using the project's rendering references. Cover @, >, ., #, d, o, +, s, r, g, a, t, q and w. Distinguish rig, exit and each crystal by shape as well as color. Include a legend. Keep the original board available as the unspoiled view.

Reveal progressively. A single-step hint shows the next direction and whether to drill. Full solution displays an overview line connecting cell centers with directional arrows and badges for paid cuts. Keep exit and rig legible. During playback draw the updated board, dim the traversed path, highlight the current move and synchronize the text instructions. Number badges by move number so they match the list. Group repeated visits or show the selected badge only on crowded cells. In this catalog 237 routes revisit a cell and the longest takes 64 moves. A single static line cannot convey their order.

Include back, next, play/pause, reset, hide solution and an accessible step slider. List every move in order with direction, walk or aim plus A, energy cost and remaining energy. Let readers select a move to jump there. Recompute from the initial state and ordered deltas for rewind. Stop at the win, when hidden and on puzzle changes. Avoid automatic motion until requested. Provide keyboard operation, concise screen reader step feedback, and load failure recovery. The guide must work when the emulator host is unavailable.

## E. Pages delivery and acceptance · frf.5

Proposed local gates from repository root

    node --test web/test/*.test.js
    node web/build.js
    python3 -m http.server 8000 --directory web

Open /out/ through the local server to uncover accidental root-relative links. Test the origin and nested subpath using a fixture player that records the decoded query values. A remote player cannot reliably fetch localhost. Use the public Pages URL for the real integration check.

Use the GitHub Pages Actions source. Run validation on pull requests and main pushes. Allow manual dispatch. Restrict deployment to main, use read-only contents permission for build, and grant pages write and id-token write only to the deploy job using the github-pages environment. Upload web/out alone with the official Pages artifact action and deploy the same artifact. Confirm supported action versions at implementation. Serialize deployments. Never require a live external emulator for deterministic CI tests.

Before release, serve the generated artifact in a clean checkout. Exercise 1, 8, 9, 26, 27, 49, 50 and 250, invalid hashes, search, rewind, spoiler reset and keyboard-only use. Check a narrow phone viewport and desktop. Verify all 250 initial and terminal renders and compare selected screenshots against the firmware. Block the player host and confirm the guide and download remain usable.

After authorized publication, capture the deployed site and player URLs. Inspect the iframe request, frame policy and actual cross-origin cart response. Verify that it loads Coreward, reacts to input, solves puzzle 1 and can return from the guide without losing that attempt. Test stored completion after reload, audio, zoom and mobile behavior in the target browsers. Document storage restrictions. If upstream framing fails, retain the direct player and cart links, record the precise failure and keep the embed criterion open. Revert to the last known working Pages artifact if the release breaks play. Changing emulator strategy requires a fresh decision.

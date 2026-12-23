# CH Crystal Jam sketch

The sketch runs the standalone Coreward excavation campaign on CHGame Rev0 and
Rev1. The compact v2 device pack holds eight lessons, 18 Medium, 23 Expert and
201 Super Expert puzzles. The game supports conductive reactions, replay undo,
close and overview zoom, numbered selection, pause and completion-only saves.
The display blinks the energy HUD at one remaining energy, shakes the drill
briefly after a rejected cut, restores a white gem glint, and labels minimum
energy wins `PERFECT`. Whole-board overview scales to fit when possible. Music
and Shuffle use compact adjacent menu rows. The idle drill bit flashes, and
completing all 250 levels turns the splash logo gold with a Lemon glint. Menu
choices click, gem-removing cuts chime, and undo plays a descending tone. Mute
respects these effects while music continues through menus and pauses.
Run `node tst/campaign250.js --verify-perfect-clear` from `CHCrystalJam/` to
recheck the exact minimum-energy table with the host solver.

The Coreward theme loops until the first puzzle starts. Shuffle is on by
default. With shuffle off before starting, playback begins with Drift and
follows the listed order. Changing shuffle never interrupts the current song.
Songs change at the loop ending nearest two minutes and keep playing through
pauses and menus.
Open the [track viewer](prototypes/music/index.html) locally to audition them. Run
`make music-test` to verify the scores and `make music-viewer` to regenerate the
browser bundle. The [firmware design](docs/chgame-firmware.md) records
the platform analysis and the earlier save analysis; the shipped save follows
the revised completion-only scope below.

## Crystal tutorial

Clear every crystal, then reach the exit. Walking through open tunnels is free;
drilling costs energy, and the gold preview shows the whole chain before you
commit. Only the first cut is paid: triggered crystals fire for free, once per
cut.

- **Sapphire** costs 1 energy to drill directly. It clears every sapphire joined
  along shared edges; diagonal neighbours stay put. A cleared seam also passes
  the strike direction to any crystal touching its edge.
- **Ruby** costs 1 energy to drill directly. It clears a 3×3 square around
  itself, including diagonal gems and terrain; crystals caught in the blast
  trigger too.
- **Emerald** costs 1 energy to drill directly. It fires a straight ray in the
  strike direction, triggering crystals along the ray. Bedrock and the board
  edge block it.
- **Amethyst** costs 1 energy to drill directly. It turns a beam 90° clockwise;
  the incoming beam stops at the amethyst.

Topaz, Rose Quartz and Aquamarine appear later in the campaign.

![Sapphire, Ruby, Emerald and Amethyst crystal tutorial](../web/public/assets/crystal-tutorial.svg)

## Controls

| Device input | Action |
| --- | --- |
| D-pad | Navigate menus/selectors; walk open tunnels or aim at the adjacent tile in a level |
| A | Choose a menu item / drill the aimed tile / advance after a win |
| B | Undo the last paid cut before solving the level |
| SELECT | Toggle close 9×8 view and whole-board overview |
| START short release | Pause: Resume, Restart or Level Select |
| Left / Right while paused | Switch tracks immediately |
| A on Music in the main menu | Switch music on or off for this session |
| A on Shuffle in the main menu | Toggle track shuffle for this session |
| SELECT while paused | Mute or unmute music for this session |
| START hold 3 s | System return to the CHGame menu |

At boot, press any button to leave the Snailware splash. The menu offers
Tutorial, Medium, Expert and Super Expert, followed by compact Music and Shuffle
settings. It highlights the first
incomplete tier.
Music and Shuffle start on and their settings last for the current session.
SELECT on the pause screen toggles Music. Shuffle changes only the next track
order and does not interrupt the current song.
On a group, A opens
that group's selector at its first unsolved level (or its first level when all
are complete). Tutorial uses a four-column grid and the other tiers use six columns.
The D-pad moves spatially, A launches, and B returns to the menu. B from the
menu resumes the current in-game level. Pause > Level Select also returns to
the menu. Finishing a tier opens the next unfinished higher tier when available. Slot grids show completion marks only; no best scores or energy
records are stored or displayed. Tutorial slots show short two-line prompts.

## Campaign capacity

The browser and handheld share 250 unique levels. The selector pages through six rows at a time.
Topaz fires a forward fan, Rose Quartz fires along all four diagonals and
Aquamarine splits a ray to both sides. Each costs two energy to drill directly
and can be triggered for free in a chain. Solution routes stay off the device.

Open [Coreward](prototypes/drill/index.html#play) to play the campaign. Story covers
levels 1–8 and Bonus covers 9–250. The handheld menu groups the same save slots by difficulty.
Each selector shows the campaign level at the bottom right.

| Menu | Campaign levels | Grid numbers |
| --- | --- | --- |
| Tutorial | 1–8 | 1–8 |
| Medium | 9–26 | 1–18 |
| Expert | 27–49 | 1–23 |
| Super Expert | 50–250 | 1–201 |

Topaz debuts at Super Expert 1, Rose Quartz at 11 and Aquamarine at 21.

Run `node tst/campaign250.js --firmware` to verify the published pack against
the catalog, replay the solutions and Super Expert alternates, test undo
and completion, and build both revisions under `build/campaign250`.

## Onboard save and player limitation

Progress uses `CRJM` version 3 with 32 bytes of completion bits (slots
0–249, LSB-first). Only version 3 is loaded. Older saves start a fresh campaign.
The sketch reads progress at boot from the CHGame
shared save pages (0xF500/0xF600) and stores once after `gfx_wait()` before the
next flush only on the first win of an unsolved level. Only completion is
written. Repeated wins, undo, replay and menu browsing do not write. If storage is unavailable
or verification fails, completion stays in RAM, `UNSAVED` appears and the game
does not retry in that session.

The two flash pages are shared by every sketch and CRJM reserves no storage.
Another CHGame game that saves can overwrite this record, so expect progress
loss when another game first saves. No SD card is used or required.

## Layout

```
<project>/
  <project>.ino      sketch: setup, input, frame loop, save timing
  src/levels.hpp     device pack decoder (no Arduino headers)
  src/levels_data.hpp generated 250-board pack
  src/game.hpp       pure excavation rules and replay undo (no Arduino)
  src/progress.hpp   pure 32-byte completion bitmap
  src/ui.hpp         pure play/pause/selector/win state machine
  src/render.hpp     device drawing (close/overview, menus, overlays)
  tst/main.cpp       native C++ checks
  tst/emulator-save.js emulator save/reboot/corruption scenario checks
  tst/stress_pack.hpp synthetic 900-cell fixtures (CH_STRESS_PACK builds only)
  Makefile
  build/             arduino-cli build tree and isolated emulator fixtures (ignored)
  dist/<board>/      .bin .hex .elf .map .chg, emu.ppm, gameplay.gif
```

Browser prototypes live in `prototypes/`; see the area
[prototype guide](../../docs/web-prototypes.md) for display and input constraints.

## Commands

```sh
make build         # Rev1 firmware -> dist/rev1/ (USB serial enabled)
make build BOARD=rev0
make size          # build + enforce binary <=50432 B and RAM <=18416 B
make size-check    # enforce the size gate on existing artifacts
make size-test     # size-gate boundary and missing-input checks
make test          # native C++ pack/rules/undo/progress/UI checks
make emu           # 3 s headless -> dist/<board>/emu.ppm
make emu-check     # deterministic frame matches saved baseline
make emu-baseline  # accept the current frame after visual review
make gif           # headless capture -> dist/<board>/gameplay.gif
make run           # SDL emulator window
make upload        # flash over USB through the bootloader
make music-generate  # regenerate optimized tracker headers in build/music
make music-promote # regenerate and publish both verified score headers to src/optimized
make music-check   # compare staged and firmware headers to clean generation
make music-test    # compare baseline and generated tracker playback
make build-candidate  # candidate firmware with generated headers -> dist/candidate/<board>/
make size-candidate   # build candidate and enforce the size gate
make clean
make help
```

Browser puzzle reference tests and emulator save scenarios:

```sh
node --test ../shared/campaign/*.test.js
node tst/emulator-save.js   # isolated fixtures under build/, both boards
```

Rebuilding the device pack is an explicit editorial step:
`node ../shared/campaign/export-device-pack.js` writes `src/levels_data.hpp` and
`tst/levels_expected.txt`; normal firmware builds only consume the header.
`../shared/campaign/export-traces.js` writes the browser replay fixture
`tst/coreward_traces.txt`. The synthetic 900-cell fixtures are regenerated with
`node ../shared/campaign/export-stress-fixture.js` for `CH_STRESS_PACK` test builds.

`EMU_PRESS` scripts input for headless runs:

```sh
make emu EMU_SECONDS=5 EMU_PRESS='--press right@1:0.5 --press a@2'
```

`EMULATOR`, `HEADLESS`, `SIZE_TOOL` and `UPLOADER` are discovered from
`../../emulator/build/` and the installed board package; override them if this
project is moved out of the area.

Normal Arduino and Make builds use the optimized headers in `src/optimized/`.
Only score generation and comparison require the sibling `../../ch-atm-fx`
checkout (override with `ATMFX_HOST`). Edit the source scores in `src/music/`
or the compositions in `tools/music/themes.py`. For Python changes, run
`make music-themes` first. Then run `make music-promote music-viewer` to
publish the verified scores, compare all eleven tracks and rebuild the viewer.
The optimizer report and staged headers are in `build/music/`. For a trial
build before promotion, run `make music-generate size-candidate BOARD=rev0`
or use `BOARD=rev1`.

## Firmware notes

- `src/levels.hpp` reads the versioned pack by record length with 16-bit cell indices and a
  a generated flash array. Normal builds use the campaign maxima for board and
  undo storage. Host and stress builds also test 900-cell boards with 254 energy.
- `src/game.hpp` and `src/ui.hpp` contain no Arduino/CHGame headers; the
  browser trace fixture compares the original 42 routes, 237 undo states and synthetic
  edge/900-cell cases against `../shared/campaign/rules.js`.
- `src/render.hpp` reads only `game::State`/`ui::State`/`progress::Data` and a
  small transient effect scalar; no heap is used and the fixed 2 KB stack has
  no recursion.
- The CRJM magic must remain unique among games on the same device; shared
  save pages can still be overwritten by another game saving.

The saved hashes cover the default three-second, no-input frame on each board.
Inspect `make emu` output before accepting an intentional change with
`make emu-baseline`. For other scenarios use matching `EMU_SECONDS`, `EMU_PRESS`,
and a separate `EMU_BASELINE` for both commands. `make size` reports flash
informationally and enforces binary extent (`<=50432`) and static RAM
(`<=18416`), including whether two, one or no save pages are available.

## Crystal Jam prototype (prototypes/)

Design exploration for the Crystal Jam rules, following the area
[browser prototype guide](../../docs/web-prototypes.md). Open
`prototypes/index.html` directly in a browser; there is no server, build step or
network access. It renders a 128x128 indexed framebuffer at a fixed 60 Hz.

### Rules being tested

Hexic ring rotation plus a Lumines-style sweep, on a 9 x 8 flat-top hex board
with five crystal colours.

- SELECT switches between **ring-6** (rotate the six hexes around the cursor)
  and **triad-3** (rotate the three hexes around a vertex).
- A resonance line sweeps the board and alternates direction each pass.
  Connected same-colour groups of 3+ pop only as the line crosses their column.
- Cleared cells stay empty until the sweep ends; gravity then compacts each
  column and new crystals refill the tops. Clusters made by that refill wait
  for the next pass.
- Each sweep has a clear target. Missing it adds a jam segment; a big clear
  removes one. Eight segments jam the board and end the run. The board itself
  is never locked, so rotation stays available everywhere.
- Sweep speed increases and the target grows with each level. Score rewards
  larger groups and multiple groups cleared in one sweep.

### Controls

| keyboard | device | action |
| --- | --- | --- |
| arrows / WASD | D-pad | move cursor |
| Z | A | rotate clockwise |
| X | B | rotate counter-clockwise |
| Shift | SELECT | ring-6 / triad-3 |
| Enter | START | pause; restart when jammed |

Tester URL parameters, not part of the device design: `?seed=12345` fixes the
seed, `?t=600` pre-runs that many ticks with no input (deterministic
screenshot state), and `?mode=triad` starts in triad mode.

Rules are host-tested with Node's built-in test runner:

```sh
node --test prototypes/rules.test.js   # or: make demo-test
```

### Palette ground rules

- **16 entries, one shared palette per frame**, drawn only as palette indices.
  The demo writes indices into a 128x128 byte buffer and blits once per frame;
  the firmware will do the same through CHGfx.
- **RGB444 values** (each channel a multiple of 17), matching the template's
  `GFX_12BPP`.
- **No blending or antialiasing inside the screen.** Every pixel is exactly one
  palette index; effects are shape and dither patterns, never mixed colours.
- Fixed roles: 0-5 environment and UI, 6-15 five crystal body/facet pairs.
  Colour is never the only cue: each crystal has its own facet glyph (dot,
  horizontal bar, vertical bar, X, square).
- Palette cycling, if added, may only animate the sweep/flash slots.

| index | colour | role |
| --- | --- | --- |
| 0 | `#111133` | background |
| 1 | `#222244` | HUD panel |
| 2 | `#333366` | hex outline / trail |
| 3 | `#7788aa` | dim ice / invalid cursor |
| 4 | `#ccddff` | ice light / HUD text |
| 5 | `#ffffff` | sweep line / pop flash |
| 6 / 7 | `#00cccc` / `#99ffff` | cyan body / facet |
| 8 / 9 | `#dd0099` / `#ff99dd` | magenta body / facet |
| 10 / 11 | `#ddaa00` / `#ffee88` | amber body / facet |
| 12 / 13 | `#22cc44` / `#99ff99` | green body / facet |
| 14 / 15 | `#6633ff` / `#bbaaff` | violet body / facet |

### Not proven by the prototype

- No sound, save, menu, or device timing. Browser frame pacing is not evidence
  of the achievable rate on hardware.
- Hexes are drawn from geometry; final crystal sprites, pop effects and the HUD
  are placeholders.
- Rules tuning (clear targets, sweep speed curve, jam segment count) needs
  physical playtests.

Open design questions: which rotation model ships (or both as modes), how the
triad cursor feels on a d-pad, alternating versus fixed sweep direction, and
whether rotations should cost a resource.

## Coreward puzzle playtest (shared/campaign/)

Open [Coreward](prototypes/drill/index.html#play) directly in a browser.
The browser drill presents eight lessons, followed by an 18-board Medium
campaign and a 16-board varied-gem Expert campaign, with two solo mines,
all six pairs, five triples and three all-four boards. The earlier twelve-board Easy and
Medium progression remains available under **Other generated and handcrafted
comparisons**, along with the generated and approved Expert puzzles. Generated
Medium and Expert boards include their routes and proof counts. The browser
saves completion separately for each campaign batch.

Expand **Digging lab** for the terrain comparisons. The four Approach puzzles move the rig
to compare 0, 2, 4 and 6 terrain cuts before the first reaction. The four
Bridges puzzles keep the rig, gems, exit and 11 energy fixed. They replace
stone shortcuts with dirt detours to require 3, 4, 5 or 6 terrain cuts.
The final four variants add air pockets. Open mouth and Side door use
Approach 6 as their baseline. Hollow seam and Twin caves use Bridges 6.
Dark cells are free to cross once reachable.
The live counters separate direct terrain cuts from gem strikes. Blocks
cleared by reactions are free. Undo and restart update both counts.
The counts describe winning routes and impose no extra win condition.

Open **Reaction lab** above the Story campaign. The last row adds four
browser-only experiments. Try **Topaz fan** and **Aqua split** from the
same side. Topaz fires straight ahead and 45° to either side. Aquamarine stops the incoming
beam and sends rays left and right relative to it. **Rose windows** introduces
Rose Quartz, which fires along all four diagonals. **Prism relay** combines
the three. Each new gem costs two energy to drill directly. Triggering it
through another gem is free. In Prism relay, compare drilling up and right
from the starting position. The drill still moves orthogonally. Rays stop at bedrock or the
edge, and chained gems can inherit diagonal directions.

The original eight puzzles keep their progress slots. Expert and both labs use
the experimental rules. Blue veins pass the strike direction to every gem
touching an edge. A purple amethyst fires a beam 90° clockwise from the
incoming direction, stopping the original beam at the turn. Each tile fires
once per cut, using the first direction that reaches it. The gold preview
shows the combined result. The lab has its own progress slot.

The demo tests replay each lab solution and exhaustively check for cheaper
wins using the JavaScript rules. Expand **Original handcrafted challenges** to try the earlier three-gem rules.

The eight original handcrafted challenges start with every tile filled except the rig
and exit. They have no bedrock and no spare energy. The second row spans 11×9 through 18×16. The overview tracks the scrolling
9×8 window and previews reactions beyond its edges.
Choose **Full map** or press **M** to fit the whole mine on the game screen.
Drilling pauses until you press **M**, **X**, **Escape** or **Back to drill**. Try each before opening
**Get a hint**. **Show solver notes** reveals the route and explains an
early decision. Expand the comparison list to play the eight generated
examples. The original nine excavations and six comparison puzzles are
also available. Each collection saves progress independently in the browser.

| Challenge | Energy | Winning first cuts | What to watch for in a playtest |
| --- | ---: | ---: | --- |
| Dividing line | 12 | 2 of 4 | Can the player spot a shared link between veins? |
| Short fuse | 7 | 1 of 4 | Does the player predict which way a blast will fire a beam? |
| Blind angle | 10 | 1 of 4 | Can the player plan a firing position before reaching the emerald? |
| Afterburn | 10 | 1 of 4 | Does the player recognize when to postpone a reaction? |
| Fault lines (11×9) | 12 | 2 of 4 | Can the player compare gaps outside the starting view? |
| Flashpoint (12×10) | 9 | 2 of 4 | Can the player predict the reach of the second blast? |
| Crosscut (14×12) | 8 | 1 of 4 | Does the player plan where two beams should cross? |
| Twin spires (18×16) | 8 | 2 of 4 | Does the preview make a distant chain reaction readable? |

The Rust solver proves these budgets. On the original four boards, the longest misleading branches
allow 6–10 additional cuts even on the winning routes with the shortest
such detours. A legal detour may look unappealing to a player. Compare
actual first choices, retries and the point where a player notices the
mistake before using these metrics to change the generator.

**Excavation** starts with a filled board. Use the arrows to aim and Z
to drill and step. Dirt and crystals cost 1 energy, stone 2 and basalt 3.
Bedrock blocks the drill. Gold marks preview the entire reaction, which
costs only the initial strike. Collect every crystal and walk to the exit.
Travel through open tunnels is free, even at zero energy.

- **Sapphire Bay** has blue diamonds that clear a vein along shared edges.
- **Ruby Ridge** has red pockets that blast a 3×3 area and ignite nearby pockets.
- **Emerald Vault** has green crystals that drill straight ahead in the
  direction of the strike until bedrock or the board edge.

Two earlier modes remain available for comparison.

- **Sliding Drill** uses arrows to aim and Z to launch. The rig slides to
  bedrock. Cross the exit with all gems collected to finish.
- **Crystal Cascade** uses arrows to move a cursor. Z clears the selected
  colour group. Falling gems that join groups of four or more trigger
  free clears. Empty the board to win.

X (B) undoes a paid move, Enter (Start) restarts, and C (Select) opens
the planet. Choose a region with left/right and a level with up/down.
Z (A) launches the selection. C returns to the current attempt.
The on-screen buttons and level list are browser conveniences.

The 60 Hz browser prototype shares the expedition's 128×128 indexed
renderer and 16-colour RGB444 palette. Undo stores board snapshots in
JavaScript; the standalone firmware described above implements undo by replay
against the reviewed pack. The browser prototype does not measure hardware
timing or audio.
Run `node --test ../shared/campaign/*.test.js` for solution replays and simulated
page inputs. Run `node ../shared/campaign/verify-challenges.js` to recheck the four
authored puzzles with the Rust solver. Rebuilding the generated examples
with `node ../shared/campaign/import-samples.js` leaves the authored boards intact.

## Earlier incremental expedition (prototypes/expedition/)

Expand **Earlier incremental expedition** on [the game page](prototypes/drill/index.html#incremental). Pick a
region with left/right, choose a depth with up/down and launch with Z (A).
Each new beacon permanently adds one energy. Light them all and drill
the bottom exit. Every four paid cuts anywhere, a Shallows mine produces
one crystal of its colour. Clearing Deep raises that to three. Replaying
a finished board earns crystals without duplicating permanent bonuses.
Finish the first layer of
each starting region to open both deeper layers, then finish both to
unlock the Emerald Vault. Try reaching the core in as few trips as possible.

| Key | Device | Action |
| --- | --- | --- |
| Arrows | D-pad | Choose a site or upgrade, aim at rock, move through tunnels |
| Z | A | Launch, drill and step, buy or acknowledge |
| X | B | Open or leave the workshop, undo up to four cuts underground |
| C | SELECT | Return to the map and keep your haul, position and excavations |
| Enter | START | Pause or resume underground, toggle the workshop on the map |

Relaunch for a full battery. Dirt, crystals, beacons and the exit cost one.
Striped rock costs four before upgrades. Blue veins clear along shared
edges. Red blasts clear a 3×3 square and can trigger more crystals.
Green cells restore four energy after the cut. Vertical pillars block blasts.

The 60 Hz browser shell renders a 128×128 indexed frame with 16 RGB444
colours. It adds touch buttons, a field guide and a reset button outside
the device screen. Browser storage holds a base64 copy of a 94-byte
record, with a 110-bit excavation mask per board. The original 64-byte
save loads with the active excavation in each region preserved. Undo history is
session-only. There is no idle income, sound or firmware port. Board
layouts and save format are experimental. Run the focused checks with
`node --test prototypes/expedition/*.test.js` from this directory.

## Earlier drilling slice (prototypes/drill/)

An arcade prototype for the core loop of an incremental mining game. Open
`prototypes/drill/index.html` directly.

### Rules being tested

- Free-moving vehicle with collision over a square tile grid, 40 columns wide
  and generated downward. The camera follows the 16×16 rig across 24×24 tiles.
- Steer continuously with the d-pad. Gravity pulls the rig down open shafts.
  Hold Up to climb. The last direction pressed aims the drill.
- Hold A to drill the aimed tile and move into the opened tunnel. If the
  center path is clear, the drill can pick up an adjacent tile blocking
  the vehicle at a seam. Partial progress stays per tile.
- Block hardness rises continuously with depth, more steeply near the
  surface. Drill upgrades increase cutting power and reduce the time needed.
  Rock takes longer than dirt, and bedrock redirects the route.
  Deeper crystal pockets and lodes take longer to drill and award more shards.
- Break tiles in quick succession to build a chain. Cuts 5, 10, and 15 raise
  the shard multiplier to 2×, 3×, and 4×. The chain expires 0.8 seconds after
  the last completed cut, including time spent drilling harder tiles.
- Breaking an X-marked rock resets the chain. Drill around it to keep the
  multiplier.
- Crystal pockets and lodes take one cargo slot each. The chain changes the
  haul's value. A full hold stops crystal cuts until you unload.
- Climb out of the starting shaft and move right to the surface shop to sell cargo and buy a larger hold, wall grip, or more
  drill power. Hold toward a wall to grip it in midair. Your cuts and
  upgrades carry over to the next trip in this mine.
- The dock sells 10 m shaft extensions through explored tunnels. Each
  extension adds a lift stop and moves the drop point deeper. Build an auto-drill for 100 banked
  shards on a mined crystal tile.
  It pays into the bank every six seconds of mining time.
- Loose rock shakes when you cut away its support. A falling rock stuns the
  rig and breaks its chain.
- Reach the core sample at 750 m, then press START to replay the same seed.

### Controls

| keyboard | device | action |
| --- | --- | --- |
| arrows / WASD | D-pad | steer, climb, and aim. Up and Down select dock items |
| Z | A | hold to drill the aimed tile |
| X | B | enter the surface shop and sell, or drop back in from the dock |
| C | SELECT | tap to build an auto-drill |
| Enter | START | pause, resume, or replay after reaching the core |

At the dock, press Z to buy the selected upgrade or choose Drop In.

Tester URL parameters: `?seed=12345`, `?t=600` pre-run ticks, `?drill=600`
pre-runs holding drill-down.

Rules are host-tested:

```sh
node --test prototypes/drill/rules.test.js   # or: make demo-test
```

## Parked polar experiment (prototypes/mine/)

The earlier map/shaft/polar-disc prototype is kept as reference but is not the
active direction. It has its own rules and tests (`prototypes/mine/rules.test.js`).

A separate mining-incremental idea in the same project: a 2D slice of a
crystal world, dug from the rim toward the mother crystal at the centre. Open
`prototypes/mine/index.html` directly in a browser. It renders a 128x128 indexed
framebuffer at 60 Hz, uses the same RGB444 palette rules and keyboard mapping
as the Crystal Jam prototype.

### Rules being tested

- The world is a large disc of 14 polar rings (798 cells), bigger than the
  screen. The map pans with the cursor and never shows the whole world. Six
  angular provinces carry a richness multiplier.
- The rim is surveyed; every other cell is fog until a cleared neighbour
  reveals it. The map cursor only enters revealed cells.
- A selects a spot on the map and enters the drill scene. On an uncleared rim
  cell, A opens a shaft first if affordable; B opens a shaft without entering.
- The drill scene pins the vehicle (a box) at the top, facing down. The world
  rotates so radial-inward is screen-down. The D-pad chooses any of the four
  neighbours; hold A to drill and advance. B returns to the map.
- Rock pays a little; crystal pockets pay much more and take much longer.
  Each ring holds one lode. Ring r needs drill tier r. Shaft cost scales with
  province richness.
- The full game wants the whole disc cleared before the core opens. This slice
  is aimed at the first five minutes.

### Controls

| keyboard | device | action |
| --- | --- | --- |
| arrows / WASD | D-pad | map: move cursor; drill: choose direction |
| Z | A | map: enter drill / open shaft+enter; drill: hold to dig |
| X | B | map: open shaft; drill: back to map |
| Enter | START | shop; A buys, START closes |

Tester URL parameters: `?seed=12345` fixes the seed, `?t=600` pre-runs that
many ticks with no input, `?scene=drill` starts in the drill scene.

### Not proven by the prototype

- No sound, save, menu, or device timing. Browser frame pacing is not evidence
  of the achievable rate on hardware.
- Polar cell rendering, fog, rotation, effects and HUD are placeholders; the
  firmware port needs a sprite/scanline pass and a size check. 798 cells of
  state would also need a procedural or packed representation on device.
- Economy tuning (upgrade costs, lode payouts, province spread) needs
  playtests. Human pacing has not been measured.

Rules are host-tested with Node's built-in test runner:

```sh
node --test prototypes/mine/rules.test.js   # or: make demo-test
```



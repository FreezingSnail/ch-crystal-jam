# CH Crystal Jam

CH Crystal Jam ships Coreward as a standalone CHGame firmware on both Rev0 and
Rev1. The 250 puzzles include 12 teaching lessons, 14 Medium, 23 Expert and
201 Super Expert boards. The game supports conductive chains, replay undo,
zoom and completion-only progress. The browser campaign and earlier prototypes
remain in `CHCrystalJam/prototypes/` as the playable reference; shared campaign
rules, generated boards and host exporters live in `shared/campaign/`.

Medium starts with eight two-gem boards, followed by six three-gem boards.
The early pairs have separate groups to clear and two spare energy. Four gem
types first appear in Expert. Existing saves retain completion by slot,
including the redesigned boards.

## Crystal tutorial

Clear every crystal and reach the exit within budget for **Solved**. Use the
minimum energy for **Perfect**. The first four lessons each take two drills
and leave two energy spare. Walk through open tunnels for free and aim from
different positions to compare the previews. In Tutorial and Medium the lower
GEMS count shows how many crystals the aimed cut would clear. Expert and
Super Expert show the total number of tiles instead. Triggered crystals fire
for free, once per cut.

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

![Sapphire, Ruby, Emerald and Amethyst crystal tutorial](web/public/assets/crystal-tutorial.svg)

## Device controls

| Device input | Action |
| --- | --- |
| Any button on the splash | Open the main menu |
| D-pad | Walk open tunnels or aim at the adjacent tile |
| A | Drill the aimed tile / advance after a win |
| B | Undo the last paid cut before solving the level |
| SELECT | Toggle close (12×9, 10 px/tile) and whole-board overview |
| START (short release) | Pause menu: Resume, Restart, Level Select |
| Left / Right while paused | Switch tracks immediately |
| A on Music in the main menu | Switch music on or off for this session |
| A on Shuffle in the main menu | Toggle track shuffle for this session |
| SELECT while paused | Mute or unmute music for this session |
| START (hold 3 s) | Return to the CHGame menu (system behavior) |

The main menu shows separate Tutorial, Medium, Expert and Super Expert
completion totals. Each tier opens at its first unsolved puzzle. Only CRJM version 3 saves are loaded. Older saves start a fresh campaign. The 32-byte completion
bitmap lives in the two shared flash pages
(0xF500/0xF600) with no reserved storage. Another CHGame game that saves can
overwrite it, so expect progress loss when another game first saves. A failed
write keeps completion in RAM and shows `UNSAVED` without retrying. The Coreward theme loops until the first puzzle starts. Shuffle is on by default. With shuffle off before starting, playback begins with Drift and follows the listed order. Changing shuffle never interrupts the current song. Songs change at the loop ending nearest two minutes and keep playing through pauses and menus. Two original puzzle-techno tracks in the viewer (Prism and Facet) are marked as made by DeepSeek. Open the [track viewer](CHCrystalJam/prototypes/music/index.html) or see the [soundtrack and preview instructions](CHCrystalJam/docs/chgame-firmware.md#soundtrack). Run `make music-viewer` in `CHCrystalJam/` to generate the ignored `tracks.js` bundle first.
No SD card or bootloader change is required.

Open [Coreward](CHCrystalJam/prototypes/drill/index.html#play) in a browser to try
the reference campaign and the other prototypes. The earlier polar-disc
experiment in `CHCrystalJam/prototypes/mine/` (fog, shafts, map/drill scenes) is
parked as reference.

The repository lives inside the CHGame area and uses its installed board package
and sibling emulator. See the area [platform](../docs/platform.md),
[development workflow](../docs/dev-flow.md), and
[browser prototype guide](../docs/web-prototypes.md).

```sh
cd CHCrystalJam
make test
node --test ../shared/campaign/*.test.js
node tst/emulator-save.js
make emu-check
make size
make size BOARD=rev0
```

Web release build from the repository root:

```sh
make -C CHCrystalJam release-cart
node --test web/test/*.test.js
node web/build.js
```

See [the sketch README](CHCrystalJam/README.md) for commands, the baseline
workflow and save details. The game uses the save magic `CRJM` (version 3).

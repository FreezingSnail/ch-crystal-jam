# Coreward on CHGame

The handheld uses the [browser campaign](../../shared/campaign/main.js) with
four menu tiers based on permanent slots. Tutorial covers slots 0–11,
Medium 12–25, Expert 26–48 and Super Expert 49–249.
All use conductive crystals. Leave alternate modes,
research sets, generation, search and proof data on the host. The
[offline plan](puzzle-implementation.md) predates this campaign.

## Budget by binary extent

The platform allows 50,944 bytes. Reserve the final two 256-byte pages for
alternating saves. Require **both** board builds to produce a .bin of at most
50,432 bytes. `make size` enforces that extent and the 18,416-byte static RAM
limit on both boards (`tst/size-check.sh`).
Treat the upstream [device table's save-pages warning](https://github.com/bateske/CHGame/blob/main/spec/chgame.md#devices)
as a release failure on either board. Installed CHGame 0.4.1 can still write
one page through 50,688 bytes, but the cart spec only promises saving through
50,432. A successful save::available() check alone cannot verify redundancy.

| Spark baseline from make size | Flash text + data | Binary bytes | Static RAM | Binary growth available |
| --- | ---: | ---: | ---: | ---: |
| Rev0 | 11,488 | 11,748 | 11,760 | 38,684 |
| Rev1 | 11,584 | 11,844 | 11,760 | 38,588 |

Use Rev1 for initial planning. Allow 10,000 additional bytes for rules,
decoder and progress, 10,000 for drawing and effects, 6,000 for menus,
font and short lesson prompts, 7,000 for tracker code, music and sound
effects, and 1,900 for levels. That leaves 3,688 bytes in reserve.
These are planning allocations. Measure deltas after linking
each slice because Spark code will drop out and new library calls can pull
in extra code. Use shared indexed tiles and palette swaps on the 128×128
display. Keep long descriptions and generated names off device.

## Host export and compression

Feed the common approved catalog to the explicit Node exporter
[export-device-pack.js](../../shared/campaign/export-device-pack.js). It preserves
the original 42 records and stable physical slots, then emits the const pack
array plus Story/Bonus presentation slot lists and stable per-slot labels in
`src/levels_data.hpp`, with host replay fixtures. Normal firmware builds
consume the header. Regeneration via build-campaign.js stays a separate
editorial decision.

### Device pack v2

The first bytes are 0xc2 and the level count (1–250). To find a slot, skip
records by length and decode only the selected record. The common header
stores a one-byte payload length and one byte containing a shape index in
the upper nibble and energy in the lower nibble. Shapes in order are 9×8,
10×8, 10×9, 11×9, 12×9 and 13×10. A zero length introduces a little-endian
16-bit payload length and explicit width, height and energy bytes. Axes
are 1–255, area at most 900 cells and energy 1–254.

Read row-major bits most significant first. Basalt uses 0 and stone 10.
The five-bit codes 11000 through 11011 represent dirt, ruby, emerald and
amethyst. The six-bit codes 111000 through 111111 represent sapphire,
tunnel, start, exit, topaz, rose quartz, aquamarine and bedrock.
Require one start, one exit, at least one gem and only zero padding up
to the next byte. Replace the start with a tunnel.

The 250 boards occupy 6,589 bytes. The handheld computes each tier from
the permanent slot ranges, so the linker can omit the presentation tables.
The exporter emits the largest board area and energy alongside the pack.
When all records have short headers, the cartridge skips records by their
one-byte lengths and trusts the generated tile stream. Only use this path
for the built-in data. Host and stress builds use the checked reader for
external fixtures. The [campaign test](../tst/campaign250.js) compares
both builds with every exported board and replays the primary and alternate
routes with undo.

### Speaker timing

The 48 MHz timer counts 1000 clocks per PWM cycle (48 kHz). Every third
interrupt mixes a sample (16 kHz). Eight samples advance one tracker tick
(2 kHz). Pausing holds the duty at 500 counts, so the carrier continues.

### Title menu driller

The [Lowpoly Modeler project](../tools/art/coreward-driller.lowpoly) supplies
nine orthographic views in the [indexed sprite sheet](../tools/art/driller.png).
Each frame is 20×14 pixels. The menu centers it at double size, mirrors the return
arc and advances every six game frames for a 16-step rotation. Palette index
15 is transparent. Runs use four bits each for length minus one and color.

Run `python3 tools/art/pack-driller.py` from CHCrystalJam with Pillow to
regenerate `src/driller.hpp`. The script also documents how to rebuild
the sheet from the model. The firmware reads 646 bytes of runs and 18
bytes of offsets directly from flash.

### Puzzle sprites

The screen uses 16 colors. Each tile type shares four palette entries across
its frames. Gems use three visible colors plus transparency. The white glint
draws separately. Each of the seven gems turns through 12 views at 30-degree
intervals, holding the front and back for three beats each. The overview
shows the front faces. The amethyst arrow stays clockwise on both faces.

The 91 terrain, portal and gem frames share 79 unique shapes. Each shape
stores 121 two-bit pixels in 31 bytes, low bits first. Shapes, the 91-byte
frame map and 56 bytes of palettes take 2,596 bytes. Tile offsets and turn
timing add 30 bytes. The gameplay driller keeps its ten palette entries at
four bits per pixel in 61 bytes, bringing the total to 2,687 bytes.

Run `python3 tools/art/pack-tiles.py` from CHCrystalJam with Pillow to
regenerate `src/tiles.hpp` and `../shared/campaign/tiles.js`. Run
`node --test ../shared/campaign/tiles.test.js` to check that the decoded
handheld frames match the browser sprites.

### Earlier compression comparisons

The 42 boards contain 3,336 cells, including 2,388 basalt or stone. All
sizes below include 126 header and 86 offset bytes, excluding decoder,
lookup tables and alignment. The three prefix variants round-tripped all
42 layouts, an odd-sized bedrock sample and a 900-cell synthetic tile
stream in a host experiment.

| Encoding | Total tile types | Campaign bytes |
| --- | ---: | ---: |
| Four-bit fixed | 16 | 1,880 |
| Prefix plus four-bit ID | 18 | 1,385 |
| Prefix plus five-bit ID | 34 | 1,505 |
| Prefix plus eight-bit ID | 258 possible codes | 1,857 |

Five-bit IDs leave 23 spare types. A 30×30 record costs 116–791 bytes
before its directory entry. Weigh the linked decoder against the 375-byte
saving over fixed nibbles. Rebudget flash when adding larger boards.
The shared [Rust board model](../tools/puzzles/src/rules.rs) uses axes 1–255
and at most 900 cells; the historical v1 codec keeps its own 18×16/288 caps.
Exercise the device path with hand-authored large and narrow fixtures
independently.

## Soundtrack

Open the [track viewer](../prototypes/music/index.html) directly in a browser.
Choose a song and press Play. Playback advances through all eleven previews.
Check Repeat track to stay on one song. Drag across the four channel lanes
to seek. Each lane shows peak volume per 20 ms of playback.

The handheld plays four-channel ATMlib2 full scores (0x03) from flash.
Coreward loops until the first puzzle starts. Choose Music and press A to
toggle sound. The Shuffle row directly below it toggles automatic track
shuffling. Both settings start enabled and last for the session; saves contain
only completion bits. SELECT while paused toggles sound.

The first button press on the splash screen seeds the shuffle with
`micros()`. With Shuffle on, automatic playback visits all ten songs before
reshuffling and avoids repeating the last song across shuffles. With Shuffle
off before starting, the first song is Drift and playback follows the table
order. Changing Shuffle affects the next track only and never interrupts the
current song. Each song plays complete loops nearest two minutes, so track
boundaries range from 103.68 to 143.42 seconds. The tracker
repeats on the same tick until the last pass, then silences the voices and
leaves the end cue pending.
The next frame loads the next track without replaying the outgoing downbeat.
Pausing, retrying, opening the main menu, and choosing a new
puzzle all keep playback running. Left or Right in the pause menu
switches tracks immediately when sound is on.

| Track | Style | Bars | Loop duration | Passes | Score bytes |
| --- | --- | ---: | ---: | ---: | ---: |
| Drift | Liquid breakbeat | 24 | 34.56 s | 3 | 1,013 |
| Magma | Hard dance | 24 | 33.41 s | 4 | 679 |
| Prism | Punchy minimal techno | 24 | 40.32 s | 3 | 1,246 |
| Shaft | Electro funk | 24 | 47.81 s | 3 | 1,019 |
| Basalt | Detroit techno | 24 | 43.78 s | 3 | 703 |
| Ratchet | Electro breaks | 24 | 35.71 s | 3 | 786 |
| Strata | Detroit techno | 24 | 43.20 s | 3 | 751 |
| Facet | Melodic arp techno | 24 | 47.23 s | 3 | 1,899 |
| Cascade | Liquid breakbeat | 32 | 47.62 s | 3 | 937 |
| Auger | Drum and bass | 32 | 41.47 s | 3 | 847 |

The viewer opens with **Coreward**, the 47.23-second title theme.
It stretches Drift’s A–C–E–D motif over a low D, adds a second pulse voice
in the gaps, then drops the percussion before looping. Its optimized score uses 1,036 bytes.
The ten gameplay scores use 9,880 bytes combined.

Magma leaves a beat of space after a snare swell. Its tracker rate of 68
gives 29 control ticks per step at 2 kHz, or 172.4 BPM at 24 steps per beat.
Ratchet (161 BPM) pairs short noise bursts with the bent whistle and moves
its breakdown to bars 9–12. Auger (185 BPM) saves its accelerating roll for
bars 16 and 32, with a low E pedal and a high answer between them.

The viewer credits Prism and Facet to DeepSeek. Facet is the effect showcase:
sustained pulse arpeggios, volume-swell pads with slide automation, vibrato
lead and tremolo pads, plus retriggered noise fills. Manual skips in the pause menu follow the
order in the table. Each song loaded this way counts toward the shuffle. `tools/music/themes.py` reads
the boards in `tst/coreward_traces.txt` and writes the shared native patterns
to `src/music/themes.hpp`. Run `make music-themes` after changing a seed.
The handheld reads the compiled scores directly from flash.

`make music-themes` also runs `make music-generate`. The host compiler uses
the sibling `../../ch-atm-fx/tools/tracker` optimizer and the vendored
player to verify all eleven tracks. Staged headers and `report.txt` go in
`build/music/`. The report includes peak commands and maximum call depth.
The current set peaks at 44 of 64 commands per tick and two nested calls.
These are interpreter limits. Check interrupt timing separately on hardware.

Use `make music-promote` to regenerate and copy the verified headers into
`src/optimized/` for normal firmware builds. `make music-check` compares
both copies with clean generation. `make music-test` compares the original
and optimized PCM and channel traces and rejects score growth. Candidate
builds use the staged headers directly.

- **Cascade** takes the six connected sapphires in Story 2 in the order the
  reaction reaches them. Each step moves up the G minor pentatonic scale.
  The climb spans two bars and the reply reverses it over Gm–Bb–F–Eb, with the
  full breakbeat entering on bar one.
- **Basalt** reads eight columns from two Story 1 rows per 16-step bar.
  Dirt, stone and basalt use their cutting costs to set pitch, accent and
  gate length. The kick stays steady as the layers change.

From CHCrystalJam, run `make music-test` with a C/C++ compiler and Python 3.
The test plays each arrangement twice through the tracker and mixer. It
compares channel volumes, checks the end cue and exercises pause, resume,
mute, manual skips and two full shuffled playlists. One complete pass per song is written
to `build/music/*.pcm` with its channel trace. Check buzzer tone and save-time
interruptions on hardware.

After editing a score, update its duration constant in 2 kHz control ticks
and run `make music-promote music-viewer` to test and regenerate `prototypes/music/tracks.js`.
The offline bundle embeds the audio and channel levels for the browser; no
separate WAV preview files are written.

The local CH-ATM2 demo (`../ch-atm-fx` from the repository root) owns the
canonical AtmFx 0.1.0 library in `AtmFx/`. The synth in `src/vendor/AtmFx` is
a snapshot of `../ch-atm-fx/AtmFx/src` with its BSD-3-Clause LICENSE, NOTICE
and library.properties. The host oscillator stub in `tst/atmfx` comes from the
same library. Preserve Coreward's local `atmfx_play_tracker_passes` extension
for finite playback. The title and the optimizer use unlimited repeats (zero
passes). Refresh the snapshot from CH-ATM2 by copying the library source; no
file renames are needed. Only AtmFx drives the buzzer. Both linked images
contain tracker_tick and omit the compact stream reader and SD fetcher. No
foreground refill is needed.

| Board | Binary with 11 scores | Free below 50,432 | Static RAM | RAM free |
| --- | ---: | ---: | ---: | ---: |
| Rev0 | 50,420 | 12 | 12,828 | 5,588 |
| Rev1 | 50,400 | 32 | 12,820 | 5,596 |

These measurements use `make size` with the default `USB=serial`.
Both boards support USB uploads and the USB serial console.

The close-view ripple follows the reaction queue and keeps dim corners visible
between pulses. Successful gem cuts scatter four colored specks for ten frames.
Collecting the final gem expands a white cross with green endpoints from the
exit. Minimum-energy wins show `PERFECT` and other wins show `SOLVED`. The energy
HUD blinks at one remaining energy while gems remain. Bedrock and unaffordable
cuts briefly shake the drill. Gems have a separate white glint. The drill bit
flashes during idle. Whole-board overview uses a compact centered layout when
the board fits at its minimum scale. Main-menu Music and Shuffle settings use
compact adjacent rows. Completing all 250 levels turns the splash logo gold and
keeps its Lemon glint. The host check
`node tst/campaign250.js --verify-perfect-clear` verifies the energy minima
used by the `PERFECT` label with the exact solver.

The menu plays a short click when an item is chosen. A cut that removes one or
more gems plays a gem chime, including the final gem. Successful undo plays a
descending tone. Mute suppresses sound effects and music. Music continues
through menus and pauses. The pause menu shows four live channel meters that
read zero while muted. A win transition also plays a quiet 100 ms accent over
the tracker without changing its playhead. The accent mixer hook is a local AtmFx extension in
`src/vendor/AtmFx/atmfx/mixer.h` and `src/vendor/AtmFx/ch_osc.cpp`. Preserve it
when refreshing the vendor snapshot.

## Runtime boundaries

* CHCrystalJam.ino owns boot, button edges and repeat timing, frame pacing,
  audio and flash I/O. Keep the existing wait/draw/flush sequence.
* src/levels.hpp reads the generated campaign. src/game.hpp owns deterministic
  input, walking, targeting, drilling, undo, restart and victory. Share one
  reaction calculation between preview and commit. Follow the queue order in
  [rules.js](../../shared/campaign/rules.js). First pulse sets direction, each tile
  fires once. Preserve free walking at zero energy. Win on reaching the exit
  with no gems left.
* src/progress.hpp owns stable level slots and save validation. The level
  selector can return to the active attempt while powered on. D-pad walks or
  aims, A drills or advances and B undoes the last paid cut. Proposed
  mapping uses Select for zoom and a short Start release for a pause menu
  with Resume, Restart and Level Select. Preserve the system Start hold.
* src/render.hpp draws board, rig, target, HUD, selector and win overlay from
  read-only state. Center small levels. Use a scrolling 9×8 viewport at
  12 pixels per tile and an overview that fits the board where possible.
  A 30×30 board fits at four pixels per tile with eight rows for the HUD.
  For very long boards, scroll at the smallest readable scale. The close-view
  hint lists B Undo, Select Map and Start Pause. Overview retains Select Back
  to Drill.

### Toggle zoom

One Select press switches views. Ignore button repeat and release. Keep
movement, aim, preview, drill and undo live at both scales. Preserve zoom
through movement, reactions, undo, pause and restart. Center the returning
close view on the rig. Zoom is session UI state outside replay and saves.
Run reactions over the full board regardless of camera position.

### Undo by replay

Keep one mutable board. For each successful paid cut append a uint16_t
containing (origin cell << 2) | direction, where U/R/D/L map to 0/1/2/3.
Record the origin immediately before the cut. Omit walking, aiming and
rejected strikes. Ten bits cover cell 899 and two bits cover direction.

On B with history, pop the last cut, decode the original puzzle from flash
into the live buffer, then reapply each remaining cut from its recorded
origin and aim in order. Use the same deterministic rules and recompute
energy. The normal drill action rewrites each history entry immediately
after reading it. Effects, audio and saves run outside the replay. Finally
set position and aim from the popped entry. This restores the free walking
before that cut and discards walking after it. Clear transient effects.
New cuts append at the shortened history length. This depends on walking
having no lasting side effects beyond rig movement and victory.

A browser experiment replayed all 42 reference routes and checked 237
successive undo states against snapshot undo for board, energy, position,
aim and win status. The longest reference history was eight cuts. Measure
device latency separately for a 900-cell board and up to 253 replayed cuts.
If needed, spread replay over frames while keeping the partial board hidden
and game input suspended.

The built-in campaign needs at most 130 cells and 10 energy. Each paid cut
consumes at least one energy, so ten history entries suffice.

| Game arrays | Cartridge bytes | Stress build bytes |
| --- | ---: | ---: |
| Mutable byte tiles | 130 | 900 |
| Reaction and sapphire traversal queues | 520 | 3,600 |
| Two cell masks | 34 | 226 |
| Two-byte paid cuts | 20 | 508 |
| Total | 704 | 5,234 |

Test indices 255, 256 and 899, rectangular boundaries, overlapping reactions,
full-queue chains, branching after undo and undo after offscreen clears.
Check one zoom toggle per press, including a held button and undo in overview.

## Save decision

Use onboard flash only. No SD card or custom bootloader is required.
Save one **completion bit** per permanent slot. In-game energy and host
solver costs stay out of the save. Use CRJM version 3 with a 32-byte payload
for 250 slots. Ignore all other versions. Leave incompatible records untouched
on boot and write only new progress after a win.
CHGame handles CRC, sequence and page rotation. The two shared pages
provide one 244-byte payload with redundancy. Other games can overwrite it.

The [SD menu guide](https://github.com/bateske/CHGame/blob/main/docs/sd-menu.md)
says to expect progress loss when another game first saves. CRJM identifies
our record in shared flash. It reserves no storage. Show this limitation
in the player guide. Avoid writing defaults on launch. Holding Start for
three seconds returns to the menu, so commit wins immediately and avoid a
destructive action on button-down (use a short release for pause).

In the installed 0.4.1 SDK, chgame/Save.h and Save.cpp place pages at
0xF500 and 0xF600. Each has an 8-byte header (u32 magic, u8 version,
u8 flag, u16 sequence), payload padded to four bytes and a CRC32 over
the preceding bytes. The 32-byte payload uses 44 bytes including framing.
Use the SDK's typed load/store with flag zero. The SDK selects the newest
valid matching record and verifies writes. Keep the size fixed within v3.

Store only `uint8_t completed[32]`. Slot i uses byte i / 8 and mask
`1u << (i % 8)`. Zero means unsolved. A fresh record is all zeroes.
Assert the payload size at compile time. Keep slots 0–41 in their original
order and preserve the added boards at slots 42–249. Ignore inactive bits when
counting completion or choosing a level. Preserve bits for other slots.
Never reuse retired slots. Migrate or bump the SDK version if the mapping
must change incompatibly.

Load once at boot. On a missing or incompatible record use defaults in RAM
without writing. Derive the first unsolved level at boot and the next
unsolved level after a win, wrapping within the active tier. When a tier
is complete, offer the next unfinished higher tier or return to the current
selector if none remains. Keep the cursor and unfinished attempt in
RAM only. Show completion marks and totals. Set a bit only on first victory
and store once between gfx_wait() and the next flush. Replaying a completed
level never requests another write. On failure keep progress in RAM, show
an unsaved indicator and avoid per-frame retries.

## First playable slice and evidence

Prove the full pack on the host first. Round-trip every record against source
rows, reject malformed lengths and padding, then replay the original 42 solutions
through native C++ comparing each action with browser state. Cover mixed
pulses, unaffordable strikes, undo and zero-energy exit walks. Test save
defaults, older versions, invalid slots, repeated wins and failed writes.

Bring up Sapphire Seam and one large mixed Expert board on device with the
same decoder and rules. Measure both binaries and static RAM before adding
the selector and polish. Use make test, make size and make emu-check for
both boards, reviewing intentional Spark frame changes before updating
baselines. Run a separate emulator session with --save across a reboot
to verify persistence and recovery with a damaged newest page.

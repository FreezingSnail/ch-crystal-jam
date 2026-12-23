# Story and Bonus puzzle intake

The host catalog is the review boundary for the campaign. The browser and
the device exporter both read it, preserving the 42-board baseline size, stable
physical save slots and the CRJM v3 completion bitmap. The browser uses Story and Bonus collections. The handheld groups the same
slots into Tutorial, Medium, Expert and Super Expert.

All 250 device slots (0–249) are assigned. Host-only candidate numbering can extend to 254.

## Published campaign

The source for each additional puzzle lives in `approved/`. The first seven
boards from the mixed Expert batch with seed 71200 fill levels 43–49.
The Super Expert batches use seeds 71100 through 71106 in order, with 30
candidates per seed. Seed 71100 keeps the generator order to introduce
Topaz, Rose Quartz and Aquamarine in ten-level groups. Each later batch
interleaves indices 0, 10, 20, 1, 11, 21 and so on. The final batch contributes
21 boards. Of the 201 Super Expert levels, 46 require exact energy and 155
allow one spare. Both winning routes are in the browser catalog.

Regenerate the exports from the approved boards with these commands.

```sh
node tools/levels/intake.js solutions
node ../shared/campaign/export-catalog.js
node ../shared/campaign/export-device-pack.js
make test
```

## Current workflow

Run from CHCrystalJam with Node. No package installation is needed.

```sh
node --test tools/levels/intake.test.js
node tools/levels/intake.js build
node tools/levels/intake.js review story-first-turn build/first-turn.json
node tools/levels/intake.js review bonus-cavern build/cavern.json
```

The two review examples expect a candidate file supplied by the author or
generator. Use one JSON object per file. For example, this tiny authored
board can be used to check the Story path.

```json
{
  "name": "First vein",
  "rows": ["@ss>"],
  "limit": 1,
  "conductive": true,
  "route": "RRR"
}
```

Story is hand-authored. Omit seed and attempt and optionally include
lesson text or a hint. Bonus is produced by the deterministic generator
(`puzzles bonus`), and its JSON includes seed, attempt, recipe provenance,
measured spend, analysis and a tight shared-solver proof. Keep that
provenance and proof intact; review rejects stale, mismatched, capped or
unproven Bonus candidates. Use lowercase IDs starting with story- or
bonus-. Each UDLR step walks or strikes the adjacent tile, exactly as in
browser replay. Review checks reachability, spend and Bonus proof evidence.
Candidate files are parsed as data. Never execute submissions or overwrite
the campaign to review a batch.

Review prints a proposed catalog entry, replay cost and projected device
bytes. It writes nothing. Stage writes a validated candidate to
`staging/<id>.json`; select copies it to `approved/<id>.json` and inserts
its catalog entry transactionally. Both accept `--root DIR` so trial runs
can stay isolated. Playtest for readable decisions, the intended mechanic
and duplicates including visually similar layouts before selecting with the
real catalog root. Create the approved directory on first use. Re-run review
against the latest catalog before adding each candidate, since previews do
not reserve slots. Run build and the tests on the combined selection.

Build emits host JSON on stdout, with Story and Bonus arrays in presentation
order and a shared pack byte estimate. Unlisted files never ship. The
digest covers rows, limit and conductivity. Renaming a level or changing
the winning witness leaves its gameplay identity intact. Keep IDs and save
slots permanent, including retired slots. Reserve 0–11 for the twelve lessons
and 12–41 for the current Medium and Expert boards. Slots 42–48 hold the seven
additional Expert boards and 49–249 hold Super Expert. Use a temporary
catalog for intake experiments because the shipping catalog is full. Reordering the catalog must never move
completion bits. Each collection has its own completion count and next-level path.
Finishing Story must not require playing Bonus.

## Operator verification

Run from CHCrystalJam unless a command changes directory. Keep candidate
trial runs in an isolated `--root` copy before promoting with the real
catalog.

```sh
# Solver/browser parity, intake and end-to-end delivery tests.
(cd tools/puzzles && cargo test --locked --release)
node --test ../shared/campaign/*.test.js tools/levels/intake.test.js

# Review and trial-promote candidates in an isolated catalog root.
mkdir -p /tmp/coreward-trial
cp tools/levels/catalog.json /tmp/coreward-trial/
node tools/levels/intake.js review bonus-demo build/bonus.json
node tools/levels/intake.js stage bonus-demo build/bonus.json --root /tmp/coreward-trial
node tools/levels/intake.js select bonus-demo --root /tmp/coreward-trial

# Deterministic exports for the browser and CHGame.
node ../shared/campaign/export-catalog.js --root tools/levels
node ../shared/campaign/export-device-pack.js --root tools/levels

# Native replay/selector tests, linked size gates and emulator checks.
make test
make size BOARD=rev0
make size BOARD=rev1
make emu-check BOARD=rev0
make emu-check BOARD=rev1
node tst/emulator-save.js
```

`export-device-pack.js` regenerates `src/levels_data.hpp` and the host replay
fixture; it fails on non-contiguous slots, malformed records or an oversized
pack. Generated Bonus candidates are only written after a tight shared-solver
proof (`min == spent == budget`); capped or unproven runs leave no files.
Both linked binaries must stay at or below 50,432 bytes with static RAM at or
below 18,416 bytes.

## Late-game host-only review and offline verification

Late-game candidates (campaign levels 43..254) have a separate host-only
path in `tools/levels/intake.js`. They never enter the shared `catalog.json`,
the browser story/bonus collections, the frozen 42 slots, saves or device
exports. Shared `catalog`, `build` and device exporters reject IDs starting
with `late-`. Late host artifacts live only under `<root>/host-late/`
(`staging/`, `approved/`, `catalog.json`, `solutions.json`).

### Supported formats and bands

- Late review bundle: `format=coreward-late-candidates`, `version=1`
  (`late_review.json` from `puzzles late`); a single candidate object is also
  accepted by `late-review`.
- Recipe `late-selection` v1, `rules_version=1`, `solver_version=3`,
  `pack_version=2`, `manifest_version=3`; host catalog
  `coreward-late-host-catalog` v1 and host solutions
  `coreward-late-host-solutions` v1.
- Campaign levels 43..254; boards are 1..255 axes and at most 900 cells;
  budgets 1..254; `M` is proven primary spend, `B=M+spare`.

| Levels | Band | Ceiling | Unlocked gems | Required special | Spare | Tight allowed |
| --- | --- | --- | --- | --- | --- | --- |
| 43-49 | Expert | 18x16 | `srga` | none | 0..1 | yes |
| 50-59 | Super Expert | 24x20 | `srgat` | `t` | 1 | no |
| 60-69 | Super Expert | 26x22 | `srgatq` | `q` | 1 | no |
| 70-79 | Super Expert | 28x24 | `srgatqw` | `w` | 1 | no |
| 80-254 | Master | 30x30 | `srgatqw` | any special | 0..1 | yes |

`standard` and `strict` use spare 1; `tight` uses spare 0 and is accepted
only in Expert and Master bands. Standard requires multiple strategies or a
proven recovery; strict requires a proven recovery; tight requires an
optimal plan at `B=M`. Exact caps remain enforcement; capped, limit or
`resource_exhausted` evidence is unknown, never a proof, and is rejected.

### Isolated operator workflow

Run from `CHCrystalJam`. Generate and verify with `puzzles late` as documented
in `tools/puzzles/README.md`, then copy the shared catalog into an isolated
root and review/stage/select there:

```sh
mkdir -p build/late-host-root
cp -f tools/levels/catalog.json build/late-host-root/catalog.json
node tools/levels/intake.js late-review \
  build/late-master-w1/late_review.json --root build/late-host-root
node tools/levels/intake.js late-stage late-80-7e2eea525caab011 \
  build/late-master-w1/late_review.json --root build/late-host-root
node tools/levels/intake.js late-select late-80-7e2eea525caab011 \
  --root build/late-host-root
node tools/levels/intake.js late-catalog --root build/late-host-root
node tools/levels/intake.js late-solutions --root build/late-host-root
```

`late-review` is read-only. `late-stage` writes only under
`<root>/host-late/staging/`; `late-select` writes only
`<root>/host-late/approved/` and `<root>/host-late/catalog.json`;
`late-catalog` and `late-solutions` read/write only the host-late files.
No shared catalog, save or device files are touched.

Measured sample for level 80 seed 2026 (`late-80-7e2eea525caab011`):
`campaign_level=80`, mode/profile `standard`, `spare=1`, minimum 86, limit
87, proof states 55 / expansions 55 / reinsertions 0 / bound_checks 109 /
bound_pruned 1, criteria `["multiple-strategies","proven-recovery"]`.
`late-review` imports `../shared/campaign/rules.js` and replays primary,
alternatives and recovery under browser rules, independently rechecks the
proof and work counts with Rust `puzzles solve`, and recomputes chain and
opening evidence. Malformed, stale, mismatched, capped or unproven evidence
is rejected.

### Offline evidence and regression checks

- Offline fixture:
  `tools/puzzles/tests/data/late_master_30x30_seed_2026.json` is a verbatim
  copy of the fixed `late_review.json` above. It is reproducible via the
  documented `puzzles late` command and is not referenced by the live
  catalog or device export.
- Browser/full-map check: `node --test ../shared/campaign/late.test.js` passes 2/0.
  It replays the fixture routes in browser `rules.js` and loads an isolated
  30x30 candidate through existing page UI: full-map button shown, toggles
  overview and back, `mine-view` SVG is `0 0 300 300` with 900 cell rects and
  all seven gem colors; the 128x128 canvas overview paints >3000
  non-background pixels (measured 3772). Known limitation without UI edits:
  the canvas full-map at 30x30 uses scale 3 (r=0) and its emerald branch
  overwrites the 1x1 green glyph with background, so emerald is not
  distinguishable in the canvas overview (also 24..28-wide scales); tracked
  as follow-up `ch-crystal-jam-1yn`. No UI change is part of this work.
- Benchmark and serial/parallel evidence: run
  `cargo run --release --locked --example late_measure` from
  `tools/puzzles` (see `tools/puzzles/README.md` for the measured matrix:
  39 cases accepted, 0 capped, 0 rejections; caps are search limits and not
  proofs). Deterministic serial/parallel parity is verified for the mixed
  range and 30x30 master artifacts.
- Frozen regression checks: the original 42 shared slots and old pack
  manifests remain unchanged; legacy v1/v2 `verify` tests and shared intake
  tests cover them. Late candidates are rejected by shared `catalog`/`build`
  and device exporters.

Gates run for this work: `cargo fmt --check`,
`cargo test --locked --release`,
`node --test tools/levels/intake.test.js ../shared/campaign/*.test.js`, `make test`,
`node tst/emulator-save.js`, plus legacy v1/v2 verify tests.

## Generator design for the next wave

Keep exactly one production Rust solver for all difficulties, author checks
and generated Bonus selection. Start with the conductive search in
tools/puzzles/src/expert/search.rs and move it behind a shared API. Preserve
useful deterministic generation, chamber construction, pruning and test
fixtures where they apply. Retire the historical search in solver.rs and
its alternate production paths as callers migrate. Do not keep a fallback
solver. Independent tests can use tiny exhaustive oracles and recorded
browser traces. Older packs with different rules can be decoded as data
without claiming new proofs under the former rules.

Current limits differ. The conductive path uses u128, 18×16 axis limits
and budgets 1–9. The older path uses five u64 words and 288 cells. The new
model checks axes 1–255, product at most 900 and budget 1–254. Use shared
cell indexing, bounds and mask operations across rules, analysis and search.
Support bedrock, tunnels and all four crystals. Test word boundaries, narrow
strips, ray stops, first incoming direction and zero-energy walking against
browser and device traces. The browser's signed horizontal offsets need
care on widths one and two. Correct those corner cases before promoting
narrow levels.

Generate deterministic connected chambers around an intended solution,
then replay and analyze the full board with one energy budget. Keep attempt
and state caps explicit. Distinguish a proven win, no win within budget,
resource exhaustion and malformed input. Report count saturation. No proof
claim on exhaustion. Record recipe version, seed, attempt, rows, budget,
route, measured spend and proof status in data-only candidate JSON. Expose
dimensions and budget independently from difficulty. Measure accepted
candidates, search states, time and peak memory on several seeds including
a 30×30 chamber layout and an elongated field. A valid shape does not
guarantee tractable exhaustive search.

## Consumer handoff

Use one catalog for browser and firmware. Export in stable slot order and
use explicit collection order for menus. Keep routes and proof metadata on
the host. Check the original 42 records before appending new ones. Reject
slot overflow and malformed record lengths, report projected size before promotion,
then check the linked binary stays within 50,432 bytes on both boards.
Test an interleaved Story addition and Bonus addition against an existing
CRJM v3 save. Keep progress on the same puzzles across display reordering.

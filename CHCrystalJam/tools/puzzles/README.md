# Coreward puzzle tools

Rust generator, solver, difficulty analyzer, pack codec and review-pack
verifier for the Coreward excavation puzzles. The crate keeps pure rules and
search on the desktop; the handheld consumes only the packed level records.


## Single conductive solver and historical rule differences

The crate has exactly one production puzzle-search engine in `src/search.rs`.
It uses the shared pure rules in `src/rules.rs` (including the browser FIFO
first-incoming-direction reaction footprint) for every command:

| Operation | Shared entry point |
| --- | --- |
| `solve`, `analyze`, `generate`, `verify`, `chambers` | `search::solve_board*`, `analysis::*`, `pack::*`, `scaling::*` |
| `expert`, `progression` | `expert::analyze*` -> `search::analyze_plans` |
| `super-expert` | `expert::super_expert` -> `search::opening_routes` (same plan table) |
| fixture replay, live rules, disabled-effect proofs | `rules::*` plus `search::CutEnumerator` |
| diagnostics | `examples/measure.rs` |

The previous `solver.rs` uniform-cost/A* searches, `solver_version` selector,
and duplicate `expert/search.rs` parser/mask/queue model are retired. There is
no fallback solver or feature flag selecting another engine. Unit and
integration tests may still contain small independent oracles and primitive
step enumerators to check the production engine.

Historical formats and rules differ from the current conductive model:

- **Current conductive rules** (`rules.rs`): FIFO queue firing each cell once
  with its first incoming direction; sapphire groups traverse U,D,L,R and relay
  to adjacent crystals in U,R,D,L order; ruby clears a clipped row-major 3x3;
  emerald rays keep the incoming direction; amethyst rays turn clockwise and
  both ray types stop after an uncleared amethyst; bedrock blocks rays and
  walking; tunnels (`.`) are always open free cells; a disabled featured
  crystal is an ordinary one-energy objective that still stops rays. The
  shared model and single solver support 1..255 rows and columns with at most
  900 cells, a 15-word (960-bit) mask whose bits at and above 900 stay zero,
  and search/analysis energy budgets 1..254 (replay remains permissive for
  zero-energy walks and unlimited-budget route checks).
- **Historical recipe and pack limits**: v1 candidate generation (`generator.rs`)
  and the retained pack v1 reader/writer (`codec.rs`) stay at the historical
  18x16 / 288-cell cap, 9-tile code alphabet and, for pack v1, 1..255 budget
  bytes. Review and chamber generators therefore still select 18x16-or-smaller
  boards, while the shared rules/search/analysis model accepts rectangular
  boards up to the 255-axis / 900-cell limit. The bonus recipe (`puzzles
  bonus`, `src/bonus.rs`) uses that shared model directly for 900-cell
  candidates; see the bonus section below.
- **Retired pre-conductive Rust model** (the old `rules.rs`/`solver.rs` pair):
  layered simultaneous waves, no amethyst or tunnel tile, all beams using the
  original strike direction, 18x16 / 288 cells, five-word masks, and A* or
  uniform-cost solvers selected by version. Its fixtures and tests are kept
  where they remain valid under the surviving formats.
- **Pack v1 reader** (`codec.rs`): still decodes the historical 9-tile code
  alphabet (0..8), 18x16 / 288-cell records and 1..255 budgets as data. New
  amethyst/tunnel tiles have codes 9/10 and are rejected by the v1 encoder;
  codes 9..15 remain invalid for decoding. Older pack bytes can be read as
  data, but new chamber/review manifests use `solver_version=3` and are not
  re-proved under retired rules.
- **Deterministic recipes**: generator candidate snapshots, `progression
  --seed 12345` and `expert --seed 12345 --count 4 --max-attempts 2000 --gems
  srga` remain byte-identical to the published browser files. Solver-derived
  canonical routes and bounded-search work counts follow the single conductive
  engine rather than the retired A*/uniform ordering.

## Generate Easy and Medium progression

From `CHCrystalJam/tools/puzzles/`, reproduce the earlier twelve-board
progression and run the browser puzzle tests.

```sh
mkdir -p ../../build
cargo run --locked --release --bin puzzles -- progression --seed 12345 --max-attempts 2000 > ../../build/progression.js &&
cp -f ../../build/progression.js ../../../shared/campaign/generated-progression.js
node --test ../../../shared/campaign/*.test.js
```

The documented command allows 2000 attempts per slot. Easy boards are 9×8
with six energy, minimum spend four, and at least three winning openings.
The six pair combinations cover every pair of gem types. Medium boards are
9×8 or 10×8 with eight energy, minimum spend seven, and two winning openings.
Their combinations include all four triples and two all-four boards.

## Generate Expert puzzles for the browser

Run from `CHCrystalJam/tools/puzzles/`. This reproduces the current four
playtest boards. Write a temporary file first so a failed search leaves
the previous batch playable.

```sh
mkdir -p ../../build
cargo run --locked --release --bin puzzles -- expert --seed 12345 --count 4 --max-attempts 2000 --gems srga > ../../build/expert.js &&
node ../../../shared/campaign/verify-expert.js ../../build/expert.js &&
cp -f ../../build/expert.js ../../../shared/campaign/generated-expert.js
node --test ../../../shared/campaign/*.test.js
cargo test --locked --release
```

Change the unsigned 32-bit seed to try another batch. The count can range
from 1 to 30. The attempt limit covers the whole batch. Each attempt has
its own deterministic random stream and a 40,000-state solver limit.
Incomplete proofs are discarded. The command fails without emitting any
boards if it exhausts the attempt limit.

The Expert recipe cycles through 9×8, 10×8 and 12×9 mines. `--gems srga`
reproduces the original four-type comparison set for seed 12345. The default
`--gems mixed` varies gem count and composition, including solos, all pairs,
triples and all four types. It places connected sapphire and ruby formations, open air cells and
a distant exit. The exact solver requires nine energy, at least seven paid
cuts, one winning opening and one to five winning cut sequences. A different
opening must lead to a route that spends all nine energy over at least six
cuts and leaves one gem. Free walks and equivalent ways of making the same
cut count once. The optional hint gives away the opening.

The Expert solver uses the shared conductive search engine and the demo's
browser-compatible sapphire and clockwise amethyst rules. The generated JavaScript includes both a
winning route and a near miss. Run `node ../../../shared/campaign/verify-expert.js`
to check the published batch and four approved reference boards against
Rust and replay the proofs through the browser rules. For a single ASCII
board use `cargo run --locked --release --example expert_check < board.txt`.

## Generate Super Expert browser playtests

From `CHCrystalJam/tools/puzzles/`, generate a separate collection and replay
both solutions under the browser rules. The checked-in playtest remains in place.

```sh
mkdir -p ../../build
cargo run --locked --release --bin puzzles -- super-expert --seed 2026 --count 12 --max-attempts 30000 > ../../build/super-expert.js &&
node ../../../shared/campaign/super-expert.test.js ../../build/super-expert.js
```

Change the seed for another batch. Use 12 boards for the current web page.
The command distributes 1–30 boards across three bands starting at 50, 60 and
70. A batch of 12 gives four each for Topaz, Rose Quartz and Aquamarine.
Every field includes the original four gems, two copies of the featured gem
and optionally earlier special gems. The recipe scatters them through dense
drillable stone and basalt on 9×8 to 13×10 fields without bedrock.

The solver accepts a minimum of 8 or 9 energy. Every fourth board has exactly
that much energy. The other boards get one spare. For batches of two or three,
only the final board is exact. A single board gets one spare. On an exact board
both saved routes must finish at the proven minimum. Walking is still free.
The solver requires
2–160 winning paid plans under that budget. The minimum route must take at
least five cuts and trigger a featured gem for free. At three or more cuts,
the player must be able to afford a strike on at least two different gems
from connected tunnels. At two or more cuts, changing the approach to a gem
must change which tiles it clears. These options can include traps.

The saved `route` and `alternate` must win from different first cuts. Each
must drill a gem that the other collects through a chain. The solver checks
the cheapest continuation of each winning opening, so it can skip a board
whose only qualifying alternative requires a costlier continuation.
The JS artifact also records the seed, zero-based attempt, number of choices
and plan count. Each attempt has a 42,000-state limit. The generator skips
incomplete searches and emits no partial batch on exhaustion.

This browser recipe leaves `late` pack generation and campaign selection unchanged.

## Review pack artifacts

`generate` writes four files into the chosen output directory:

| File | Contents |
| --- | --- |
| `puzzles.bin` | Pack v1: little-endian `u16` offset table (ten entries for nine boards) followed by encoded level records |
| `puzzles.h` | `emit_cpp_array("kCorewardPuzzlesPack", binary)` — the exact binary bytes plus a `_SIZE` constant |
| `manifest.txt` | Deterministic, strictly ordered key=value manifest with versions, inputs, thresholds, rows, routes, metrics, proof results and rejection counts |
| `solutions.json` | One winning route per zero-based pack slot |

Both `generate` and `chambers` save the same solution format. Start from a fresh
board and follow each U, R, D or L direction, drilling when the target is solid.
Verification checks the file when present and accepts older packs without it.
For the reviewed campaign, run `node ../levels/intake.js solutions` to refresh
`../levels/solutions.json` by save slot. No runtime loads these files.

A review pack contains the nine campaign slots: Sapphire Bay, Ruby Ridge and
Emerald Vault, each with Learn (9x8), Practice (9x8) and Challenge (12x10).
The manifest records the per-slot generator recipe, profile thresholds, board
rows, canonical and witness routes, minimum energy, budget, difficulty
metrics, effect report, proof statuses and rejection counts by reason. It
contains no timings, host paths or timestamps.

Before publishing, `generate` decodes the binary, checks the header and hash,
re-solves every board, re-scores difficulty and the disabled-effect proof,
replays canonical and witness routes, re-checks selection filters and rebuilds
the manifest byte-for-byte. If any check fails, the previous accepted output
in the destination directory is left untouched.

## Commands

Run from `CHCrystalJam/tools/puzzles/`:

```sh
# Full test gates (debug and release)
cargo test --locked
cargo test --release --locked

# Generate the seed 2026 nine-board review pack
cargo run --locked -- generate --seed 2026 --out ../../build/puzzles
cargo run --release --locked -- generate --seed 2026 --out ../../build/puzzles

# Independently verify an existing pack directory
cargo run --locked -- verify ../../build/puzzles
cargo run --release --locked -- verify ../../build/puzzles
```

`generate` prints deterministic lines:

```text
result=generated
seed=2026
slots=9
pack_size=443
pack_fnv1a64=...
bin=puzzles.bin
header=puzzles.h
manifest=manifest.txt
```

`verify` prints `result=verified`, `slot_count`, `pack_size` and
`pack_fnv1a64`. On any verification failure it prints `result=invalid` and an
`error=` line and exits nonzero. `generate --max-attempts N` is available for
failure/limit tests; the default is 64. A failed generation prints
`result=failed`, exits nonzero and writes no files.

### Debug/release parity

The generator uses unsigned wrapping arithmetic and frozen xorshift32/mixing
constants so debug and release builds agree byte for byte. Generate into two
directories and compare all four artifacts:

```sh
cargo run --locked -- generate --seed 2026 --out target/test-artifacts/debug-pack
cargo run --release --locked -- generate --seed 2026 --out target/test-artifacts/release-pack
cmp target/test-artifacts/debug-pack/puzzles.bin target/test-artifacts/release-pack/puzzles.bin
cmp target/test-artifacts/debug-pack/puzzles.h target/test-artifacts/release-pack/puzzles.h
cmp target/test-artifacts/debug-pack/manifest.txt target/test-artifacts/release-pack/manifest.txt
cmp target/test-artifacts/debug-pack/solutions.json target/test-artifacts/release-pack/solutions.json
```

Measured seed 2026 output: all three files are identical between clean debug
and release builds; `puzzles.bin` is 443 bytes with
`pack_fnv1a64=a9d4292544820a19`.

### Tamper and failure checks

The `tests/review.rs` suite drives permanent native Rust tests for:

- pack build (nine slots, 443 bytes, full manifest) and independent verify;
- canonical manifest/binary/header regeneration determinism;
- rejection of tampered binary bytes, offset table, budget byte, truncation,
  header bytes, manifest rows, canonical routes (invalid and alternate valid),
  witness routes, metrics/critical values, proof results, pack hash/size,
  rejection total/attempt/count, malformed/unknown/truncated/reordered
  manifest lines;
- failed generation (`--max-attempts 0` in-process and CLI) preserving sentinel
  previous files byte-for-byte under
  `target/test-artifacts/preserve`;
- CLI `generate`/`verify` roundtrip in `target/test-artifacts/cli-pack` and
  nonzero `verify` on tampered copies in `target/test-artifacts/cli-tampered`.

## Late-game campaign packs (levels 43+)

`puzzles late` is a separate, opt-in publish/verify path for campaign levels
43 and above. It uses the extended v2 codec (`encode_extended_pack` /
`decode_extended_pack`) so seven gems and fields through 30x30 are preserved
without widening the frozen legacy v1 pack. Levels 1-42 remain frozen and are
rejected by `late`.

### Commands and options

```sh
puzzles late (--level N | --start-level N [--count N])
             --seed N [--size WxH | --width W --height H]
             [--profile standard|strict|tight]
             [--gems default|<subset of srgatqw>]
             [--attempts N]
             [--proof-cap N] [--strategy-cap N] [--recovery-cap N]
             [--analysis-cap N] [--disabled-cap N]
             [--workers N] --out DIR
```

- `--level N` selects one level; `--start-level N --count M` selects the
  inclusive range `N..N+M-1` (default count 1). Both/missing/zero/>254/<43 and
  range overflow past 254 are rejected before generation.
- `--size WxH` (or `--width`/`--height`; conflicting forms are rejected) is an
  explicit playable size. If omitted, each level uses its band ceiling:
  43-49 `18x16`, 50-59 `24x20`, 60-69 `26x22`, 70-79 `28x24`, 80+ `30x30`.
- Ranges crossing unlock bands are validated per level through `policy.rs`
  before any attempt runs: an explicit size must fit every level's band
  ceiling, each level's gems must be unlocked there, each Super Expert band
  requires its newly unlocked special in an explicit subset, and `Master`
  requires at least one unlocked special. For example, `--start-level 49
  --count 4 --size 24x20` is rejected because level 49 (Expert) is capped at
  `18x16`; use a size that fits every level (such as `12x10`) or omit `--size`.
- `--profile standard|strict|tight` maps to the selection mode with spare 1 for
  Standard/Strict and spare 0 for Tight. Tight is accepted only where spare 0
  is permitted (Expert 43-49 and Master 80+), and is rejected for 50-79 where
  policy requires one spare energy.
- `--attempts` must be `1..=1024`. Every state cap must be positive (defaults:
  proof 60000, strategy 200000, recovery 200000, analysis 60000, disabled
  60000). `--workers N` is deterministic `1..=16` and is excluded from the
  canonical recipe identity and manifest inputs, so worker counts produce
  byte-identical artifacts.

### Reproduction: mixed late-game pack

From `CHCrystalJam/tools/puzzles/`, generate a pack crossing the Expert/Topaz
unlock boundary (levels 49, 50, 51, 52) with fixed seed, size, profile,
attempts, 2 workers and explicit caps, then independently verify it:

```sh
cargo run --release --locked --bin puzzles -- late \
  --start-level 49 --count 4 --seed 2026 --size 12x10 \
  --profile standard --attempts 4 \
  --proof-cap 60000 --strategy-cap 200000 --recovery-cap 200000 \
  --analysis-cap 60000 --disabled-cap 60000 \
  --workers 2 --out ../../build/late-mixed
cargo run --release --locked --bin puzzles -- verify ../../build/late-mixed
```

Expected measured output for seed 2026: `slots=4`, `pack_size=269`,
`pack_fnv1a64=15311ed68511d569`; `verify` reports `result=verified`,
`slot_count=4` and the same size/hash. Workers 1 and 3 produce
byte-identical files. A single 30x30 Master board reproduces with:

```sh
cargo run --release --locked --bin puzzles -- late \
  --level 80 --seed 2026 --size 30x30 --profile standard --attempts 1 \
  --workers 2 --out ../../build/late-master
cargo run --release --locked --bin puzzles -- verify ../../build/late-master
```

Expected measured output for seed 2026: `slots=1`, `pack_size=461`,
`pack_fnv1a64=08d779d8d1bb75dc`; `verify` reports `result=verified`,
`slot_count=1` and the same size/hash. Workers 1, 2 and 4 produce
byte-identical artifacts.

### Artifacts and versions

`late` writes five deterministic files into a fresh output directory:

| File | Contents |
| --- | --- |
| `late_pack.bin` | Extended codec v2 pack (`pack_version=2`) of boards and budgets |
| `late_pack.h` | Exact binary bytes only as a C++ array `kCorewardLatePuzzlesPack` (no routes, answers or evidence) |
| `late_manifest.txt` | `manifest_version=3`, recipe `late-selection` v1, rules/solver versions, canonical workers-free inputs, pack hash/size and per-slot evidence |
| `late_solutions.json` | `format=coreward-late-solutions`, version 1; solutions keyed by `late-<level>-<digest16>` identity plus primary/alternative/recovery routes, spends, counts/status and work limits |
| `late_review.json` | `format=coreward-late-candidates`, version 1; data-only host candidates (`id`, `campaign_level`, rows, `limit=B`, conductive true, provenance, proof/analysis, routes, recovery, openings, strategy counts, limits, chain evidence, digest) |

The manifest records per slot: slot index, campaign level, board identity
(canonical key and digest), dimensions, `M`, `B`, primary route and spend, up
to three alternative UDLR routes with spend, opening/strategy counts and
status, recovery examples/count/status/coverage, qualification criteria,
new-gem chain evidence, difficulty metrics, proof/work limits and states, and
attempt/rejection counts. The extended binary is the handheld-facing data;
answers live only in the manifest and host JSON sidecars.

Before publishing, `late` verifies everything in memory: it decodes the v2
pack, checks versions/count/IDs/digests/levels/header/hash, independently
re-proves `M`, recomputes `B` from policy, replays every primary, alternative
and recovery route with shared rules, re-runs strategy and recovery analysis
with the recorded limits, rebuilds the selection deterministically with
`workers=1`, and compares all five artifacts byte-for-byte. Publication uses a
staging directory and atomic rename into a fresh directory; invalid arguments,
exhaustion, a state cap, verification failure or an existing destination writes
nothing and leaves previous output untouched.

`verify DIR` recognizes `late_manifest.txt` (`manifest_version=3`) and applies
this late verification, while preserving legacy v1 review (`manifest.txt`) and
v2 chambers behavior, including older packs without legacy solution sidecars.
Late verification rejects edited or missing solutions, stale IDs/digests,
wrong route spends, forged counts, invalid levels, version confusion, corrupted
binary/header/manifest/solutions and trailing/truncated files.

### Multi-seed benchmark, serial/parallel parity and review samples

The fixed benchmark matrix lives in `examples/late_measure.rs`. From
`CHCrystalJam/tools/puzzles/`, run:

```sh
mkdir -p ../../build/wave12
/usr/bin/time -l cargo run --release --locked --example late_measure \
  > ../../build/wave12/late_measure-final.log 2>&1
```

It covers seeds `2026,2027,2028`, 4 attempts per case and the Standard
profile over 8 band-ceiling configs (`49@18x16`, `50@24x20`, `59@24x20`,
`60@26x22`, `69@26x22`, `70@28x24`, `79@28x24`, `80@30x30`) plus 5 smaller
12x10 configs at levels 49, 50, 60, 70 and 80: 13 configs x 3 seeds = 39
cases.

Measured final result: `cases=39 accepted=39 failed=0 capped=0`. Every case
was accepted at `attempt=0` with `attempts_used=1`
(`attempts_used_sum=39`), `construction_rejections_sum=0`,
`selection_rejections_sum=0`, `proof_states_sum=3555`,
`proof_expansions_sum=3555`, `strategy_states_sum=7346`,
`optimal_plans_sum=39`, `within_budget_plans_sum=1076`,
`recoveries_sum=1036`, `replay_ok=true` and `band_ok=true`.
Measured timings: `t_total_ms_sum=4245.348` ms,
`t_construction_ms_sum=89.675`, `t_selection_ms_sum=4155.673`,
`t_phase_proof_ms_sum=25.144`, `t_phase_strategy_ms_sum=61.976`,
`t_phase_recovery_ms_sum=2243.637`. From `/usr/bin/time -l`: peak RSS
`9,568,256` bytes (~9.12 MiB), wall `7.48` s.

Timings and RSS are host-dependent. The `t_phase_*` timings are diagnostic
re-runs of proof, strategy and recovery on accepted boards after selection;
they are not part of artifact identity. Tests and review rely on the
deterministic counts, attempt indices and acceptance results, not on elapsed
time or memory.

Per-config results (seeds in order 2026/2027/2028; `M` = proven minimum,
`B` = limit; plans shown as optimal:within-budget; recovery counts; proof and
strategy state sums; construction+selection total):

| Config | Gems | M | B | Plans | Recovery | Proof states | Strategy states | Total ms |
| --- | --- | --- | --- | --- | --- | ---: | ---: | ---: |
| 49 18x16 | srga | 115/48/152 | 116/49/153 | 1:12/1:29/1:15 | 11/28/14 | 213 | 477 | 142.975 |
| 50 24x20 | srgat | 233/123/208 | 234/124/209 | 1:6/1:2/1:2 | 5/1/1 | 339 | 683 | 663.831 |
| 59 24x20 | srgat | 123/40/200 | 124/41/201 | 1:16/1:2/1:119 | 15/1/118 | 349 | 699 | 277.268 |
| 60 26x22 | srgatq | 94/242/57 | 95/243/58 | 1:58/1:23/1:13 | 57/22/12 | 310 | 663 | 315.688 |
| 69 26x22 | srgatq | 209/221/61 | 210/222/62 | 1:5/1:130/1:38 | 4/129/37 | 457 | 921 | 578.823 |
| 70 28x24 | srgatqw | 235/234/235 | 236/235/236 | 1:135/1:137/1:18 | 134/136/17 | 694 | 1385 | 1224.992 |
| 79 28x24 | srgatqw | 80/128/209 | 81/129/210 | 1:11/1:78/1:3 | 10/77/2 | 343 | 689 | 432.399 |
| 80 30x30 | srgatqw | 86/234/231 | 87/235/232 | 1:2/1:7/1:6 | 1/6/5 | 327 | 667 | 521.722 |
| 49 12x10 | srga | 12/24/43 | 13/25/44 | 1:10/1:3/1:6 | 9/2/5 | 55 | 145 | 13.922 |
| 50 12x10 | srgat | 44/33/28 | 45/34/29 | 1:9/1:20/1:7 | 8/19/6 | 88 | 205 | 10.012 |
| 60 12x10 | srgatq | 39/42/17 | 40/43/18 | 1:2/1:25/1:15 | 1/24/14 | 82 | 210 | 12.694 |
| 70 12x10 | srgatqw | 57/26/77 | 58/27/78 | 1:35/1:2/1:2 | 34/1/1 | 133 | 271 | 26.434 |
| 80 12x10 | srgatqw | 51/61/36 | 52/62/37 | 1:34/1:35/1:4 | 33/34/2 | 165 | 331 | 24.589 |

Every row has 3 accepted cases, all at attempt 0, with 0 construction and
selection rejections, 0 capped cases, and `replay_ok`/`band_ok` true.

#### Caps, limits and assumptions

- Defaults: `proof_cap=60000`, `strategy_cap=200000`,
  `recovery_cap=200000`, `analysis_cap=60000`, `disabled_cap=60000`. The
  benchmark matrix hit none of them (`capped=0`).
- Caps are search limits, not proof results. A capped, limit or
  `resource_exhausted` outcome is unknown and is never treated as a proof of
  loss or win; `late` rejects capped selection. `--attempts` is `1..=1024`;
  caps are positive up to `10,000,000`; `--workers` is `1..=16` and excluded
  from canonical recipe identity and artifact bytes.
- Band size ceilings and policy ceiling sizes remain enforced even when an
  explicit smaller size is accepted.
- This evidence is for the fixed seed matrix only. Generated ceiling fields
  use the deterministic sparse corridor construction, and exact caps may
  exhaust on other seeds; this benchmark does not claim universal
  tractability. It also performs no live-catalog promotion.
- The browser canvas full-map overview has a known emerald glyph limitation
  at large widths (documented below, tracked as `ch-crystal-jam-1yn`).

#### Deterministic serial/parallel output comparison

Mixed range (levels 49..52, 12x10):

```sh
cargo run --release --locked --bin puzzles -- late \
  --start-level 49 --count 4 --seed 2026 --size 12x10 \
  --profile standard --attempts 4 --workers 1 --out ../../build/late-mixed-w1
cargo run --release --locked --bin puzzles -- late \
  --start-level 49 --count 4 --seed 2026 --size 12x10 \
  --profile standard --attempts 4 --workers 3 --out ../../build/late-mixed-w3
cargo run --release --locked --bin puzzles -- verify ../../build/late-mixed-w1
```

Both runs print `slots=4 pack_size=269 pack_fnv1a64=15311ed68511d569`; all
five files (`late_pack.bin`, `late_pack.h`, `late_manifest.txt`,
`late_solutions.json`, `late_review.json`) are byte-identical by `cmp`.
`verify` reports `result=verified slot_count=4 pack_size=269
pack_fnv1a64=15311ed68511d569`.

30x30 Master (level 80):

```sh
cargo run --release --locked --bin puzzles -- late \
  --level 80 --seed 2026 --size 30x30 --profile standard --attempts 1 \
  --workers 1 --out ../../build/late-master-w1
cargo run --release --locked --bin puzzles -- late \
  --level 80 --seed 2026 --size 30x30 --profile standard --attempts 1 \
  --workers 4 --out ../../build/late-master-w4
cargo run --release --locked --bin puzzles -- verify ../../build/late-master-w1
```

Workers 1, 2 and 4 all print `slots=1 pack_size=461
pack_fnv1a64=08d779d8d1bb75dc`; all five files are byte-identical by `cmp`.
`verify` reports `result=verified slot_count=1 pack_size=461
pack_fnv1a64=08d779d8d1bb75dc`.

#### Verified 30x30 Master sample and browser-rules review

The level 80 seed 2026 sample is candidate
`late-80-7e2eea525caab011` (Master, 30x30 = 900 cells, all seven gems
`srgatqw`): `M=86`, `B=87`, `spare=1`, primary spend 86 with 54 paid cuts,
1 alternative spend 87 with 55 cuts, openings winning=1 optimal=1, strategy
`within_budget_plans=2 optimal_plans=1 states=113 routes_saved=2` with
complete/non-saturated counts, recovery_count=1 (decision 53, prefix spend
83, deviation cost 1, continuation cost 3, total 87; complete), proof limit
60000 with states=55 expansions=55 reinsertions=0 bound_checks=109
bound_pruned=1, criteria `multiple-strategies,proven-recovery`, and chain
evidence present: trigger `s`, featured `w`, `cost_saved=1`, `linked_cost=1`,
`linked_hits=2`, `direct_cost=2`, `direct_hits=11`, `cascade_depth=1`.

Generate and verify the sample into isolated output directories, then review
it with the browser rules.

From `CHCrystalJam/tools/puzzles`:

```sh
cargo run --release --locked --bin puzzles -- late \
  --level 80 --seed 2026 --size 30x30 --profile standard --attempts 1 \
  --workers 1 --out ../../build/late-master-w1
cargo run --release --locked --bin puzzles -- verify ../../build/late-master-w1
mkdir -p ../../build/late-host-root
cp -f ../levels/catalog.json ../../build/late-host-root/catalog.json
```

From `CHCrystalJam`:

```sh
# From CHCrystalJam:
node tools/levels/intake.js late-review \
  build/late-master-w1/late_review.json --root build/late-host-root
```

The review prints entry id, `campaign_level=80`, mode/profile `standard`,
`spare=1`, minimum 86, limit 87, proof states 55 / expansions 55 /
reinsertions 0 / bound_checks 109 / bound_pruned 1, and criteria
`["multiple-strategies","proven-recovery"]`. `intake.js` imports
`shared/campaign/rules.js` and replays primary, alternatives and recovery through
browser rules, independently rechecks the proof with Rust `puzzles solve`,
and recomputes chain/opening evidence. It rejects malformed or stale
evidence and never writes shared catalog, save or device files. The host
commands `late-stage`, `late-select`, `late-catalog` and `late-solutions`
operate only under `<root>/host-late/`; shared `catalog`, `build` and device
exporters reject late candidates.

Offline fixture:
`tests/data/late_master_30x30_seed_2026.json` is a verbatim offline copy of
that fixed `late_review.json`; it is reproducible with the documented command
above and is not referenced by the live catalog or device export.

Browser/full-map test from `CHCrystalJam`:

```sh
node --test ../shared/campaign/late.test.js
```

Measured pass: 2 tests passed, 0 failed. The test replays the fixture's
primary/alternatives/recovery in browser `rules.js` and loads an isolated
30x30 candidate through the existing page UI without UI edits: the full-map
button is shown, toggles to overview and back, and `mine-view` full-field SVG
has `viewBox 0 0 300 300` with all 900 cell rects and all seven gem colors.
The 128x128 canvas overview renders >3000 non-background pixels (measured
3772).

Known limitation without UI edits: for 30x30, the canvas full-map uses scale
3 (r=0) and its emerald branch overwrites the 1x1 green glyph with
background, so emerald is not distinguishable in the canvas overview (also
affects 24..28-wide scales). This is tracked as follow-up Bead
`ch-crystal-jam-1yn`; no UI change is part of this work.

## Measured version 1 large-board limits

These are measured facts from the existing tests and docs; they are not
projections for a finished larger campaign.

- A maximum generator/codec v1 18x16 board has 288 cells and a pack v1 record
  of **147 bytes** (3-byte header plus 144 bytes of nibbles); its cleared mask
  is 36 bytes on device. The shared rules/search model itself accepts
  1..255 axes with at most 900 cells (30x30, 90x10, 255x1 are all valid) and
  masks up to 15 words / 120 bytes in host tools.
- Optimal search, exact budget analysis and the disabled-effect proof each
  have a separate **60,000** cap. The recipe allows **64 attempts** per slot.
  Incomplete proofs are reported as unknown/limit, never as a loss, and skip
  the candidate.
- The four-attempt large Practice probe (Sapphire Bay, 18x16: spare 1,
  cuts 4–9, minimum critical choices 1, effect required) exhausts on
  `analysis-limit=4` with the single conductive engine. Large fields are not
  yet a validated campaign size.
- The small Challenge probe (Emerald Vault, Challenge thresholds on 9x8) passes
  at **attempt 0** (`minimum_energy=11`, cuts 8..8, critical_min 6).
- The nine-board review pack is **443 bytes**: six 9x8 records (39 bytes each)
  plus three 12x10 records (63 bytes each) = 423 bytes of records, plus 20
  bytes of offset table.
- The documented maximum 90-board estimate is `90 × 147 = 13,230` bytes of
  records plus `91 × 2 = 182` bytes of offsets = **13,412 bytes**.

## Bonus chamber candidates

`bonus` generates one reviewable, data-only JSON candidate for large or
elongated boards on the single conductive engine. It never publishes to
`tools/levels`; the output directory is chosen explicitly by the caller.

```sh
cargo run --release --locked -- bonus \
  --seed 42 --width 30 --height 30 --budget 12 \
  --out ../../build/bonus-square
cargo run --release --locked -- bonus \
  --seed 42 --width 90 --height 10 --budget 12 \
  --out ../../build/bonus-elongated
```

| Option | Default | Meaning |
| --- | --- | --- |
| `--seed` | required | Unsigned 32-bit seed |
| `--width`, `--height` | required | Axes 1..255 with area at most 900 cells |
| `--budget` | required | Exact shared energy budget, 1..254 |
| `--out` | required | Directory for `<out>/bonus-<seed>-<attempt>.json` |
| `--attempts` | 16 | Positive attempt limit, searched in order |
| `--search-cap` | 60000 | Positive state cap passed to `solve_board_with_limit` |

The recipe builds a single-cell-wide L-shaped bedrock corridor from the start
to the exit across the full width and height. Corridor cells are open tunnels
except for deterministic paid cuts. The last intermediate cell before the exit
is always a crystal (sapphire, ruby, emerald or amethyst chosen by the
attempt's RNG stream); the other cuts are dirt, stone or basalt with costs
1, 2 and 3, chosen so their costs sum exactly to `--budget`. Attempts are
stateless and deterministic from `(seed, width, height, budget, attempt)`.
Deterministic single-cell dead-end tunnel alcoves beside straight open
corridor runs add chamber pockets; each is checked to touch only its open
parent corridor cell and bedrock, so it can never bypass a cut.
The generator replays the planned route with `replay_route` and requires a win
spending exactly the budget. It then calls the shared solver and requires
`Solved` with `min_energy == budget` and a solver route that replays winning at
that minimum. A capped solve, a cheaper bypass, an over-budget or unreachable
board, or malformed input is rejected and never written.

The candidate JSON object has this fixed key order and a final newline:

```json
{
  "name": "Bonus Chamber 30x30 Seed 42 Attempt 1",
  "rows": ["@...#", "..."],
  "route": "RRR...",
  "limit": 12,
  "conductive": true,
  "seed": 42,
  "attempt": 1,
  "provenance": {
    "generator": "bonus-chambers",
    "recipe_version": 1,
    "solver_version": 3,
    "rules_version": 1,
    "width": 30,
    "height": 30,
    "budget": 12
  },
  "analysis": {
    "minimum_energy": 12,
    "route_spent": 12,
    "paid_cuts": 10,
    "free_steps": 48,
    "changed_cells": 10,
    "search_states": 11,
    "search_expansions": 11
  },
  "proof": {
    "status": "proven_win",
    "min": 12,
    "spent": 12,
    "budget": 12,
    "states": 11,
    "expansions": 11,
    "search_cap": 60000,
    "capped": false
  }
}
```

`attempt` is one-based consistently in JSON, filename and stdout. `name`,
`rows`, `route`, `limit`, `conductive`, `seed` and `attempt` are the fields
required by `tools/levels/intake.js` candidates (`limit` equals the budget and
`conductive` is `true`). No timings, host paths or code appear in the file.

Proof status labels are stable and shared by library attempts, JSON and stdout:

| Status | Meaning |
| --- | --- |
| `proven_win` | Shared solver proved a winning route; the generator additionally requires exact `min == spent == budget` before writing |
| `no_win_within_budget` | Shared solver proved over-budget/unreachable, or the corridor is too small to fit the budget |
| `resource_exhausted` | Shared solver hit `--search-cap`; `capped` is true and no candidate is published |
| `malformed` | Invalid options, rows/board, or an internal recipe/proof inconsistency |

Only a `proven_win` candidate is written. On success the CLI writes exactly
`<out>/bonus-<seed>-<attempt>.json`, creating `<out>` if needed, and prints
deterministic `result=generated`, seed/attempt, proof status, energy, state and
expansion counts, attempt/rejection counters (`rejected_no_win`,
`rejected_resource_exhausted`, `rejected_malformed`, `capped_searches`) and
`file=`. Same options produce byte-identical JSON and stdout (timings are never
printed). Counters are saturating: they never wrap, and reaching `usize::MAX`
sets a matching `*_saturated=true` audit flag. If the target file already
exists the command refuses to overwrite it, exits nonzero and leaves the old
file byte-for-byte untouched. If every attempt fails, is capped or invalid, it
writes nothing and exits nonzero with `result=failed` and the rejection
counters. Because the corridor has one frontier cut at a time, the search is
small; a cap of 1 intentionally reports `resource_exhausted` for every
attempt.

Measure multi-seed acceptance, attempted proof statuses, states, expansions
and elapsed time (stdout only; candidates stay timing-free) with:

```sh
cargo run --release --locked --example bonus_measure
/usr/bin/time -l cargo run --release --locked --example bonus_measure
```

The example runs seeds 42..46 for 30x30 and 90x10 at budget 12 with four
attempts per seed and prints per-seed and summary lines. On the authoring host
all five seeds were accepted on attempt 1 for both shapes with 8–13 solver
states/expansions per board (53 total for 30x30, 49 total for 90x10), no capped
searches and under 2 ms elapsed per seed; peak RSS is available from
`/usr/bin/time -l`. Tests in
`tests/bonus.rs` cover byte-identical repeat generation, strict JSON schema
and parseability, large square/elongated replay plus CLI `solve` agreement,
invalid option rejection, refused overwrite preservation, all four proof
statuses, capped search rejection and saturating counters.

## Existing command set

`replay <fixture> [--trace]`, `parse`, `solve [--limit N]` and
`analyze [--budget N] [--feature s|r|g|a]` remain available and unchanged.

## Chamber generator and exact solver v2

From `CHCrystalJam/tools/puzzles`, use a fresh directory for each chamber
pack. The default command builds one two-chamber Sapphire Practice field.
The `generate` and `chambers` commands share the packed tile format and the
single conductive search engine; manifests record `manifest_version=1` for
the review pack and `manifest_version=2` with `solver_version=3` for chamber
artifacts. The verifier checks the recorded format and recomputes every proof
with the same engine; there is no alternate solver selected by the manifest.

```sh
cargo run --release --locked -- chambers --seed 2026 --out ../../build/practice
cargo run --release --locked -- verify ../../build/practice
cargo run --release --locked -- chambers --seed 2027 --region Ruby --profile Deep --width 18 --height 16 --chambers 3 --count 4 --workers 4 --out ../../build/ruby
cargo run --release --locked -- chambers --min-revisits 1 --out ../../build/return
cargo run --release --locked --example measure
```

The plan reserves a route and regional formation before adding side pockets.
Some attempts include a separate crystal that requires returning to the
first tunnel. A bedrock divider has one opening. All rooms share one
energy budget. The generator replays the planned route as an upper bound.
The exact conductive search can find a cheaper route. Selection tests the
final board against the profile and rejects failures in attempt order.
Verification independently solves the decoded records without hints,
regenerates the campaign serially, and compares the binary, C++ header and
full evidence byte for byte.

| Option | Default | Meaning |
| --- | --- | --- |
| `--seed` | 2026 | Unsigned 32-bit campaign seed |
| `--region` | Sapphire | Sapphire, Ruby or Emerald |
| `--profile` | Practice | Learn, Practice, Challenge or Deep |
| `--width`, `--height` | 18, 16 | 6–18 columns and 5–16 rows, independent of profile |
| `--chambers` | 2 | 1 through floor(width / 3) |
| `--count` | 1 | 1–64 slots with shared settings and distinct layouts |
| `--attempts` | 64 | 1–64 attempts per slot |
| `--workers` | 1 | 1–16 concurrent slots, excluded from recipe identity |
| `--min-depth` | 0 | 0–255 additional affordable strikes after a mistake |
| `--min-false` | 0 | 0–918000 summed misleading outcomes along a route |
| `--min-cascade` | 0 | 0–900 waves of newly affected cells from a strike |
| `--min-revisits` | 0 | 0–229500 free steps returning to a traversed cell, zero skips the extra proof |

Each minimum must hold on every budget-winning route. Some combinations
are infeasible. Exhaustion reports the slot and rejection counts. A false
route is a proven losing outcome costing at most the cheapest viable cut.
Equivalent outcomes count once per decision. Depth takes the longest tail
of additional affordable cuts after such an error, then the maximum over
the route. An immediate trap has depth zero. Cascade depth takes the maximum
over strikes. These are structural measures to calibrate in playtests.
Revisits in a replay describe that route. Proving required revisits uses
a separate search with rig position and visited cells. A capped proof
cannot satisfy a requirement.

| Profile | Spare energy | Paid cuts | Minimum critical choices | Featured effect required |
| --- | ---: | ---: | ---: | --- |
| Learn | 2 | 2–6 | 0 | No |
| Practice | 1 | 4–9 | 1 | Yes |
| Challenge | 0 | 6–12 | 2 | Yes |
| Deep | 0 | 9–18 | 3 | Yes |

### Search and measurements

The single conductive engine memoizes exact remaining cost by canonical
cleared mask (free walking makes reachable cells interchangeable), propagates
the caller's upper bound down the search, and prunes with admissible remaining
energy bounds. It collapses connected sapphire veins into weighted vertices on
pure Sapphire boards and uses a Steiner tree bound for up to eight terminals.
For blasts and beams a directed network grants all potential effects, even
mutually exclusive directions; reverse distances allocate costs across
objectives without charging shared rock twice. Disabled-crystal proofs use the
same engine with the featured effect disabled. Independent tiny-board oracle
tests cover disabled effects, alternate paths, turns, tunnels and remote
reactions.

Run the measure example above for the current host. These results used the
60,000-state search limits, the authored budgets for analysis and no route
hints. A dash or incomplete pass means the cap was hit and the result remains
unknown, never a loss.

| Fixture | Minimum | Solve states | Analysis pairs | Disabled states | Incomplete passes |
| --- | ---: | ---: | ---: | ---: | --- |
| Blue seam | 10 | 10 | 18306 | 60000 | disabled |
| Dogleg | 13 | 13 | 60000 | 60000 | analysis, disabled |
| Forked vein | 16 | 16 | 60000 | 60000 | analysis, disabled |
| First spark | 6 | 7 | 600 | 15 | none |
| Crossfire | 12 | 117 | 52652 | 60000 | disabled |
| Fuse box | 12 | 12 | 25514 | 60000 | disabled |
| Sightline | 10 | 213 | 12296 | 49 | none |
| Right angle | 13 | 2040 | 43040 | 60000 | disabled |
| Prism fault | 19 | 42510 | 60000 | 4361 | analysis |

The v2 seed 2026 Sapphire Practice field at 18×16 passed on attempt zero
with minimum 9, budget 10, six cuts, three critical choices, seven solve
states, 42 analysis pairs and 320 disabled states. Its single record
plus offsets occupies 151 bytes. Each of the 36 combinations of seeds
2026–2028, three regions and four profiles produced a verified 18×16 field.
Five slots needed retries. All nine rejected attempts missed the critical
choice minimum. This sample measures generation feasibility. The route
templates are limited and larger-map readability still needs playtesting.

Parallel slots use bounded batches. Earlier slots win duplicate conflicts
and conflicting later slots rerun against accepted layouts. Release timings
are host-dependent; the following historical table used five release CLI runs
per configuration with 12 Sapphire Practice boards and reports medians and
maximum process resident sizes. Verification is serial. One slot offers no
parallel speedup.

| Seed | Workers | Median elapsed | Peak RSS |
| --- | ---: | ---: | ---: |
| 2026 | 1 | 45.90 ms | 5.84 MiB |
| 2026 | 4 | 36.69 ms | 7.11 MiB |
| 2027 | 1 | 36.90 ms | 4.70 MiB |
| 2027 | 4 | 29.96 ms | 6.30 MiB |

## Reproduce the browser campaign batches

Run from `CHCrystalJam/tools/puzzles/`. The script builds the locked release
CLI, selects four three-gem Medium boards from seed 73 and two from seed 72
(5000 attempts per slot), and 16 Expert boards from seed 407 (10000 attempts). It
checks duplicates against the prior generated batches and atomically writes
the combined browser artifact. Twelve lessons and eight authored Medium boards occupy the earlier slots.

```sh
node ../../../shared/campaign/build-campaign.js
node --test ../../../shared/campaign/*.test.js
```

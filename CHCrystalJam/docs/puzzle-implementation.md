# Coreward implementation plan

Companion to the [puzzle pipeline design](puzzle-pipeline.md). All file names,
commands and thresholds below are proposals. The first milestone ends with a
verified offline review pack. Device gameplay, art, the planet screen and
campaign expansion are separate decisions.

## Development sequence

| Phase | Proposed boundary | Evidence needed before proceeding |
| --- | --- | --- |
| 1. Freeze excavation rules | `src/rules.rs` and shared replay fixtures | All nine reference routes win, mixed reactions agree with the demo, and invalid moves leave state unchanged. |
| 2. Prove the solver | `src/solver.rs` and `tests/solver.rs` | Minimum costs agree with an independent small-board oracle. Every successful result replays. Bounded searches report unknown distinctly. |
| 2b. Measure difficulty | `src/analysis.rs` and [profile tests](puzzle-difficulty.md) | Tiny exhaustive fixtures agree on viable cuts, forced runs and minimum critical choices, including a bypass and a capped branch. |
| 3. Generate candidates | `src/generator.rs` and regional recipes | Candidate snapshots match for fixed inputs. Each region produces boards where its mechanic changes a decision. |
| 4. Assemble the review pack | `src/pack.rs` and `src/main.rs` | Two clean builds agree byte for byte. Nine decoded records pass replay and quality checks. Failure leaves the previously accepted pack intact. |
| 5. Review before scaling | Host manifest and human playtest | The opening, practice and challenge puzzles for each region teach different decisions. Record accepted board IDs and freeze the reviewed data. |

Paths in the table are relative to a proposed Rust Cargo package at
`CHCrystalJam/tools/puzzles/`. Keep the rules, solver, generator and pack
format in a library with a small CLI. Use Cargo tests and retain
`Cargo.lock` for reproducible tool builds. The later C++ firmware port
only needs the packed record reader, action rules and a small mutable state.

## 1. Reference fixtures and action interface

Capture each excavation board and its known winning input sequence from
[the demo tests](../../shared/campaign/rules.test.js) as plain-text fixtures.
Record the starting budget, energy actually spent, crystal count and changed
cells after representative cuts. These routes are known solutions. They are
not assumed to be optimal.

A position consists of the board, rig cell, a cleared mask (five u64 words for up to 288 cells, unused bits zero) and energy
remaining. A paid action specifies the adjacent origin and strike direction.
Preview computes the cost and affected mask. Applying that preview updates
the position atomically. The desktop replay format uses U, R, D, L. A letter
means walk one tile if open, otherwise aim and confirm one cut. Record the
action cost so the verifier can distinguish paid cuts from movement.

Boundary fixtures include a corner ruby, two overlapping blasts, a beam
through the exit, a blast hitting a beam, a blocked beam, a sapphire touching
only diagonally, an unaffordable cut, and a zero-energy walk to victory.

## 2. Solver contract

Proposed invocation from `CHCrystalJam/tools/puzzles/` after implementation:

```sh
cargo run --release --locked -- solve < board.txt
```

Input is a rectangle of 1–16 lines of 1–18 symbols each using the design's alphabet. Validate
equal row lengths, dimensions, symbols, exactly one start and exit, and at least one crystal.
Solve without an authored energy cap. Compare the proven minimum to an
authored budget only after solving.

| Result | Interpretation | Generation policy |
| --- | --- | --- |
| Solved | Minimum energy plus a replayable route | Eligible for scoring |
| Impossible | Search exhausted with no route | Reject |
| Limit | State budget exhausted before proof | Skip and count separately |
| Invalid | Malformed data or inconsistent rules | Fail with the offending cell or fixture |

Use the smallest reachable cell index as the component representative.
When a solution is dequeued, append the free path to the exit. Verify it
with exactly the computed energy, then confirm that the same route cannot
win with one less. Optimality comes from the search, not that last check.

For the oracle, embed small layouts inside a bedrock border. Explore
individual legal steps with exact player positions and a bounded energy
budget, raising that budget one unit at a time. Compare the first winning
budget to the production solver. This tests free-walk compression and the
ordering of paid moves without relying on the same search implementation.

Test indices 255, 256 and 287, word boundaries, odd-width rows, and reactions
across viewport edges. Use u16 for indices and search costs. Run the same
board with different allowances and verify that the minimum stays constant
while viable choices can change. Compare all profile metrics to exhaustive
winning paths on tiny fields.

## 3. Recipe and quality experiments

Apply the [difficulty profiles](puzzle-difficulty.md) per slot.
Start with campaign seed 2026. Proposed initial limits are 60,000 accepted
search nodes per candidate and 64 attempts per slot. Count reinsertions
after a cost improvement. Report exhaustion rather than silently relaxing
filters. Tune these values from measured rejection counts before freezing
the recipe.

| Region | Introduction | Practice | Challenge |
| --- | --- | --- | --- |
| Sapphire Bay | One obvious bending vein | Choose between two entry points | Use branching veins to bypass basalt and reach the exit |
| Ruby Ridge | Expose a passage with one blast | Link offset pockets | Choose the blast route that opens a cheaper passage around basalt |
| Emerald Vault | Align one beam with a rock seam | Approach a crystal from another side | Aim a beam through another crystal type with a bedrock stop |

Use integer placement rules and explicit placement priority. Reserve start
and exit first, place the featured formation, then fill remaining cells
with weighted materials. Verify the final shape after all placements.
Compare candidates under horizontal and vertical reflection and 180-degree
rotation. A duplicate advances only the conflicting slot's attempt counter.

For each accepted board report minimum cost, extra energy, paid strikes,
free steps, largest reaction, and the number of distinct affordable opening
cuts that still permit a win. Count equivalent openings once by resulting
state. Reject incomplete analysis. Include the resolved profile, choice counts,
forced runs, cut ranges and evidence for the easiest winning route.
A level that costs 12 energy may be easier than one costing 8. Review the
number of viable choices and whether the key reaction is visible.

## 4. Packaging and verification

Proposed commands from the Cargo package directory:

```sh
cargo test --locked
cargo run --release --locked -- generate --seed 2026 --out ../../build/puzzles
cargo run --release --locked -- verify ../../build/puzzles
```

Rust writes a binary pack, a C++ header containing those same bytes as a
constant array, and a human-readable manifest. Decode the binary in Rust
and replay every route. Compare debug and release output byte for byte.
Only publish a complete set. A normal build consumes reviewed data and never
silently generates new levels. An explicit review step promotes the chosen
pack from build output into the repository.

The manifest includes the tuple and acceptance evidence for each slot,
the literal board rows, the winning path, the energy allowance and failure
counts by reason. Keep one fixed seed as a regression fixture and use
additional seeds to check variety and rejection rates.

During the firmware port, add framework-free C++ tests under
`CHCrystalJam/tst/`. Decode the generated header and compare every byte
to the binary pack. Run the shared fixtures and accepted solutions through
the device rules and compare each step to the Rust replay data.
Run native tests, both board builds, the existing emulator baseline, and
the size gate before integrating any firmware changes. Measure the final
linked image after adding the pack. Test mixed sizes, corrupt offsets, odd-cell padding and truncated records.
The proposed 443-byte review pack estimate includes offsets and excludes
the decoder, UI, lookup tables, alignment and any level names.

## Scope of the next decision

The first implementation slice is the Rust rules plus the independent
solver checks. Its output should answer how much energy each of the nine
handcrafted levels really needs and where alternate solutions exist.
Use that evidence to choose how forgiving the first generated region should
be before expanding to a full puzzle library.

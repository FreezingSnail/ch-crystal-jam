# Rust implementation sequence

Use `bd show ch-crystal-jam-wid` and the child IDs below for the live checklist.
The [pipeline](../../../puzzle-pipeline.md), [difficulty model](../../../puzzle-difficulty.md)
and [implementation contracts](../../../puzzle-implementation.md) define the scope.
Work in `CHCrystalJam/tools/puzzles`. Start each increment with failing cases,
then run `cargo test --locked` and demonstrate the result.

## ch-crystal-jam-wid.1 — Replay excavation fixtures in a Rust rules library

Start here. Create CHCrystalJam/tools/puzzles with Cargo.lock, a library and a small CLI. Capture all nine reference excavations and URDL routes from `shared/campaign` as language-neutral fixtures. Implement parsing, previews, atomic cuts, reactions and free movement through 18×16.

**Tests and demo**  Replay all nine wins with matching energy and changed cells. Cover invalid input, zero-energy walks, unaffordable cuts, mixed chains, seam crossings and indices 255, 256 and 287. Show a fixture trace.

## ch-crystal-jam-wid.2 — Prove minimum drilling energy and reconstruct a winning route

Requires ch-crystal-jam-wid.1. Implement solve on stdin using uniform-cost search over paid cuts, cleared masks and smallest reachable cell. Preserve distinct beam angles. Order by energy then insertion, row-major origins and URDL. Rebuild free walks and final exit path.

**Tests and demo**  Compare costs to independent exhaustive single-step search on tiny boards including disconnected cavities. Demonstrate solved, impossible, invalid and limit results. Replay each proof at minimum energy and report the nine fixture outcomes.

## ch-crystal-jam-wid.3 — Measure critical choices and regional mechanic dependence

Requires ch-crystal-jam-wid.2. Memoize outcome analysis by state and remaining budget. Group equivalent cuts, compute viable branches, min/max cuts, longest forced run, minimum critical choices across all wins and an easiest witness. Re-solve with featured effect disabled.

**Tests and demo**  Compare with exhaustive tiny paths including a bypass. Show the same board losing a critical choice with one extra energy. Report optional effects and incomplete proofs separately. No unknown branch counts as a loss.

## ch-crystal-jam-wid.4 — Build seeded candidate fields for all three crystal regions

Requires ch-crystal-jam-wid.1. Implement versioned per-slot streams, wrapping seed mixing, nonzero xorshift32, rejection sampling and stable placement order. Expose size, rock weights, formation spacing and bedrock options. Construct veins, blast pockets and directional beam layouts.

**Tests and demo**  Show readable candidate rows for each region. Freeze draw vectors and snapshots across debug and release. Cover 9×8, 12×10 and 18×16, failed placement and independent retry streams.

## ch-crystal-jam-wid.5 — Select a reproducible campaign using difficulty profiles

Requires ch-crystal-jam-wid.3 and ch-crystal-jam-wid.4. Combine candidate generation and analysis. Resolve Learn, Practice, Challenge and Deep independently of size. Enforce cut range, critical choices, forced cap, allowance and effect requirements. Reject mirrored and half-turn duplicates in stable slot order.

**Tests and demo**  Demonstrate deterministic selection and rejection counts using seed 2026. Exercise 64 attempts per slot and separate 60,000 limits per proof pass. Exhaustion names the failed slot and never relaxes a filter. Report results for small Challenge and large Practice probes.

## ch-crystal-jam-wid.6 — Encode and decode variable-size handheld level records

Requires ch-crystal-jam-wid.1. Implement pack v1 in Rust with little-endian u16 offsets including end, width, height, budget and low-first nibble cells. Emit equivalent binary and C++ constant array.

**Tests and demo**  Round-trip mixed fixtures including odd widths and 18×16. Reject corrupt offsets, padding, tile codes, budgets and truncation. Demonstrate 443 bytes for six small and three medium records including offsets.

## ch-crystal-jam-wid.7 — Generate and independently verify the nine-board review pack

Requires ch-crystal-jam-wid.5 and ch-crystal-jam-wid.6. Wire generate and verify CLI commands to binary, header and deterministic manifest. Include versions, inputs, thresholds, rows, routes, proof results and rejection counts. Decode, re-solve, re-score and replay before publishing.

**Tests and demo**  Show three regions with Learn, Practice and Challenge each. Compare clean debug and release outputs byte for byte. Verify detects tampered data and routes. Failed generation preserves the previous accepted output. Document commands and measured large-board limits.

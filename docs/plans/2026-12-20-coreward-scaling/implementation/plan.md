# Coreward scaling implementation plan

Use `bd list --parent ch-crystal-jam-a36 --all` for the live checklist.
The [Rust baseline](../../../../tools/puzzles/README.md) and
[difficulty design](../../../puzzle-difficulty.md) define existing behaviour.
Each section corresponds to one Bead. Start with failing cases, run
`cargo test --locked` in `CHCrystalJam/tools/puzzles`, and show the stated
demo before closing. Coordinate edits to solver.rs, analysis.rs and pack.rs
when independent branches overlap. Keep timing outside deterministic output.

## Exact search

### ch-crystal-jam-a36.1 — Prove crystal-aware lower bounds and safe connectivity checks

Start here. Add board-local optimistic reachability and remaining-energy estimates in solver.rs. Treat possible remote effects generously, including mixed reactions. Prove each bound in comments. Combine overlapping estimates by maximum. Expose estimates with a diagnostic comparison to uniform-cost search.

**Tests and demo**  Compare every reachable tiny state to an independent oracle with and without effects. Estimates never exceed true remaining cost, goals score zero, and no feasible state is rejected. Include disconnected exit, remotely clearable gem, aligned beam and chained blast.



### ch-crystal-jam-a36.2 — Use deterministic A* and verified route bounds for exact solving

Requires ch-crystal-jam-a36.1. Order by spent plus admissible remaining cost with stable ties and reopen cheaper states. Use a replayed legal solution as an upper bound when available. Preserve the uniform-cost reference and legacy pack verification. Count search work explicitly.

**Tests and demo**  Show optimality on oracle cases, equal-cost ties, reopens and disabled effects. A capped incumbent stays unknown until proved. Replay proofs. Report insertions and expansions on all nine fixtures beside baseline. Keep the seed 2026 v1 pack verifiable.



### ch-crystal-jam-a36.3 — Cut repeated flood fills and reaction previews in Rust search

Requires ch-crystal-jam-a36.1. Use bit masks to enumerate only the reachable boundary in stable order. Reuse scratch buffers. Cache repeated previews with all relevant board, cleared-state, direction and disabled-effect context, bounded to a solve. Share enumeration with analysis.

**Tests and demo**  Compare complete ordered successors against reference across seams, mixed reactions, disconnected cavities and indices through 287. Show cache hits, flood fills, memory and release timing before and after. Keep only measured wins. Preserve replay and limit behavior.



### ch-crystal-jam-a36.4 — Scale budget analysis and prove the nine reference minima

Requires ch-crystal-jam-a36.2 and ch-crystal-jam-a36.3. Apply safe remaining-energy pruning to analysis.rs and the effect-disabled pass. Preserve outcome grouping, unknown propagation, and difficulty metrics. Profile remaining outliers and refine admissible bounds until all nine reference minima fit the original cap.

**Tests and demo**  Demonstrate nine optimal proofs and replays at 60,000 insertions each without fixture-specific hints. Compare exact metrics with tiny exhaustive oracles. Report all three pass counts separately including any unknowns. Recheck seed 2026 pack parity. Leave open if target missed.

## Puzzle construction and throughput

### ch-crystal-jam-a36.5 — Construct regional puzzles around replayable drilling routes

Requires ch-crystal-jam-a36.2. Add an opt-in versioned recipe in generator.rs. Plan paid cuts, approach directions and regional reactions before filling terrain. Add plausible detours. Replay the intended route on the finished field and pass it as an upper bound only. Let exact search find cheaper routes and reject unintended bypasses against the selected profile.

**Tests and demo**  Demonstrate reproducible Sapphire, Ruby and Emerald boards with legal route traces. Test a blocked plan, a cheaper shortcut, mixed effects and independent retries. Confirm the original recipe still produces the same rows.



### ch-crystal-jam-a36.6 — Generate connected chambers with one continuous energy budget

Requires ch-crystal-jam-a36.5. Add configurable chamber count and connectors to the new recipe. Place bedrock separators and reserve entrances on the intended route. Use global coordinates, persistent tunnels and one shared budget. Verify cross-room effects on the whole board.

**Tests and demo**  Show a replay spanning multiple chambers on 18×16. Test a seam-crossing reaction, a disconnected layout, invalid chamber counts and a detour that exhausts the shared allowance. Record actual chamber geometry and connector positions.



### ch-crystal-jam-a36.7 — Select and verify large puzzles within the original search limits

Requires ch-crystal-jam-a36.4 and ch-crystal-jam-a36.6. Integrate the new recipe with selection.rs and pack.rs. Carry recipe and solver versions through verification. Measure acceptance by region, seed, profile and rejection reason. Start with the failing 18×16 Sapphire Practice case and compare the original generator. Keep size independent of profile.

**Tests and demo**  Require a verified seed 2026 Sapphire Practice 18×16 selection within 64 attempts and 60,000 per proof pass. Publish measured results across additional fixed seeds and all regions including Deep, documenting failures. Compare debug and release artifacts and preserve v1 verification. Never accept incomplete proofs.



### ch-crystal-jam-a36.8 — Evaluate generated candidates in parallel with stable selection

Requires ch-crystal-jam-a36.7. Add bounded opt-in Rust workers for independent candidate evaluation. Consume results by canonical slot and attempt order, resolving duplicate conflicts serially. Keep caches local and bound outstanding work. Preserve a single-worker path.

**Tests and demo**  Compare one and multiple workers with forced out-of-order finishes, duplicates and exhausted slots. Require byte-identical artifacts, attempts and rejection totals. Report release timings and peak memory on fixed seeds, including any slowdowns.

## Difficulty analysis

### ch-crystal-jam-a36.9 — Measure misleading routes and decision depth with witnesses

Requires ch-crystal-jam-a36.4. Extend analysis.rs with explicit proxies for human planning. Group equal outcomes. Count proven losing alternatives priced no higher than the cheapest viable cut. Measure how many additional affordable cuts can follow such a mistake before unavoidable exhaustion, stopping when no cut remains. Record a witness and distinguish this depth from human difficulty.

**Tests and demo**  Demonstrate an immediate trap, delayed trap, bypass, and an alternative rescued by one spare energy. Compare against exhaustive tiny paths. Unknowns never imply a trap. Distinguish local counts, replay metrics and route-wide aggregates.



### ch-crystal-jam-a36.10 — Trace crystal cascades and tunnel revisits on winning routes

Requires ch-crystal-jam-a36.5. Add replay diagnostics to rules.rs and analysis.rs. Record trigger layers from the paid strike with simultaneous hits deduplicated, plus free steps revisiting previously traversed cells on the canonical replay. Distinguish example backtracking from required backtracking. For a requirement, prove a lower bound across budget-winning routes with explicit position and visit history or return unknown.

**Tests and demo**  Show chain depth versus total tiles hit, overlapping blasts, mixed reactions and optional versus unavoidable retracing on tiny oracle boards. Confirm free-walk loops cannot inflate mandatory counts. Preserve existing movement and reaction results.



### ch-crystal-jam-a36.11 — Expose difficulty controls and verify the expanded review manifest

Requires ch-crystal-jam-a36.7 and ch-crystal-jam-a36.9 and ch-crystal-jam-a36.10. Integrate measured depth, false routes, cascade depth, backtracking and chamber count into optional versioned recipe settings and CLI reports. Reuse spare energy and effect proofs. Specify units, ranges, aggregation and defaults. Keep descriptive replay metrics separate from proven requirements. Recompute accepted evidence during verification.

**Tests and demo**  Demonstrate two profiles at the same size and one profile across sizes. Reject invalid settings, unknown required proofs and tampered metrics. Replay witnesses and verify deterministic versioned artifacts. Document commands, limits and measured tradeoffs in the Rust README.

//! Differential soundness tests for unequal-cost cut outcomes and the
//! special gems (Topaz, Quartz, Aquamarine). Every oracle here uses only the
//! primitive rules (walk_step / preview_strike_with_disabled /
//! apply_strike_with_disabled) and never the engine enumerator, bounds or memo
//! deduplication.

use coreward_puzzles::*;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

fn parse(text: &str) -> Board {
    Board::parse(text).expect("board parses")
}

// ---------------------------------------------------------------------------
// Independent primitive oracles
// ---------------------------------------------------------------------------

fn max_affordable_budget(board: &Board) -> u16 {
    board
        .tiles
        .iter()
        .filter_map(|tile| match tile {
            Tile::Start | Tile::Exit | Tile::Bedrock => None,
            other => other.cost(),
        })
        .sum()
}

fn oracle_wins_with_budget(board: &Board, budget: u16, off: Option<Tile>) -> bool {
    let mut seen: HashSet<(u16, [u64; MASK_WORDS], u16)> = HashSet::new();
    let mut stack = vec![State::initial(board, budget)];
    while let Some(state) = stack.pop() {
        if !seen.insert((state.pos, *state.cleared.words(), state.energy)) {
            continue;
        }
        if state.is_won(board) {
            return true;
        }
        for dir in Dir::ALL {
            if let Ok(next) = walk_step(board, &state, dir) {
                stack.push(next);
            } else if let Ok(outcome) = apply_strike_with_disabled(board, &state, dir, off) {
                stack.push(outcome.state);
            }
        }
    }
    false
}

fn oracle_min_energy(board: &Board, off: Option<Tile>) -> Option<u16> {
    for budget in 0..=max_affordable_budget(board) {
        if oracle_wins_with_budget(board, budget, off) {
            return Some(budget);
        }
    }
    None
}

fn primitive_reach(board: &Board, cleared: Mask, from: u16) -> Mask {
    let mut seen = Mask::new();
    let mut stack = vec![from];
    seen.set(from);
    while let Some(cell) = stack.pop() {
        let state = State {
            pos: cell,
            cleared,
            energy: 0,
        };
        for dir in Dir::ALL {
            if let Ok(next) = walk_step(board, &state, dir) {
                if !seen.get(next.pos) {
                    seen.set(next.pos);
                    stack.push(next.pos);
                }
            }
        }
    }
    seen
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct OraclePlanSummary {
    count: u32,
    openings: usize,
    energy: u16,
    cuts: u16,
}

fn oracle_plan_solve(
    board: &Board,
    gems: Mask,
    cleared: Mask,
    left: u16,
    memo: &mut HashMap<([u64; MASK_WORDS], u16), OraclePlanSummary>,
) -> OraclePlanSummary {
    let key = (*cleared.words(), left);
    if let Some(&value) = memo.get(&key) {
        return value;
    }
    let gems_left = gems.difference_popcount(&cleared);
    if gems_left == 0 && primitive_reach(board, cleared, board.start).get(board.exit) {
        let value = OraclePlanSummary {
            count: 1,
            ..OraclePlanSummary::default()
        };
        memo.insert(key, value);
        return value;
    }
    let mut out = OraclePlanSummary::default();
    if left > 0 {
        let reach = primitive_reach(board, cleared, board.start);
        let mut seen: Vec<(Mask, u16)> = Vec::new();
        for firing in 0..board.tiles.len() as u16 {
            if !reach.get(firing) {
                continue;
            }
            for dir in Dir::ALL {
                let Some(origin) = board.neighbors(firing, dir) else {
                    continue;
                };
                let Some(tile) = board.tile(origin) else {
                    continue;
                };
                let state = State {
                    pos: firing,
                    cleared,
                    energy: left,
                };
                if state.is_open(board, origin) || tile == Tile::Bedrock {
                    continue;
                }
                let Ok(preview) = preview_strike_with_disabled(board, &state, dir, None) else {
                    continue;
                };
                let cost = preview.cost;
                if cost > left {
                    continue;
                }
                let mut next = cleared;
                next.union(&preview.affected);
                if seen.contains(&(next, cost)) {
                    continue;
                }
                seen.push((next, cost));
                let child = oracle_plan_solve(board, gems, next, left - cost, memo);
                if child.count > 0 {
                    out.openings += 1;
                    if out.count == 0 || cost.saturating_add(child.energy) < out.energy {
                        out.energy = cost + child.energy;
                    }
                    if out.count == 0 || child.cuts.saturating_add(1) < out.cuts {
                        out.cuts = child.cuts + 1;
                    }
                    out.count = out.count.saturating_add(child.count);
                }
            }
        }
    }
    memo.insert(key, out);
    out
}

fn oracle_plans(board: &Board, budget: u16) -> OraclePlanSummary {
    let mut gems = Mask::new();
    for (index, tile) in board.tiles.iter().enumerate() {
        if tile.is_crystal() {
            gems.set(index as u16);
        }
    }
    let mut memo = HashMap::new();
    oracle_plan_solve(board, gems, Mask::new(), budget, &mut memo)
}

fn assert_solver_matches_oracle(board: &Board, off: Option<Tile>, label: &str) {
    let oracle = oracle_min_energy(board, off);
    let result = match off {
        None => solve_board(board),
        Some(tile) => solve_board_with_disabled_effect(board, tile, 60_000),
    };
    match oracle {
        Some(expected) => {
            let (min_energy, route) = match &result.status {
                SolveStatus::Solved { min_energy, route } => (*min_energy, route.as_str()),
                other => panic!("{label}: expected solved min {expected}, got {other:?}"),
            };
            assert_eq!(min_energy, expected, "{label}: min energy");
            let replay = replay_route(board, min_energy, route, false)
                .unwrap_or_else(|err| panic!("{label}: replay {route:?} failed: {err}"));
            assert!(replay.won, "{label}: route {route:?} did not win");
            assert_eq!(replay.spent, min_energy, "{label}: route spent");
        }
        None => assert_eq!(
            result.status,
            SolveStatus::Impossible,
            "{label}: expected impossible"
        ),
    }
}

fn assert_plans_match_oracle(board: &Board, budget: u16, label: &str) {
    let proof = analyze_plans(board, budget, 200_000)
        .unwrap_or_else(|err| panic!("{label}: analyze_plans failed: {err}"));
    let oracle = oracle_plans(board, budget);
    assert_eq!(proof.plans, oracle.count, "{label}: plan count");
    assert_eq!(proof.openings, oracle.openings, "{label}: opening count");
    if oracle.count > 0 {
        assert_eq!(proof.min_energy, oracle.energy, "{label}: min energy");
        assert_eq!(proof.min_cuts, oracle.cuts, "{label}: min cuts");
        let replay = replay_route(board, budget, &proof.route, false)
            .unwrap_or_else(|err| panic!("{label}: route {:?} failed: {err}", proof.route));
        assert!(replay.won, "{label}: route {:?} did not win", proof.route);
    } else {
        assert_eq!(proof.min_energy, 0, "{label}: empty plan energy");
        assert_eq!(proof.min_cuts, 0, "{label}: empty plan cuts");
        assert_eq!(proof.route, "", "{label}: empty plan route");
    }
}

// ---------------------------------------------------------------------------
// Bounds oracle: exact remaining paid cost for every reachable configuration
// ---------------------------------------------------------------------------

const INF_COST: u32 = u32::MAX / 4;

struct ConfigGraph {
    configs: Vec<(u16, Mask)>,
    dist: Vec<u32>,
}

fn config_graph(board: &Board, off: Option<Tile>) -> ConfigGraph {
    let mut index: HashMap<(u16, [u64; MASK_WORDS]), usize> = HashMap::new();
    let mut configs: Vec<(u16, Mask)> = Vec::new();
    let mut edges: Vec<(usize, usize, u32)> = Vec::new();
    let empty = Mask::new();
    index.insert((board.start, *empty.words()), 0);
    configs.push((board.start, empty));
    let mut cursor = 0;
    while cursor < configs.len() {
        let (pos, cleared) = configs[cursor];
        let state = State {
            pos,
            cleared,
            energy: u16::MAX,
        };
        for dir in Dir::ALL {
            let next = if let Ok(walked) = walk_step(board, &state, dir) {
                Some((walked.pos, walked.cleared, 0u32))
            } else if let Ok(outcome) = apply_strike_with_disabled(board, &state, dir, off) {
                Some((
                    outcome.state.pos,
                    outcome.state.cleared,
                    outcome.cost as u32,
                ))
            } else {
                None
            };
            let Some((next_pos, next_cleared, cost)) = next else {
                continue;
            };
            let key = (next_pos, *next_cleared.words());
            let target = match index.get(&key) {
                Some(&existing) => existing,
                None => {
                    let fresh = configs.len();
                    index.insert(key, fresh);
                    configs.push((next_pos, next_cleared));
                    fresh
                }
            };
            edges.push((cursor, target, cost));
        }
        cursor += 1;
    }
    let mut reverse = vec![Vec::new(); configs.len()];
    for (from, to, cost) in edges {
        reverse[to].push((from, cost));
    }
    let mut dist = vec![INF_COST; configs.len()];
    let mut heap: BinaryHeap<Reverse<(u32, usize)>> = BinaryHeap::new();
    for (idx, &(pos, cleared)) in configs.iter().enumerate() {
        let state = State {
            pos,
            cleared,
            energy: 0,
        };
        if state.is_won(board) {
            dist[idx] = 0;
            heap.push(Reverse((0, idx)));
        }
    }
    while let Some(Reverse((cost, at))) = heap.pop() {
        if cost != dist[at] {
            continue;
        }
        for &(prev, step) in &reverse[at] {
            let next_cost = cost.saturating_add(step);
            if next_cost < dist[prev] {
                dist[prev] = next_cost;
                heap.push(Reverse((next_cost, prev)));
            }
        }
    }
    ConfigGraph { configs, dist }
}

fn assert_bounds_admissible(board: &Board, off: Option<Tile>, label: &str) {
    let graph = config_graph(board, off);
    for (idx, &(pos, cleared)) in graph.configs.iter().enumerate() {
        let exact = graph.dist[idx];
        let bound = remaining_energy_lower_bound(board, cleared, pos, off);
        if exact < INF_COST {
            match bound {
                LowerBound::Energy(value) => assert!(
                    u32::from(value) <= exact,
                    "{label} config {idx}: bound {value} > exact {exact} (pos={pos}, cleared={:?})",
                    cleared.bits()
                ),
                LowerBound::Impossible => panic!(
                    "{label} config {idx}: Impossible bound for winnable state exact {exact}"
                ),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Independent cut enumeration reference (board scan, fresh component flood)
// ---------------------------------------------------------------------------

fn reference_cuts(
    b: &Board,
    cleared: Mask,
    rep: u16,
    energy_limit: u16,
    off: Option<Tile>,
) -> Vec<CutOption> {
    let open = |cell: u16| match b.tile(cell) {
        Some(Tile::Start) | Some(Tile::Exit) | Some(Tile::Tunnel) => true,
        Some(Tile::Bedrock) | None => false,
        Some(_) => cleared.get(cell),
    };
    let mut reach = Mask::new();
    if !open(rep) {
        return Vec::new();
    }
    let mut todo = vec![rep];
    reach.set(rep);
    while let Some(cell) = todo.pop() {
        for d in Dir::ALL {
            if let Some(n) = b.neighbors(cell, d) {
                if !reach.get(n) && open(n) {
                    reach.set(n);
                    todo.push(n);
                }
            }
        }
    }
    let mut out = Vec::new();
    for origin in 0..b.tiles.len() as u16 {
        let Some(tile) = b.tile(origin) else { continue };
        if matches!(
            tile,
            Tile::Start | Tile::Exit | Tile::Bedrock | Tile::Tunnel
        ) || open(origin)
        {
            continue;
        }
        for dir in Dir::ALL {
            let opposite = match dir {
                Dir::U => Dir::D,
                Dir::R => Dir::L,
                Dir::D => Dir::U,
                Dir::L => Dir::R,
            };
            let Some(firing_cell) = b.neighbors(origin, opposite) else {
                continue;
            };
            if !reach.get(firing_cell) {
                continue;
            }
            let before = State {
                pos: firing_cell,
                cleared,
                energy: u16::MAX,
            };
            let Ok(preview) = preview_strike_with_disabled(b, &before, dir, off) else {
                continue;
            };
            if preview.cost > energy_limit {
                continue;
            }
            let mut new_cleared = cleared;
            new_cleared.union(&preview.affected);
            let after = State {
                pos: preview.origin,
                cleared: new_cleared,
                energy: 0,
            };
            let mut seen = Mask::new();
            let mut stack = vec![preview.origin];
            seen.set(preview.origin);
            while let Some(cell) = stack.pop() {
                for step in Dir::ALL {
                    if let Some(n) = b.neighbors(cell, step) {
                        if !seen.get(n) && after.is_open(b, n) {
                            seen.set(n);
                            stack.push(n);
                        }
                    }
                }
            }
            let new_rep = seen.first_bit().unwrap_or(preview.origin);
            out.push(CutOption {
                origin: preview.origin,
                dir,
                firing_cell,
                cost: preview.cost,
                new_cleared,
                new_rep,
                reaction_size: preview.hit_count,
                cascade_depth: preview.cascade_depth,
            });
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Test fixtures
// ---------------------------------------------------------------------------

/// Initial reachable component is connected through open tunnels; R and T are
/// adjacent. Cutting Ruby (cost 1) clears {R, T}; cutting Topaz into Ruby
/// (cost 2) clears the same cells. `mirrored = true` flips the row so Topaz's
/// origin index precedes Ruby's, exercising the expensive-first order.
fn unequal_cost_board(mirrored: bool) -> Board {
    if mirrored {
        parse("#######\n#>.tr@#\n#.....#\n#######")
    } else {
        parse("#######\n#@rt.>#\n#.....#\n#######")
    }
}

const TOPAZ_DIAGONAL: &str = "@t.>#\n##d##";
const QUARTZ_DIAGONALS: &str = "#d#d#\nd@q.>\n#d#d#";
const AQUAMARINE_SPLIT: &str = "##d##\n#@w.>\n##d##";
const ISOLATED_POCKET: &str = "###s#\n#@r##\n#d###\n#>###";
const ORIGINAL_MIX: &str = "@g>\n#r#\n#s#";
const ZERO_EXIT_WALK: &str = "@s.>";
const UNSOLVABLE_TQW: &str = "#####\n#@t##\n#####\n#q>##\n#####";

#[test]
fn unequal_cost_same_mask_both_enumeration_orders_and_repeated_runs() {
    for mirrored in [false, true] {
        let board = unequal_cost_board(mirrored);
        let label = if mirrored { "mirrored" } else { "forward" };

        // Solver minimum must be the cheaper cost-1 Ruby action regardless of
        // whether Topaz's cost-2 action is enumerated first.
        let oracle = oracle_min_energy(&board, None);
        assert_eq!(oracle, Some(1), "{label}: oracle minimum");
        let first = solve_board(&board);
        let second = solve_board(&board);
        assert_eq!(first, second, "{label}: deterministic solve");
        match first.status {
            SolveStatus::Solved { min_energy, route } => {
                assert_eq!(min_energy, 1, "{label}: solver minimum");
                let replay = replay_route(&board, 1, &route, false).expect("route replays");
                assert!(replay.won, "{label}: route wins");
            }
            other => panic!("{label}: expected solved, got {other:?}"),
        }

        // Plan counting keeps cost-distinct cut outcomes and never lets
        // enumeration order drop the cheaper one.
        assert_plans_match_oracle(&board, 2, label);
        let proof = analyze_plans(&board, 2, 100_000).expect("plans budget two");
        assert_eq!(proof.min_energy, 1, "{label}: plans minimum");
        assert_eq!(proof.plans, 2, "{label}: cost-distinct plans counted");
        assert_eq!(proof.openings, 2, "{label}: cost-distinct openings count");

        // Full analysis retains both cost-1 and cost-2 viable root outcomes
        // leading to the same cleared mask.
        let analysis = analyze_board(&board, 2, None, &AnalysisOptions::default());
        assert!(
            matches!(analysis.root_status, RootStatus::Win(_)),
            "{label}: analysis win"
        );
        let cost1_viable = analysis
            .root_branches
            .iter()
            .filter(|branch| branch.cost == 1 && branch.viable)
            .count();
        let cost2_viable = analysis
            .root_branches
            .iter()
            .filter(|branch| branch.cost == 2 && branch.viable)
            .count();
        assert!(cost1_viable >= 1, "{label}: cost-1 viable branch preserved");
        assert!(cost2_viable >= 1, "{label}: cost-2 viable branch preserved");
    }

    // Mirror symmetry: both enumeration orders produce the same plan metrics.
    let forward = analyze_plans(&unequal_cost_board(false), 2, 100_000).unwrap();
    let mirrored = analyze_plans(&unequal_cost_board(true), 2, 100_000).unwrap();
    assert_eq!(forward.plans, mirrored.plans);
    assert_eq!(forward.openings, mirrored.openings);
    assert_eq!(forward.min_energy, mirrored.min_energy);
    assert_eq!(forward.min_cuts, mirrored.min_cuts);
}

#[test]
fn oracle_matches_solver_and_plans_on_mixed_gem_tiny_boards() {
    let boards: [(&str, &str, u16); 8] = [
        ("unequal_forward", "#######\n#@rt.>#\n#.....#\n#######", 2),
        ("unequal_mirrored", "#######\n#>.tr@#\n#.....#\n#######", 2),
        ("topaz_diagonal", TOPAZ_DIAGONAL, 3),
        ("quartz_diagonals", QUARTZ_DIAGONALS, 3),
        ("aquamarine_split", AQUAMARINE_SPLIT, 3),
        ("isolated_pocket", ISOLATED_POCKET, 2),
        ("original_mix", ORIGINAL_MIX, 3),
        ("zero_exit_walk", ZERO_EXIT_WALK, 1),
    ];
    for (name, rows, budget) in boards {
        let board = parse(rows);
        assert_solver_matches_oracle(&board, None, name);
        assert_plans_match_oracle(&board, budget, name);
        // Repeated plan analysis is deterministic.
        let first = analyze_plans(&board, budget, 200_000).unwrap();
        let second = analyze_plans(&board, budget, 200_000).unwrap();
        assert_eq!(first, second, "{name}: deterministic analyze_plans");

        // Full budget analysis agrees with the unpruned plan oracle: root is
        // Win exactly when a budget-winning plan exists, minimum cuts match,
        // and the witness replays to a win; otherwise root is Lose (never a
        // capped partial status because limits are generous here).
        let oracle_min = oracle_min_energy(&board, None);
        let summary = oracle_plans(&board, budget);
        let analysis = analyze_board(&board, budget, None, &AnalysisOptions::default());
        assert_eq!(analysis.minimum, oracle_min, "{name}: optimal minimum");
        assert!(
            analysis.incomplete_passes.is_empty(),
            "{name}: unexpected incomplete pass {:?}",
            analysis.incomplete_passes
        );
        if summary.count > 0 {
            match analysis.root_status {
                RootStatus::Win(metrics) => {
                    assert_eq!(
                        metrics.min_cuts, summary.cuts as u32,
                        "{name}: analysis min cuts"
                    );
                }
                other => panic!("{name}: oracle has winning plans, root status {other:?}"),
            }
            let witness = analysis.witness.as_ref().expect("winning witness");
            let replay = replay_route(&board, budget, &witness.route, false)
                .unwrap_or_else(|err| panic!("{name}: witness replay failed: {err}"));
            assert!(replay.won, "{name}: witness route wins");
            assert!(
                analysis.canonical.is_some(),
                "{name}: canonical replay counts found in analysis memo"
            );
            let canonical_route = analysis
                .canonical_route
                .as_deref()
                .expect("winning analysis has canonical route");
            let canonical_replay = replay_route(&board, budget, canonical_route, false)
                .unwrap_or_else(|err| panic!("{name}: canonical replay failed: {err}"));
            assert!(canonical_replay.won, "{name}: canonical route wins");
        } else {
            assert_eq!(
                analysis.root_status,
                RootStatus::Lose,
                "{name}: no winning plans means root Lose"
            );
            assert!(analysis.witness.is_none());
        }
    }

    // The final paid cut can spend the last energy and leave a free exit walk:
    // replay wins with zero energy remaining and no extra paid cut.
    let zero = parse(ZERO_EXIT_WALK);
    match solve_board(&zero).status {
        SolveStatus::Solved { min_energy, route } => {
            assert_eq!(min_energy, 1);
            let replay =
                replay_route(&zero, min_energy, &route, false).expect("zero route replays");
            assert!(replay.won);
            assert_eq!(replay.spent, min_energy);
            assert_eq!(replay.state.energy, 0);
            assert_eq!(replay.state.remaining_crystals(&zero), 0);
            assert_eq!(replay.state.pos, zero.exit);
        }
        other => panic!("zero-energy exit walk expected solved, got {other:?}"),
    }
    let zero_plans = analyze_plans(&zero, 1, 1_000).unwrap();
    assert!(zero_plans.plans >= 1);
    assert_eq!(zero_plans.min_energy, 1);
    assert_eq!(zero_plans.min_cuts, 1);

    // Unsolvable special-gem board stays Impossible with the oracle agreeing.
    let impossible = parse(UNSOLVABLE_TQW);
    assert_eq!(oracle_min_energy(&impossible, None), None);
    assert_eq!(solve_board(&impossible).status, SolveStatus::Impossible);
    assert_plans_match_oracle(&impossible, 3, "unsolvable_tqw");
}

#[test]
fn bounds_never_exceed_exact_remaining_cost_on_mixed_gems_and_disabled_effects() {
    let boards: [(&str, &str, &[Option<Tile>]); 6] = [
        (
            "unequal_forward",
            "#######\n#@rt.>#\n#.....#\n#######",
            &[None, Some(Tile::Topaz), Some(Tile::Ruby)],
        ),
        (
            "topaz_diagonal",
            TOPAZ_DIAGONAL,
            &[None, Some(Tile::Topaz), Some(Tile::Ruby)],
        ),
        (
            "quartz_diagonals",
            QUARTZ_DIAGONALS,
            &[None, Some(Tile::Quartz), Some(Tile::Topaz)],
        ),
        (
            "aquamarine_split",
            AQUAMARINE_SPLIT,
            &[None, Some(Tile::Aquamarine), Some(Tile::Quartz)],
        ),
        (
            "isolated_pocket",
            ISOLATED_POCKET,
            &[None, Some(Tile::Ruby), Some(Tile::Sapphire)],
        ),
        (
            "original_mix",
            ORIGINAL_MIX,
            &[
                None,
                Some(Tile::Ruby),
                Some(Tile::Emerald),
                Some(Tile::Sapphire),
                Some(Tile::Amethyst),
            ],
        ),
    ];
    for (name, rows, offs) in boards {
        let board = parse(rows);
        for &off in offs {
            assert_bounds_admissible(&board, off, &format!("{name}/{off:?}"));
        }
    }
}

#[test]
fn enumerator_matches_reference_on_special_gem_geometry_and_disabled_effects() {
    let boards: [(&str, &str, &[Option<Tile>]); 5] = [
        (
            "unequal",
            "#######\n#@rt.>#\n#.....#\n#######",
            &[None, Some(Tile::Topaz)],
        ),
        ("topaz", TOPAZ_DIAGONAL, &[None, Some(Tile::Topaz)]),
        ("quartz", QUARTZ_DIAGONALS, &[None, Some(Tile::Quartz)]),
        ("aqua", AQUAMARINE_SPLIT, &[None, Some(Tile::Aquamarine)]),
        (
            "pocket",
            ISOLATED_POCKET,
            &[None, Some(Tile::Ruby), Some(Tile::Sapphire)],
        ),
    ];
    let mut enumerator = CutEnumerator::new(32);
    for (name, rows, offs) in boards {
        let board = parse(rows);
        for &off in offs {
            let graph = config_graph(&board, off);
            for (idx, &(pos, cleared)) in graph.configs.iter().enumerate() {
                let expected = reference_cuts(&board, cleared, pos, 100, off);
                let first = enumerator.enumerate(&board, cleared, pos, 100, off);
                let second = enumerator.enumerate(&board, cleared, pos, 100, off);
                assert_eq!(first, expected, "{name}/{off:?} config {idx}");
                assert_eq!(second, expected, "{name}/{off:?} config {idx} repeat");
            }
        }
    }
    assert!(enumerator.cache_hits() > 0);
}

#[test]
fn cap_exhaustion_is_limit_or_unknown_never_impossible_or_lose() {
    let unequal = unequal_cost_board(true);
    for limit in [0usize, 1] {
        assert_eq!(
            solve_board_with_limit(&unequal, limit).status,
            SolveStatus::Limit { limit },
            "solver cap {limit} is Limit, not Impossible"
        );
    }
    let impossible = parse(UNSOLVABLE_TQW);
    // A zero cap exhausts immediately: Limit is never collapsed into
    // Impossible. With one insertion the optimistic bound may still prove the
    // separated pockets impossible, which is a genuine proof rather than a cap
    // artifact.
    assert_eq!(
        solve_board_with_limit(&impossible, 0).status,
        SolveStatus::Limit { limit: 0 },
        "zero cap on unsolvable special-gem board stays Limit"
    );
    assert!(matches!(
        solve_board_with_limit(&impossible, 1).status,
        SolveStatus::Impossible | SolveStatus::Limit { limit: 1 }
    ));

    for limit in [0usize, 1] {
        let options = AnalysisOptions {
            analysis_limit: limit,
            ..AnalysisOptions::default()
        };
        let analysis = analyze_board(&unequal, 2, None, &options);
        assert_eq!(
            analysis.root_status,
            RootStatus::Unknown,
            "analysis cap {limit} stays Unknown"
        );
        assert!(analysis.metrics.is_none());
        assert!(analysis.witness.is_none());
        assert!(analysis.incomplete_passes.contains(&ProofPass::Analysis));
        assert!(!analysis.incomplete_passes.contains(&ProofPass::Optimal));
        assert_eq!(analysis.analysis_pairs, limit.min(1));
        assert!(analysis
            .root_branches
            .iter()
            .all(|branch| branch.child_status == ChildStatus::Unknown && !branch.viable));
    }

    let capped = analyze_board(
        &unequal,
        2,
        None,
        &AnalysisOptions {
            optimal_limit: 1,
            ..AnalysisOptions::default()
        },
    );
    assert_eq!(capped.optimal_status, SolveStatus::Limit { limit: 1 });
    assert!(capped.optimal_incomplete);
    assert_eq!(capped.minimum, None);
    assert!(capped.incomplete_passes.contains(&ProofPass::Optimal));

    let disabled_capped = analyze_board(
        &unequal,
        2,
        Some(Tile::Topaz),
        &AnalysisOptions {
            disabled_limit: 1,
            ..AnalysisOptions::default()
        },
    );
    assert_eq!(
        disabled_capped.effect.status,
        EffectStatus::Inconclusive { limit: 1 }
    );
    assert!(disabled_capped
        .incomplete_passes
        .contains(&ProofPass::Disabled));
    assert!(!matches!(
        disabled_capped.effect.status,
        EffectStatus::Required | EffectStatus::Optional { .. }
    ));
}

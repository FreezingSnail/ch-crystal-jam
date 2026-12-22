//! Independent primitive-rule oracle tests for canonical winning strategy
//! counting, route reconstruction and state-limit statuses.

use std::collections::{HashMap, HashSet};

use coreward_puzzles::analysis;
use coreward_puzzles::expert;
use coreward_puzzles::search::{
    analyze_strategies, MinimumStatus, StrategyAnalysis, StrategyStatus,
};
use coreward_puzzles::{
    analyze_plans, apply_strike, preview_strike, replay_route, walk_step, Board, Dir, Mask, State,
    Tile, TraceAction, MASK_WORDS,
};

type OutcomeKey = ([u64; MASK_WORDS], u16);
type StrategySignature = Vec<OutcomeKey>;

fn parse(text: &str) -> Board {
    Board::parse(text).expect("board parses")
}

fn primitive_open(board: &Board, cleared: Mask, index: u16) -> bool {
    match board.tile(index) {
        Some(Tile::Start) | Some(Tile::Exit) | Some(Tile::Tunnel) => true,
        Some(Tile::Bedrock) | None => false,
        Some(_) => cleared.get(index),
    }
}

fn primitive_reach(board: &Board, cleared: Mask, from: u16) -> Mask {
    let mut seen = Mask::new();
    if !primitive_open(board, cleared, from) {
        return seen;
    }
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

fn primitive_rep(board: &Board, cleared: Mask) -> u16 {
    primitive_reach(board, cleared, board.start)
        .first_bit()
        .unwrap_or(board.start)
}

#[derive(Clone, Copy, Debug)]
struct OracleOutcome {
    key: OutcomeKey,
    cost: u16,
    new_cleared: Mask,
    new_rep: u16,
}

fn oracle_outcomes(
    board: &Board,
    cleared: Mask,
    rep: u16,
    energy_limit: u16,
) -> Vec<OracleOutcome> {
    let reach = primitive_reach(board, cleared, rep);
    let mut grouped: HashMap<OutcomeKey, OracleOutcome> = HashMap::new();
    for firing in reach.bits() {
        for dir in Dir::ALL {
            let Some(origin) = board.neighbors(firing, dir) else {
                continue;
            };
            let Some(tile) = board.tile(origin) else {
                continue;
            };
            if tile == Tile::Bedrock || primitive_open(board, cleared, origin) {
                continue;
            }
            let before = State {
                pos: firing,
                cleared,
                energy: energy_limit,
            };
            let Ok(preview) = preview_strike(board, &before, dir) else {
                continue;
            };
            if preview.cost > energy_limit {
                continue;
            }
            let Ok(outcome) = apply_strike(board, &before, dir) else {
                continue;
            };
            let new_cleared = outcome.state.cleared;
            let new_rep = primitive_rep(board, new_cleared);
            let key = (*new_cleared.words(), new_rep);
            let candidate = OracleOutcome {
                key,
                cost: preview.cost,
                new_cleared,
                new_rep,
            };
            match grouped.get(&key) {
                Some(existing) if existing.cost <= candidate.cost => {}
                _ => {
                    grouped.insert(key, candidate);
                }
            }
        }
    }
    let mut outcomes: Vec<OracleOutcome> = grouped.into_values().collect();
    outcomes.sort_by_key(|outcome| outcome.key);
    outcomes
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct OracleStrategy {
    signature: StrategySignature,
    spend: u16,
}

fn oracle_collect(
    board: &Board,
    crystals: &[u16],
    cleared: Mask,
    rep: u16,
    left: u16,
    spent: u16,
    signature: &mut StrategySignature,
    out: &mut Vec<OracleStrategy>,
) {
    let all_crystals = crystals.iter().all(|&cell| cleared.get(cell));
    if all_crystals && primitive_reach(board, cleared, rep).get(board.exit) {
        out.push(OracleStrategy {
            signature: signature.clone(),
            spend: spent,
        });
        return;
    }
    if left == 0 {
        return;
    }
    for outcome in oracle_outcomes(board, cleared, rep, left) {
        signature.push(outcome.key);
        oracle_collect(
            board,
            crystals,
            outcome.new_cleared,
            outcome.new_rep,
            left - outcome.cost,
            spent + outcome.cost,
            signature,
            out,
        );
        signature.pop();
    }
}

fn oracle_strategies(board: &Board, budget: u16) -> Vec<OracleStrategy> {
    let crystals: Vec<u16> = board
        .tiles
        .iter()
        .enumerate()
        .filter(|(_, tile)| tile.is_crystal())
        .map(|(index, _)| index as u16)
        .collect();
    let cleared = Mask::new();
    let rep = primitive_rep(board, cleared);
    let mut out = Vec::new();
    let mut signature = Vec::new();
    oracle_collect(
        board,
        &crystals,
        cleared,
        rep,
        budget,
        0,
        &mut signature,
        &mut out,
    );
    let unique: HashSet<StrategySignature> = out.iter().map(|s| s.signature.clone()).collect();
    assert_eq!(
        unique.len(),
        out.len(),
        "oracle produced duplicate signatures"
    );
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct OracleSummary {
    within: u32,
    optimal: u32,
    min: Option<u16>,
    openings: u32,
    optimal_openings: u32,
}

fn oracle_summary(strategies: &[OracleStrategy]) -> OracleSummary {
    let min = strategies.iter().map(|strategy| strategy.spend).min();
    let optimal = strategies
        .iter()
        .filter(|strategy| Some(strategy.spend) == min)
        .count() as u32;
    let mut openings: HashSet<OutcomeKey> = HashSet::new();
    let mut optimal_openings: HashSet<OutcomeKey> = HashSet::new();
    for strategy in strategies {
        if let Some(first) = strategy.signature.first() {
            openings.insert(*first);
            if Some(strategy.spend) == min {
                optimal_openings.insert(*first);
            }
        }
    }
    OracleSummary {
        within: strategies.len() as u32,
        optimal,
        min,
        openings: openings.len() as u32,
        optimal_openings: optimal_openings.len() as u32,
    }
}

fn route_signature(board: &Board, budget: u16, route: &str) -> (bool, u16, StrategySignature) {
    let replay = replay_route(board, budget, route, true).expect("route replays");
    let mut cleared = Mask::new();
    let mut signature = Vec::new();
    for step in &replay.trace {
        if step.action != TraceAction::Cut {
            continue;
        }
        cleared.union(&step.cleared_new);
        signature.push((*cleared.words(), primitive_rep(board, cleared)));
    }
    (replay.won, replay.spent, signature)
}

fn common_prefix(a: &StrategySignature, b: &StrategySignature) -> usize {
    a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count()
}

fn check_against_oracle(name: &str, rows: &str, budget: u16) -> StrategyAnalysis {
    let board = parse(rows);
    let strategies = oracle_strategies(&board, budget);
    let oracle = oracle_summary(&strategies);
    let analysis = analyze_strategies(&board, budget, 200_000)
        .unwrap_or_else(|err| panic!("{name}: analyze_strategies failed: {err}"));

    assert_eq!(
        analysis.status,
        StrategyStatus::Complete,
        "{name}: expected complete strategy search"
    );
    assert!(!analysis.counts_incomplete, "{name}: incomplete flag");
    assert!(!analysis.counts_saturated, "{name}: saturation flag");
    assert_eq!(analysis.budget, budget, "{name}: budget");

    if let Some(expected_min) = oracle.min {
        assert_eq!(
            analysis.minimum,
            MinimumStatus::Proven(expected_min),
            "{name}: proven minimum"
        );
        assert_eq!(
            analysis.within_budget_plans, oracle.within,
            "{name}: within-budget strategies"
        );
        assert_eq!(
            analysis.optimal_plans, oracle.optimal,
            "{name}: optimal strategies"
        );
        assert_eq!(
            analysis.winning_openings, oracle.openings,
            "{name}: winning openings"
        );
        assert_eq!(
            analysis.optimal_openings, oracle.optimal_openings,
            "{name}: optimal openings"
        );
        assert_eq!(analysis.routes_saved(), analysis.routes.len());
        assert_eq!(
            analysis.routes.len(),
            oracle.within.min(4) as usize,
            "{name}: expected primary plus up to three alternatives"
        );
        assert!(
            analysis.alternatives().len() <= 3,
            "{name}: too many alternatives"
        );

        let oracle_signatures: HashSet<StrategySignature> =
            strategies.iter().map(|s| s.signature.clone()).collect();
        let mut saved: HashSet<StrategySignature> = HashSet::new();
        for route in &analysis.routes {
            let (won, spent, signature) = route_signature(&board, budget, &route.route);
            assert!(won, "{name}: route did not win: {}", route.route);
            assert_eq!(spent, route.spend, "{name}: replay spend mismatch");
            assert!(route.spend <= budget, "{name}: route exceeds budget");
            assert_eq!(
                route.optimal,
                route.spend == expected_min,
                "{name}: optimal flag mismatch"
            );
            assert!(
                oracle_signatures.contains(&signature),
                "{name}: route strategy is not in the oracle set"
            );
            assert!(
                saved.insert(signature),
                "{name}: saved routes are not distinct strategies"
            );
        }
        let primary = analysis.primary().expect("winning board has primary route");
        assert!(primary.optimal, "{name}: primary must be optimal");
        assert_eq!(primary.spend, expected_min, "{name}: primary minimum spend");
    } else {
        assert_eq!(
            analysis.within_budget_plans, 0,
            "{name}: no win within budget"
        );
        assert_eq!(
            analysis.optimal_plans, 0,
            "{name}: no optimal within budget"
        );
        assert!(
            analysis.routes.is_empty(),
            "{name}: no routes without a win"
        );
    }
    analysis
}

const MANY_FREE_WALKS: &str = "@s.>\n....";
const MULTIPLE_OPENINGS: &str = "s@s.>";
const ONE_OPENING_FORKS: &str = "##g##\n#@d.>\n##g##";
const FOUR_CRYSTALS: &str = "#s#\ns@s\n#s>";
const FORK_GATE: &str = "#####\n>#g##\n@d.s#\n##s##\n#####";
const ALTERNATE_ONLY_AT_B: &str = "##...##\n>@.t.s#\n#######";
const UNEQUAL_COSTS: &str = "#######\n#@rt.>#\n#.....#\n#######";

#[test]
fn free_walks_and_equivalent_strikes_collapse_to_one_strategy() {
    let analysis = check_against_oracle("many_free_walks", MANY_FREE_WALKS, 1);
    assert_eq!(analysis.within_budget_plans, 1);
    assert_eq!(analysis.optimal_plans, 1);
    assert_eq!(analysis.winning_openings, 1);
    assert_eq!(analysis.routes.len(), 1);
    let primary = analysis.primary().unwrap();
    let (won, spent, signature) = route_signature(&parse(MANY_FREE_WALKS), 1, &primary.route);
    assert!(won);
    assert_eq!(spent, 1);
    assert_eq!(signature.len(), 1, "only one paid outcome");
}

#[test]
fn multiple_winning_openings_and_budget_one_has_no_win() {
    let analysis = check_against_oracle("multiple_openings", MULTIPLE_OPENINGS, 2);
    assert_eq!(analysis.winning_openings, 2);
    assert_eq!(analysis.optimal_openings, 2);
    assert_eq!(analysis.within_budget_plans, 2);
    assert_eq!(analysis.optimal_plans, 2);
    assert_eq!(analysis.routes.len(), 2);

    let board = parse(MULTIPLE_OPENINGS);
    let low = analyze_strategies(&board, 1, 200_000).unwrap();
    assert_eq!(low.status, StrategyStatus::Complete);
    assert_eq!(low.minimum, MinimumStatus::Proven(2));
    assert_eq!(low.within_budget_plans, 0);
    assert_eq!(low.optimal_plans, 0);
    assert_eq!(low.winning_openings, 0);
    assert!(low.routes.is_empty());
}

#[test]
fn one_opening_with_later_forks_counts_each_later_strategy() {
    let analysis = check_against_oracle("one_opening_forks", ONE_OPENING_FORKS, 3);
    assert_eq!(analysis.winning_openings, 1, "only the gate opens");
    assert_eq!(analysis.optimal_openings, 1);
    assert_eq!(analysis.within_budget_plans, 2, "two later orders");
    assert_eq!(analysis.optimal_plans, 2);
    assert_eq!(analysis.routes.len(), 2);

    let board = parse(ONE_OPENING_FORKS);
    let signatures: Vec<StrategySignature> = analysis
        .routes
        .iter()
        .map(|route| route_signature(&board, 3, &route.route).2)
        .collect();
    assert_eq!(common_prefix(&signatures[0], &signatures[1]), 1);
    assert_ne!(signatures[0], signatures[1]);
}

#[test]
fn merging_paths_keep_distinct_intermediate_outcomes() {
    let analysis = check_against_oracle("merging_paths", MULTIPLE_OPENINGS, 2);
    let board = parse(MULTIPLE_OPENINGS);
    let signatures: Vec<StrategySignature> = analysis
        .routes
        .iter()
        .map(|route| route_signature(&board, 2, &route.route).2)
        .collect();
    assert_eq!(signatures.len(), 2);
    assert_ne!(
        signatures[0][0], signatures[1][0],
        "different first outcomes"
    );
    assert_eq!(
        signatures[0].last(),
        signatures[1].last(),
        "paths converge on the same final canonical state"
    );
}

#[test]
fn alternate_route_only_within_budget_b_is_counted_separately() {
    let at_minimum = check_against_oracle("alternate_at_M", ALTERNATE_ONLY_AT_B, 2);
    assert_eq!(at_minimum.minimum, MinimumStatus::Proven(2));
    assert_eq!(at_minimum.optimal_plans, 1);
    assert_eq!(at_minimum.within_budget_plans, 1);
    assert_eq!(at_minimum.winning_openings, 1);

    let at_plus_one = check_against_oracle("alternate_at_M_plus_1", ALTERNATE_ONLY_AT_B, 3);
    assert_eq!(at_plus_one.minimum, MinimumStatus::Proven(2));
    assert_eq!(at_plus_one.optimal_plans, 1, "optimal count stays M-only");
    assert_eq!(
        at_plus_one.within_budget_plans, 3,
        "extra budget exposes alternatives"
    );
    assert_eq!(at_plus_one.winning_openings, 3);
    assert_eq!(at_plus_one.optimal_openings, 1);
    assert!(at_plus_one.within_budget_plans > at_plus_one.optimal_plans);
}

#[test]
fn equivalent_strikes_aim_only_and_expensive_same_outcome_are_not_extra_strategies() {
    let analysis = check_against_oracle("unequal_costs_strategies", UNEQUAL_COSTS, 2);
    assert_eq!(analysis.within_budget_plans, 1);
    assert_eq!(analysis.optimal_plans, 1);
    assert_eq!(analysis.winning_openings, 1);

    // Legacy plan counting remains additive and still preserves cost-distinct
    // actions for recovery analysis: ruby (cost 1) and topaz (cost 2) both
    // reach the same cleared mask and legacy counts two plans.
    let board = parse(UNEQUAL_COSTS);
    let legacy = analyze_plans(&board, 2, 100_000).unwrap();
    assert_eq!(legacy.plans, 2);
    assert_eq!(legacy.min_energy, 1);

    let extra = analyze_strategies(&board, 3, 200_000).unwrap();
    assert_eq!(extra.optimal_plans, 1);
    assert_eq!(extra.optimal_openings, 1);
    assert_eq!(extra.within_budget_plans, 2);
}

#[test]
fn state_limit_is_explicit_and_never_a_complete_proof() {
    let board = parse(MULTIPLE_OPENINGS);
    for limit in [0usize, 1] {
        let analysis = analyze_strategies(&board, 2, limit).unwrap();
        assert_eq!(analysis.status, StrategyStatus::Limit { limit });
        assert!(analysis.counts_incomplete);
        assert!(
            matches!(analysis.minimum, MinimumStatus::Unknown { .. }),
            "limit {limit} must not claim a proven minimum: {:?}",
            analysis.minimum
        );
        assert!(analysis.routes.is_empty());
    }
    // Legacy analyze_plans Err-on-limit behaviour is preserved.
    assert_eq!(
        analyze_plans(&board, 2, 0).unwrap_err(),
        "state limit exceeded"
    );
}

#[test]
fn routes_reconstruct_minimum_plus_up_to_three_preferred_alternatives() {
    let board = parse(FOUR_CRYSTALS);
    let analysis = check_against_oracle("four_crystals", FOUR_CRYSTALS, 4);
    assert_eq!(analysis.minimum, MinimumStatus::Proven(4));
    assert_eq!(analysis.within_budget_plans, 24);
    assert_eq!(analysis.optimal_plans, 24);
    assert_eq!(analysis.winning_openings, 4);
    assert_eq!(analysis.routes_saved(), 4);
    assert_eq!(analysis.alternatives().len(), 3);

    let signatures: Vec<StrategySignature> = analysis
        .routes
        .iter()
        .map(|route| route_signature(&board, 4, &route.route).2)
        .collect();
    let firsts: HashSet<OutcomeKey> = signatures.iter().map(|sig| sig[0]).collect();
    assert_eq!(
        firsts.len(),
        4,
        "alternatives prefer different first paid outcomes while available"
    );
    assert!(analysis.routes.iter().all(|route| route.optimal));

    // With one opening and a three-way fork after it, the first alternative
    // prefers the deepest divergence (longest shared prefix with primary).
    let fork_board = parse(FORK_GATE);
    let fork = check_against_oracle("fork_gate", FORK_GATE, 4);
    assert_eq!(fork.within_budget_plans, 6);
    assert_eq!(fork.winning_openings, 1);
    assert_eq!(fork.routes.len(), 4);
    let fork_signatures: Vec<StrategySignature> = fork
        .routes
        .iter()
        .map(|route| route_signature(&fork_board, 4, &route.route).2)
        .collect();
    assert_deterministic(&fork, &fork_board, 4);
    assert_eq!(
        common_prefix(&fork_signatures[0], &fork_signatures[1]),
        2,
        "first alternative differs only at the deepest available fork"
    );
    assert_eq!(
        common_prefix(&fork_signatures[0], &fork_signatures[2]),
        1,
        "next alternative diverges earlier"
    );
    let unique: HashSet<StrategySignature> = fork_signatures.into_iter().collect();
    assert_eq!(unique.len(), 4, "all saved routes are distinct strategies");
}

fn assert_deterministic(analysis: &StrategyAnalysis, board: &Board, budget: u16) {
    let first = analyze_strategies(board, budget, 200_000).unwrap();
    let second = analyze_strategies(board, budget, 200_000).unwrap();
    assert_eq!(&first, analysis);
    assert_eq!(first, second);
}

#[test]
fn repeated_and_serial_calls_are_identical_and_adapters_agree() {
    let board = parse(FORK_GATE);
    let first = analyze_strategies(&board, 4, 200_000).unwrap();
    // Interleave unrelated calls before repeating.
    let _ = analyze_strategies(&parse(FOUR_CRYSTALS), 4, 200_000).unwrap();
    let _ = analyze_strategies(&parse(ALTERNATE_ONLY_AT_B), 3, 200_000).unwrap();
    let second = analyze_strategies(&board, 4, 200_000).unwrap();
    assert_eq!(first, second);

    let rows: Vec<String> = FORK_GATE.lines().map(str::to_owned).collect();
    let expert = expert::analyze_strategies(&rows, 4, 200_000).unwrap();
    assert_eq!(expert.minimum, first.minimum);
    assert_eq!(expert.optimal_plans, first.optimal_plans);
    assert_eq!(expert.within_budget_plans, first.within_budget_plans);
    assert_eq!(expert.routes, first.routes);
    assert_eq!(expert.status, first.status);

    let analysis_adapter = analysis::analyze_strategies(&board, 4, 200_000).unwrap();
    assert_eq!(analysis_adapter, first);

    assert!(expert::analyze_strategies(&[], 4, 100).is_err());
    assert!(expert::analyze_strategies(&rows, 0, 100).is_err());
    assert!(expert::analyze_strategies(&rows, 255, 100).is_err());
    assert!(analyze_strategies(&board, 0, 100).is_err());
    assert!(analyze_strategies(&board, 255, 100).is_err());

    // Legacy expert outputs remain unchanged by the additive strategy API.
    let legacy = expert::analyze(&["@s.o>".into()], 100).unwrap();
    assert_eq!(
        (legacy.min_energy, legacy.min_cuts, legacy.route.as_str()),
        (3, 2, "RRRR")
    );
}

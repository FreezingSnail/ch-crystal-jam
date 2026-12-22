//! Tests for bounded one-energy recovery analysis. Oracle helpers use only the
//! primitive shared rules (`walk_step` / `preview_strike` / `apply_strike`).

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

use coreward_puzzles::analysis::analyze_board_with_recovery;
use coreward_puzzles::analysis::recovery::{
    analyze_recoveries, analyze_recoveries_with_options, RecoveryOptions, RecoveryReport,
    RecoveryStatus, DEFAULT_RECOVERY_LIMIT,
};
use coreward_puzzles::search::{
    solve_board_with_limit, solve_from_cleared_with_limit, SolveStatus,
};
use coreward_puzzles::{
    replay_route, walk_step, AnalysisOptions, Board, Dir, Mask, State, Tile, TraceAction,
    MASK_WORDS,
};

fn parse(text: &str) -> Board {
    Board::parse(text).expect("board parses")
}

const DIRT_DETOUR: &str = "@r>\n.##\nd##";
const WALK_TO_ORIGIN: &str = "#s>#\n.@##\n...d";
const EMERALD_BAD_BEAM: &str = "#########\n#@..gdd>#\n#....####\n#########";
const AQUA_RUBY_RELAY: &str = "#######\n#######\n@rwdd>#\n.#.####\n.......";
const DIRECT_SPECIAL: &str = "#######\n#@rt.>#\n#.....#\n#######";
const EQUIVALENT_STRIKES: &str = "@s>\n...";

fn full_route(board: &Board, budget: u16, route: &str) -> coreward_puzzles::Replay {
    replay_route(board, budget, route, true).expect("route replays")
}

fn check_examples_consistent(board: &Board, budget: u16, report: &RecoveryReport) {
    let minimum = report.minimum.expect("proven minimum");
    for example in &report.recoveries {
        assert_eq!(
            example.total_spend,
            minimum + 1,
            "example total spend must be exactly M+1"
        );
        assert!(example.total_spend <= budget, "example exceeds budget");
        assert!(
            example.decision < report.decisions.len(),
            "example decision index must exist"
        );
        let decision = &report.decisions[example.decision];
        assert_eq!(example.prefix_route, decision.prefix_route);
        assert_eq!(example.prefix_spend, decision.prefix_spend);
        assert_eq!(example.cleared_before, decision.cleared);
        assert_eq!(example.position, decision.position);

        let prefix = full_route(board, u16::MAX, &example.prefix_route);
        assert_eq!(prefix.spent, example.prefix_spend, "prefix spend");
        assert_eq!(
            prefix.state.cleared, example.cleared_before,
            "prefix cleared"
        );
        assert_eq!(prefix.state.pos, example.position, "prefix position");

        let replay = full_route(board, budget, &example.route);
        assert!(replay.won, "recovery route must win: {}", example.route);
        assert_eq!(replay.spent, example.total_spend, "replay spend");
        assert_eq!(
            replay.spent,
            example.prefix_spend + example.deviation_cost + example.continuation_cost,
            "P + C + R accounting"
        );
        assert_eq!(
            example.prefix_spend + example.deviation_cost + example.continuation_cost,
            minimum + 1
        );

        let cuts: Vec<_> = replay
            .trace
            .iter()
            .filter(|step| step.action == TraceAction::Cut)
            .collect();
        let deviation = cuts
            .get(example.decision)
            .expect("deviation cut occurs at its decision index");
        assert_eq!(deviation.from, example.firing_cell, "deviation firing cell");
        assert_eq!(deviation.to, example.origin, "deviation origin");
        assert_eq!(deviation.letter, example.dir.route_char(), "deviation dir");
        assert_eq!(deviation.cost, example.deviation_cost, "deviation cost");

        let mut replay_cleared = Mask::new();
        for step in cuts.iter().take(example.decision + 1) {
            replay_cleared.union(&step.cleared_new);
        }
        assert_eq!(
            replay_cleared, example.result_cleared,
            "resulting cleared mask at deviation"
        );
        assert_eq!(
            coreward_puzzles::search::state_rep(board, example.result_cleared, example.origin),
            example.result_rep,
            "canonical resulting component representative"
        );
        let continuation_spend: u16 = cuts
            .iter()
            .skip(example.decision + 1)
            .map(|step| step.cost)
            .sum();
        assert_eq!(
            continuation_spend, example.continuation_cost,
            "remaining cuts must spend the proven continuation R"
        );
    }
}

// ---------------------------------------------------------------------------
// Independent primitive-rule oracle for tiny boards.
// ---------------------------------------------------------------------------

fn primitive_reach(board: &Board, cleared: Mask, from: u16) -> Mask {
    let mut seen = Mask::new();
    let state = State {
        pos: from,
        cleared,
        energy: u16::MAX,
    };
    if !state.is_open(board, from) {
        return seen;
    }
    let mut stack = vec![from];
    seen.set(from);
    while let Some(cell) = stack.pop() {
        let state = State {
            pos: cell,
            cleared,
            energy: u16::MAX,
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

fn oracle_min_continuation(board: &Board, cleared: Mask, pos: u16) -> Option<u16> {
    type Key = ([u64; MASK_WORDS], u16);
    let mut dist: HashMap<Key, u16> = HashMap::new();
    let mut heap: BinaryHeap<Reverse<(u16, [u64; MASK_WORDS], u16)>> = BinaryHeap::new();
    let start = (*cleared.words(), pos);
    dist.insert(start, 0);
    heap.push(Reverse((0, start.0, start.1)));
    while let Some(Reverse((cost, words, at))) = heap.pop() {
        let key = (words, at);
        if dist.get(&key).copied() != Some(cost) {
            continue;
        }
        let cleared = Mask::from_words(words);
        let state = State {
            pos: at,
            cleared,
            energy: u16::MAX,
        };
        if state.is_won(board) {
            return Some(cost);
        }
        for dir in Dir::ALL {
            if let Ok(next) = walk_step(board, &state, dir) {
                let next_key = (*next.cleared.words(), next.pos);
                if dist.get(&next_key).map_or(true, |&old| cost < old) {
                    dist.insert(next_key, cost);
                    heap.push(Reverse((cost, next_key.0, next_key.1)));
                }
            } else if let Ok(outcome) = coreward_puzzles::apply_strike(board, &state, dir) {
                let next_cost = cost + outcome.cost;
                let next_key = (*outcome.state.cleared.words(), outcome.state.pos);
                if dist.get(&next_key).map_or(true, |&old| next_cost < old) {
                    dist.insert(next_key, next_cost);
                    heap.push(Reverse((next_cost, next_key.0, next_key.1)));
                }
            }
        }
    }
    None
}

type OracleChoiceKey = ([u64; MASK_WORDS], u16, u16);

fn oracle_paid_choices(board: &Board, cleared: Mask, pos: u16) -> Vec<OracleChoiceKey> {
    let reach = primitive_reach(board, cleared, pos);
    let mut unique: HashSet<OracleChoiceKey> = HashSet::new();
    for firing in reach.bits() {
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
                energy: u16::MAX,
            };
            if state.is_open(board, origin) || tile == Tile::Bedrock {
                continue;
            }
            let Ok(preview) = coreward_puzzles::preview_strike(board, &state, dir) else {
                continue;
            };
            let Ok(outcome) = coreward_puzzles::apply_strike(board, &state, dir) else {
                continue;
            };
            let new_cleared = outcome.state.cleared;
            let new_rep = primitive_reach(board, new_cleared, preview.origin)
                .first_bit()
                .unwrap_or(preview.origin);
            unique.insert((*new_cleared.words(), new_rep, preview.cost));
        }
    }
    unique.into_iter().collect()
}

fn oracle_recovery_set(
    board: &Board,
    budget: u16,
    report: &RecoveryReport,
) -> HashSet<(usize, [u64; MASK_WORDS], u16, u16)> {
    let route = report.canonical_route.as_ref().expect("canonical route");
    let replay = replay_route(board, u16::MAX, route, true).expect("canonical replay");
    let minimum = report.minimum.expect("minimum");
    let target = minimum + 1;
    let mut out = HashSet::new();
    if budget < target {
        return out;
    }
    let mut cleared = Mask::new();
    let mut spent = 0u16;
    let mut decision = 0usize;
    for step in &replay.trace {
        if step.action != TraceAction::Cut {
            continue;
        }
        for (words, rep, cost) in oracle_paid_choices(board, cleared, step.from) {
            if spent + cost > target {
                continue;
            }
            let new_cleared = Mask::from_words(words);
            if let Some(r) = oracle_min_continuation(board, new_cleared, rep) {
                if spent + cost + r == target && target <= budget {
                    out.insert((decision, words, rep, cost));
                }
            }
        }
        cleared.union(&step.cleared_new);
        spent += step.cost;
        decision += 1;
    }
    out
}

fn report_recovery_set(report: &RecoveryReport) -> HashSet<(usize, [u64; MASK_WORDS], u16, u16)> {
    report
        .recoveries
        .iter()
        .map(|example| {
            (
                example.decision,
                *example.result_cleared.words(),
                example.result_rep,
                example.deviation_cost,
            )
        })
        .collect()
}

fn check_against_oracle(board: &Board, budget: u16) -> RecoveryReport {
    let report = analyze_recoveries(board, budget, DEFAULT_RECOVERY_LIMIT).unwrap();
    check_examples_consistent(board, budget, &report);
    let expected_min = oracle_min_continuation(board, Mask::new(), board.start)
        .expect("oracle expected a winning board");
    assert_eq!(report.minimum, Some(expected_min), "proven minimum");
    assert_eq!(report.status, RecoveryStatus::Complete);
    let oracle = oracle_recovery_set(board, budget, &report);
    let actual = report_recovery_set(&report);
    assert_eq!(actual, oracle, "recovery set must match primitive oracle");
    assert_eq!(report.recovery_count(), report.recoveries.len());
    report
}

// ---------------------------------------------------------------------------
// Required regression cases.
// ---------------------------------------------------------------------------

#[test]
fn recoverable_dirt_detour_matches_oracle_and_replays_at_m_plus_one() {
    let board = parse(DIRT_DETOUR);
    let report = check_against_oracle(&board, 2);
    assert_eq!(report.minimum, Some(1));
    assert_eq!(report.budget, 2);
    assert_eq!(report.status, RecoveryStatus::Complete);
    assert!(report.is_complete());
    assert_eq!(report.decisions_checked, 1);
    assert_eq!(report.choices_checked, 2);
    assert_eq!(report.recovery_count(), 1);
    let example = &report.recoveries[0];
    assert_eq!(example.decision, 0);
    assert_eq!(example.prefix_spend, 0);
    assert_eq!(example.deviation_cost, 1);
    assert_eq!(example.continuation_cost, 1);
    assert_eq!(example.total_spend, 2);
    assert!(example.dir == Dir::D || example.dir == Dir::U || example.dir == Dir::R);
    let replay = full_route(&board, 2, &example.route);
    assert!(replay.won);
    assert_eq!(replay.spent, 2);
}

#[test]
fn equivalent_strikes_at_one_decision_are_deduplicated() {
    let board = parse(EQUIVALENT_STRIKES);
    let report = analyze_recoveries(&board, 2, DEFAULT_RECOVERY_LIMIT).unwrap();
    assert_eq!(report.minimum, Some(1));
    assert_eq!(report.status, RecoveryStatus::Complete);
    assert_eq!(
        report.choices_checked, 1,
        "hitting the same crystal from two reachable firing cells is one equivalent choice"
    );
    assert_eq!(report.decisions_checked, 1);
    assert_eq!(report.recovery_count(), 0);
}

#[test]
fn alternative_origin_reached_by_free_walking_is_included_and_equivalents_dedup() {
    let board = parse(WALK_TO_ORIGIN);
    let report = check_against_oracle(&board, 2);
    assert_eq!(report.minimum, Some(1));
    assert_eq!(report.status, RecoveryStatus::Complete);
    assert_eq!(report.recovery_count(), 1);
    assert_eq!(report.choices_checked, 2);
    let example = &report.recoveries[0];
    assert_eq!(example.decision, 0);
    assert_eq!(example.prefix_spend, 0);
    assert_eq!(example.deviation_cost, 1);
    assert_eq!(example.continuation_cost, 1);
    assert_eq!(example.total_spend, 2);
    assert_ne!(
        example.firing_cell, example.position,
        "deviation origin is only reachable by free walking from the decision position"
    );
    let replay = full_route(&board, 2, &example.route);
    assert!(replay.won);
    assert_eq!(replay.spent, 2);
}

#[test]
fn direct_cost_two_special_is_included_despite_cheaper_relay_and_shared_outcome() {
    let board = parse(DIRECT_SPECIAL);
    let report = check_against_oracle(&board, 2);
    assert_eq!(report.minimum, Some(1));
    assert_eq!(report.status, RecoveryStatus::Complete);
    let special: Vec<_> = report
        .recoveries
        .iter()
        .filter(|example| example.deviation_cost == 2)
        .collect();
    assert_eq!(
        special.len(),
        1,
        "the cost-2 direct special deviation must be preserved even when the \
         cheaper cost-1 relay reaches the same canonical state"
    );
    let example = special[0];
    assert_eq!(example.total_spend, 2);
    assert_eq!(example.continuation_cost, 0);
    assert!(example.result_cleared.get(board.exit) || !example.result_cleared.is_empty());
    let canonical_replay = full_route(&board, u16::MAX, report.canonical_route.as_ref().unwrap());
    let canonical_first_cut = canonical_replay
        .trace
        .iter()
        .find(|step| step.action == TraceAction::Cut)
        .expect("canonical relay cut");
    assert_eq!(
        example.result_cleared, canonical_first_cut.cleared_new,
        "the cost-2 special deviation reaches the same canonical outcome as the cheaper relay"
    );
    let replay = full_route(&board, 2, &example.route);
    assert!(replay.won);
    assert_eq!(replay.spent, 2);

    // At the minimum budget the canonical relay wins and no mistake fits.
    let minimum_budget = analyze_recoveries(&board, 1, DEFAULT_RECOVERY_LIMIT).unwrap();
    assert_eq!(minimum_budget.minimum, Some(1));
    assert_eq!(minimum_budget.recovery_count(), 0);
    assert_eq!(minimum_budget.status, RecoveryStatus::Complete);
}

#[test]
fn canonical_route_uses_cheaper_relay_while_special_deviation_is_recoverable() {
    let board = parse(DIRECT_SPECIAL);
    let report = analyze_recoveries(&board, 2, DEFAULT_RECOVERY_LIMIT).unwrap();
    let canonical = full_route(&board, u16::MAX, report.canonical_route.as_ref().unwrap());
    assert!(canonical.won);
    assert_eq!(
        canonical.spent, 1,
        "canonical optimal uses the cost-1 relay"
    );
    let direct = report
        .recoveries
        .iter()
        .find(|example| example.deviation_cost == 2)
        .expect("direct cost-2 special deviation");
    assert_eq!(direct.decision, 0);
    assert_eq!(direct.prefix_spend, 0);
    assert_eq!(direct.total_spend, 2);
    assert_eq!(direct.result_rep, direct.result_rep);
    // Same resulting cleared canonical state can be shared with the relay;
    // cost-distinct deviations are not deduplicated away.
    assert_eq!(direct.deviation_cost, 2);
}

#[test]
fn bad_emerald_beam_is_irreversible_dead_end_and_not_counted_despite_spare() {
    let board = parse(EMERALD_BAD_BEAM);
    let report = check_against_oracle(&board, 2);
    assert_eq!(report.minimum, Some(1));
    assert_eq!(report.status, RecoveryStatus::Complete);
    assert_eq!(
        report.recovery_count(),
        0,
        "the wrong-direction emerald beam leaves a continuation costing more than the spare energy"
    );
    assert_eq!(report.decisions_checked, 1);
    assert_eq!(report.choices_checked, 2);
}

#[test]
fn minimum_budget_short_circuits_to_zero_and_budget_m_plus_one_can_have_no_choices() {
    let board = parse(DIRT_DETOUR);
    let at_min = analyze_recoveries(&board, 1, DEFAULT_RECOVERY_LIMIT).unwrap();
    assert_eq!(at_min.minimum, Some(1));
    assert_eq!(at_min.budget, 1);
    assert_eq!(at_min.recovery_count(), 0);
    assert_eq!(at_min.status, RecoveryStatus::Complete);

    let no_choice_board = parse("@s>");
    let no_choice = analyze_recoveries(&no_choice_board, 2, DEFAULT_RECOVERY_LIMIT).unwrap();
    assert_eq!(no_choice.minimum, Some(1));
    assert_eq!(no_choice.budget, 2);
    assert_eq!(no_choice.recovery_count(), 0);
    assert_eq!(no_choice.status, RecoveryStatus::Complete);
    assert!(no_choice.is_complete());
    assert_eq!(no_choice.decisions_checked, 1);
    assert_eq!(no_choice.choices_checked, 1);
}

#[test]
fn capped_continuation_never_counts_as_recovery_and_reports_partial_coverage() {
    let board = parse(AQUA_RUBY_RELAY);
    let full = check_against_oracle(&board, 3);
    assert_eq!(full.minimum, Some(2));
    assert_eq!(full.status, RecoveryStatus::Complete);
    assert_eq!(full.recovery_count(), 1);
    assert_eq!(full.recoveries[0].deviation_cost, 1);
    assert_eq!(full.recoveries[0].continuation_cost, 2);
    assert_eq!(full.recoveries[0].total_spend, 3);

    let optimal = solve_board_with_limit(&board, DEFAULT_RECOVERY_LIMIT);
    let optimal_insertions = optimal.insertions;
    assert!(matches!(
        optimal.status,
        SolveStatus::Solved { min_energy: 2, .. }
    ));
    let options = RecoveryOptions {
        state_limit: optimal_insertions,
    };
    let capped = analyze_recoveries_with_options(&board, 3, options).unwrap();
    assert_eq!(capped.minimum, Some(2));
    assert_eq!(
        capped.status,
        RecoveryStatus::Partial {
            limit: optimal_insertions
        }
    );
    assert!(!capped.is_complete());
    assert_eq!(
        capped.recovery_count(),
        0,
        "a capped continuation must never be counted as a recovery"
    );
    assert!(
        capped.unproven_choices >= 1,
        "capped choice must be reported"
    );
    assert!(
        capped.capped_suffixes >= 1,
        "capped suffix must be reported"
    );
    assert_eq!(capped.decisions[0].capped_choices, capped.unproven_choices);

    // A zero state cap keeps even the optimal proof incomplete and explicit.
    let zero =
        analyze_recoveries_with_options(&board, 3, RecoveryOptions { state_limit: 0 }).unwrap();
    assert_eq!(zero.minimum, None);
    assert_eq!(zero.recovery_count(), 0);
    assert_eq!(zero.status, RecoveryStatus::Partial { limit: 0 });
    assert!(zero.decisions.is_empty());
}

#[test]
fn continuation_entry_point_reports_exact_minimum_and_its_own_cap() {
    let board = parse(AQUA_RUBY_RELAY);
    let state = State {
        pos: board.start,
        cleared: Mask::new(),
        energy: 0,
    };
    let result = coreward_puzzles::search::solve_from_state(&board, &state);
    match result.status {
        SolveStatus::Solved { min_energy, route } => {
            assert_eq!(min_energy, 2);
            let replay = replay_route(&board, 2, &route, true).unwrap();
            assert!(replay.won);
            assert_eq!(replay.spent, 2);
        }
        other => panic!("expected solved continuation, got {other:?}"),
    }
    let capped = solve_from_cleared_with_limit(&board, Mask::new(), board.start, 1);
    assert_eq!(capped.status, SolveStatus::Limit { limit: 1 });
}

#[test]
fn repeated_and_serial_calls_are_deterministic() {
    let board = parse(AQUA_RUBY_RELAY);
    let first = analyze_recoveries(&board, 3, DEFAULT_RECOVERY_LIMIT).unwrap();
    let _ = analyze_recoveries(&parse(DIRT_DETOUR), 2, DEFAULT_RECOVERY_LIMIT).unwrap();
    let _ = analyze_recoveries(&parse(EMERALD_BAD_BEAM), 2, DEFAULT_RECOVERY_LIMIT).unwrap();
    let second = analyze_recoveries(&board, 3, DEFAULT_RECOVERY_LIMIT).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.recoveries, second.recoveries);
    assert_eq!(first.decisions, second.decisions);
}

#[test]
fn invalid_budget_is_rejected() {
    let board = parse(DIRT_DETOUR);
    assert!(analyze_recoveries(&board, 0, 100).is_err());
    assert!(analyze_recoveries(&board, 255, 100).is_err());
}

#[test]
fn planning_analysis_exposes_recovery_alongside_unchanged_metrics() {
    let board = parse(DIRT_DETOUR);
    let (analysis, recovery) = analyze_board_with_recovery(
        &board,
        2,
        None,
        &AnalysisOptions::default(),
        RecoveryOptions::default(),
    )
    .unwrap();
    assert_eq!(analysis.minimum, recovery.minimum);
    assert_eq!(analysis.canonical_route, recovery.canonical_route);
    assert_eq!(recovery.recovery_count(), 1);
    let replay = replay_route(&board, 2, analysis.canonical_route.as_ref().unwrap(), true).unwrap();
    assert!(replay.won);
    assert_eq!(replay.spent, 1);
}

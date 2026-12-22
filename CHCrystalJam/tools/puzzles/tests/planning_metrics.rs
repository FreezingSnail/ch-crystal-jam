use coreward_puzzles::{
    analyze_board, apply_strike, preview_strike, prove_required_backtracking, replay_route,
    walk_step, AnalysisOptions, BacktrackProof, Board, Dir, RootStatus, State, Tile, MASK_WORDS,
};
use std::collections::HashSet;

fn brute_max_additional_cuts(
    board: &Board,
    state: State,
    seen: &mut HashSet<(u16, [u64; MASK_WORDS], u16)>,
) -> u32 {
    let key = (state.pos, *state.cleared.words(), state.energy);
    if !seen.insert(key) {
        return 0;
    }
    let mut best = 0;
    for dir in Dir::ALL {
        let Some(next) = board.neighbors(state.pos, dir) else {
            continue;
        };
        if state.is_open(board, next) {
            if let Ok(moved) = walk_step(board, &state, dir) {
                best = best.max(brute_max_additional_cuts(board, moved, seen));
            }
        } else if let Ok(preview) = preview_strike(board, &state, dir) {
            if preview.cost <= state.energy {
                if let Ok(outcome) = apply_strike(board, &state, dir) {
                    best = best.max(1 + brute_max_additional_cuts(board, outcome.state, seen));
                }
            }
        }
    }
    seen.remove(&key);
    best
}

#[test]
fn route_metrics_are_descriptive_and_backtracking_proof_is_explicitly_bounded() {
    let board = Board::parse("###\n@rr\n#>#\n").unwrap();
    let mut options = AnalysisOptions::default();
    options.backtracking_limit = Some(100_000);
    let analysis = analyze_board(&board, 2, Some(Tile::Ruby), &options);
    assert!(matches!(analysis.root_status, RootStatus::Win(_)));

    let diagnostics = analysis
        .replay_diagnostics
        .as_ref()
        .expect("replay diagnostics");
    let replay = replay_route(&board, 2, &diagnostics.route, true).unwrap();
    assert!(replay.won);
    assert_eq!(diagnostics.paid_cuts, replay.paid_cuts);
    assert_eq!(diagnostics.free_steps, replay.free_steps);
    assert_eq!(diagnostics.revisit_steps, replay.revisit_steps);
    assert_eq!(diagnostics.max_cascade_depth, replay.max_cascade_depth);
    assert_eq!(analysis.required_backtracking, BacktrackProof::ProvenMin(0));

    assert_eq!(
        prove_required_backtracking(&board, 2, 0),
        BacktrackProof::Unknown { limit: 0 },
        "a capped proof must never claim that revisiting is unnecessary"
    );
}

#[test]
fn trap_witnesses_replay_to_a_loss_after_an_affordable_mistake() {
    let board = Board::parse("@ds>\nd###").unwrap();
    let analysis = analyze_board(&board, 2, None, &AnalysisOptions::default());
    assert!(matches!(analysis.root_status, RootStatus::Win(_)));
    let witness = analysis
        .planning
        .root_trap_witness
        .as_ref()
        .expect("a proven losing root choice should have a witness");
    assert!(
        witness.extra_cuts > 0,
        "the trap should allow further drilling"
    );
    let replay = replay_route(&board, 2, &witness.route, true).unwrap();
    assert!(
        !replay.won,
        "trap witness must end without satisfying the exit"
    );
    assert_eq!(witness.remaining_energy, replay.state.energy);

    // Independently enumerate individual free steps and strikes after the
    // witnessed first mistake. Stop at path-local repeated states to avoid
    // counting arbitrary tunnel loops as additional drilling decisions.
    let state = State::initial(&board, 2);
    let mut mistake = None;
    for dir in Dir::ALL {
        if let Ok(preview) = preview_strike(&board, &state, dir) {
            if preview.origin == witness.origin && dir == witness.dir {
                mistake = apply_strike(&board, &state, dir)
                    .ok()
                    .map(|outcome| outcome.state);
                break;
            }
        }
    }
    let mistake = mistake.expect("witness must begin with its stated cut");
    let oracle_depth = brute_max_additional_cuts(&board, mistake, &mut HashSet::new());
    assert_eq!(witness.extra_cuts, oracle_depth);
}

#[test]
fn decision_depth_counts_only_proven_losing_routes() {
    let board = Board::parse("@ds>\nd###").unwrap();
    let low = analyze_board(&board, 2, None, &AnalysisOptions::default());
    let extra_energy = analyze_board(&board, 3, None, &AnalysisOptions::default());
    assert!(low.planning.root_false_routes > 0);
    assert_eq!(extra_energy.planning.root_false_routes, 0);
    assert!(low.planning.root_trap_witness.is_some());
}

#[test]
fn cascade_depth_tracks_generations_and_only_winning_routes() {
    // The ruby blast hits the emerald, whose beam clears the next row.
    let board = Board::parse("#####\n#@r##\n#dgd#\n##>##\n#####").unwrap();
    let analysis = analyze_board(&board, 1, Some(Tile::Ruby), &AnalysisOptions::default());
    assert!(matches!(analysis.root_status, RootStatus::Win(_)));
    let route = analysis.canonical_route.as_ref().expect("optimal replay");
    let replay = replay_route(&board, 1, route, true).unwrap();
    assert!(replay.won);
    assert_eq!(
        analysis
            .replay_diagnostics
            .as_ref()
            .unwrap()
            .max_cascade_depth,
        replay.max_cascade_depth
    );
    assert_eq!(
        analysis.planning.cascade_depth_min,
        replay.max_cascade_depth
    );
    assert_eq!(
        analysis.planning.cascade_depth_max,
        replay.max_cascade_depth
    );
}

#[test]
fn every_winning_route_must_revisit_start_to_return_to_exit() {
    let board = Board::parse(">@s").unwrap();
    let proof = prove_required_backtracking(&board, 1, 100_000);
    assert_eq!(proof, BacktrackProof::ProvenMin(1));
    let mut options = AnalysisOptions::default();
    options.backtracking_limit = Some(100_000);
    let analysis = analyze_board(&board, 1, Some(Tile::Sapphire), &options);
    assert!(matches!(analysis.root_status, RootStatus::Win(_)));
    let replay = replay_route(
        &board,
        1,
        analysis.canonical_route.as_deref().unwrap(),
        true,
    )
    .unwrap();
    assert!(replay.won);
    assert!(replay.revisit_steps >= 1);
    assert_eq!(analysis.required_backtracking, BacktrackProof::ProvenMin(1));
}

#[test]
fn immediate_mistake_and_bounded_losing_tails() {
    let board = Board::parse("@s>\nd##").unwrap();
    let a = analyze_board(&board, 1, None, &AnalysisOptions::default());
    assert_eq!(a.planning.root_false_routes, 1);
    assert_eq!(a.planning.root_trap_witness.unwrap().extra_cuts, 0);
    let b = Board::parse("@ddds>\ndddddd").unwrap();
    let options = AnalysisOptions {
        analysis_limit: 4,
        ..Default::default()
    };
    let a = analyze_board(&b, 3, None, &options);
    assert!(matches!(a.root_status, RootStatus::Unknown));
    assert_eq!(a.analysis_pairs, 4);
    assert!(a.planning.root_trap_witness.is_none());
}

#[test]
fn recovery_report_is_exposed_alongside_planning_metrics_without_changing_them() {
    use coreward_puzzles::analysis::{
        analyze_board_with_recovery, analyze_recoveries, RecoveryOptions, RecoveryStatus,
    };

    let board = Board::parse("@r>\n.##\nd##").unwrap();
    let (analysis, recovery) = analyze_board_with_recovery(
        &board,
        2,
        Some(Tile::Ruby),
        &AnalysisOptions::default(),
        RecoveryOptions::default(),
    )
    .unwrap();
    // Existing planning metrics still describe the same canonical analysis.
    assert!(matches!(analysis.root_status, RootStatus::Win(_)));
    assert_eq!(analysis.minimum, recovery.minimum);
    assert_eq!(analysis.canonical_route, recovery.canonical_route);
    let replay = replay_route(
        &board,
        2,
        analysis.canonical_route.as_deref().unwrap(),
        true,
    )
    .unwrap();
    assert!(replay.won);
    assert_eq!(replay.spent, 1);

    // The bounded recovery adapter reports a recoverable one-energy detour.
    assert_eq!(recovery.budget, 2);
    assert_eq!(recovery.minimum, Some(1));
    assert_eq!(recovery.status, RecoveryStatus::Complete);
    assert_eq!(recovery.recoveries.len(), 1);
    let again = analyze_recoveries(&board, 2, RecoveryOptions::default().state_limit).unwrap();
    assert_eq!(again, recovery);
    let replay = replay_route(&board, 2, &recovery.recoveries[0].route, true).unwrap();
    assert!(replay.won);
    assert_eq!(replay.spent, 2);
}

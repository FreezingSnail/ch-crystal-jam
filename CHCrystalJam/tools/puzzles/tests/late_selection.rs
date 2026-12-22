//! Tests for deterministic late-game selection using proven minimum,
//! strategy, recovery, chain and difficulty evidence.

use coreward_puzzles::campaign::{
    generate_attempt, generate_attempts, CampaignCandidate, CampaignSpec, ChainEvidence,
};
use coreward_puzzles::campaign_select::{
    qualify_board, qualify_candidate, select_late_campaign, select_late_campaign_slots,
    LateSelectionError, LateSelectionOptions, QualifiedBoard, SelectionRejectionReason,
};
use coreward_puzzles::policy::{evaluate_policy, PolicyInput};
use coreward_puzzles::rules::{preview_strike, replay_route, Board, Dir, State, Tile, TraceAction};
use coreward_puzzles::{Gem, SelectionMode};

const SEED: u32 = 0x5EED_1234;

fn parse(text: &str) -> Board {
    Board::parse(text).expect("board parses")
}

fn policy(
    level: u32,
    width: u32,
    height: u32,
    spare: u32,
    mode: SelectionMode,
) -> coreward_puzzles::CampaignPolicy {
    evaluate_policy(&PolicyInput::new(level, width, height, spare, mode)).expect("policy")
}

fn spec(level: u32, width: u32, height: u32, spare: u32, mode: SelectionMode) -> CampaignSpec {
    CampaignSpec::new(level, width, height, spare, mode)
}

fn replay_witnesses(board: &Board, qualified: &QualifiedBoard) {
    let budget = qualified.budget;
    let mut routes: Vec<(&str, u16)> = Vec::new();
    routes.push((
        &qualified.strategy.primary.route,
        qualified.strategy.primary.spend,
    ));
    for alternative in &qualified.strategy.alternatives {
        routes.push((&alternative.route, alternative.spend));
    }
    for example in &qualified.recovery.examples {
        routes.push((&example.route, example.total_spend));
    }
    assert!(!qualified.strategy.primary.route.is_empty());
    for (route, expected_spend) in routes {
        let replay = replay_route(board, budget, route, true).expect("witness replays");
        assert!(replay.won, "witness must win: {route}");
        assert_eq!(
            replay.spent, expected_spend,
            "witness spend matches: {route}"
        );
        assert!(replay.spent <= budget);
    }
    assert_eq!(
        qualified.strategy.primary.spend, qualified.minimum,
        "primary witness is optimal"
    );
    assert!(qualified.strategy.primary.optimal);
}

fn verify_chain_test(board: &Board, route: &str, evidence: &ChainEvidence) {
    let replay = replay_route(board, u16::MAX, route, true).expect("route replay");
    assert!(replay.won, "route must win");
    let step = &replay.trace[evidence.route_step];
    assert_eq!(step.action, TraceAction::Cut);
    assert_eq!(step.to, evidence.trigger_cell);
    assert!(step.cleared_new.get(evidence.featured_cell));
    assert_ne!(evidence.trigger_tile, evidence.featured_tile);
    assert_eq!(
        board.tile(evidence.trigger_cell),
        Some(evidence.trigger_tile)
    );
    assert_eq!(
        board.tile(evidence.featured_cell),
        Some(evidence.featured_tile)
    );
    assert!(evidence.featured_tile.is_crystal());
    assert!(evidence.trigger_tile.is_crystal());
    assert!(matches!(
        evidence.featured_tile,
        Tile::Topaz | Tile::Quartz | Tile::Aquamarine
    ));

    let prefix = &route[..evidence.route_step];
    let pre = replay_route(board, u16::MAX, prefix, false)
        .expect("prefix replay")
        .state;
    let linked = preview_strike(board, &pre, evidence.trigger_dir).expect("linked preview");
    assert_eq!(linked.origin, evidence.trigger_cell);
    assert_eq!(linked.cost, evidence.linked_cost);
    assert_eq!(linked.hit_count, evidence.linked_hits);
    assert_eq!(linked.cascade_depth, evidence.cascade_depth);
    assert!(linked.affected.get(evidence.featured_cell));
    assert_eq!(step.cost, evidence.linked_cost);
    assert_eq!(step.cleared_new, linked.affected);
    assert!(evidence.cascade_depth >= 1);

    let direct_state = State {
        pos: evidence.direct_from,
        ..pre
    };
    let direct = preview_strike(board, &direct_state, evidence.direct_dir).expect("direct preview");
    assert_eq!(direct.origin, evidence.featured_cell);
    assert_eq!(direct.cost, evidence.direct_cost);
    assert_eq!(direct.hit_count, evidence.direct_hits);
    if evidence.linked_cost < evidence.direct_cost {
        assert_eq!(
            evidence.cost_saved,
            Some(evidence.direct_cost - evidence.linked_cost)
        );
    } else {
        assert_eq!(evidence.cost_saved, None);
    }
}

fn verify_qualified(qualified: &QualifiedBoard) {
    let board = qualified.board().expect("accepted board parses");
    assert_eq!(board.width, qualified.width);
    assert_eq!(board.height, qualified.height);
    assert_eq!(qualified.rows, board.rows());
    assert_eq!(qualified.difficulty, qualified.band.difficulty_name());
    assert!(qualified.budget <= 254);
    assert_eq!(qualified.budget, qualified.minimum + qualified.spare as u16);
    assert!(qualified.budget >= qualified.minimum);
    assert_eq!(qualified.difficulty_metrics.minimum, qualified.minimum);
    assert_eq!(qualified.difficulty_metrics.budget, qualified.budget);
    assert_eq!(
        qualified.difficulty_metrics.optimal_plans,
        qualified.strategy.optimal_plans
    );
    assert_eq!(
        qualified.difficulty_metrics.within_budget_plans,
        qualified.strategy.within_budget_plans
    );
    assert_eq!(
        qualified.opening_metrics.winning_openings,
        qualified.strategy.winning_openings
    );
    assert_eq!(
        qualified.opening_metrics.optimal_openings,
        qualified.strategy.optimal_openings
    );
    assert!(qualified.strategy.status == coreward_puzzles::analysis::StrategyStatus::Complete);
    assert!(qualified.recovery.complete);
    assert!(matches!(
        qualified.recovery.status,
        coreward_puzzles::analysis::RecoveryStatus::Complete
    ));
    assert!(qualified.criteria.labels().len() >= 1);
    replay_witnesses(&board, qualified);

    match qualified.band {
        coreward_puzzles::CampaignBand::Expert => {
            assert!(qualified.new_gem.is_none());
            for special in ['t', 'q', 'w'] {
                assert!(!qualified.rows_text().contains(special));
            }
        }
        _ => {
            let evidence = qualified.new_gem.expect("late band new-gem evidence");
            let chain_route = qualified
                .candidate
                .as_ref()
                .map(|candidate| candidate.planned_route.as_str())
                .unwrap_or(qualified.strategy.primary.route.as_str());
            verify_chain_test(&board, chain_route, &evidence.chain);
            assert_eq!(evidence.featured, evidence.chain.featured_tile_symbol_gem());
            let expected = match qualified.band {
                coreward_puzzles::CampaignBand::SuperExpertTopaz => Tile::Topaz,
                coreward_puzzles::CampaignBand::SuperExpertRoseQuartz => Tile::Quartz,
                coreward_puzzles::CampaignBand::SuperExpertAquamarine => Tile::Aquamarine,
                coreward_puzzles::CampaignBand::Master => evidence.featured_tile,
                _ => unreachable!(),
            };
            assert_eq!(evidence.featured_tile, expected);
            assert!(qualified.gems_used.contains(evidence.featured));
            assert!(qualified
                .rows_text()
                .contains(evidence.featured_tile.symbol()));
        }
    }
    if let Some(candidate) = &qualified.candidate {
        assert_eq!(candidate.rows, qualified.rows);
        assert_eq!(candidate.minimum, qualified.minimum);
        assert_eq!(candidate.budget, qualified.budget);
        assert_eq!(qualified.seed, Some(candidate.seed));
        assert_eq!(qualified.attempt, Some(candidate.attempt));
    }
}

trait FeaturedGemHelper {
    fn featured_tile_symbol_gem(&self) -> Gem;
}

impl FeaturedGemHelper for ChainEvidence {
    fn featured_tile_symbol_gem(&self) -> Gem {
        Gem::from_symbol(self.featured_tile.symbol()).expect("featured gem")
    }
}

// ---------------------------------------------------------------------------
// Small-board qualification criteria.
// ---------------------------------------------------------------------------

const MULTIPLE_OPENINGS: &str = "s@s.>";
const FOUR_CRYSTALS: &str = "#s#\ns@s\n#s>";
const ALTERNATE_AT_B: &str = "@s>\nd##";
const DIRECT_SPECIAL: &str = "#######\n#@rt.>#\n#.....#\n#######";
const MISLEADING_SPARE: &str = "@s>";

#[test]
fn multiple_optimal_plans_qualify_standard_by_multiple_strategies() {
    let board = parse(FOUR_CRYSTALS);
    let p = policy(43, 3, 3, 1, SelectionMode::Standard);
    let qualified = qualify_board(&board, &p, &LateSelectionOptions::default()).expect("qualifies");
    assert_eq!(qualified.minimum, 4);
    assert_eq!(qualified.budget, 5);
    assert!(qualified.strategy.optimal_plans >= 2);
    assert!(qualified.strategy.within_budget_plans >= 2);
    assert!(qualified.criteria.multiple_strategies);
    assert!(qualified.strategy.alternatives.len() >= 1);
    verify_qualified(&qualified);

    let board = parse(MULTIPLE_OPENINGS);
    let p = policy(43, 5, 1, 1, SelectionMode::Standard);
    let qualified = qualify_board(&board, &p, &LateSelectionOptions::default()).expect("qualifies");
    assert!(qualified.strategy.optimal_plans >= 2);
    assert!(qualified.strategy.winning_openings >= 2);
    assert!(qualified.criteria.multiple_strategies);
    verify_qualified(&qualified);
}

#[test]
fn alternate_path_using_spare_qualifies_with_unique_optimum() {
    let board = parse(ALTERNATE_AT_B);
    // M=1 by cutting only the sapphire; at B=M+1 an optional dirt cut yields
    // a second distinct winning strategy.
    let p = policy(43, 3, 2, 1, SelectionMode::Standard);
    let qualified = qualify_board(&board, &p, &LateSelectionOptions::default()).expect("qualifies");
    assert_eq!(qualified.minimum, 1);
    assert_eq!(qualified.budget, 2);
    assert_eq!(qualified.strategy.optimal_plans, 1);
    assert!(qualified.strategy.within_budget_plans >= 2);
    assert!(qualified.criteria.multiple_strategies);
    assert!(!qualified.criteria.tight_exact);
    verify_qualified(&qualified);
}

#[test]
fn unique_optimum_with_proven_recovery_qualifies_by_recovery_and_chain() {
    let board = parse(DIRECT_SPECIAL);
    // Topaz band: Ruby relay clears Topaz at M=1; directly cutting the cost-2
    // Topaz is a proven one-energy recovery at B=2 and does not create a second
    // distinct canonical strategy.
    let p = policy(50, 7, 4, 1, SelectionMode::Standard);
    let options = LateSelectionOptions {
        include_difficulty_analysis: true,
        ..LateSelectionOptions::default()
    };
    let qualified = qualify_board(&board, &p, &options).expect("qualifies");
    assert_eq!(qualified.minimum, 1);
    assert_eq!(qualified.budget, 2);
    assert_eq!(qualified.strategy.optimal_plans, 1);
    assert_eq!(qualified.strategy.within_budget_plans, 1);
    assert!(qualified.recovery.examples.len() >= 1);
    assert!(qualified.criteria.proven_recovery);
    assert!(!qualified.criteria.multiple_strategies);
    let new_gem = qualified.new_gem.expect("Topaz chain evidence");
    assert_eq!(new_gem.featured_tile, Tile::Topaz);
    assert_eq!(new_gem.trigger_tile, Tile::Ruby);
    assert_eq!(new_gem.cost_saved, Some(1));
    assert!(
        qualified.difficulty_metrics.analysis.status
            != coreward_puzzles::campaign_select::AnalysisStatus::NotRun
    );
    verify_qualified(&qualified);

    // Strict profile accepts the same proven recovery.
    let strict = policy(50, 7, 4, 1, SelectionMode::Strict);
    let qualified = qualify_board(&board, &strict, &options).expect("strict qualifies");
    assert!(qualified.criteria.strict_recovery);
    assert!(qualified.criteria.proven_recovery);
    assert_eq!(
        qualified.criteria.labels().contains(&"strict-recovery"),
        true
    );
    verify_qualified(&qualified);
}

#[test]
fn misleading_spare_with_no_qualifying_outcome_is_rejected() {
    let board = parse(MISLEADING_SPARE);
    let p = policy(43, 3, 1, 1, SelectionMode::Standard);
    let err = qualify_board(&board, &p, &LateSelectionOptions::default())
        .expect_err("must reject misleading spare");
    assert_eq!(err.reason, SelectionRejectionReason::Unqualified);
    assert!(err.detail.contains("within_budget=1"));
    assert!(err.detail.contains("recoveries=0"));

    let strict = policy(43, 3, 1, 1, SelectionMode::Strict);
    let err = qualify_board(&board, &strict, &LateSelectionOptions::default())
        .expect_err("strict requires recovery");
    assert_eq!(err.reason, SelectionRejectionReason::Unqualified);
}

#[test]
fn deliberate_tight_master_is_accepted_only_with_complete_proof() {
    let board = parse(DIRECT_SPECIAL);
    let p = policy(80, 7, 4, 0, SelectionMode::Tight);
    let qualified = qualify_board(&board, &p, &LateSelectionOptions::default())
        .expect("tight Master qualifies");
    assert_eq!(qualified.minimum, 1);
    assert_eq!(qualified.budget, 1);
    assert_eq!(qualified.budget, qualified.minimum);
    assert!(qualified.criteria.tight_exact);
    assert_eq!(qualified.strategy.optimal_plans, 1);
    assert_eq!(qualified.recovery.examples.len(), 0);
    assert!(qualified.recovery.complete);
    let new_gem = qualified.new_gem.expect("Master chain evidence");
    assert!(matches!(
        new_gem.featured_tile,
        Tile::Topaz | Tile::Quartz | Tile::Aquamarine
    ));
    verify_qualified(&qualified);

    // A tight board with no optimal plan under B=M cannot occur after a
    // successful proof; an impossible/mismatched policy still rejects early.
    let err = evaluate_policy(&PolicyInput::new(50, 7, 4, 0, SelectionMode::Tight))
        .expect_err("tight not allowed in Topaz band");
    assert!(matches!(
        err,
        coreward_puzzles::PolicyError::TightNotAllowed { level: 50 }
    ));
}

#[test]
fn capped_proofs_and_incomplete_strategy_or_recovery_are_rejected() {
    let board = parse(DIRECT_SPECIAL);
    let p = policy(50, 7, 4, 1, SelectionMode::Standard);

    let mut options = LateSelectionOptions::default();
    options.proof_limit = 0;
    let err = qualify_board(&board, &p, &options).expect_err("capped minimum proof");
    assert_eq!(err.reason, SelectionRejectionReason::ProofLimit);

    let mut options = LateSelectionOptions::default();
    options.strategy_limit = 0;
    let err = qualify_board(&board, &p, &options).expect_err("capped strategy proof");
    assert_eq!(err.reason, SelectionRejectionReason::StrategyLimit);

    let mut options = LateSelectionOptions::default();
    options.recovery_limit = 0;
    let err = qualify_board(&board, &p, &options).expect_err("capped recovery proof");
    assert_eq!(err.reason, SelectionRejectionReason::RecoveryLimit);

    // A tight board accepts complete proof but a capped strategy proof still
    // rejects; caps are never treated as proof.
    let tight = policy(80, 7, 4, 0, SelectionMode::Tight);
    let mut options = LateSelectionOptions::default();
    options.strategy_limit = 1;
    let err = qualify_board(&board, &tight, &options).expect_err("tight capped strategy");
    assert_eq!(err.reason, SelectionRejectionReason::StrategyLimit);
}

#[test]
fn expert_rejects_specials_and_missing_chain_is_explicit() {
    let board = parse(DIRECT_SPECIAL);
    let expert = policy(49, 7, 4, 1, SelectionMode::Standard);
    let err = qualify_board(&board, &expert, &LateSelectionOptions::default())
        .expect_err("Expert has no specials");
    assert_eq!(err.reason, SelectionRejectionReason::ExpertSpecialPresent);

    let no_chain_board = parse("@s>");
    let topaz_plain = policy(50, 3, 1, 1, SelectionMode::Standard);
    let err = qualify_board(
        &no_chain_board,
        &topaz_plain,
        &LateSelectionOptions::default(),
    )
    .expect_err("missing Topaz special");
    assert_eq!(err.reason, SelectionRejectionReason::MissingBandSpecial);
}

// ---------------------------------------------------------------------------
// Candidate staleness / mismatch rejection.
// ---------------------------------------------------------------------------

#[test]
fn candidate_stale_proof_budget_and_chain_are_rejected() {
    let base_spec = spec(50, 12, 10, 1, SelectionMode::Standard);
    let raw = generate_attempt(&base_spec, SEED, 0).expect("raw candidate");
    let p = policy(50, 12, 10, 1, SelectionMode::Standard);

    let mut stale = raw.clone();
    stale.minimum += 1;
    let err =
        qualify_candidate(&stale, &p, &LateSelectionOptions::default()).expect_err("stale minimum");
    assert_eq!(err.reason, SelectionRejectionReason::ProofMismatch);

    let mut mismatched = raw.clone();
    mismatched.budget += 1;
    let err = qualify_candidate(&mismatched, &p, &LateSelectionOptions::default())
        .expect_err("budget mismatch");
    assert_eq!(err.reason, SelectionRejectionReason::BudgetMismatch);

    let mut capped = raw.clone();
    capped.proof_status = coreward_puzzles::CampaignProofStatus::SearchLimit;
    let err = qualify_candidate(&capped, &p, &LateSelectionOptions::default())
        .expect_err("candidate status");
    assert_eq!(err.reason, SelectionRejectionReason::CandidateProofStatus);

    let mut capped_states = raw.clone();
    capped_states.proof_states = capped_states.proof_state_cap + 1;
    let err = qualify_candidate(&capped_states, &p, &LateSelectionOptions::default())
        .expect_err("candidate states over cap");
    assert_eq!(err.reason, SelectionRejectionReason::CandidateProofStatus);

    let selected = select_late_campaign(&base_spec, SEED, 1, 1, &LateSelectionOptions::default())
        .expect("adapted selection");
    let adapted_candidate = selected.accepted.candidate.clone().expect("candidate");
    let mut no_chain = adapted_candidate.clone();
    no_chain.chain_evidence = None;
    let err = qualify_candidate(&no_chain, &p, &LateSelectionOptions::default())
        .expect_err("missing candidate chain evidence");
    assert_eq!(err.reason, SelectionRejectionReason::ChainMissing);

    let mut bad_level = adapted_candidate.clone();
    bad_level.level = 60;
    let err = qualify_candidate(&bad_level, &p, &LateSelectionOptions::default())
        .expect_err("candidate metadata mismatch");
    assert_eq!(err.reason, SelectionRejectionReason::CandidateMismatch);
}

// ---------------------------------------------------------------------------
// Integration with deterministic campaign generation.
// ---------------------------------------------------------------------------

#[test]
fn fixed_seed_selects_late_candidates_across_bands_and_profiles() {
    let samples: &[(u32, u32, u32, u32, SelectionMode, Option<Tile>, u32)] = &[
        (49, 10, 8, 1, SelectionMode::Standard, None, 0),
        (50, 12, 10, 1, SelectionMode::Standard, Some(Tile::Topaz), 0),
        (
            60,
            14,
            10,
            1,
            SelectionMode::Standard,
            Some(Tile::Quartz),
            0,
        ),
        (
            70,
            14,
            12,
            1,
            SelectionMode::Standard,
            Some(Tile::Aquamarine),
            0,
        ),
        (
            80,
            16,
            12,
            1,
            SelectionMode::Standard,
            Some(Tile::Aquamarine),
            0,
        ),
        (50, 12, 10, 1, SelectionMode::Strict, Some(Tile::Topaz), 0),
        (80, 12, 10, 0, SelectionMode::Tight, Some(Tile::Topaz), 0),
        (49, 10, 8, 0, SelectionMode::Tight, None, 0),
    ];
    let options = LateSelectionOptions {
        include_difficulty_analysis: true,
        ..LateSelectionOptions::default()
    };
    for &(level, width, height, spare, mode, expected_special, _) in samples {
        let s = spec(level, width, height, spare, mode);
        let result = select_late_campaign(&s, SEED, 2, 2, &options)
            .unwrap_or_else(|err| panic!("level {level} mode {mode:?}: {err}"));
        let accepted = &result.accepted;
        assert_eq!(accepted.level, level);
        assert_eq!(accepted.mode, mode);
        assert_eq!(accepted.spare, spare);
        assert_eq!(
            (accepted.width, accepted.height),
            (width as u16, height as u16)
        );
        assert_eq!(result.seed, SEED);
        assert_eq!(accepted.seed, Some(SEED));
        assert_eq!(
            accepted.attempt,
            Some(result.attempts.last().unwrap().attempt)
        );
        assert!(result.attempts.last().unwrap().accepted);
        match expected_special {
            Some(tile) => {
                let new_gem = accepted.new_gem.expect("new-gem evidence");
                assert!(matches!(
                    new_gem.featured_tile,
                    Tile::Topaz | Tile::Quartz | Tile::Aquamarine
                ));
                if level < 80 {
                    assert_eq!(new_gem.featured_tile, tile);
                }
                assert!(accepted
                    .rows_text()
                    .contains(new_gem.featured_tile.symbol()));
            }
            None => {
                assert!(accepted.new_gem.is_none());
                for special in ['t', 'q', 'w'] {
                    assert!(!accepted.rows_text().contains(special));
                }
            }
        }
        if mode == SelectionMode::Tight {
            assert_eq!(accepted.budget, accepted.minimum);
            assert!(accepted.criteria.tight_exact);
            assert!(accepted.adaptation.is_none());
        } else {
            assert!(accepted.adaptation.is_some());
            assert!(accepted.budget > accepted.minimum);
        }
        assert!(
            accepted.difficulty_metrics.analysis.status
                != coreward_puzzles::campaign_select::AnalysisStatus::NotRun
        );
        verify_qualified(accepted);
    }
}

#[test]
fn selection_is_identical_across_worker_counts_and_repeated_calls() {
    let s = spec(50, 12, 10, 1, SelectionMode::Standard);
    let options = LateSelectionOptions::default();
    let serial = select_late_campaign(&s, SEED, 3, 1, &options).expect("serial");
    let parallel4 = select_late_campaign(&s, SEED, 3, 4, &options).expect("workers 4");
    let parallel16 = select_late_campaign(&s, SEED, 3, 16, &options).expect("workers 16");
    let clamped = select_late_campaign(&s, SEED, 3, 0, &options).expect("clamped");
    let repeated = select_late_campaign(&s, SEED, 3, 1, &options).expect("repeat");
    assert_eq!(serial, parallel4);
    assert_eq!(serial, parallel16);
    assert_eq!(serial, clamped);
    assert_eq!(serial, repeated);
    assert_eq!(serial.attempts_used, 1);
    assert_eq!(serial.accepted.attempt, Some(0));

    // Restrict to attempts that actually exercise worker ordering parity.
    let report_serial = generate_attempts(&s, SEED, 3, 1).expect("serial report");
    let report_parallel = generate_attempts(&s, SEED, 3, 4).expect("parallel report");
    assert_eq!(report_serial, report_parallel);
}

#[test]
fn duplicate_emitted_layouts_are_rejected_deterministically() {
    let s = spec(50, 8, 8, 1, SelectionMode::Standard);
    let options = LateSelectionOptions::default();
    let err = select_late_campaign_slots(&[s.clone(), s.clone()], SEED, 1, 2, &options)
        .expect_err("second slot duplicates the first accepted layout");
    match err {
        LateSelectionError::Exhausted {
            slot_index,
            selection_rejections,
            attempts_evaluated,
            construction_rejections,
            ..
        } => {
            assert_eq!(slot_index, Some(1));
            assert_eq!(
                selection_rejections
                    .get(&SelectionRejectionReason::Duplicate)
                    .copied()
                    .unwrap_or(0),
                1
            );
            assert!(construction_rejections.is_empty());
            assert_eq!(attempts_evaluated.len(), 1);
            assert_eq!(
                attempts_evaluated[0].selection_reason,
                Some(SelectionRejectionReason::Duplicate)
            );
        }
        other => panic!("expected exhaustion, got {other:?}"),
    }
}

#[test]
fn exhaustion_returns_explicit_counts_without_fallback() {
    let s = spec(50, 12, 10, 1, SelectionMode::Standard);
    let options = LateSelectionOptions {
        allow_recipe_adaptation: false,
        ..LateSelectionOptions::default()
    };
    let err =
        select_late_campaign(&s, SEED, 1, 2, &options).expect_err("raw candidate unqualified");
    match err {
        LateSelectionError::Exhausted {
            slot_index,
            policy,
            seed,
            attempts,
            construction_rejections,
            selection_rejections,
            attempts_evaluated,
            ..
        } => {
            assert_eq!(slot_index, None);
            assert_eq!(policy.level, 50);
            assert_eq!(seed, SEED);
            assert_eq!(attempts, 1);
            assert!(construction_rejections.is_empty());
            assert_eq!(
                selection_rejections
                    .get(&SelectionRejectionReason::Unqualified)
                    .copied()
                    .unwrap_or(0),
                1
            );
            assert_eq!(attempts_evaluated.len(), 1);
            assert!(!attempts_evaluated[0].accepted);
            assert_eq!(
                attempts_evaluated[0].selection_reason,
                Some(SelectionRejectionReason::Unqualified)
            );
        }
        other => panic!("expected exhaustion, got {other:?}"),
    }

    // Zero attempts also exhausts explicitly with empty counts.
    let err = select_late_campaign(&s, SEED, 0, 1, &LateSelectionOptions::default())
        .expect_err("zero attempts");
    assert!(matches!(
        err,
        LateSelectionError::Exhausted {
            attempts: 0,
            ref construction_rejections,
            ref selection_rejections,
            ..
        } if construction_rejections.is_empty() && selection_rejections.is_empty()
    ));

    // Adaptation disabled by a zero trial bound fails explicitly.
    let options = LateSelectionOptions {
        max_adaptation_trials: 0,
        ..LateSelectionOptions::default()
    };
    let err = select_late_campaign(&s, SEED, 1, 1, &options).expect_err("zero adaptation trials");
    match err {
        LateSelectionError::Exhausted {
            selection_rejections,
            ..
        } => {
            assert_eq!(
                selection_rejections
                    .get(&SelectionRejectionReason::AdaptationFailed)
                    .copied()
                    .unwrap_or(0),
                1
            );
        }
        other => panic!("expected exhaustion, got {other:?}"),
    }

    // Invalid specs fail before generation.
    let bad = CampaignSpec::new(10, 12, 10, 1, SelectionMode::Standard);
    let err = select_late_campaign(&bad, SEED, 1, 1, &LateSelectionOptions::default())
        .expect_err("legacy level rejected");
    assert!(matches!(err, LateSelectionError::InvalidSpec { .. }));
}

#[test]
fn raw_campaign_candidates_remain_unchanged_and_misleading_spare_rejects() {
    let s = spec(50, 12, 10, 1, SelectionMode::Standard);
    let raw = generate_attempt(&s, SEED, 0).expect("raw");
    // Legacy campaign generation output is untouched.
    let report = generate_attempts(&s, SEED, 1, 1).expect("report");
    assert_eq!(report.candidates[0], raw);
    let p = policy(50, 12, 10, 1, SelectionMode::Standard);
    let err = qualify_candidate(&raw, &p, &LateSelectionOptions::default())
        .expect_err("raw linear candidate has misleading spare");
    assert_eq!(err.reason, SelectionRejectionReason::Unqualified);
}

#[test]
fn accepted_candidate_metadata_is_complete_for_manifest_consumers() {
    let s = spec(60, 14, 10, 1, SelectionMode::Standard);
    let result =
        select_late_campaign(&s, SEED, 1, 1, &LateSelectionOptions::default()).expect("selection");
    let q = &result.accepted;
    assert_eq!(q.rows.len(), 10);
    assert!(q.rows.iter().all(|row| row.chars().count() == 14));
    assert!(q.strategy.primary.route.len() >= 1);
    assert!(q.strategy.alternatives.len() <= 3);
    assert!(q.strategy.routes().len() <= 4);
    assert!(q.recovery.examples.len() >= 1);
    assert!(q.proof.limit == coreward_puzzles::campaign_select::DEFAULT_LATE_PROOF_LIMIT);
    assert!(q.proof.planned_route_verified);
    assert!(q.digest != 0);
    assert_eq!(q.digest, coreward_puzzles::fnv1a64(&q.canonical_key));
    assert_eq!(
        q.canonical_key,
        coreward_puzzles::canonical_board_key(&q.board().unwrap())
    );
    assert_eq!(q.level, 60);
    assert_eq!(
        q.band,
        coreward_puzzles::CampaignBand::SuperExpertRoseQuartz
    );
    assert_eq!(q.difficulty, "Super Expert");
    assert_eq!(
        q.recipe_version,
        coreward_puzzles::campaign_select::LATE_SELECTION_RECIPE_VERSION
    );
    assert!(q.candidate.is_some());
    assert!(q.difficulty_metrics.strategy_band.is_some());
    assert_eq!(q.recovery.recovery_count, q.recovery.examples.len());
    assert_eq!(q.recovery.decisions_checked >= 1, true);
}

// Suppress unused-import warning for helpers used by some test builds.
#[allow(dead_code)]
fn _unused_candidate_helper(candidate: &CampaignCandidate) -> Vec<u8> {
    coreward_puzzles::canonical_board_key(&candidate.board().unwrap())
}

#[allow(dead_code)]
fn _unused_dir_order() -> [Dir; 4] {
    Dir::ALL
}

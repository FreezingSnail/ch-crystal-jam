//! Deterministic late-game campaign sample, chain, proof, validation and
//! worker-parity tests for the opt-in late-game campaign recipe.

use std::collections::BTreeSet;
use std::path::PathBuf;

use coreward_puzzles::campaign::{
    campaign_attempt_seed, generate_attempt, generate_attempts, validate_campaign_spec,
    CampaignCandidate, CampaignError, CampaignProofStatus, CampaignSpec, ChainEvidence,
    ConstructionFailure, ConstructionReason, CAMPAIGN_SEARCH_CAP, MAX_CAMPAIGN_WORKERS,
};
use coreward_puzzles::{
    preview_strike, replay_route, Board, CampaignBand, PolicyError, SelectionMode, State, Tile,
    TraceAction,
};

const SEED: u32 = 0x5EED_1234;

fn spec(level: u32, width: u32, height: u32) -> CampaignSpec {
    let (spare, mode) = if (50..=79).contains(&level) {
        (1, SelectionMode::Standard)
    } else {
        (1, SelectionMode::Standard)
    };
    CampaignSpec::new(level, width, height, spare, mode)
}

fn crystal_counts(board: &Board) -> BTreeSet<char> {
    board
        .tiles
        .iter()
        .filter(|tile| tile.is_crystal())
        .map(|tile| tile.symbol())
        .collect()
}

fn verify_chain(board: &Board, route: &str, evidence: &ChainEvidence) {
    let replay = replay_route(board, u16::MAX, route, true).expect("route replay");
    assert!(replay.won, "route must win");
    let step = &replay.trace[evidence.route_step];
    assert_eq!(step.action, TraceAction::Cut);
    assert_eq!(step.to, evidence.trigger_cell);
    assert!(step.cleared_new.get(evidence.featured_cell));
    assert_ne!(evidence.trigger_cell, evidence.featured_cell);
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

fn verify_candidate(candidate: &CampaignCandidate) {
    let board = candidate.board().expect("candidate board");
    assert_eq!(board.width, candidate.width);
    assert_eq!(board.height, candidate.height);
    assert_eq!(candidate.rows.len(), candidate.height as usize);
    assert!(candidate
        .rows
        .iter()
        .all(|row| row.chars().count() == candidate.width as usize));
    assert_eq!(candidate.difficulty, candidate.band.difficulty_name());
    assert_eq!(candidate.recipe_version, 1);
    assert_eq!(candidate.proof_status, CampaignProofStatus::ProvenMinimum);
    assert_eq!(candidate.proof_state_cap, CAMPAIGN_SEARCH_CAP);
    assert!(candidate.proof_states <= candidate.proof_state_cap);
    assert_eq!(candidate.proof_states, candidate.proof_insertions);
    assert_eq!(candidate.budget, candidate.minimum + candidate.spare as u16);
    assert!(candidate.budget <= 254);
    assert_eq!(candidate.planned_spend, candidate.minimum);
    assert!(candidate.planned_spend <= candidate.budget);

    let replay = replay_route(&board, candidate.budget, &candidate.planned_route, true)
        .expect("planned route replay");
    assert!(replay.won, "planned route wins at budget");
    assert_eq!(replay.spent, candidate.planned_spend);
    assert_eq!(replay.state.pos, board.exit);
    assert_eq!(replay.state.remaining_crystals(&board), 0);
    assert_eq!(
        replay.state.energy,
        candidate.budget - candidate.planned_spend
    );

    let present = crystal_counts(&board);
    let expected: BTreeSet<char> = candidate.gems_used.iter().map(|gem| gem.symbol()).collect();
    assert_eq!(present, expected, "exact requested gem set appears");
    assert!(!present.is_empty());

    match candidate.band {
        CampaignBand::Expert => {
            assert!(candidate.chain_evidence.is_none());
            for symbol in ['t', 'q', 'w'] {
                assert!(!present.contains(&symbol), "no {symbol} in Expert");
            }
        }
        _ => {
            let evidence = candidate
                .chain_evidence
                .as_ref()
                .expect("non-Expert candidate has chain evidence");
            verify_chain(&board, &candidate.planned_route, evidence);
            let featured_symbol = match candidate.band {
                CampaignBand::SuperExpertTopaz => 't',
                CampaignBand::SuperExpertRoseQuartz => 'q',
                CampaignBand::SuperExpertAquamarine => 'w',
                CampaignBand::Master => evidence.featured_tile.symbol(),
                CampaignBand::Expert | CampaignBand::Frozen => unreachable!(),
            };
            assert_eq!(evidence.featured_tile.symbol(), featured_symbol);
            assert_eq!(
                evidence.featured_tile.symbol(),
                match evidence.featured_tile {
                    Tile::Topaz => 't',
                    Tile::Quartz => 'q',
                    Tile::Aquamarine => 'w',
                    _ => panic!("featured must be a special"),
                }
            );
        }
    }
}

#[test]
fn fixed_seed_samples_cover_every_band_and_larger_fields() {
    // Level 50: Topaz plus originals, full ceiling 24x20.
    let c50 = generate_attempt(&spec(50, 24, 20), SEED, 0).expect("level 50 attempt");
    assert_eq!(c50.level, 50);
    assert_eq!(c50.band, CampaignBand::SuperExpertTopaz);
    assert_eq!(c50.gems_used.symbols(), vec!['s', 'r', 'g', 'a', 't']);
    assert!((c50.width, c50.height) == (24, 20));
    assert!(c50.chain_evidence.unwrap().featured_tile == Tile::Topaz);
    assert_eq!(c50.chain_evidence.unwrap().cost_saved, Some(1));
    verify_candidate(&c50);

    // Level 60: Rose Quartz plus earlier gems, full ceiling 26x22.
    let c60 = generate_attempt(&spec(60, 26, 22), SEED, 0).expect("level 60 attempt");
    assert_eq!(c60.level, 60);
    assert_eq!(c60.band, CampaignBand::SuperExpertRoseQuartz);
    assert_eq!(c60.gems_used.symbols(), vec!['s', 'r', 'g', 'a', 't', 'q']);
    assert!((c60.width, c60.height) == (26, 22));
    let e60 = c60.chain_evidence.unwrap();
    assert_eq!(e60.featured_tile, Tile::Quartz);
    assert_eq!(e60.cost_saved, Some(1));
    verify_candidate(&c60);

    // Level 70: Aquamarine plus earlier gems, full ceiling 28x24.
    let c70 = generate_attempt(&spec(70, 28, 24), SEED, 0).expect("level 70 attempt");
    assert_eq!(c70.level, 70);
    assert_eq!(c70.band, CampaignBand::SuperExpertAquamarine);
    assert_eq!(
        c70.gems_used.symbols(),
        vec!['s', 'r', 'g', 'a', 't', 'q', 'w']
    );
    assert!((c70.width, c70.height) == (28, 24));
    let e70 = c70.chain_evidence.unwrap();
    assert_eq!(e70.featured_tile, Tile::Aquamarine);
    assert_eq!(e70.cost_saved, Some(1));
    verify_candidate(&c70);

    // Level 80+: full seven-gem mix on a 30x30 field (900 cells).
    let c80 = generate_attempt(&spec(80, 30, 30), SEED, 0).expect("level 80 attempt");
    assert_eq!(c80.level, 80);
    assert_eq!(c80.band, CampaignBand::Master);
    assert_eq!(c80.difficulty, "Master");
    assert_eq!(
        c80.gems_used.symbols(),
        vec!['s', 'r', 'g', 'a', 't', 'q', 'w']
    );
    assert_eq!((c80.width, c80.height), (30, 30));
    assert_eq!(c80.width as u32 * c80.height as u32, 900);
    assert_eq!(c80.rows.len(), 30);
    assert!(c80.rows.iter().all(|row| row.chars().count() == 30));
    verify_candidate(&c80);

    // Level 49: Expert originals only, no t/q/w anywhere.
    let c49 = generate_attempt(&spec(49, 18, 16), SEED, 0).expect("level 49 attempt");
    assert_eq!(c49.band, CampaignBand::Expert);
    assert_eq!(c49.gems_used.symbols(), vec!['s', 'r', 'g', 'a']);
    assert!(c49.chain_evidence.is_none());
    assert_eq!((c49.width, c49.height), (18, 16));
    for symbol in ['t', 'q', 'w'] {
        assert!(!c49.rows_text().contains(symbol));
    }
    verify_candidate(&c49);
}

#[test]
fn smaller_layouts_are_valid_for_every_band() {
    let samples = [
        (49u32, 10u32, 8u32, CampaignBand::Expert),
        (50, 12, 10, CampaignBand::SuperExpertTopaz),
        (60, 14, 10, CampaignBand::SuperExpertRoseQuartz),
        (70, 14, 12, CampaignBand::SuperExpertAquamarine),
        (80, 16, 12, CampaignBand::Master),
    ];
    let mut layouts = BTreeSet::new();
    for (level, width, height, band) in samples {
        let candidate = generate_attempt(&spec(level, width, height), SEED + 7, 0)
            .unwrap_or_else(|err| panic!("level {level} ({width}x{height}): {err:?}"));
        assert_eq!(candidate.band, band);
        assert_eq!(
            (candidate.width, candidate.height),
            (width as u16, height as u16)
        );
        verify_candidate(&candidate);
        assert!(layouts.insert(candidate.rows_text()), "distinct layouts");
    }
}

#[test]
fn explicit_subsets_are_honored_exactly_including_chain_geometries() {
    let cases: &[(u32, u32, u32, &[char], Tile, u16)] = &[
        (50, 12, 10, &['t', 'r'], Tile::Topaz, 1),
        (60, 14, 10, &['q', 'a'], Tile::Quartz, 1),
        (70, 14, 12, &['w', 'q'], Tile::Aquamarine, 0),
        (70, 14, 12, &['w', 'a'], Tile::Aquamarine, 1),
        (80, 16, 12, &['w', 'q', 's'], Tile::Aquamarine, 1),
    ];
    for &(level, width, height, gems, featured, saved) in cases {
        let candidate =
            generate_attempt(&spec(level, width, height).with_gems(gems), 0xCAFE_BABE, 0)
                .unwrap_or_else(|err| panic!("level {level} gems {gems:?}: {err:?}"));
        assert_eq!(candidate.gems_used.symbols(), {
            let mut sorted = gems.to_vec();
            sorted.sort_by_key(|c| {
                ['s', 'r', 'g', 'a', 't', 'q', 'w']
                    .iter()
                    .position(|x| x == c)
                    .unwrap()
            });
            sorted
        });
        let evidence = candidate.chain_evidence.expect("explicit subset chain");
        assert_eq!(evidence.featured_tile, featured);
        assert_eq!(
            evidence.cost_saved,
            if saved > 0 { Some(saved) } else { None }
        );
        verify_candidate(&candidate);
    }
}

#[test]
fn default_schedule_varies_subsets_across_attempts() {
    let report = generate_attempts(&spec(60, 18, 14), SEED, 5, 2).expect("batch");
    assert_eq!(report.candidates.len(), 5);
    for candidate in &report.candidates {
        // Every attempt keeps q and at least one earlier gem.
        assert!(candidate
            .gems_used
            .contains(coreward_puzzles::Gem::RoseQuartz));
        assert!(candidate.gems_used.iter().any(|gem| gem.symbol() != 'q'));
        verify_candidate(candidate);
    }
    let subsets: BTreeSet<Vec<char>> = report
        .candidates
        .iter()
        .map(|candidate| candidate.gems_used.symbols())
        .collect();
    assert!(subsets.len() >= 2, "subsets vary across attempts");
    let with_topaz = report
        .candidates
        .iter()
        .filter(|candidate| candidate.gems_used.contains(coreward_puzzles::Gem::Topaz))
        .count();
    let without_topaz = report.candidates.len() - with_topaz;
    assert!(
        with_topaz > 0 && without_topaz > 0,
        "earlier special varies"
    );

    let master = generate_attempts(&spec(80, 20, 16), SEED, 8, 3).expect("master batch");
    assert_eq!(master.candidates.len(), 8);
    let master_subsets: BTreeSet<Vec<char>> = master
        .candidates
        .iter()
        .map(|candidate| candidate.gems_used.symbols())
        .collect();
    assert!(master_subsets.len() >= 4, "Master varies mixed specials");
    assert!(master
        .candidates
        .iter()
        .any(|candidate| candidate.gems_used.len() == 7));
    for candidate in &master.candidates {
        verify_candidate(candidate);
    }
}

#[test]
fn attempts_are_reproducible_and_worker_counts_match() {
    let sample = spec(70, 16, 14).with_gems(&['w', 't', 'q', 's', 'r']);

    let seed_a = campaign_attempt_seed(&sample, SEED, 0).expect("seed");
    let seed_b = campaign_attempt_seed(&sample, SEED, 0).expect("seed");
    assert_eq!(seed_a, seed_b);
    assert_ne!(seed_a, campaign_attempt_seed(&sample, SEED, 1).unwrap());
    assert_ne!(seed_a, campaign_attempt_seed(&sample, SEED + 1, 0).unwrap());

    let first = generate_attempt(&sample, SEED, 0).expect("attempt");
    let second = generate_attempt(&sample, SEED, 0).expect("attempt");
    assert_eq!(first, second, "same seed and attempt are byte-identical");
    assert_ne!(
        first,
        generate_attempt(&sample, SEED, 1).unwrap(),
        "distinct attempts produce distinct candidates"
    );

    let serial = generate_attempts(&sample, SEED, 5, 1).expect("serial report");
    let parallel = generate_attempts(&sample, SEED, 5, 4).expect("parallel report");
    let parallel16 =
        generate_attempts(&sample, SEED, 5, MAX_CAMPAIGN_WORKERS).expect("max worker report");
    let clamped_zero = generate_attempts(&sample, SEED, 5, 0).expect("clamped report");
    let clamped_over = generate_attempts(&sample, SEED, 5, 99).expect("clamped report");
    assert_eq!(serial, parallel);
    assert_eq!(serial, parallel16);
    assert_eq!(serial, clamped_zero);
    assert_eq!(serial, clamped_over);

    assert_eq!(serial.attempts_used, 5);
    for (index, outcome) in serial.attempts.iter().enumerate() {
        assert_eq!(outcome.attempt, index as u32);
        assert_eq!(
            outcome.outcome,
            generate_attempt(&sample, SEED, index as u32)
        );
    }
    let layouts: BTreeSet<String> = serial
        .candidates
        .iter()
        .map(|candidate| candidate.rows_text())
        .collect();
    assert_eq!(layouts.len(), serial.candidates.len());
    for candidate in &serial.candidates {
        verify_candidate(candidate);
    }
}

#[test]
fn invalid_specs_fail_before_any_generation() {
    let cases: Vec<(CampaignSpec, fn(&CampaignError) -> bool, &str)> = vec![
        (
            spec(0, 12, 10),
            |e| matches!(e, CampaignError::Policy(PolicyError::ZeroLevel)),
            "zero level",
        ),
        (
            spec(10, 12, 10),
            |e| matches!(e, CampaignError::LegacyLevel(10)),
            "legacy level",
        ),
        (
            spec(255, 12, 10),
            |e| matches!(e, CampaignError::Policy(PolicyError::LevelOverflow(255))),
            "level overflow",
        ),
        (
            spec(50, 25, 20),
            |e| {
                matches!(
                    e,
                    CampaignError::Policy(PolicyError::OversizedWidth { width: 25, .. })
                )
            },
            "oversized width",
        ),
        (
            spec(50, 24, 21),
            |e| {
                matches!(
                    e,
                    CampaignError::Policy(PolicyError::OversizedHeight { height: 21, .. })
                )
            },
            "oversized height",
        ),
        (
            spec(80, 30, 31),
            |e| matches!(e, CampaignError::Policy(PolicyError::AreaExceeded { .. })),
            "area exceeded",
        ),
        (
            spec(49, 12, 10).with_gems(&['t']),
            |e| {
                matches!(
                    e,
                    CampaignError::Policy(PolicyError::GemNotUnlocked { gem: 't', .. })
                )
            },
            "early special",
        ),
        (
            spec(50, 12, 10).with_gems(&['s', 'w']),
            |e| {
                matches!(
                    e,
                    CampaignError::Policy(PolicyError::GemNotUnlocked { gem: 'w', .. })
                )
            },
            "special not yet unlocked",
        ),
        (
            spec(50, 12, 10).with_gems(&['s', 's', 't']),
            |e| matches!(e, CampaignError::Policy(PolicyError::DuplicateGem('s'))),
            "duplicate gem",
        ),
        (
            spec(50, 12, 10).with_gems(&['s', 'x', 't']),
            |e| matches!(e, CampaignError::Policy(PolicyError::InvalidGem('x'))),
            "invalid gem",
        ),
        (
            spec(50, 12, 10).with_gems(&[]),
            |e| matches!(e, CampaignError::Policy(PolicyError::EmptyGemSubset)),
            "empty subset",
        ),
        (
            CampaignSpec::new(50, 12, 10, 0, SelectionMode::Standard),
            |e| {
                matches!(
                    e,
                    CampaignError::Policy(PolicyError::SpareNotAllowed { .. })
                )
            },
            "missing spare",
        ),
        (
            CampaignSpec::new(50, 12, 10, 2, SelectionMode::Standard),
            |e| {
                matches!(
                    e,
                    CampaignError::Policy(PolicyError::SpareNotAllowed { .. })
                )
            },
            "spare too large",
        ),
        (
            CampaignSpec::new(50, 12, 10, 0, SelectionMode::Tight),
            |e| {
                matches!(
                    e,
                    CampaignError::Policy(PolicyError::TightNotAllowed { .. })
                )
            },
            "tight not allowed in Super Expert",
        ),
        (
            CampaignSpec::new(50, 12, 10, 1, SelectionMode::Tight),
            |e| {
                matches!(
                    e,
                    CampaignError::Policy(PolicyError::ModeSpareMismatch { .. })
                )
            },
            "tight with spare",
        ),
        (
            spec(50, 12, 10).with_gems(&['s', 'r']),
            |e| matches!(e, CampaignError::MissingBandSpecial { level: 50, .. }),
            "missing topaz",
        ),
        (
            spec(60, 12, 10).with_gems(&['s', 't']),
            |e| matches!(e, CampaignError::MissingBandSpecial { level: 60, .. }),
            "missing rose quartz",
        ),
        (
            spec(70, 12, 10).with_gems(&['s', 'q']),
            |e| matches!(e, CampaignError::MissingBandSpecial { level: 70, .. }),
            "missing aquamarine",
        ),
        (
            spec(80, 12, 10).with_gems(&['s', 'r', 'g', 'a']),
            |e| matches!(e, CampaignError::MissingBandSpecial { level: 80, .. }),
            "missing master special",
        ),
        (
            spec(50, 12, 10).with_search_cap(0),
            |e| matches!(e, CampaignError::ZeroSearchCap),
            "zero search cap",
        ),
        (
            spec(43, 12, 10).with_gems(&['s', 't']),
            |e| matches!(e, CampaignError::Policy(PolicyError::GemNotUnlocked { .. })),
            "expert special",
        ),
    ];

    for (bad, expected, label) in cases {
        assert!(
            validate_campaign_spec(&bad).is_err(),
            "{label}: validation rejects"
        );
        let err = validate_campaign_spec(&bad).unwrap_err();
        assert!(expected(&err), "{label}: unexpected error {err:?}");
        assert!(campaign_attempt_seed(&bad, SEED, 0).is_err(), "{label}");
        let report = generate_attempts(&bad, SEED, 3, 4);
        assert!(report.is_err(), "{label}: batch fails before generation");
        assert!(matches!(report, Err(_)));
        let failure = generate_attempt(&bad, SEED, 0)
            .expect_err("single invalid spec fails before generation");
        assert_eq!(failure.reason, ConstructionReason::InvalidSpec);
        assert_eq!(failure.spec_error.as_ref(), Some(&err));
        assert_eq!(failure.proof_states, 0);
        assert_eq!(failure.planned_spend, None);
    }
}

#[test]
fn failed_construction_reasons_are_counted_and_exhaustion_is_side_effect_free() {
    let sentinel = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/campaign42.txt");
    let before = std::fs::read(&sentinel).expect("read sentinel fixture");

    // Valid policy/content spec, but a single gem cannot form a cross-type chain.
    let single_featured = spec(50, 12, 10).with_gems(&['t']);
    assert!(validate_campaign_spec(&single_featured).is_ok());
    let report = generate_attempts(&single_featured, SEED, 3, 2).expect("valid spec batch");
    assert!(
        report.candidates.is_empty(),
        "exhaustion yields no candidates"
    );
    assert_eq!(report.attempts_used, 3);
    assert_eq!(report.attempt_count, 3);
    assert_eq!(report.attempts.len(), 3);
    assert_eq!(
        report.rejection_count(ConstructionReason::NoChainTrigger),
        3
    );
    assert_eq!(
        report.rejection_counts.values().sum::<usize>(),
        report.attempts_used
    );
    for outcome in &report.attempts {
        let failure: &ConstructionFailure = outcome.outcome.as_ref().expect_err("failed attempt");
        assert_eq!(failure.reason, ConstructionReason::NoChainTrigger);
        assert_eq!(failure.proof_states, 0);
    }

    // A field below the recipe's minimum geometry reports a distinct reason.
    let tiny = spec(50, 3, 3);
    assert!(validate_campaign_spec(&tiny).is_ok());
    let tiny_report = generate_attempts(&tiny, SEED, 2, 4).expect("tiny batch");
    assert!(tiny_report.candidates.is_empty());
    assert_eq!(
        tiny_report.rejection_count(ConstructionReason::GeometryTooSmall),
        2
    );
    assert_eq!(tiny_report.attempts_used, 2);

    // Explicit proof cap exhaustion is reported distinctly.
    let capped = generate_attempts(&spec(50, 14, 12), SEED, 2, 2).expect("cap batch");
    assert!(capped.candidates.len() == 2);
    let tight_cap = spec(50, 14, 12).with_search_cap(1);
    let capped_report = generate_attempts(&tight_cap, SEED, 2, 2).expect("tight cap batch");
    assert!(capped_report.candidates.is_empty());
    assert_eq!(
        capped_report.rejection_count(ConstructionReason::ProofSearchLimit),
        2
    );
    for outcome in &capped_report.attempts {
        let failure = outcome.outcome.as_ref().expect_err("capped failure");
        assert_eq!(failure.reason, ConstructionReason::ProofSearchLimit);
        assert_eq!(failure.proof_status, Some(CampaignProofStatus::SearchLimit));
        assert_eq!(failure.proof_state_cap, 1);
        assert_eq!(failure.proof_states, 1);
    }

    let after = std::fs::read(&sentinel).expect("re-read sentinel fixture");
    assert_eq!(
        before, after,
        "no review/fixture output is touched on exhaustion"
    );
}

#[test]
fn api_reexports_and_empty_batch_behave_explicitly() {
    let sample = spec(50, 12, 10);
    let report = coreward_puzzles::generate_attempts(&sample, SEED, 0, 4).expect("empty batch");
    assert_eq!(report.attempts_used, 0);
    assert!(report.attempts.is_empty());
    assert!(report.candidates.is_empty());
    assert!(report.rejection_counts.is_empty());

    let candidate =
        coreward_puzzles::generate_campaign_attempt(&sample, SEED, 0).expect("re-exported attempt");
    verify_candidate(&candidate);
    let board = candidate.board().expect("board helper");
    assert_eq!(board.crystal_count() as usize, candidate.gems_used.len());
    assert_eq!(candidate.attempt, 0);
    assert_eq!(candidate.seed, SEED);
    assert_eq!(candidate.mode, SelectionMode::Standard);
    assert_eq!(candidate.spare, 1);
    let evidence = candidate.chain_evidence.unwrap();
    assert_eq!(evidence.trigger_dir, evidence.trigger_dir);
}

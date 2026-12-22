use coreward_puzzles::{
    campaign_slots, canonical_board_key, generate_candidate, select_campaign, select_slot, Board,
    EffectStatus, Profile, ProofPass, Region, RejectionCounts, RejectionReason, SelectionError,
    SelectionOptions, SlotSpec, Tile, DEFAULT_ANALYSIS_LIMIT, DEFAULT_DISABLED_LIMIT,
    DEFAULT_OPTIMAL_LIMIT,
};

fn profile_defaults(profile: Profile) -> (u8, u8, u16, u32, u32) {
    match profile {
        Profile::Learn => (9, 8, 2, 2, 6),
        Profile::Practice => (9, 8, 1, 4, 9),
        Profile::Challenge => (12, 10, 0, 6, 12),
        Profile::Deep => (18, 16, 0, 9, 18),
    }
}

fn profile_min_critical(profile: Profile) -> u32 {
    match profile {
        Profile::Learn => 0,
        Profile::Practice => 1,
        Profile::Challenge => 2,
        Profile::Deep => 3,
    }
}

fn profile_effect_required(profile: Profile) -> bool {
    profile != Profile::Learn
}

fn assert_profile_matches_spec(spec: &SlotSpec, profile: Profile) {
    let (_, _, spare, min_cuts, max_cuts) = profile_defaults(profile);
    assert_eq!(spec.profile, profile);
    assert_eq!(spec.spare_energy, spare);
    assert_eq!(spec.min_paid_cuts, min_cuts);
    assert_eq!(spec.max_paid_cuts, max_cuts);
    assert_eq!(spec.min_critical_choices, profile_min_critical(profile));
    assert_eq!(spec.max_consecutive_forced, None);
    assert_eq!(spec.effect_required, profile_effect_required(profile));
}

#[test]
fn profiles_resolve_independently_of_size() {
    assert_eq!(Profile::ALL.len(), 4);
    assert_eq!(Profile::Learn.name(), "Learn");
    assert_eq!(Profile::Practice.name(), "Practice");
    assert_eq!(Profile::Challenge.name(), "Challenge");
    assert_eq!(Profile::Deep.name(), "Deep");

    for region in Region::ALL {
        let defaults = region.default_options();
        for profile in Profile::ALL {
            let spec = SlotSpec::from_profile(region, profile, 7);
            assert_eq!(spec.region, region);
            assert_eq!(spec.profile, profile);
            assert_eq!(spec.slot, 7);
            assert_profile_matches_spec(&spec, profile);
            let (default_width, default_height, _, _, _) = profile_defaults(profile);
            assert_eq!(spec.generator.width, default_width);
            assert_eq!(spec.generator.height, default_height);
            assert_eq!(spec.generator.rock_weights, defaults.rock_weights);
            assert_eq!(spec.generator.formation_spacing, defaults.formation_spacing);
            assert_eq!(spec.generator.formation_count, defaults.formation_count);
            assert_eq!(spec.generator.formation_size, defaults.formation_size);
            assert_eq!(spec.generator.bedrock, defaults.bedrock);

            for (width, height) in [(9u8, 8u8), (12, 10), (18, 16), (6, 5)] {
                let resized = spec.clone().with_size(width, height);
                assert_profile_matches_spec(&resized, profile);
                assert_eq!(resized.generator.width, width);
                assert_eq!(resized.generator.height, height);
                assert_eq!(resized.generator.rock_weights, spec.generator.rock_weights);
                assert_eq!(
                    resized.generator.formation_spacing,
                    spec.generator.formation_spacing
                );
                assert_eq!(
                    resized.generator.formation_count,
                    spec.generator.formation_count
                );
                assert_eq!(
                    resized.generator.formation_size,
                    spec.generator.formation_size
                );
                assert_eq!(resized.generator.bedrock, spec.generator.bedrock);
                assert_eq!(resized.spare_energy, spec.spare_energy);
                assert_eq!(resized.min_paid_cuts, spec.min_paid_cuts);
                assert_eq!(resized.max_paid_cuts, spec.max_paid_cuts);
                assert_eq!(resized.min_critical_choices, spec.min_critical_choices);
                assert_eq!(resized.max_consecutive_forced, spec.max_consecutive_forced);
                assert_eq!(resized.effect_required, spec.effect_required);
            }
        }
    }

    // Changing size keeps overridden thresholds and forced caps untouched.
    let mut custom = SlotSpec::from_profile(Region::Ruby, Profile::Challenge, 3);
    custom.spare_energy = 4;
    custom.min_paid_cuts = 3;
    custom.max_paid_cuts = 11;
    custom.min_critical_choices = 2;
    custom.max_consecutive_forced = Some(2);
    custom.effect_required = false;
    custom.generator.formation_count = 5;
    custom.generator.formation_size = 4;
    custom.generator.formation_spacing = 1;
    custom.generator.bedrock.blocks = 1;
    let resized = custom.clone().with_size(18, 16);
    assert_eq!(resized.generator.width, 18);
    assert_eq!(resized.generator.height, 16);
    assert_eq!(resized.generator.formation_count, 5);
    assert_eq!(resized.generator.formation_size, 4);
    assert_eq!(resized.generator.formation_spacing, 1);
    assert_eq!(resized.generator.bedrock.blocks, 1);
    assert_eq!(resized.spare_energy, 4);
    assert_eq!(resized.min_paid_cuts, 3);
    assert_eq!(resized.max_paid_cuts, 11);
    assert_eq!(resized.min_critical_choices, 2);
    assert_eq!(resized.max_consecutive_forced, Some(2));
    assert!(!resized.effect_required);
}

#[test]
fn invalid_ranges_and_generator_options_reject_deterministically() {
    let mut bad_range = SlotSpec::from_profile(Region::Sapphire, Profile::Learn, 0);
    bad_range.min_paid_cuts = 7;
    bad_range.max_paid_cuts = 6;
    let first = select_slot(2026, &bad_range, &SelectionOptions::default()).unwrap_err();
    let second = select_slot(2026, &bad_range, &SelectionOptions::default()).unwrap_err();
    assert_eq!(first, second);
    match &first {
        SelectionError::InvalidSlot {
            slot_index,
            region,
            profile,
            slot,
            message,
        } => {
            assert_eq!(*slot_index, Some(0));
            assert_eq!(*region, Region::Sapphire);
            assert_eq!(*profile, Profile::Learn);
            assert_eq!(*slot, 0);
            assert!(message.contains("min_paid_cuts"));
            assert!(message.contains('7'));
            assert!(message.contains('6'));
        }
        other => panic!("expected InvalidSlot, got {other:?}"),
    }
    let rendered = first.to_string();
    assert!(rendered.contains("Sapphire Bay"));
    assert!(rendered.contains("Learn"));
    assert!(rendered.contains("min_paid_cuts"));
    let standalone = bad_range.validate().unwrap_err();
    assert!(matches!(
        standalone,
        SelectionError::InvalidSlot {
            slot_index: None,
            ..
        }
    ));
    assert!(standalone.to_string().contains("min_paid_cuts"));

    let bad_dimensions: Vec<(u8, u8)> = vec![(0, 8), (19, 8), (9, 0), (9, 17)];
    for (width, height) in bad_dimensions {
        let spec =
            SlotSpec::from_profile(Region::Ruby, Profile::Practice, 2).with_size(width, height);
        let err = select_slot(2026, &spec, &SelectionOptions::default()).unwrap_err();
        assert!(matches!(err, SelectionError::InvalidSlot { .. }), "{err:?}");
        let standalone = spec.validate().unwrap_err();
        assert!(matches!(
            standalone,
            SelectionError::InvalidSlot {
                slot_index: None,
                ..
            }
        ));
        let rendered = err.to_string();
        assert!(rendered.contains("Ruby Ridge"));
        assert!(rendered.contains("Practice"));
        assert!(rendered.contains("invalid slot 2"));
        assert!(rendered.contains("generator options"));
    }

    let mut bad_weights = SlotSpec::from_profile(Region::Emerald, Profile::Deep, 4);
    bad_weights.generator.rock_weights.dirt = 0;
    bad_weights.generator.rock_weights.stone = 0;
    bad_weights.generator.rock_weights.basalt = 0;
    let err = select_slot(2026, &bad_weights, &SelectionOptions::default()).unwrap_err();
    assert!(matches!(err, SelectionError::InvalidSlot { .. }));
    assert!(err.to_string().contains("rock_weights"));

    let mut bad_formation = SlotSpec::from_profile(Region::Sapphire, Profile::Challenge, 5);
    bad_formation.generator.formation_size = 2;
    let err = select_slot(2026, &bad_formation, &SelectionOptions::default()).unwrap_err();
    assert!(matches!(err, SelectionError::InvalidSlot { .. }));
    assert!(err.to_string().contains("formation_size"));

    // Invalid later slot reports its own index before any attempt runs.
    let good = SlotSpec::from_profile(Region::Sapphire, Profile::Learn, 0);
    let mut slots = vec![good, bad_range.clone()];
    slots[1].slot = 9;
    let err = select_campaign(2026, &slots, &SelectionOptions::default()).unwrap_err();
    match err {
        SelectionError::InvalidSlot {
            slot_index, slot, ..
        } => {
            assert_eq!(slot_index, Some(1));
            assert_eq!(slot, 9);
        }
        other => panic!("expected InvalidSlot, got {other:?}"),
    }
}

#[test]
fn rejection_labels_and_counts_are_stable_and_ordered() {
    assert_eq!(RejectionReason::ALL.len(), RejectionReason::COUNT);
    let required_labels = [
        "generation-failed",
        "invalid-options",
        "optimal-impossible",
        "optimal-limit",
        "analysis-lose",
        "analysis-incomplete",
        "analysis-limit",
        "cut-below-min",
        "cut-above-max",
        "critical-below-min",
        "forced-run-above-cap",
        "effect-not-visible",
        "effect-optional",
        "effect-inconclusive",
        "effect-proof-limit",
        "effect-not-requested",
        "duplicate",
        "budget-out-of-range",
        "invalid-slot",
    ];
    for (reason, expected) in RejectionReason::ALL.iter().zip(required_labels.iter()) {
        assert_eq!(reason.label(), *expected);
        assert_eq!(reason.to_string(), *expected);
        assert_eq!(reason.index(), *reason as usize);
    }
    let mut counts = RejectionCounts::default();
    assert_eq!(counts.total(), 0);
    counts.increment(RejectionReason::Duplicate);
    counts.increment(RejectionReason::Duplicate);
    counts.increment(RejectionReason::OptimalLimit);
    assert_eq!(counts.get(RejectionReason::Duplicate), 2);
    assert_eq!(counts.get(RejectionReason::OptimalLimit), 1);
    assert_eq!(counts.get(RejectionReason::CutBelowMin), 0);
    assert_eq!(counts.total(), 3);
    assert_eq!(counts.counts().iter().sum::<u32>(), 3);
    let ordered: Vec<RejectionReason> = counts.iter().map(|(reason, _)| reason).collect();
    assert_eq!(ordered, RejectionReason::ALL.to_vec());
    let rendered = counts.to_string();
    assert!(rendered.starts_with("total=3"));
    for label in required_labels {
        assert!(rendered.contains(&format!(" {label}=")), "missing {label}");
    }
    let duplicate_pos = rendered.find(" duplicate=").unwrap();
    let limit_pos = rendered.find(" optimal-limit=").unwrap();
    assert!(limit_pos < duplicate_pos);
}

fn mirror_board(board: &Board, flip_h: bool, flip_v: bool) -> Board {
    let width = board.width as usize;
    let height = board.height as usize;
    let mut tiles = vec![Tile::Dirt; width * height];
    let index = |row: usize, col: usize| -> u16 { (row * width + col) as u16 };
    for row in 0..height {
        for col in 0..width {
            let source_row = if flip_v { height - 1 - row } else { row };
            let source_col = if flip_h { width - 1 - col } else { col };
            tiles[row * width + col] = board.tiles[source_row * width + source_col];
        }
    }
    let start = {
        let (row, col) = (board.start as usize / width, board.start as usize % width);
        let (row, col) = (
            if flip_v { height - 1 - row } else { row },
            if flip_h { width - 1 - col } else { col },
        );
        index(row, col)
    };
    let exit = {
        let (row, col) = (board.exit as usize / width, board.exit as usize % width);
        let (row, col) = (
            if flip_v { height - 1 - row } else { row },
            if flip_h { width - 1 - col } else { col },
        );
        index(row, col)
    };
    Board {
        width: board.width,
        height: board.height,
        tiles,
        start,
        exit,
    }
}

#[test]
fn canonical_key_is_minimum_over_reflections_and_half_turn() {
    let base = generate_candidate(
        2026,
        Region::Sapphire,
        0,
        0,
        &Region::Sapphire.default_options(),
    )
    .unwrap();
    let key = canonical_board_key(&base);
    for (flip_h, flip_v) in [(false, false), (true, false), (false, true), (true, true)] {
        let transformed = mirror_board(&base, flip_h, flip_v);
        assert_eq!(
            canonical_board_key(&transformed),
            key,
            "flip_h={flip_h} flip_v={flip_v}"
        );
        let mut raw = Vec::with_capacity(2 + base.tiles.len());
        raw.push(transformed.width as u8);
        raw.push(transformed.height as u8);
        raw.extend(transformed.tiles.iter().map(|tile| tile.code()));
        assert!(key <= raw, "canonical key must be the minimum transform");
    }
    // Same width/height, distinct shape produces a distinct key.
    let other = generate_candidate(
        2026,
        Region::Sapphire,
        0,
        1,
        &Region::Sapphire.default_options(),
    )
    .unwrap();
    assert_ne!(canonical_board_key(&other), key);

    // Quarter turn is not part of the canonical set.
    let board_2x3 = Board::parse("@dr\ns>#").unwrap();
    let turned = Board::parse("@s\nd>\nr#").unwrap();
    assert_ne!(
        canonical_board_key(&board_2x3),
        canonical_board_key(&turned)
    );
}

fn tiny_base_spec() -> SlotSpec {
    let mut spec = SlotSpec::from_profile(Region::Sapphire, Profile::Learn, 0).with_size(6, 6);
    spec.generator.formation_count = 1;
    spec.generator.formation_size = 3;
    spec.generator.formation_spacing = 2;
    spec.generator.bedrock.blocks = 2;
    spec
}

#[test]
fn duplicate_candidates_advance_only_conflicting_slot() {
    let tiny = tiny_base_spec();
    let options = SelectionOptions {
        max_attempts: 8,
        ..SelectionOptions::default()
    };
    let standalone = select_slot(2026, &tiny, &options).unwrap();
    assert_eq!(standalone.attempt, 0);

    let results = select_campaign(2026, &[tiny.clone(), tiny.clone()], &options).unwrap();
    assert_eq!(results.len(), 2);
    assert_eq!(results[0], standalone, "earlier slot must be unaffected");
    assert_eq!(
        results[0].canonical_key,
        canonical_board_key(&results[0].board)
    );
    assert!(
        results[1].attempt > 0,
        "conflicting slot advances past duplicate"
    );
    assert!(
        results[1].rejections.get(RejectionReason::Duplicate) >= 1,
        "duplicate reason counted for conflicting slot: {}",
        results[1].rejections
    );
    assert_eq!(results[1].rejections.total(), results[1].attempt);
    assert_ne!(results[1].canonical_key, results[0].canonical_key);
    assert_eq!(results[1].spec.slot, results[0].spec.slot);
    assert_eq!(results[1].slot_index, 1);

    // Exhausting a duplicate-only conflict names the later slot and keeps the
    // filters unrelaxed.
    let tight = SelectionOptions {
        max_attempts: 1,
        ..SelectionOptions::default()
    };
    let err = select_campaign(2026, &[tiny.clone(), tiny], &tight).unwrap_err();
    match err {
        SelectionError::Exhausted {
            slot_index,
            region,
            profile,
            slot,
            attempts,
            rejections,
        } => {
            assert_eq!(slot_index, Some(1));
            assert_eq!(region, Region::Sapphire);
            assert_eq!(profile, Profile::Learn);
            assert_eq!(slot, 0);
            assert_eq!(attempts, 1);
            assert_eq!(rejections.total(), 1);
            assert_eq!(rejections.get(RejectionReason::Duplicate), 1);
            let rendered = err.to_string();
            assert!(rendered.contains("slot 0"));
            assert!(rendered.contains("index 1"));
            assert!(rendered.contains("duplicate=1"));
        }
        other => panic!("expected duplicate exhaustion, got {other:?}"),
    }
}

const EXPECTED_CAMPAIGN_ROWS: [&[&str]; 9] = [
    &[
        "odo+d+ddd",
        "d>dsdoddo",
        "ddssddd+d",
        "odod+d+do",
        "oo@+++ddo",
        "o+ooooodo",
        "o+ooood++",
        "ood+o+++o",
    ],
    &[
        "++++++sd+",
        "d++#sssd+",
        "d+do+>+d+",
        "+#+++++o+",
        "o++##++o+",
        "+oo+d++#+",
        "ooo+d+++@",
        "##o++od#+",
    ],
    &[
        "d#dodddoodod",
        "#odddd#odo#+",
        "od+oo+dsodd+",
        "o#d+@dos#+#d",
        "o+d+#dssdodo",
        "#d++#d+#d#d+",
        "do#o##d+dodo",
        "#doo+ddd#d#d",
        "o+++#d###o++",
        "oddddod+#>#o",
    ],
    &[
        "o++oddo+o",
        "+@+++od++",
        "+o++o+d+d",
        "r+oooo+oo",
        "oro+o++d+",
        "+o+d++o+o",
        "rr+d+o++d",
        ">++++oooo",
    ],
    &[
        "dod++oodd",
        ">dd+++od+",
        "d+oo+oodo",
        "dd+@o+do+",
        "d+d+o++od",
        "d+oo+do+o",
        "rr+dd++d+",
        "rr+od+ddd",
    ],
    &[
        "+do+++do+ood",
        "+doooddood+o",
        "++oo+d+do+++",
        "+do+d+d+d+do",
        "o++ood++++++",
        "+odoood+++d>",
        "ddoo++++ood+",
        "+ddd++odo+++",
        "do@oodo+dor+",
        "oo+++ddo+rro",
    ],
    &[
        "@d+d+oddd",
        "dooo+oo>o",
        "+goooodoo",
        "od++dddd+",
        "dooododdd",
        "oo++ood+d",
        "dooo+d+od",
        "+odo+ooo+",
    ],
    &[
        "ood+dodd+",
        "oodod+ooo",
        "o+odo+o##",
        "@#d#o##g#",
        "+oooog>od",
        "o####o#o#",
        "ddoddd#o#",
        "ddd++d+o#",
    ],
    &[
        "+d+dd+doodod",
        "oo+ddddo@odd",
        "ooodoogdoood",
        "g+doooododdd",
        "oodooooooddd",
        "oo+d++dddddd",
        "d+odddoododo",
        "ooo>+ooododd",
        "oddoood+ddoo",
        "ddddo++do++o",
    ],
];

const EXPECTED_ATTEMPTS: [u32; 9] = [2, 4, 3, 1, 2, 3, 2, 6, 1];
const EXPECTED_MIN_ENERGY: [u16; 9] = [4, 13, 11, 7, 9, 15, 5, 13, 9];
const EXPECTED_BUDGET: [u16; 9] = [6, 14, 11, 9, 10, 15, 7, 14, 9];
const EXPECTED_MIN_CUTS: [u32; 9] = [3, 7, 9, 4, 7, 10, 3, 7, 6];
const EXPECTED_MAX_CUTS: [u32; 9] = [5, 8, 9, 6, 8, 10, 4, 8, 7];
const EXPECTED_CRITICAL_MIN: [u32; 9] = [0, 2, 7, 0, 1, 10, 0, 3, 3];
const EXPECTED_FORCED_RUN: [u32; 9] = [0, 1, 0, 1, 0, 0, 0, 1, 0];
const EXPECTED_ROUTES: [&str; 9] = [
    "UUUL",
    "UULUUULLD",
    "RDRRRDDRDDD",
    "DLDDDDD",
    "LLLUDDDDUUUUU",
    "RRRDRRRRUURUUR",
    "DDRRRRRRRU",
    "DRRRRRRRUDL",
    "LDLLLLLLLDDDDDRRR",
];

#[test]
fn deterministic_campaign_seed_2026_selection_and_report() {
    let slots = campaign_slots();
    let options = SelectionOptions::default();
    let first = select_campaign(2026, &slots, &options).expect("seed 2026 campaign must select");
    let second = select_campaign(2026, &slots, &options).expect("second run must select");
    assert_eq!(first, second, "two clean runs must match exactly");
    assert_eq!(first.len(), 9);

    for (index, result) in first.iter().enumerate() {
        assert_eq!(result.slot_index, index);
        assert_eq!(result.spec, slots[index]);
        assert_eq!(
            result.attempt, EXPECTED_ATTEMPTS[index],
            "slot {index} attempt"
        );
        assert_eq!(result.rejections.total(), result.attempt);
        assert_eq!(
            result.rows, EXPECTED_CAMPAIGN_ROWS[index],
            "slot {index} rows"
        );
        assert_eq!(result.board.rows(), EXPECTED_CAMPAIGN_ROWS[index]);
        assert_eq!(
            result.board,
            Board::parse(&EXPECTED_CAMPAIGN_ROWS[index].join("\n")).unwrap()
        );
        assert_eq!(result.minimum_energy, EXPECTED_MIN_ENERGY[index]);
        assert_eq!(result.budget, EXPECTED_BUDGET[index]);
        assert_eq!(result.spare_energy, result.spec.spare_energy);
        assert_eq!(result.metrics.min_cuts, EXPECTED_MIN_CUTS[index]);
        assert_eq!(result.metrics.max_cuts, EXPECTED_MAX_CUTS[index]);
        assert_eq!(result.metrics.critical_min, EXPECTED_CRITICAL_MIN[index]);
        assert_eq!(
            result.metrics.longest_forced_run,
            EXPECTED_FORCED_RUN[index]
        );
        assert_eq!(
            result.canonical_route.as_deref(),
            Some(EXPECTED_ROUTES[index])
        );
        assert!(result.effect.visible);
        assert!(result.effect.visible_example.is_some());
        assert!(result.analysis.canonical.is_some());
        assert!(result.analysis.witness.is_some());
        assert_eq!(result.canonical_key, canonical_board_key(&result.board));
        // Filters held on the selected candidate.
        assert!(result.metrics.min_cuts >= result.spec.min_paid_cuts);
        assert!(result.metrics.max_cuts <= result.spec.max_paid_cuts);
        assert!(result.metrics.critical_min >= result.spec.min_critical_choices);
        if let Some(cap) = result.spec.max_consecutive_forced {
            assert!(result.metrics.longest_forced_run <= cap);
        }
        println!(
            "campaign slot {index} {} / {} slot_id={} attempt={} rejections=[{}] M={} B={} cuts={}..{} critical_min={} forced_run={} effect={:?}",
            result.spec.region.name(),
            result.spec.profile.name(),
            result.spec.slot,
            result.attempt,
            result.rejections,
            result.minimum_energy,
            result.budget,
            result.metrics.min_cuts,
            result.metrics.max_cuts,
            result.metrics.critical_min,
            result.metrics.longest_forced_run,
            result.effect.status,
        );
    }

    // Frozen per-slot rejection evidence for the single conductive solver.
    assert_eq!(first[0].rejections.get(RejectionReason::AnalysisLimit), 1);
    assert_eq!(first[0].rejections.get(RejectionReason::CutAboveMax), 1);
    assert_eq!(first[1].rejections.get(RejectionReason::AnalysisLimit), 1);
    assert_eq!(first[1].rejections.get(RejectionReason::CutBelowMin), 1);
    assert_eq!(first[1].rejections.get(RejectionReason::CutAboveMax), 1);
    assert_eq!(
        first[1].rejections.get(RejectionReason::CriticalBelowMin),
        1
    );
    assert_eq!(first[2].rejections.get(RejectionReason::AnalysisLimit), 2);
    assert_eq!(first[2].rejections.get(RejectionReason::CutAboveMax), 1);
    assert_eq!(first[3].rejections.get(RejectionReason::CutAboveMax), 1);
    assert_eq!(
        first[4].rejections.get(RejectionReason::CriticalBelowMin),
        2
    );
    assert_eq!(first[5].rejections.get(RejectionReason::AnalysisLimit), 2);
    assert_eq!(
        first[5].rejections.get(RejectionReason::CriticalBelowMin),
        1
    );
    assert_eq!(first[6].rejections.get(RejectionReason::AnalysisLimit), 1);
    assert_eq!(first[6].rejections.get(RejectionReason::CutAboveMax), 1);
    assert_eq!(
        first[7].rejections.get(RejectionReason::OptimalImpossible),
        2
    );
    assert_eq!(first[7].rejections.get(RejectionReason::OptimalLimit), 1);
    assert_eq!(first[7].rejections.get(RejectionReason::AnalysisLimit), 3);
    assert_eq!(first[8].rejections.get(RejectionReason::OptimalLimit), 1);

    // Learn effect requirement is false: visible Optional is accepted and
    // flagged; every required profile resolves Required.
    assert_eq!(
        first[0].effect.status,
        EffectStatus::Optional { min_energy: 6 }
    );
    assert!(first[0].effect_optional);
    assert!(!first[0].effect_inconclusive);
    for result in &first[1..] {
        assert_eq!(result.effect.status, EffectStatus::Required);
        assert!(!result.effect_optional);
        assert!(!result.effect_inconclusive);
    }
    assert!(!first[3].effect_optional);
    assert!(!first[3].effect_inconclusive);
    assert!(!first[6].effect_optional);
}

#[test]
fn effect_and_filter_enforcement_is_never_relaxed() {
    let tiny = tiny_base_spec();

    // Accepted Learn board exposes visible optional effect with no hard proof.
    let accepted = select_slot(2026, &tiny, &SelectionOptions::default()).unwrap();
    assert_eq!(accepted.attempt, 0);
    assert_eq!(accepted.rejections.total(), 0);
    assert!(accepted.effect.visible);
    assert_eq!(
        accepted.effect.status,
        EffectStatus::Optional { min_energy: 5 }
    );
    assert!(accepted.effect_optional);
    assert!(!accepted.effect_inconclusive);

    // Requiring the effect rejects an Optional board.
    let mut required = tiny.clone();
    required.effect_required = true;
    let options_one = SelectionOptions {
        max_attempts: 1,
        ..SelectionOptions::default()
    };
    let err = select_slot(2026, &required, &options_one).unwrap_err();
    match &err {
        SelectionError::Exhausted {
            slot_index,
            region,
            profile,
            slot,
            attempts,
            rejections,
        } => {
            assert_eq!(*slot_index, Some(0));
            assert_eq!(*region, Region::Sapphire);
            assert_eq!(*profile, Profile::Learn);
            assert_eq!(*slot, 0);
            assert_eq!(*attempts, 1);
            assert_eq!(rejections.total(), 1);
            assert_eq!(rejections.counts().iter().sum::<u32>(), 1);
            assert_eq!(rejections.get(RejectionReason::EffectOptional), 1);
            let rendered = err.to_string();
            assert!(rendered.contains("slot 0"));
            assert!(rendered.contains("index 0"));
            assert!(rendered.contains("Sapphire Bay"));
            assert!(rendered.contains("Learn"));
            assert!(rendered.contains("effect-optional=1"));
        }
        other => panic!("expected EffectOptional exhaustion, got {other:?}"),
    }

    // Impossible critical threshold: all 64 attempts rejected, never relaxed.
    let mut high_critical = tiny.clone();
    high_critical.min_critical_choices = 99;
    let err = select_slot(2026, &high_critical, &SelectionOptions::default()).unwrap_err();
    match &err {
        SelectionError::Exhausted {
            attempts,
            rejections,
            slot_index,
            ..
        } => {
            assert_eq!(*slot_index, Some(0));
            assert_eq!(*attempts, 64);
            assert_eq!(rejections.total(), 64);
            assert_eq!(rejections.counts().iter().sum::<u32>(), 64);
            assert_eq!(rejections.get(RejectionReason::CriticalBelowMin), 30);
            assert_eq!(rejections.get(RejectionReason::CutAboveMax), 30);
            assert_eq!(rejections.get(RejectionReason::CutBelowMin), 4);
            assert_eq!(rejections.get(RejectionReason::AnalysisLimit), 0);
        }
        other => panic!("expected CriticalBelowMin exhaustion, got {other:?}"),
    }
    assert!(err.to_string().contains("critical-below-min=30"));
    assert!(err.to_string().contains("after 64 attempts"));

    // Impossible minimum-cut threshold: every attempt rejected CutBelowMin.
    let mut high_min_cuts = tiny.clone();
    high_min_cuts.min_paid_cuts = 50;
    high_min_cuts.max_paid_cuts = 50;
    let err = select_slot(2026, &high_min_cuts, &SelectionOptions::default()).unwrap_err();
    match &err {
        SelectionError::Exhausted {
            attempts,
            rejections,
            ..
        } => {
            assert_eq!(*attempts, 64);
            assert_eq!(rejections.total(), 64);
            assert_eq!(rejections.counts().iter().sum::<u32>(), 64);
            assert_eq!(rejections.get(RejectionReason::CutBelowMin), 64);
        }
        other => panic!("expected CutBelowMin exhaustion, got {other:?}"),
    }

    // Upper cut bound rejects directly.
    let mut low_max_cuts = tiny.clone();
    low_max_cuts.min_paid_cuts = 0;
    low_max_cuts.max_paid_cuts = 1;
    let err = select_slot(2026, &low_max_cuts, &options_one).unwrap_err();
    match &err {
        SelectionError::Exhausted { rejections, .. } => {
            assert_eq!(rejections.total(), 1);
            assert_eq!(rejections.get(RejectionReason::CutAboveMax), 1);
        }
        other => panic!("expected CutAboveMax, got {other:?}"),
    }

    // Forced-run cap rejects a candidate whose longest run exceeds it.
    let mut capped = campaign_slots()[3].clone();
    capped.max_consecutive_forced = Some(0);
    let options_two = SelectionOptions {
        max_attempts: 2,
        ..SelectionOptions::default()
    };
    let err = select_slot(2026, &capped, &options_two).unwrap_err();
    match &err {
        SelectionError::Exhausted {
            attempts,
            rejections,
            ..
        } => {
            assert_eq!(*attempts, 2);
            assert_eq!(rejections.total(), 2);
            assert_eq!(rejections.get(RejectionReason::CutAboveMax), 1);
            assert_eq!(rejections.get(RejectionReason::ForcedRunAboveCap), 1);
        }
        other => panic!("expected ForcedRunAboveCap, got {other:?}"),
    }

    // Pack budget byte range checked before analysis.
    let mut huge_spare = tiny.clone();
    huge_spare.spare_energy = u16::MAX;
    let err = select_slot(2026, &huge_spare, &options_one).unwrap_err();
    match &err {
        SelectionError::Exhausted { rejections, .. } => {
            assert_eq!(rejections.total(), 1);
            assert_eq!(rejections.get(RejectionReason::BudgetOutOfRange), 1);
        }
        other => panic!("expected BudgetOutOfRange, got {other:?}"),
    }
}

#[test]
fn attempts_and_separate_proof_limits_are_independent() {
    let defaults = SelectionOptions::default();
    assert_eq!(defaults.optimal_limit, 60_000);
    assert_eq!(defaults.analysis_limit, 60_000);
    assert_eq!(defaults.disabled_limit, 60_000);
    assert_eq!(defaults.optimal_limit, DEFAULT_OPTIMAL_LIMIT);
    assert_eq!(defaults.analysis_limit, DEFAULT_ANALYSIS_LIMIT);
    assert_eq!(defaults.disabled_limit, DEFAULT_DISABLED_LIMIT);
    assert_eq!(defaults.max_attempts, 64);

    // Optimal pass cap alone -> OptimalLimit.
    let camp0 = campaign_slots()[0].clone();
    let optimal_tiny = SelectionOptions {
        optimal_limit: 1,
        max_attempts: 1,
        ..SelectionOptions::default()
    };
    let err = select_slot(2026, &camp0, &optimal_tiny).unwrap_err();
    match &err {
        SelectionError::Exhausted {
            attempts,
            rejections,
            ..
        } => {
            assert_eq!(*attempts, 1);
            assert_eq!(rejections.total(), 1);
            assert_eq!(rejections.get(RejectionReason::OptimalLimit), 1);
            assert_eq!(rejections.get(RejectionReason::AnalysisLimit), 0);
            assert_eq!(rejections.get(RejectionReason::EffectInconclusive), 0);
        }
        other => panic!("expected OptimalLimit, got {other:?}"),
    }

    // Analysis memo cap alone -> AnalysisLimit on all three attempts.
    let analysis_tiny = SelectionOptions {
        analysis_limit: 1,
        max_attempts: 3,
        ..SelectionOptions::default()
    };
    let err = select_slot(2026, &camp0, &analysis_tiny).unwrap_err();
    match &err {
        SelectionError::Exhausted {
            attempts,
            rejections,
            ..
        } => {
            assert_eq!(*attempts, 3);
            assert_eq!(rejections.total(), 3);
            assert_eq!(rejections.get(RejectionReason::AnalysisLimit), 3);
            assert_eq!(rejections.get(RejectionReason::OptimalLimit), 0);
            assert_eq!(rejections.get(RejectionReason::EffectInconclusive), 0);
        }
        other => panic!("expected AnalysisLimit, got {other:?}"),
    }

    // Disabled-effect proof cap with effect required -> EffectInconclusive,
    // after earlier distinct attempt rejections.
    let mut required = camp0.clone();
    required.effect_required = true;
    let disabled_tiny = SelectionOptions {
        disabled_limit: 1,
        max_attempts: 3,
        ..SelectionOptions::default()
    };
    let err = select_slot(2026, &required, &disabled_tiny).unwrap_err();
    match &err {
        SelectionError::Exhausted {
            attempts,
            rejections,
            ..
        } => {
            assert_eq!(*attempts, 3);
            assert_eq!(rejections.total(), 3);
            assert_eq!(rejections.get(RejectionReason::AnalysisLimit), 1);
            assert_eq!(rejections.get(RejectionReason::CutAboveMax), 1);
            assert_eq!(rejections.get(RejectionReason::EffectInconclusive), 1);
            assert_eq!(rejections.get(RejectionReason::OptimalLimit), 0);
            assert_eq!(rejections.get(RejectionReason::AnalysisIncomplete), 0);
        }
        other => panic!("expected EffectInconclusive, got {other:?}"),
    }

    // Same disabled cap with effect not required: the visible Optional/
    // Inconclusive candidate is accepted and flagged, never called a loss.
    let allowed = select_slot(2026, &camp0, &disabled_tiny).unwrap();
    assert_eq!(allowed.attempt, 2);
    assert_eq!(allowed.rejections.total(), 2);
    assert_eq!(allowed.rejections.get(RejectionReason::AnalysisLimit), 1);
    assert_eq!(allowed.rejections.get(RejectionReason::CutAboveMax), 1);
    assert_eq!(
        allowed.effect.status,
        EffectStatus::Inconclusive { limit: 1 }
    );
    assert!(!allowed.effect_optional);
    assert!(allowed.effect_inconclusive);
    assert!(allowed
        .analysis
        .incomplete_passes
        .contains(&ProofPass::Disabled));
    assert_eq!(
        allowed.budget,
        allowed.minimum_energy + allowed.spec.spare_energy
    );

    // Exhaustion uses all 64 attempts and names the failing slot position,
    // while a normal slot still selects.
    let normal = select_slot(2026, &tiny_base_spec(), &SelectionOptions::default()).unwrap();
    assert_eq!(normal.attempt, 0);
    let mut failing = tiny_base_spec();
    failing.slot = 9;
    failing.min_critical_choices = 99;
    let err = select_campaign(
        2026,
        &[tiny_base_spec(), failing],
        &SelectionOptions::default(),
    )
    .unwrap_err();
    match &err {
        SelectionError::Exhausted {
            slot_index,
            region,
            profile,
            slot,
            attempts,
            rejections,
        } => {
            assert_eq!(*slot_index, Some(1));
            assert_eq!(*region, Region::Sapphire);
            assert_eq!(*profile, Profile::Learn);
            assert_eq!(*slot, 9);
            assert_eq!(*attempts, 64);
            assert_eq!(rejections.total(), 64);
            assert_eq!(rejections.counts().iter().sum::<u32>(), 64);
            assert!(rejections.get(RejectionReason::CriticalBelowMin) > 0);
            let rendered = err.to_string();
            assert!(rendered.contains("slot 9"));
            assert!(rendered.contains("index 1"));
            assert!(rendered.contains("after 64 attempts"));
        }
        other => panic!("expected campaign exhaustion at slot 1, got {other:?}"),
    }
}

#[test]
fn small_challenge_and_large_practice_probes() {
    // Small Challenge probe: Challenge thresholds on 9x8, fixed Emerald Vault.
    let small_spec = SlotSpec::from_profile(Region::Emerald, Profile::Challenge, 0).with_size(9, 8);
    assert_eq!(small_spec.generator.width, 9);
    assert_eq!(small_spec.generator.height, 8);
    assert_eq!(small_spec.min_paid_cuts, 6);
    assert_eq!(small_spec.max_paid_cuts, 12);
    assert_eq!(small_spec.min_critical_choices, 2);
    assert_eq!(small_spec.spare_energy, 0);
    assert!(small_spec.effect_required);
    let small_options = SelectionOptions::default();
    match select_slot(2026, &small_spec, &small_options) {
        Ok(result) => {
            assert_eq!(result.attempt, 0);
            assert_eq!(result.minimum_energy, 11);
            assert_eq!(result.budget, 11);
            assert_eq!(result.metrics.min_cuts, 8);
            assert_eq!(result.metrics.max_cuts, 8);
            assert_eq!(result.metrics.critical_min, 6);
            assert_eq!(result.metrics.longest_forced_run, 0);
            assert_eq!(result.effect.status, EffectStatus::Required);
            assert!(result.effect.visible);
            assert_eq!(result.rejections.total(), 0);
            println!(
                "small Challenge probe (Emerald 9x8): PASS attempt={} M={} B={} cuts={}..{} crit={} forced={} rejections=[{}] effect={:?}",
                result.attempt,
                result.minimum_energy,
                result.budget,
                result.metrics.min_cuts,
                result.metrics.max_cuts,
                result.metrics.critical_min,
                result.metrics.longest_forced_run,
                result.rejections,
                result.effect.status
            );
            println!("small Challenge rows: {:?}", result.rows);
        }
        Err(err) => panic!("small Challenge probe exhausted: {err}"),
    }

    // Large Practice probe: Practice thresholds on 18x16, fixed Sapphire Bay.
    // With all 64 attempts a release run exhausts at optimal-limit=63 and
    // critical-below-min=1; cap at 4 attempts here to keep test runtime
    // reasonable. All profile thresholds, filters and proof limits stay at
    // their defaults.
    let large_spec =
        SlotSpec::from_profile(Region::Sapphire, Profile::Practice, 0).with_size(18, 16);
    assert_eq!(large_spec.generator.width, 18);
    assert_eq!(large_spec.generator.height, 16);
    assert_eq!(large_spec.min_paid_cuts, 4);
    assert_eq!(large_spec.max_paid_cuts, 9);
    assert_eq!(large_spec.min_critical_choices, 1);
    assert_eq!(large_spec.spare_energy, 1);
    assert!(large_spec.effect_required);
    let large_options = SelectionOptions {
        max_attempts: 4,
        ..SelectionOptions::default()
    };
    match select_slot(2026, &large_spec, &large_options) {
        Ok(result) => {
            println!(
                "large Practice probe (Sapphire 18x16): PASS attempt={} M={} B={} cuts={}..{} crit={} forced={} rejections=[{}] effect={:?}",
                result.attempt,
                result.minimum_energy,
                result.budget,
                result.metrics.min_cuts,
                result.metrics.max_cuts,
                result.metrics.critical_min,
                result.metrics.longest_forced_run,
                result.rejections,
                result.effect.status
            );
            println!("large Practice rows: {:?}", result.rows);
        }
        Err(err) => {
            match &err {
                SelectionError::Exhausted {
                    slot_index,
                    region,
                    profile,
                    slot,
                    attempts,
                    rejections,
                } => {
                    assert_eq!(*slot_index, Some(0));
                    assert_eq!(*region, Region::Sapphire);
                    assert_eq!(*profile, Profile::Practice);
                    assert_eq!(*slot, 0);
                    assert_eq!(*attempts, 4);
                    assert_eq!(rejections.total(), 4);
                    assert_eq!(rejections.counts().iter().sum::<u32>(), 4);
                    assert_eq!(rejections.get(RejectionReason::AnalysisLimit), 4);
                }
                other => panic!("unexpected large Practice error: {other:?}"),
            }
            println!("large Practice probe (Sapphire 18x16, attempts capped 4): Exhausted {err}");
        }
    }
}

#[test]
fn campaign_slots_are_nine_stable_identities() {
    let slots = campaign_slots();
    assert_eq!(slots.len(), 9);
    let expected_profiles = [Profile::Learn, Profile::Practice, Profile::Challenge];
    for (index, slot) in slots.iter().enumerate() {
        assert_eq!(slot.slot, index as u32);
        assert_eq!(slot.region, Region::ALL[index / 3]);
        assert_eq!(slot.profile, expected_profiles[index % 3]);
        assert_profile_matches_spec(slot, slot.profile);
        let (default_width, default_height, _, _, _) = profile_defaults(slot.profile);
        assert_eq!(slot.generator.width, default_width);
        assert_eq!(slot.generator.height, default_height);
        assert!(slot.validate().is_ok());
    }
    // Slot identity and profile thresholds do not depend on the campaign seed;
    // generators stay within each region's default field dimensions.
    assert_eq!(campaign_slots(), slots);
}

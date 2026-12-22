//! Campaign policy boundary tests: content numbering, unlocks, ceilings,
//! selection modes, strategy bands and deterministic errors.

use coreward_puzzles::policy::*;
use coreward_puzzles::{Profile, MAX_ENERGY};

fn base_input(level: u32, width: u32, height: u32, spare: u32, mode: SelectionMode) -> PolicyInput {
    PolicyInput {
        level: Some(level),
        collection: None,
        physical_slot: None,
        width: Some(width),
        height: Some(height),
        gems: None,
        spare: Some(spare),
        mode: Some(mode),
    }
}

struct Row {
    level: u32,
    band: CampaignBand,
    name: &'static str,
    max_w: u32,
    max_h: u32,
    spare: (u32, u32),
    allowed: &'static str,
    tight_ok: bool,
}

const ROWS: [Row; 10] = [
    Row {
        level: 42,
        band: CampaignBand::Frozen,
        name: "Frozen",
        max_w: 18,
        max_h: 16,
        spare: (0, 2),
        allowed: "srga",
        tight_ok: true,
    },
    Row {
        level: 43,
        band: CampaignBand::Expert,
        name: "Expert",
        max_w: 18,
        max_h: 16,
        spare: (0, 1),
        allowed: "srga",
        tight_ok: true,
    },
    Row {
        level: 49,
        band: CampaignBand::Expert,
        name: "Expert",
        max_w: 18,
        max_h: 16,
        spare: (0, 1),
        allowed: "srga",
        tight_ok: true,
    },
    Row {
        level: 50,
        band: CampaignBand::SuperExpertTopaz,
        name: "Super Expert",
        max_w: 24,
        max_h: 20,
        spare: (1, 1),
        allowed: "srgat",
        tight_ok: false,
    },
    Row {
        level: 59,
        band: CampaignBand::SuperExpertTopaz,
        name: "Super Expert",
        max_w: 24,
        max_h: 20,
        spare: (1, 1),
        allowed: "srgat",
        tight_ok: false,
    },
    Row {
        level: 60,
        band: CampaignBand::SuperExpertRoseQuartz,
        name: "Super Expert",
        max_w: 26,
        max_h: 22,
        spare: (1, 1),
        allowed: "srgatq",
        tight_ok: false,
    },
    Row {
        level: 69,
        band: CampaignBand::SuperExpertRoseQuartz,
        name: "Super Expert",
        max_w: 26,
        max_h: 22,
        spare: (1, 1),
        allowed: "srgatq",
        tight_ok: false,
    },
    Row {
        level: 70,
        band: CampaignBand::SuperExpertAquamarine,
        name: "Super Expert",
        max_w: 28,
        max_h: 24,
        spare: (1, 1),
        allowed: "srgatqw",
        tight_ok: false,
    },
    Row {
        level: 79,
        band: CampaignBand::SuperExpertAquamarine,
        name: "Super Expert",
        max_w: 28,
        max_h: 24,
        spare: (1, 1),
        allowed: "srgatqw",
        tight_ok: false,
    },
    Row {
        level: 80,
        band: CampaignBand::Master,
        name: "Master",
        max_w: 30,
        max_h: 30,
        spare: (0, 1),
        allowed: "srgatqw",
        tight_ok: true,
    },
];

#[test]
fn table_boundaries_unlocks_ceilings_and_spares() {
    for row in ROWS {
        let policy = evaluate_policy(&base_input(
            row.level,
            row.max_w,
            row.max_h,
            1,
            SelectionMode::Standard,
        ))
        .unwrap();
        assert_eq!(policy.band, row.band, "level {}", row.level);
        assert_eq!(policy.difficulty_name(), row.name, "level {}", row.level);
        assert_eq!(policy.max_width, row.max_w, "level {}", row.level);
        assert_eq!(policy.max_height, row.max_h, "level {}", row.level);
        assert_eq!(policy.spare_range(), row.spare, "level {}", row.level);
        assert_eq!(
            policy.allowed_gems.symbols(),
            row.allowed.chars().collect::<Vec<_>>(),
            "level {}",
            row.level
        );
        assert_eq!(policy.requested_gems, policy.allowed_gems);
        assert!(policy.uses_full_pool());
        assert_eq!(validate_level(row.level).unwrap(), row.band);
        assert_eq!(
            max_dimensions_for_level(row.level).unwrap(),
            (row.max_w, row.max_h)
        );
        assert_eq!(spare_range_for_level(row.level).unwrap(), row.spare);
        assert_eq!(
            allowed_gems_for_level(row.level).unwrap().symbols(),
            row.allowed.chars().collect::<Vec<_>>()
        );
        // Spare 1 is always legal in Standard and Strict.
        for mode in [SelectionMode::Standard, SelectionMode::Strict] {
            let p = evaluate_policy(&base_input(row.level, 1, 1, 1, mode)).unwrap();
            assert_eq!(p.mode, mode);
            assert_eq!(p.spare, 1);
        }
        // Tight requires spare 0 and is legal only where spare 0 is permitted.
        let tight = evaluate_policy(&base_input(row.level, 1, 1, 0, SelectionMode::Tight));
        if row.tight_ok {
            let p = tight.unwrap();
            assert_eq!(p.mode, SelectionMode::Tight);
            assert_eq!(p.spare, 0);
        } else {
            assert_eq!(
                tight.unwrap_err(),
                PolicyError::TightNotAllowed { level: row.level }
            );
        }
        // Max spare in band accepted; one beyond rejected.
        let (_, max_spare) = row.spare;
        let top = evaluate_policy(&base_input(
            row.level,
            1,
            1,
            max_spare,
            SelectionMode::Standard,
        ))
        .unwrap();
        assert_eq!(top.spare, max_spare);
        if max_spare >= 1 {
            let over = evaluate_policy(&base_input(
                row.level,
                1,
                1,
                max_spare + 1,
                SelectionMode::Standard,
            ))
            .unwrap_err();
            assert_eq!(
                over,
                PolicyError::SpareNotAllowed {
                    spare: max_spare + 1,
                    min: row.spare.0,
                    max: row.spare.1,
                },
                "level {}",
                row.level
            );
        }
        // Smaller positive boards are always accepted.
        let small =
            evaluate_policy(&base_input(row.level, 3, 2, 1, SelectionMode::Standard)).unwrap();
        assert_eq!((small.width, small.height), (3, 2));
    }
}

#[test]
fn lowest_level_and_overflow_boundaries() {
    let p = evaluate_policy(&base_input(1, 18, 16, 2, SelectionMode::Standard)).unwrap();
    assert_eq!(p.band, CampaignBand::Frozen);
    assert_eq!(p.difficulty_name(), "Frozen");
    assert_eq!(p.allowed_gems.symbols(), vec!['s', 'r', 'g', 'a']);
    assert_eq!(p.max_width, 18);
    assert_eq!(p.max_height, 16);
    assert_eq!((p.min_spare, p.max_spare), (0, 2));

    assert_eq!(
        evaluate_policy(&base_input(0, 1, 1, 1, SelectionMode::Standard)).unwrap_err(),
        PolicyError::ZeroLevel
    );
    assert_eq!(
        evaluate_policy(&base_input(255, 1, 1, 1, SelectionMode::Standard)).unwrap_err(),
        PolicyError::LevelOverflow(255)
    );
    assert_eq!(
        evaluate_policy(&base_input(u32::MAX, 1, 1, 1, SelectionMode::Standard)).unwrap_err(),
        PolicyError::LevelOverflow(u32::MAX)
    );
    assert_eq!(validate_level(254).unwrap(), CampaignBand::Master);
}

#[test]
fn reordered_slots_and_collections_yield_identical_policy() {
    let a = base_input(50, 24, 20, 1, SelectionMode::Standard)
        .with_collection("Alpha")
        .with_slot(3)
        .with_gems(&['a', 't', 's']);
    let b = base_input(50, 24, 20, 1, SelectionMode::Standard)
        .with_collection("Zeta")
        .with_slot(17)
        .with_gems(&['s', 'a', 't']);
    let c = base_input(50, 24, 20, 1, SelectionMode::Standard)
        .with_collection("Zeta")
        .with_slot(1)
        .with_gems(&['s', 'a', 't']);
    let pa = a.evaluate().unwrap();
    let pb = b.evaluate().unwrap();
    let pc = c.evaluate().unwrap();
    assert_eq!(pa, pb);
    assert_eq!(pa, pc);
    // Requested ordering is canonicalized deterministically.
    assert_eq!(pa.requested_gems.symbols(), vec!['s', 'a', 't']);
    assert!(!pa.uses_full_pool());
    // Slot/collection are carried separately on the input, not in policy.
    assert_eq!(a.physical_slot, Some(3));
    assert_eq!(b.collection.as_deref(), Some("Zeta"));
    // Policy not influenced by collection/slot, even when absent.
    let bare = base_input(50, 24, 20, 1, SelectionMode::Standard).with_gems(&['s', 'a', 't']);
    assert_eq!(bare.evaluate().unwrap(), pa);
}

#[test]
fn accepts_smaller_accepts_but_rejects_each_oversized_axis() {
    for row in ROWS {
        // Smaller positive board accepted across both axes.
        let ok = evaluate_policy(&base_input(row.level, 1, 1, 1, SelectionMode::Standard)).unwrap();
        assert_eq!((ok.width, ok.height), (1, 1));
        let ok2 = evaluate_policy(&base_input(
            row.level,
            row.max_w - 1,
            row.max_h - 1,
            1,
            SelectionMode::Standard,
        ))
        .unwrap();
        assert_eq!((ok2.width, ok2.height), (row.max_w - 1, row.max_h - 1));

        let wide = evaluate_policy(&base_input(
            row.level,
            row.max_w + 1,
            2,
            1,
            SelectionMode::Standard,
        ))
        .unwrap_err();
        assert_eq!(
            wide,
            PolicyError::OversizedWidth {
                width: row.max_w + 1,
                max: row.max_w,
            },
            "level {}",
            row.level
        );
        let tall = evaluate_policy(&base_input(
            row.level,
            2,
            row.max_h + 1,
            1,
            SelectionMode::Standard,
        ))
        .unwrap_err();
        assert_eq!(
            tall,
            PolicyError::OversizedHeight {
                height: row.max_h + 1,
                max: row.max_h,
            },
            "level {}",
            row.level
        );
    }
}

#[test]
fn area_over_900_rejected() {
    let err = evaluate_policy(&base_input(80, 31, 31, 1, SelectionMode::Standard)).unwrap_err();
    assert_eq!(
        err,
        PolicyError::AreaExceeded {
            width: 31,
            height: 31,
            max_cells: 900,
        }
    );
    let err = evaluate_policy(&base_input(80, 30, 31, 1, SelectionMode::Standard)).unwrap_err();
    assert_eq!(
        err,
        PolicyError::AreaExceeded {
            width: 30,
            height: 31,
            max_cells: 900,
        }
    );
    // 30x30 = 900 exactly is the accepted maximum.
    let ok = evaluate_policy(&base_input(80, 30, 30, 1, SelectionMode::Standard)).unwrap();
    assert_eq!((ok.width, ok.height), (30, 30));
}

#[test]
fn gem_subsets_validated_and_canonicalized() {
    // Allowed mix at 50s: originals + Topaz.
    let p = evaluate_policy(
        &base_input(59, 10, 10, 1, SelectionMode::Standard).with_gems(&['t', 'g', 's', 'r', 'a']),
    )
    .unwrap();
    assert_eq!(p.requested_gems.symbols(), vec!['s', 'r', 'g', 'a', 't']);
    assert!(p.requested_gems.is_subset_of(p.allowed_gems));
    let mix =
        evaluate_policy(&base_input(50, 10, 10, 1, SelectionMode::Standard).with_gems(&['t', 's']))
            .unwrap();
    assert_eq!(mix.requested_gems.symbols(), vec!['s', 't']);
    // All seven at 80+.
    let all = evaluate_policy(
        &base_input(80, 20, 20, 1, SelectionMode::Standard)
            .with_gems(&['w', 'q', 't', 'a', 'g', 'r', 's']),
    )
    .unwrap();
    assert_eq!(
        all.requested_gems.symbols(),
        vec!['s', 'r', 'g', 'a', 't', 'q', 'w']
    );
    assert!(all.uses_full_pool());

    assert_eq!(
        evaluate_policy(&base_input(50, 10, 10, 1, SelectionMode::Standard).with_gems(&[]))
            .unwrap_err(),
        PolicyError::EmptyGemSubset
    );
    assert_eq!(
        evaluate_policy(&base_input(50, 10, 10, 1, SelectionMode::Standard).with_gems(&['x']))
            .unwrap_err(),
        PolicyError::InvalidGem('x')
    );
    assert_eq!(
        evaluate_policy(
            &base_input(50, 10, 10, 1, SelectionMode::Standard).with_gems(&['s', 't', 's'])
        )
        .unwrap_err(),
        PolicyError::DuplicateGem('s')
    );
    // Early specials rejected.
    for (level, gem) in [(49, 't'), (59, 'q'), (69, 'w')] {
        assert_eq!(
            evaluate_policy(
                &base_input(level, 10, 10, 1, SelectionMode::Standard).with_gems(&[gem])
            )
            .unwrap_err(),
            PolicyError::GemNotUnlocked { gem, level },
            "level {} gem {}",
            level,
            gem
        );
    }
    // Each unlock becomes available at its band start.
    assert!(
        evaluate_policy(&base_input(50, 10, 10, 1, SelectionMode::Standard).with_gems(&['t']))
            .is_ok()
    );
    assert!(
        evaluate_policy(&base_input(60, 10, 10, 1, SelectionMode::Standard).with_gems(&['q']))
            .is_ok()
    );
    assert!(
        evaluate_policy(&base_input(70, 10, 10, 1, SelectionMode::Standard).with_gems(&['w']))
            .is_ok()
    );
}

#[test]
fn spare_budgets_and_modes_rejected_clearly() {
    // 50-79 require spare exactly 1 for Standard/Strict and forbid Tight.
    for level in [50, 59, 60, 69, 70, 79] {
        for mode in [SelectionMode::Standard, SelectionMode::Strict] {
            assert_eq!(
                evaluate_policy(&base_input(level, 10, 10, 0, mode)).unwrap_err(),
                PolicyError::SpareNotAllowed {
                    spare: 0,
                    min: 1,
                    max: 1
                }
            );
            assert_eq!(
                evaluate_policy(&base_input(level, 10, 10, 2, mode)).unwrap_err(),
                PolicyError::SpareNotAllowed {
                    spare: 2,
                    min: 1,
                    max: 1
                }
            );
            assert!(evaluate_policy(&base_input(level, 10, 10, 1, mode)).is_ok());
        }
        assert_eq!(
            evaluate_policy(&base_input(level, 10, 10, 0, SelectionMode::Tight)).unwrap_err(),
            PolicyError::TightNotAllowed { level }
        );
    }
    // Tight with nonzero spare mismatch.
    assert_eq!(
        evaluate_policy(&base_input(43, 10, 10, 1, SelectionMode::Tight)).unwrap_err(),
        PolicyError::ModeSpareMismatch {
            mode: SelectionMode::Tight,
            spare: 1,
        }
    );
    // Standard/Strict with spare 0 rejected where band permits spare 0.
    for level in [1, 42, 43, 49, 80] {
        for mode in [SelectionMode::Standard, SelectionMode::Strict] {
            assert_eq!(
                evaluate_policy(&base_input(level, 10, 10, 0, mode)).unwrap_err(),
                PolicyError::ModeSpareMismatch { mode, spare: 0 }
            );
        }
        assert!(evaluate_policy(&base_input(level, 10, 10, 0, SelectionMode::Tight)).is_ok());
    }
    // Frozen permits spare 2 but not 3.
    assert!(evaluate_policy(&base_input(42, 10, 10, 2, SelectionMode::Standard)).is_ok());
    assert_eq!(
        evaluate_policy(&base_input(42, 10, 10, 3, SelectionMode::Standard)).unwrap_err(),
        PolicyError::SpareNotAllowed {
            spare: 3,
            min: 0,
            max: 2
        }
    );
    // Expert/Master permit 1 but not 2.
    for level in [43, 49, 80, 254] {
        assert!(evaluate_policy(&base_input(level, 10, 10, 1, SelectionMode::Standard)).is_ok());
        assert_eq!(
            evaluate_policy(&base_input(level, 10, 10, 2, SelectionMode::Standard)).unwrap_err(),
            PolicyError::SpareNotAllowed {
                spare: 2,
                min: 0,
                max: 1
            }
        );
    }
    // Spare >254 overflow.
    assert_eq!(
        evaluate_policy(&base_input(50, 10, 10, 255, SelectionMode::Standard)).unwrap_err(),
        PolicyError::SpareOverflow(255)
    );
    assert_eq!(
        evaluate_policy(&base_input(50, 10, 10, u32::MAX, SelectionMode::Standard)).unwrap_err(),
        PolicyError::SpareOverflow(u32::MAX)
    );
}

#[test]
fn missing_zero_and_overflow_numbers_rejected() {
    let empty = PolicyInput::default();
    assert_eq!(
        evaluate_policy(&empty).unwrap_err(),
        PolicyError::MissingField(PolicyField::Level)
    );
    let mut input = base_input(50, 10, 10, 1, SelectionMode::Standard);
    input.width = None;
    assert_eq!(
        evaluate_policy(&input).unwrap_err(),
        PolicyError::MissingField(PolicyField::Width)
    );
    let mut input = base_input(50, 10, 10, 1, SelectionMode::Standard);
    input.height = None;
    assert_eq!(
        evaluate_policy(&input).unwrap_err(),
        PolicyError::MissingField(PolicyField::Height)
    );
    let mut input = base_input(50, 10, 10, 1, SelectionMode::Standard);
    input.spare = None;
    assert_eq!(
        evaluate_policy(&input).unwrap_err(),
        PolicyError::MissingField(PolicyField::Spare)
    );
    let mut input = base_input(50, 10, 10, 1, SelectionMode::Standard);
    input.mode = None;
    assert_eq!(
        evaluate_policy(&input).unwrap_err(),
        PolicyError::MissingField(PolicyField::Mode)
    );

    assert_eq!(
        evaluate_policy(&base_input(50, 0, 10, 1, SelectionMode::Standard)).unwrap_err(),
        PolicyError::ZeroWidth
    );
    assert_eq!(
        evaluate_policy(&base_input(50, 10, 0, 1, SelectionMode::Standard)).unwrap_err(),
        PolicyError::ZeroHeight
    );
    assert_eq!(
        evaluate_policy(&base_input(50, 255, 10, 1, SelectionMode::Standard)).unwrap_err(),
        PolicyError::WidthOverflow(255)
    );
    assert_eq!(
        evaluate_policy(&base_input(50, 10, 255, 1, SelectionMode::Standard)).unwrap_err(),
        PolicyError::HeightOverflow(255)
    );
    assert_eq!(
        evaluate_policy(&base_input(50, u32::MAX, 10, 1, SelectionMode::Standard)).unwrap_err(),
        PolicyError::WidthOverflow(u32::MAX)
    );
    assert_eq!(
        evaluate_policy(&base_input(50, 10, u32::MAX, 1, SelectionMode::Standard)).unwrap_err(),
        PolicyError::HeightOverflow(u32::MAX)
    );
}

#[test]
fn standard_super_expert_budget_is_minimum_plus_one() {
    let policy = evaluate_policy(&base_input(50, 24, 20, 1, SelectionMode::Standard)).unwrap();
    assert_eq!(policy.spare, 1);
    for minimum in 0..=MAX_ENERGY as u32 - 1 {
        let budget = policy.budget_for_minimum(minimum).unwrap();
        assert_eq!(budget as u32, minimum + 1);
        assert_eq!(budget, budget_for_minimum(minimum, 1).unwrap());
    }
    assert_eq!(
        policy.budget_for_minimum(MAX_ENERGY as u32).unwrap_err(),
        PolicyError::BudgetOverflow {
            minimum: MAX_ENERGY as u32,
            spare: 1,
            max: MAX_ENERGY as u32,
        }
    );
    assert_eq!(budget_for_minimum(10, 1).unwrap(), 11);
    assert_eq!(budget_for_minimum(254, 0).unwrap(), 254);
    assert_eq!(
        budget_for_minimum(253, 2).unwrap_err(),
        PolicyError::BudgetOverflow {
            minimum: 253,
            spare: 2,
            max: MAX_ENERGY as u32,
        }
    );
    assert_eq!(
        budget_for_minimum(255, 0).unwrap_err(),
        PolicyError::BudgetOverflow {
            minimum: 255,
            spare: 0,
            max: MAX_ENERGY as u32,
        }
    );
    assert!(budget_for_minimum(u32::MAX, u32::MAX).is_err());
}

#[test]
fn strategy_bands_are_tunable_metrics_distinct_from_validation() {
    assert_eq!(StrategyBand::ALL.len(), 5);
    assert_eq!(StrategyBand::Beginner.min_paid_cuts(), 10);
    assert_eq!(StrategyBand::Beginner.max_paid_cuts(), None);
    assert_eq!(StrategyBand::Medium.min_paid_cuts(), 5);
    assert_eq!(StrategyBand::Medium.max_paid_cuts(), Some(20));
    assert_eq!(StrategyBand::Expert.min_paid_cuts(), 3);
    assert_eq!(StrategyBand::Expert.max_paid_cuts(), Some(10));
    assert_eq!(StrategyBand::SuperExpert.min_paid_cuts(), 2);
    assert_eq!(StrategyBand::SuperExpert.max_paid_cuts(), Some(6));
    assert_eq!(StrategyBand::Master.min_paid_cuts(), 1);
    assert_eq!(StrategyBand::Master.max_paid_cuts(), Some(4));

    assert!(StrategyBand::Beginner.allows_paid_cuts(10));
    assert!(StrategyBand::Beginner.allows_paid_cuts(100));
    assert!(!StrategyBand::Beginner.allows_paid_cuts(9));
    assert!(StrategyBand::Medium.allows_paid_cuts(5));
    assert!(StrategyBand::Medium.allows_paid_cuts(20));
    assert!(!StrategyBand::Medium.allows_paid_cuts(4));
    assert!(!StrategyBand::Medium.allows_paid_cuts(21));
    assert!(StrategyBand::Expert.allows_paid_cuts(3));
    assert!(StrategyBand::Expert.allows_paid_cuts(10));
    assert!(!StrategyBand::Expert.allows_paid_cuts(11));
    assert!(StrategyBand::SuperExpert.allows_paid_cuts(2));
    assert!(StrategyBand::SuperExpert.allows_paid_cuts(6));
    assert!(!StrategyBand::SuperExpert.allows_paid_cuts(7));
    assert!(StrategyBand::Master.allows_paid_cuts(1));
    assert!(StrategyBand::Master.allows_paid_cuts(4));
    assert!(!StrategyBand::Master.allows_paid_cuts(0));
    assert!(!StrategyBand::Master.allows_paid_cuts(5));
    let names: Vec<&str> = StrategyBand::ALL.iter().map(|b| b.name()).collect();
    assert_eq!(
        names,
        vec!["Beginner", "Medium", "Expert", "Super Expert", "Master"]
    );

    // Strategy ranges do not gate hard unlocks or size validation.
    let policy = evaluate_policy(&base_input(50, 24, 20, 1, SelectionMode::Standard)).unwrap();
    assert_eq!(policy.allowed_gems.symbols(), vec!['s', 'r', 'g', 'a', 't']);
    assert_eq!((policy.max_width, policy.max_height), (24, 20));
    // A board that fits Master but not Expert fails on size, regardless of cuts.
    let err = evaluate_policy(&base_input(49, 24, 20, 1, SelectionMode::Standard)).unwrap_err();
    assert_eq!(err, PolicyError::OversizedWidth { width: 24, max: 18 });
}

#[test]
fn deterministic_error_equality_and_messages() {
    let a = evaluate_policy(&base_input(50, 0, 10, 1, SelectionMode::Standard)).unwrap_err();
    let b = evaluate_policy(&base_input(50, 0, 10, 1, SelectionMode::Standard)).unwrap_err();
    assert_eq!(a, b);
    assert_eq!(a.to_string(), "width must be at least 1");

    let cases = [
        (
            PolicyError::MissingField(PolicyField::Level),
            "missing level",
        ),
        (PolicyError::ZeroLevel, "level must be at least 1"),
        (
            PolicyError::LevelOverflow(255),
            "level 255 exceeds maximum 254",
        ),
        (PolicyError::ZeroWidth, "width must be at least 1"),
        (PolicyError::ZeroHeight, "height must be at least 1"),
        (
            PolicyError::WidthOverflow(255),
            "width 255 exceeds maximum representable 254",
        ),
        (
            PolicyError::HeightOverflow(255),
            "height 255 exceeds maximum representable 254",
        ),
        (
            PolicyError::OversizedWidth { width: 19, max: 18 },
            "width 19 exceeds band maximum 18",
        ),
        (
            PolicyError::OversizedHeight {
                height: 17,
                max: 16,
            },
            "height 17 exceeds band maximum 16",
        ),
        (
            PolicyError::AreaExceeded {
                width: 31,
                height: 31,
                max_cells: 900,
            },
            "board area 31x31 exceeds the 900-cell limit",
        ),
        (PolicyError::EmptyGemSubset, "gem subset must not be empty"),
        (PolicyError::InvalidGem('x'), "invalid gem symbol 'x'"),
        (PolicyError::DuplicateGem('s'), "duplicate gem symbol 's'"),
        (
            PolicyError::GemNotUnlocked {
                gem: 't',
                level: 49,
            },
            "gem 't' is not unlocked at level 49",
        ),
        (
            PolicyError::SpareOverflow(255),
            "spare energy 255 exceeds maximum 254",
        ),
        (
            PolicyError::SpareNotAllowed {
                spare: 2,
                min: 0,
                max: 1,
            },
            "spare energy 2 is outside allowed range 0..=1",
        ),
        (
            PolicyError::ModeSpareMismatch {
                mode: SelectionMode::Tight,
                spare: 1,
            },
            "selection mode tight is incompatible with spare energy 1",
        ),
        (
            PolicyError::TightNotAllowed { level: 50 },
            "tight selection mode is not allowed at level 50",
        ),
        (
            PolicyError::BudgetOverflow {
                minimum: 254,
                spare: 1,
                max: 254,
            },
            "energy budget 254+1=255 exceeds maximum 254",
        ),
    ];
    for (err, message) in cases {
        assert_eq!(err, err);
        assert_eq!(err.to_string(), message);
    }
}

#[test]
fn legacy_profile_defaults_unchanged() {
    // Read-only regression guard: adding campaign policy must not alter
    // existing generator/evaluation profile defaults.
    assert_eq!(Profile::Learn.default_spare_energy(), 2);
    assert_eq!(Profile::Practice.default_spare_energy(), 1);
    assert_eq!(Profile::Challenge.default_spare_energy(), 0);
    assert_eq!(Profile::Deep.default_spare_energy(), 0);

    assert_eq!(Profile::Learn.default_width(), 9);
    assert_eq!(Profile::Practice.default_width(), 9);
    assert_eq!(Profile::Challenge.default_width(), 12);
    assert_eq!(Profile::Deep.default_width(), 18);
    assert_eq!(Profile::Learn.default_height(), 8);
    assert_eq!(Profile::Practice.default_height(), 8);
    assert_eq!(Profile::Challenge.default_height(), 10);
    assert_eq!(Profile::Deep.default_height(), 16);

    assert_eq!(Profile::Learn.default_min_paid_cuts(), 2);
    assert_eq!(Profile::Practice.default_min_paid_cuts(), 4);
    assert_eq!(Profile::Challenge.default_min_paid_cuts(), 6);
    assert_eq!(Profile::Deep.default_min_paid_cuts(), 9);
    assert_eq!(Profile::Learn.default_max_paid_cuts(), 6);
    assert_eq!(Profile::Practice.default_max_paid_cuts(), 9);
    assert_eq!(Profile::Challenge.default_max_paid_cuts(), 12);
    assert_eq!(Profile::Deep.default_max_paid_cuts(), 18);
    assert_eq!(Profile::Learn.default_min_critical_choices(), 0);
    assert_eq!(Profile::Practice.default_min_critical_choices(), 1);
    assert_eq!(Profile::Challenge.default_min_critical_choices(), 2);
    assert_eq!(Profile::Deep.default_min_critical_choices(), 3);
    assert_eq!(Profile::Learn.default_max_consecutive_forced(), None);
    assert!(!Profile::Learn.default_effect_required());
    assert!(Profile::Practice.default_effect_required());
    assert!(Profile::Challenge.default_effect_required());
    assert!(Profile::Deep.default_effect_required());
    assert_eq!(Profile::ALL.len(), 4);
    assert_eq!(
        Profile::ALL.map(Profile::name),
        ["Learn", "Practice", "Challenge", "Deep"]
    );
}

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use coreward_puzzles::{
    analyze_board, apply_strike, apply_strike_with_disabled, parse_fixture, preview_strike,
    preview_strike_with_disabled, replay_route, solve_board, solve_board_with_disabled_effect,
    AnalysisOptions, Board, ChildStatus, Dir, EffectStatus, Mask, NodeMetrics, ProofPass,
    RootStatus, SolveStatus, State, Tile, MASK_WORDS,
};

fn parse(text: &str) -> Board {
    Board::parse(text).expect("board parses")
}

// ---------------------------------------------------------------------------
// Independent tiny-board oracle.
//
// Uses only rules primitives and its own flood fill / grouping / recursion.
// It does not call the production analysis or solver helper functions.
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
struct OracleMetrics {
    min_cuts: u32,
    max_cuts: u32,
    critical_min: u32,
    longest_forced_prefix: u32,
    longest_forced_run: u32,
    viable_outcomes: u32,
    total_outcomes: u32,
    equivalent_cuts: u32,
    local_critical: bool,
    local_forced: bool,
}

impl OracleMetrics {
    fn zero() -> OracleMetrics {
        OracleMetrics {
            min_cuts: 0,
            max_cuts: 0,
            critical_min: 0,
            longest_forced_prefix: 0,
            longest_forced_run: 0,
            viable_outcomes: 0,
            total_outcomes: 0,
            equivalent_cuts: 0,
            local_critical: false,
            local_forced: false,
        }
    }

    fn from_node(metrics: &NodeMetrics) -> OracleMetrics {
        OracleMetrics {
            min_cuts: metrics.min_cuts,
            max_cuts: metrics.max_cuts,
            critical_min: metrics.critical_min,
            longest_forced_prefix: metrics.longest_forced_prefix,
            longest_forced_run: metrics.longest_forced_run,
            viable_outcomes: metrics.viable_outcomes,
            total_outcomes: metrics.total_outcomes,
            equivalent_cuts: metrics.equivalent_cuts,
            local_critical: metrics.local_critical,
            local_forced: metrics.local_forced,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum OracleOutcome {
    Win(OracleMetrics),
    Lose,
    Unknown,
}

fn oracle_is_open(board: &Board, cleared: Mask, index: u16) -> bool {
    match board.tile(index) {
        Some(Tile::Start) | Some(Tile::Exit) | Some(Tile::Tunnel) => true,
        Some(Tile::Bedrock) | None => false,
        Some(_) => cleared.get(index),
    }
}

fn oracle_reachable(board: &Board, cleared: Mask, from: u16) -> Mask {
    let mut seen = Mask::new();
    if !oracle_is_open(board, cleared, from) {
        return seen;
    }
    let mut stack = vec![from];
    seen.set(from);
    while let Some(cell) = stack.pop() {
        for dir in Dir::ALL {
            if let Some(next) = board.neighbors(cell, dir) {
                if !seen.get(next) && oracle_is_open(board, cleared, next) {
                    seen.set(next);
                    stack.push(next);
                }
            }
        }
    }
    seen
}

fn oracle_rep(board: &Board, cleared: Mask, pos: u16) -> u16 {
    let reach = oracle_reachable(board, cleared, pos);
    let cells = board.width as u16 * board.height as u16;
    for index in 0..cells {
        if reach.get(index) {
            return index;
        }
    }
    pos
}

fn oracle_opposite(dir: Dir) -> Dir {
    match dir {
        Dir::U => Dir::D,
        Dir::R => Dir::L,
        Dir::D => Dir::U,
        Dir::L => Dir::R,
    }
}

#[derive(Clone, Copy, Debug)]
struct OracleGroup {
    cost: u16,
    new_cleared: Mask,
    new_rep: u16,
    equivalent_count: u32,
}

fn oracle_groups(board: &Board, cleared: Mask, rep: u16, energy: u16) -> Vec<OracleGroup> {
    let reach = oracle_reachable(board, cleared, rep);
    let cells = board.width as u16 * board.height as u16;
    let mut groups: Vec<OracleGroup> = Vec::new();
    let mut index: HashMap<([u64; MASK_WORDS], u16, u16), usize> = HashMap::new();
    for origin in 0..cells {
        let Some(tile) = board.tile(origin) else {
            continue;
        };
        if matches!(tile, Tile::Start | Tile::Exit | Tile::Bedrock) || cleared.get(origin) {
            continue;
        }
        for dir in Dir::ALL {
            let Some(firing_cell) = board.neighbors(origin, oracle_opposite(dir)) else {
                continue;
            };
            if !reach.get(firing_cell) {
                continue;
            }
            let before = State {
                pos: firing_cell,
                cleared,
                energy,
            };
            let Ok(preview) = preview_strike(board, &before, dir) else {
                continue;
            };
            if preview.cost > energy {
                continue;
            }
            let Ok(outcome) = apply_strike(board, &before, dir) else {
                continue;
            };
            let new_cleared = outcome.state.cleared;
            let new_rep = oracle_rep(board, new_cleared, preview.origin);
            let key = (*new_cleared.words(), new_rep, preview.cost);
            if let Some(&existing) = index.get(&key) {
                groups[existing].equivalent_count += 1;
            } else {
                let position = groups.len();
                index.insert(key, position);
                groups.push(OracleGroup {
                    cost: preview.cost,
                    new_cleared,
                    new_rep,
                    equivalent_count: 1,
                });
            }
        }
    }
    groups
}

struct Oracle {
    crystals: Vec<u16>,
    limit: usize,
    memo: HashMap<([u64; MASK_WORDS], u16, u16), Option<OracleOutcome>>,
}

impl Oracle {
    fn new(board: &Board, limit: usize) -> Oracle {
        let crystals = board
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, tile)| tile.is_crystal())
            .map(|(index, _)| index as u16)
            .collect();
        Oracle {
            crystals,
            limit,
            memo: HashMap::new(),
        }
    }

    fn all_cleared(&self, cleared: Mask) -> bool {
        self.crystals.iter().all(|&index| cleared.get(index))
    }

    fn eval(&mut self, board: &Board, cleared: Mask, rep: u16, energy: u16) -> OracleOutcome {
        let key = (*cleared.words(), rep, energy);
        if let Some(entry) = self.memo.get(&key) {
            return match entry {
                Some(outcome) => outcome.clone(),
                None => OracleOutcome::Unknown,
            };
        }
        if self.memo.len() >= self.limit {
            return OracleOutcome::Unknown;
        }
        self.memo.insert(key, None);
        let outcome = self.eval_new(board, cleared, rep, energy);
        self.memo.insert(key, Some(outcome.clone()));
        outcome
    }

    fn eval_new(&mut self, board: &Board, cleared: Mask, rep: u16, energy: u16) -> OracleOutcome {
        if self.all_cleared(cleared) && oracle_reachable(board, cleared, rep).get(board.exit) {
            return OracleOutcome::Win(OracleMetrics::zero());
        }
        let groups = oracle_groups(board, cleared, rep, energy);
        if groups.is_empty() {
            return OracleOutcome::Lose;
        }
        let total_outcomes = groups.len() as u32;
        let equivalent_cuts: u32 = groups.iter().map(|group| group.equivalent_count).sum();
        let local_forced = total_outcomes == 1;

        let mut children = Vec::new();
        for group in &groups {
            let child = self.eval(board, group.new_cleared, group.new_rep, energy - group.cost);
            if matches!(child, OracleOutcome::Unknown) {
                return OracleOutcome::Unknown;
            }
            children.push((*group, child));
        }

        let viable_count = children
            .iter()
            .filter(|(_, child)| matches!(child, OracleOutcome::Win(_)))
            .count() as u32;
        if viable_count == 0 {
            return OracleOutcome::Lose;
        }
        let sole_viable_cost = if viable_count == 1 {
            children
                .iter()
                .find(|(_, child)| matches!(child, OracleOutcome::Win(_)))
                .map(|(group, _)| group.cost)
        } else {
            None
        };
        let local_critical = match sole_viable_cost {
            Some(cost) => children
                .iter()
                .any(|(group, child)| matches!(child, OracleOutcome::Lose) && group.cost <= cost),
            None => false,
        };

        let mut min_cuts = u32::MAX;
        let mut max_cuts = 0u32;
        let mut critical_min = u32::MAX;
        let mut max_prefix = 0u32;
        let mut max_run = 0u32;
        for (_, child) in &children {
            let OracleOutcome::Win(metrics) = child else {
                continue;
            };
            min_cuts = min_cuts.min(1 + metrics.min_cuts);
            max_cuts = max_cuts.max(1 + metrics.max_cuts);
            critical_min = critical_min.min((local_critical as u32) + metrics.critical_min);
            max_prefix = max_prefix.max(metrics.longest_forced_prefix);
            max_run = max_run.max(metrics.longest_forced_run);
        }

        OracleOutcome::Win(OracleMetrics {
            min_cuts,
            max_cuts,
            critical_min,
            longest_forced_prefix: if local_forced { 1 + max_prefix } else { 0 },
            longest_forced_run: if local_forced {
                std::cmp::max(1 + max_prefix, max_run)
            } else {
                max_run
            },
            viable_outcomes: viable_count,
            total_outcomes,
            equivalent_cuts,
            local_critical,
            local_forced,
        })
    }
}

fn compare_oracle(board: &Board, budget: u16) {
    let analysis = analyze_board(board, budget, None, &AnalysisOptions::default());
    let mut oracle = Oracle::new(board, usize::MAX);
    let root_rep = oracle_rep(board, Mask::new(), board.start);
    let expected = oracle.eval(board, Mask::new(), root_rep, budget);
    match &analysis.root_status {
        RootStatus::Win(metrics) => {
            assert_eq!(
                expected,
                OracleOutcome::Win(OracleMetrics::from_node(metrics)),
                "oracle mismatch on\n{}\nbudget {budget}",
                board.rows().join("\n")
            );
            assert_eq!(analysis.metrics, Some(*metrics));
            let planned_viable = analysis
                .root_branches
                .iter()
                .filter(|branch| branch.viable)
                .count() as u32;
            assert_eq!(planned_viable, metrics.viable_outcomes);
            assert_eq!(analysis.root_branches.len() as u32, metrics.total_outcomes);
        }
        RootStatus::Lose => assert_eq!(
            expected,
            OracleOutcome::Lose,
            "oracle mismatch on\n{}\nbudget {budget}",
            board.rows().join("\n")
        ),
        RootStatus::Unknown => assert_eq!(
            expected,
            OracleOutcome::Unknown,
            "oracle mismatch on\n{}\nbudget {budget}",
            board.rows().join("\n")
        ),
    }
}

fn assert_witness_wins(
    board: &Board,
    budget: u16,
    analysis: &coreward_puzzles::DifficultyAnalysis,
) {
    let witness = analysis.witness.as_ref().expect("witness");
    let replay = replay_route(board, budget, &witness.route, false)
        .unwrap_or_else(|err| panic!("witness route {:?} failed: {err}", witness.route));
    assert!(replay.won, "witness route did not win: {replay:?}");
    assert_eq!(replay.paid_cuts, witness.paid_cuts);
    assert_eq!(replay.state.energy, witness.remaining_energy);
    assert_eq!(witness.remaining_energy, budget - replay.spent);
    if let RootStatus::Win(metrics) = &analysis.root_status {
        assert_eq!(witness.paid_cuts, metrics.min_cuts);
        assert_eq!(witness.critical_choices, metrics.critical_min);
        assert!(witness.paid_cuts <= metrics.max_cuts);
    }
}

#[test]
fn independent_exhaustive_oracle_matches_metrics_on_tiny_boards() {
    let cases: [(&str, &str, u16); 11] = [
        ("forced_chain", "@ds>", 2),
        ("critical_choice_budget2", "@ds>\nd###", 2),
        ("critical_choice_budget3_bypass", "@ds>\nd###", 3),
        ("critical_choice_budget1_lose", "@ds>\nd###", 1),
        (
            "emerald_direction",
            "#####\n#@d##\n#dgd#\n##>##\n#####\n",
            2,
        ),
        ("ruby_blast", "#####\n#@r##\n#ddd#\n##>##\n#####\n", 1),
        (
            "disconnected_cavity",
            "######\n###s>#\n#@r#d#\n#dddd#\n######\n######\n",
            3,
        ),
        (
            "walled_impossible_active",
            "#####\n#@s##\n#####\n#>s##\n#####\n",
            2,
        ),
        ("ruby_budget_optional_effect", "###\n@rr\n#>#\n", 2),
        ("tunnel_walk_free_then_crystal", "@.s>", 1),
        ("amethyst_clockwise_relay", "@ra\nd>d", 1),
    ];

    for (name, text, budget) in cases {
        let board = parse(text);
        println!("oracle case {name} budget={budget}");
        compare_oracle(&board, budget);
    }
}

#[test]
fn forced_chain_reports_two_forced_cuts_and_zero_critical() {
    let board = parse("@ds>");
    let analysis = analyze_board(&board, 2, None, &AnalysisOptions::default());
    assert_eq!(analysis.minimum, Some(2));
    assert!(!analysis.shortfall);
    assert!(!analysis.optimal_incomplete);
    assert!(analysis.incomplete_passes.is_empty());
    match analysis.root_status {
        RootStatus::Win(metrics) => {
            assert_eq!(metrics.min_cuts, 2);
            assert_eq!(metrics.max_cuts, 2);
            assert_eq!(metrics.critical_min, 0);
            assert_eq!(metrics.longest_forced_prefix, 2);
            assert_eq!(metrics.longest_forced_run, 2);
            assert_eq!(metrics.viable_outcomes, 1);
            assert_eq!(metrics.total_outcomes, 1);
            assert_eq!(metrics.equivalent_cuts, 1);
            assert!(metrics.local_forced);
            assert!(!metrics.local_critical);
        }
        other => panic!("expected win, got {other:?}"),
    }
    let witness = analysis.witness.as_ref().expect("witness");
    assert_eq!(witness.critical_choices, 0);
    assert_eq!(witness.paid_cuts, 2);
    assert_eq!(witness.remaining_energy, 0);
    assert_witness_wins(&board, 2, &analysis);
    compare_oracle(&board, 2);
}

#[test]
fn critical_choice_disappears_with_one_extra_energy_and_detour() {
    let board = parse("@ds>\nd###");

    let tight = analyze_board(&board, 2, None, &AnalysisOptions::default());
    assert_eq!(tight.minimum, Some(2));
    assert!(!tight.shortfall);
    match tight.root_status {
        RootStatus::Win(metrics) => {
            assert_eq!(metrics.min_cuts, 2);
            assert_eq!(metrics.max_cuts, 2);
            assert_eq!(metrics.critical_min, 2);
            assert_eq!(metrics.longest_forced_prefix, 0);
            assert_eq!(metrics.longest_forced_run, 0);
            assert_eq!(metrics.viable_outcomes, 1);
            assert_eq!(metrics.total_outcomes, 2);
            assert_eq!(metrics.equivalent_cuts, 2);
            assert!(metrics.local_critical);
            assert!(!metrics.local_forced);
        }
        other => panic!("expected win, got {other:?}"),
    }
    assert_eq!(tight.root_branches.len(), 2);
    assert_eq!(tight.root_branches[0].origin, 1);
    assert_eq!(tight.root_branches[0].dir, Dir::R);
    assert!(tight.root_branches[0].viable);
    assert_eq!(tight.root_branches[0].child_status, ChildStatus::Win);
    assert_eq!(tight.root_branches[0].child_min_cuts, Some(1));
    assert_eq!(tight.root_branches[0].child_critical_min, Some(1));
    assert_eq!(tight.root_branches[1].origin, 4);
    assert_eq!(tight.root_branches[1].dir, Dir::D);
    assert!(!tight.root_branches[1].viable);
    assert_eq!(tight.root_branches[1].child_status, ChildStatus::Lose);
    assert_eq!(tight.root_branches[1].child_min_cuts, None);
    assert_eq!(tight.root_branches[1].child_critical_min, None);
    let tight_witness = tight.witness.as_ref().expect("witness");
    assert_eq!(tight_witness.critical_choices, 2);
    assert_eq!(tight_witness.paid_cuts, 2);
    assert_witness_wins(&board, 2, &tight);
    compare_oracle(&board, 2);

    let loose = analyze_board(&board, 3, None, &AnalysisOptions::default());
    assert_eq!(loose.minimum, Some(2));
    assert!(!loose.shortfall);
    match loose.root_status {
        RootStatus::Win(metrics) => {
            assert_eq!(metrics.min_cuts, 2);
            assert_eq!(metrics.max_cuts, 3);
            assert_eq!(metrics.critical_min, 0);
            assert_eq!(metrics.longest_forced_prefix, 0);
            assert_eq!(metrics.longest_forced_run, 2);
            assert_eq!(metrics.viable_outcomes, 2);
            assert_eq!(metrics.total_outcomes, 2);
            assert!(!metrics.local_critical);
            assert!(!metrics.local_forced);
        }
        other => panic!("expected win, got {other:?}"),
    }
    assert_eq!(loose.root_branches.len(), 2);
    assert!(loose.root_branches[0].viable);
    assert!(loose.root_branches[1].viable);
    assert_eq!(loose.root_branches[0].child_status, ChildStatus::Win);
    assert_eq!(loose.root_branches[0].child_min_cuts, Some(1));
    assert_eq!(loose.root_branches[0].child_critical_min, Some(0));
    assert_eq!(loose.root_branches[1].child_status, ChildStatus::Win);
    assert_eq!(loose.root_branches[1].child_min_cuts, Some(2));
    assert_eq!(loose.root_branches[1].child_critical_min, Some(0));
    let loose_witness = loose.witness.as_ref().expect("witness");
    assert_eq!(loose_witness.critical_choices, 0);
    assert_eq!(
        loose_witness.paid_cuts, 2,
        "easiest witness prefers fewer critical choices then cuts"
    );
    assert_witness_wins(&board, 3, &loose);
    compare_oracle(&board, 3);

    // Same geometry and same proven minimum; only the allowance changes.
    assert_eq!(tight.minimum, loose.minimum);
    match (&tight.root_status, &loose.root_status) {
        (RootStatus::Win(a), RootStatus::Win(b)) => {
            assert!(a.critical_min > 0);
            assert_eq!(b.critical_min, 0);
            assert!(b.max_cuts > a.max_cuts);
        }
        _ => panic!("both budgets should win"),
    }
}

#[test]
fn disabled_crystal_is_ordinary_one_energy_objective_and_other_effects_work() {
    let board = parse("###\n@rr\n#>#");
    let state = board.initial_state(2);

    let enabled = preview_strike(&board, &state, Dir::R).expect("enabled preview");
    assert_eq!(enabled.cost, 1);
    assert_eq!(enabled.affected.bits(), vec![4, 5]);

    let disabled_ruby = preview_strike_with_disabled(&board, &state, Dir::R, Some(Tile::Ruby))
        .expect("disabled ruby preview");
    assert_eq!(disabled_ruby.cost, 1);
    assert_eq!(disabled_ruby.affected.bits(), vec![4]);
    assert_eq!(disabled_ruby.hit_count, 1);
    let outcome =
        apply_strike_with_disabled(&board, &state, Dir::R, Some(Tile::Ruby)).expect("strike");
    assert_eq!(outcome.cost, 1);
    assert_eq!(outcome.cleared_new.bits(), vec![4]);
    assert_eq!(outcome.state.cleared.bits(), vec![4]);
    assert_eq!(outcome.state.energy, 1);

    // Disabling a different crystal type leaves the ruby reaction intact.
    let other_disabled = preview_strike_with_disabled(&board, &state, Dir::R, Some(Tile::Sapphire))
        .expect("other disabled preview");
    assert_eq!(other_disabled.affected.bits(), vec![4, 5]);

    match solve_board(&board).status {
        SolveStatus::Solved { min_energy, .. } => assert_eq!(min_energy, 1),
        other => panic!("expected solved, got {other:?}"),
    }
    match solve_board_with_disabled_effect(&board, Tile::Ruby, 60_000).status {
        SolveStatus::Solved { min_energy, .. } => assert_eq!(min_energy, 2),
        other => panic!("expected disabled solve, got {other:?}"),
    }
}

#[test]
fn optional_required_visible_and_inconclusive_effects_are_separate() {
    let blast = parse("###\n@rr\n#>#");

    let required = analyze_board(&blast, 1, Some(Tile::Ruby), &AnalysisOptions::default());
    assert_eq!(required.minimum, Some(1));
    match required.root_status {
        RootStatus::Win(metrics) => assert!(metrics.local_forced),
        other => panic!("expected win, got {other:?}"),
    }
    assert!(required.effect.visible);
    let example = required.effect.visible_example.expect("visible example");
    assert_eq!(example.origin, 4);
    assert_eq!(example.dir, Dir::R);
    assert_eq!(example.cleared_count, 2);
    assert_eq!(required.effect.status, EffectStatus::Required);
    assert_eq!(required.effect.disabled_min_energy, Some(2));
    assert_eq!(required.effect.disabled_limit, None);
    assert!(!required.incomplete_passes.contains(&ProofPass::Disabled));
    let canonical = required.canonical.expect("canonical counts");
    assert_eq!(canonical.critical_choices, 0);
    assert_eq!(canonical.forced_cuts, 1);
    assert_eq!(canonical.paid_cuts, 1);
    assert_witness_wins(&blast, 1, &required);

    let optional = analyze_board(&blast, 2, Some(Tile::Ruby), &AnalysisOptions::default());
    assert_eq!(optional.minimum, Some(1));
    assert!(!optional.shortfall);
    assert!(optional.effect.visible);
    assert_eq!(
        optional.effect.visible_example.map(|e| e.cleared_count),
        Some(2)
    );
    assert_eq!(
        optional.effect.status,
        EffectStatus::Optional { min_energy: 2 }
    );
    assert_eq!(optional.effect.disabled_min_energy, Some(2));
    assert_eq!(optional.effect.disabled_limit, None);
    assert_witness_wins(&blast, 2, &optional);

    // Isolated ruby: canonical cut clears only one cell, so no visible reaction.
    let isolated = parse("###\n@r>\n###");
    let hidden = analyze_board(&isolated, 1, Some(Tile::Ruby), &AnalysisOptions::default());
    assert_eq!(hidden.minimum, Some(1));
    assert!(!hidden.effect.visible);
    assert!(hidden.effect.visible_example.is_none());
    assert_eq!(
        hidden.effect.status,
        EffectStatus::Optional { min_energy: 1 }
    );
    assert_eq!(hidden.effect.disabled_min_energy, Some(1));
    assert!(!hidden.incomplete_passes.contains(&ProofPass::Disabled));

    // A capped disabled proof is inconclusive, never required or optional.
    let tiny = AnalysisOptions {
        disabled_limit: 1,
        ..AnalysisOptions::default()
    };
    let capped = analyze_board(&blast, 1, Some(Tile::Ruby), &tiny);
    assert_eq!(capped.minimum, Some(1));
    assert_eq!(
        capped.effect.status,
        EffectStatus::Inconclusive { limit: 1 }
    );
    assert_eq!(capped.effect.disabled_limit, Some(1));
    assert_eq!(capped.effect.disabled_min_energy, None);
    assert!(capped.incomplete_passes.contains(&ProofPass::Disabled));
    assert!(!matches!(
        capped.effect.status,
        EffectStatus::Required | EffectStatus::Optional { .. }
    ));
    assert!(capped.effect.visible);
}

#[test]
fn incomplete_analysis_reports_unknown_not_lose_and_optimal_limit_is_distinct() {
    let board = parse("@ds>\nd###");

    for limit in [0usize, 1] {
        let options = AnalysisOptions {
            analysis_limit: limit,
            ..AnalysisOptions::default()
        };
        let analysis = analyze_board(&board, 3, None, &options);
        assert_eq!(analysis.root_status, RootStatus::Unknown, "limit {limit}");
        assert!(analysis.metrics.is_none());
        assert!(analysis.witness.is_none());
        assert!(
            analysis.incomplete_passes.contains(&ProofPass::Analysis),
            "limit {limit}"
        );
        assert!(
            !analysis.incomplete_passes.contains(&ProofPass::Optimal),
            "limit {limit}"
        );
        assert_eq!(analysis.analysis_pairs, limit.min(1));
        if limit == 1 {
            assert!(analysis
                .root_branches
                .iter()
                .all(|branch| branch.child_status == ChildStatus::Unknown && !branch.viable));
        }
    }

    let optimal_capped = AnalysisOptions {
        optimal_limit: 1,
        ..AnalysisOptions::default()
    };
    let analysis = analyze_board(&board, 3, None, &optimal_capped);
    assert_eq!(analysis.optimal_status, SolveStatus::Limit { limit: 1 });
    assert_eq!(analysis.minimum, None);
    assert!(analysis.optimal_incomplete);
    assert!(!analysis.shortfall);
    assert!(analysis.incomplete_passes.contains(&ProofPass::Optimal));
    assert!(!analysis.incomplete_passes.contains(&ProofPass::Analysis));
    assert!(matches!(analysis.root_status, RootStatus::Win(_)));

    let zero_capped = AnalysisOptions {
        optimal_limit: 0,
        ..AnalysisOptions::default()
    };
    let zero = analyze_board(&board, 3, None, &zero_capped);
    assert_eq!(zero.optimal_status, SolveStatus::Limit { limit: 0 });
    assert_eq!(zero.minimum, None);
    assert!(zero.optimal_incomplete);
    assert!(zero.incomplete_passes.contains(&ProofPass::Optimal));

    // A true loss at a lower budget remains Lose, not Unknown.
    let losing = analyze_board(&board, 1, None, &AnalysisOptions::default());
    assert_eq!(losing.root_status, RootStatus::Lose);
    assert!(losing.metrics.is_none());
    assert!(losing.witness.is_none());
    assert!(!losing.incomplete_passes.contains(&ProofPass::Analysis));
    compare_oracle(&board, 1);
}

fn fixture_paths() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .expect("fixtures directory")
        .map(|entry| entry.expect("dir entry").path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("txt"))
        .collect();
    paths.sort();
    paths
}

fn region_tile(region: u8) -> Tile {
    match region {
        0 => Tile::Sapphire,
        1 => Tile::Ruby,
        2 => Tile::Emerald,
        other => panic!("unknown fixture region {other}"),
    }
}

fn root_label(status: &RootStatus) -> String {
    match status {
        RootStatus::Win(metrics) => format!(
            "win(min_cuts={},max_cuts={},critical_min={},forced_run={},viable={}/{})",
            metrics.min_cuts,
            metrics.max_cuts,
            metrics.critical_min,
            metrics.longest_forced_run,
            metrics.viable_outcomes,
            metrics.total_outcomes
        ),
        RootStatus::Lose => "lose".to_string(),
        RootStatus::Unknown => "unknown".to_string(),
    }
}

fn effect_label(status: EffectStatus) -> String {
    match status {
        EffectStatus::NotRequested => "not_requested".to_string(),
        EffectStatus::Optional { min_energy } => format!("optional(min={min_energy})"),
        EffectStatus::Required => "required".to_string(),
        EffectStatus::Inconclusive { limit } => format!("inconclusive(limit={limit})"),
    }
}

#[test]
fn nine_fixtures_analysis_reports_outcomes_without_false_losses_or_impossible() {
    let paths = fixture_paths();
    assert_eq!(paths.len(), 9);
    for path in paths {
        let text = fs::read_to_string(&path).expect("read fixture");
        let fixture = parse_fixture(&text).expect("parse fixture");
        let featured = region_tile(fixture.region);
        let analysis = analyze_board(
            &fixture.board,
            fixture.budget,
            Some(featured),
            &AnalysisOptions::default(),
        );
        let witness_text = analysis
            .witness
            .as_ref()
            .map(|w| {
                format!(
                    "route={} cuts={} critical={} left={}",
                    w.route, w.paid_cuts, w.critical_choices, w.remaining_energy
                )
            })
            .unwrap_or_else(|| "none".to_string());
        let incomplete: Vec<String> = analysis
            .incomplete_passes
            .iter()
            .map(|pass| match pass {
                ProofPass::Optimal => "optimal".to_string(),
                ProofPass::Analysis => "analysis".to_string(),
                ProofPass::Disabled => "disabled".to_string(),
            })
            .collect();
        println!(
            "fixture {} region={} budget={} min={:?} shortfall={} optimal={:?} root={} effect_visible={} effect={} disabled_min={:?} witness={} incomplete=[{}]",
            fixture.name,
            fixture.region,
            fixture.budget,
            analysis.minimum,
            analysis.shortfall,
            analysis.optimal_status,
            root_label(&analysis.root_status),
            analysis.effect.visible,
            effect_label(analysis.effect.status),
            analysis.effect.disabled_min_energy,
            witness_text,
            incomplete.join(",")
        );

        assert!(
            !matches!(analysis.optimal_status, SolveStatus::Impossible),
            "{}: known winning reference route exists",
            fixture.name
        );
        assert!(
            !matches!(analysis.root_status, RootStatus::Lose),
            "{}: known winning reference route exists within budget",
            fixture.name
        );

        if let RootStatus::Win(metrics) = &analysis.root_status {
            let witness = analysis
                .witness
                .as_ref()
                .expect("winning analysis has witness");
            let replay = replay_route(&fixture.board, fixture.budget, &witness.route, false)
                .unwrap_or_else(|err| panic!("{}: witness failed: {err}", fixture.name));
            assert!(replay.won, "{}: witness route did not win", fixture.name);
            assert_eq!(replay.paid_cuts, witness.paid_cuts, "{}", fixture.name);
            assert_eq!(
                replay.state.energy, witness.remaining_energy,
                "{}",
                fixture.name
            );
            assert_eq!(
                witness.remaining_energy,
                fixture.budget - replay.spent,
                "{}",
                fixture.name
            );
            assert_eq!(witness.paid_cuts, metrics.min_cuts, "{}", fixture.name);
            assert_eq!(
                witness.critical_choices, metrics.critical_min,
                "{}",
                fixture.name
            );
            assert!(metrics.min_cuts <= metrics.max_cuts, "{}", fixture.name);
            assert!(metrics.viable_outcomes >= 1, "{}", fixture.name);
            assert!(
                metrics.total_outcomes >= metrics.viable_outcomes,
                "{}",
                fixture.name
            );
            assert!(
                !analysis.incomplete_passes.contains(&ProofPass::Analysis),
                "{}: winning root implies complete analysis",
                fixture.name
            );
            if let (Some(canonical_route), Some(counts)) =
                (&analysis.canonical_route, &analysis.canonical)
            {
                let canonical_replay =
                    replay_route(&fixture.board, fixture.budget, canonical_route, false)
                        .expect("canonical route replays at budget");
                assert!(canonical_replay.won, "{}", fixture.name);
                assert_eq!(
                    counts.paid_cuts, canonical_replay.paid_cuts,
                    "{}",
                    fixture.name
                );
            }
        }

        match analysis.effect.status {
            EffectStatus::Optional { min_energy } => {
                assert!(min_energy <= fixture.budget, "{}", fixture.name);
                assert_eq!(analysis.effect.disabled_min_energy, Some(min_energy));
            }
            EffectStatus::Required => {
                if let Some(min) = analysis.effect.disabled_min_energy {
                    assert!(min > fixture.budget, "{}", fixture.name);
                }
            }
            EffectStatus::Inconclusive { limit } => {
                assert_eq!(analysis.effect.disabled_limit, Some(limit));
                assert!(analysis.incomplete_passes.contains(&ProofPass::Disabled));
            }
            EffectStatus::NotRequested => {
                panic!("{}: featured crystal was requested", fixture.name)
            }
        }
    }
}

fn run_cli(args: &[&str], input: &str) -> std::process::Output {
    let bin = env!("CARGO_BIN_EXE_puzzles");
    let mut child = Command::new(bin)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn puzzles");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn cli_analyze_prints_summary_and_rejects_invalid_board() {
    let board = "###\n@rr\n#>#\n";
    let output = run_cli(&["analyze", "--budget", "2", "--feature", "r"], board);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("result=analyzed\n"), "{stdout}");
    assert!(stdout.contains("minimum=1\n"), "{stdout}");
    assert!(stdout.contains("budget=2\n"), "{stdout}");
    assert!(stdout.contains("root_status=win\n"), "{stdout}");
    assert!(stdout.contains("min_cuts=1\n"), "{stdout}");
    assert!(stdout.contains("effect_visible=true\n"), "{stdout}");
    assert!(stdout.contains("effect_status=optional\n"), "{stdout}");
    assert!(
        stdout.contains("effect_optional_min_energy=2\n"),
        "{stdout}"
    );
    assert!(stdout.contains("witness=present\n"), "{stdout}");
    assert!(stdout.contains("witness_route=RD\n"), "{stdout}");
    assert!(stdout.contains("canonical=present\n"), "{stdout}");
    assert!(stdout.contains("incomplete_passes=none\n"), "{stdout}");
    assert!(
        stdout.lines().any(|line| line.starts_with("branch ")),
        "{stdout}"
    );

    let invalid = run_cli(&["analyze", "--budget", "1"], "not a board\n");
    assert!(!invalid.status.success());
    let stdout = String::from_utf8_lossy(&invalid.stdout);
    assert!(stdout.contains("result=invalid\n"), "{stdout}");
    let stderr = String::from_utf8_lossy(&invalid.stderr);
    assert!(stderr.contains("error:"), "{stderr}");

    let bad_feature = run_cli(&["analyze", "--feature", "x"], board);
    assert!(!bad_feature.status.success());
}

#[test]
fn cli_analyze_rejects_invalid_or_unresolvable_budget_without_panicking() {
    let board = "###\n@rr\n#>#\n";
    for bad in ["0", "255"] {
        let output = run_cli(&["analyze", "--budget", bad], board);
        assert!(!output.status.success(), "budget {bad} must fail");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stdout.contains("result=invalid\n"), "{stdout}");
        assert!(stderr.contains("energy budget"), "{stderr}");
        assert!(!stderr.contains("panicked"), "{stderr}");
    }

    let impossible = run_cli(&["analyze"], "@#s>\n");
    assert!(!impossible.status.success());
    let stdout = String::from_utf8_lossy(&impossible.stdout);
    let stderr = String::from_utf8_lossy(&impossible.stderr);
    assert!(stdout.contains("result=invalid\n"), "{stdout}");
    assert!(stderr.contains("no winning route"), "{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");

    let mut rows = vec!["@".to_string()];
    rows.extend(std::iter::repeat_n("+".to_string(), 252));
    rows.push("s".to_string());
    rows.push(">".to_string());
    let huge = rows.join("\n") + "\n";
    let above = run_cli(&["analyze"], &huge);
    assert!(!above.status.success());
    let stdout = String::from_utf8_lossy(&above.stdout);
    let stderr = String::from_utf8_lossy(&above.stderr);
    assert!(stdout.contains("result=invalid\n"), "{stdout}");
    assert!(stderr.contains("outside 1..=254"), "{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");

    let explicit_high = run_cli(&["analyze", "--budget", "254"], "@s>");
    assert!(
        explicit_high.status.success(),
        "{}",
        String::from_utf8_lossy(&explicit_high.stderr)
    );

    for budget in [0u16, 255] {
        let rejected = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            coreward_puzzles::prove_required_backtracking(&parse("@ds>"), budget, 100)
        }));
        assert!(
            rejected.is_err(),
            "backtracking budget {budget} must be validated"
        );
    }
}

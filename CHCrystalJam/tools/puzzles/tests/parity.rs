//! Shared narrow/large-board trace parity fixture.
//!
//! `data/parity_cases.txt` is replay-checked by both this Rust test and the
//! browser test `shared/campaign/parity.test.js`, which also compares the emitted
//! Rust CLI replay trace.

use coreward_puzzles::{replay_route, solve_board, Board, SolveStatus, TraceAction};

struct Step {
    letter: char,
    action: TraceAction,
    from: u16,
    to: u16,
    cost: u16,
    energy_before: u16,
    energy_after: u16,
    cleared: Vec<u16>,
}

struct Case {
    name: String,
    budget: u16,
    min_energy: u16,
    route: String,
    steps: Vec<Step>,
    cleared: Vec<u16>,
    rows: Vec<String>,
}

fn cases() -> Vec<Case> {
    let text = include_str!("data/parity_cases.txt");
    let mut cases = Vec::new();
    for (line_no, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!(fields.len(), 7, "line {} fields", line_no + 1);
        let mut steps = Vec::new();
        for raw in fields[4].split(';').filter(|s| !s.is_empty()) {
            let p: Vec<&str> = raw.split(':').collect();
            assert_eq!(p.len(), 8, "step {raw:?}");
            steps.push(Step {
                letter: p[0].chars().next().unwrap(),
                action: match p[1] {
                    "walk" => TraceAction::Walk,
                    "cut" => TraceAction::Cut,
                    other => panic!("action {other}"),
                },
                from: p[2].parse().unwrap(),
                to: p[3].parse().unwrap(),
                cost: p[4].parse().unwrap(),
                energy_before: p[5].parse().unwrap(),
                energy_after: p[6].parse().unwrap(),
                cleared: p[7]
                    .split(',')
                    .filter(|s| !s.is_empty())
                    .map(|s| s.parse().unwrap())
                    .collect(),
            });
        }
        cases.push(Case {
            name: fields[0].to_string(),
            budget: fields[1].parse().unwrap(),
            min_energy: fields[2].parse().unwrap(),
            route: fields[3].to_string(),
            steps,
            cleared: fields[5]
                .split(',')
                .filter(|s| !s.is_empty())
                .map(|s| s.parse().unwrap())
                .collect(),
            rows: fields[6].split('/').map(str::to_string).collect(),
        });
    }
    cases
}

#[test]
fn shared_browser_trace_fixture_matches_rust_replay_and_solver() {
    let cases = cases();
    assert_eq!(cases.len(), 8);
    for case in &cases {
        let board = Board::parse(&case.rows.join("\n"))
            .unwrap_or_else(|e| panic!("{} parse: {e}", case.name));
        let replay = replay_route(&board, case.budget, &case.route, true)
            .unwrap_or_else(|e| panic!("{} replay: {e}", case.name));
        assert!(replay.won, "{}", case.name);
        assert_eq!(replay.spent, case.budget - replay.state.energy);
        assert_eq!(replay.state.energy, case.budget - replay.spent);
        assert_eq!(replay.state.pos, board.exit, "{} exit position", case.name);
        assert_eq!(
            replay.state.remaining_crystals(&board),
            0,
            "{} remaining crystals",
            case.name
        );
        assert_eq!(
            replay.trace.last().map(|step| step.to),
            Some(board.exit),
            "{} final trace step enters exit",
            case.name
        );
        assert_eq!(
            replay.changed.bits(),
            case.cleared,
            "{} cleared cells",
            case.name
        );
        assert_eq!(replay.trace.len(), case.steps.len(), "{} steps", case.name);
        for (index, (actual, expected)) in replay.trace.iter().zip(&case.steps).enumerate() {
            assert_eq!(actual.step, index);
            assert_eq!(actual.letter, expected.letter, "{} step {index}", case.name);
            assert_eq!(actual.action, expected.action, "{} step {index}", case.name);
            assert_eq!(actual.from, expected.from, "{} step {index}", case.name);
            assert_eq!(actual.to, expected.to, "{} step {index}", case.name);
            assert_eq!(actual.cost, expected.cost, "{} step {index}", case.name);
            assert_eq!(
                actual.energy_before, expected.energy_before,
                "{} step {index}",
                case.name
            );
            assert_eq!(
                actual.energy_after, expected.energy_after,
                "{} step {index}",
                case.name
            );
            assert_eq!(
                actual.cleared_new.bits(),
                expected.cleared,
                "{} step {index}",
                case.name
            );
        }
        match solve_board(&board).status {
            SolveStatus::Solved { min_energy, route } => {
                assert_eq!(min_energy, case.min_energy, "{} minimum", case.name);
                let replay_opt = replay_route(&board, min_energy, &route, false)
                    .unwrap_or_else(|e| panic!("{} optimal replay: {e}", case.name));
                assert!(replay_opt.won, "{} optimal route", case.name);
            }
            other => panic!("{} expected solved, got {other:?}", case.name),
        }
    }
}

fn lab_case<'a>(cases: &'a [Case], name: &str) -> &'a Case {
    cases
        .iter()
        .find(|case| case.name == name)
        .unwrap_or_else(|| panic!("missing lab parity case {name}"))
}

const LAB_CASES: [(&str, u16, u16, &str); 4] = [
    ("topaz_fan", 3, 3, "URRRRR"),
    ("aqua_split", 3, 3, "RURRRR"),
    ("rose_windows", 3, 3, "UULLUULU"),
    ("prism_relay", 2, 2, "URUUULL"),
];

#[test]
fn special_gem_lab_cases_have_canonical_budget_minimum_and_route() {
    let cases = cases();
    for (name, budget, min_energy, route) in LAB_CASES {
        let case = lab_case(&cases, name);
        assert_eq!(case.budget, budget, "{name} budget");
        assert_eq!(case.min_energy, min_energy, "{name} min_energy");
        assert_eq!(case.route, route, "{name} route");
        let board =
            Board::parse(&case.rows.join("\n")).unwrap_or_else(|e| panic!("{name} parse: {e}"));
        let replay = replay_route(&board, budget, route, true)
            .unwrap_or_else(|e| panic!("{name} replay: {e}"));
        assert!(replay.won, "{name} canonical route wins");
        assert_eq!(replay.spent, budget, "{name} spends full budget");
        assert_eq!(replay.state.energy, 0, "{name} ends with zero energy");
        assert_eq!(
            replay.state.remaining_crystals(&board),
            0,
            "{name} clears every crystal"
        );
        match solve_board(&board).status {
            SolveStatus::Solved {
                min_energy: actual,
                route: optimal,
            } => {
                assert_eq!(actual, min_energy, "{name} minimum");
                let optimal_replay = replay_route(&board, actual, &optimal, false)
                    .unwrap_or_else(|e| panic!("{name} optimal replay: {e}"));
                assert!(optimal_replay.won, "{name} optimal route wins");
            }
            other => panic!("{name} expected solved, got {other:?}"),
        }
    }
}

#[test]
fn prism_relay_openings_expose_direct_waste_and_indirect_saving() {
    let cases = cases();
    let case = lab_case(&cases, "prism_relay");
    let board = Board::parse(&case.rows.join("\n")).expect("prism_relay parse");

    let direct = replay_route(&board, 2, "R", true).expect("direct right opening");
    assert_eq!(direct.spent, 2, "direct right spends two energy");
    assert_eq!(direct.state.energy, 0, "direct right leaves zero energy");
    assert_eq!(
        direct.state.remaining_crystals(&board),
        0,
        "direct right still clears every gem"
    );
    assert!(
        !direct.won,
        "direct right cannot reach exit with zero energy"
    );
    assert!(!direct.state.is_won(&board));
    assert_ne!(direct.state.pos, board.exit);

    let indirect = replay_route(&board, 2, "U", true).expect("indirect up opening");
    assert_eq!(indirect.spent, 1, "indirect up spends one energy");
    assert_eq!(indirect.state.energy, 1, "indirect up leaves one energy");
    assert_eq!(
        indirect.state.remaining_crystals(&board),
        0,
        "indirect up still clears every gem"
    );
    assert!(!indirect.won, "indirect up alone does not reach exit");
    assert_eq!(
        indirect.state.pos, 39,
        "indirect up moves onto the sapphire cell"
    );

    let canonical = replay_route(&board, 2, "URUUULL", true).expect("canonical route");
    assert!(canonical.won, "canonical route wins");
    assert_eq!(canonical.spent, 2, "canonical route spends two energy");
    assert_eq!(canonical.state.energy, 0);
    assert_eq!(canonical.state.pos, board.exit);

    match solve_board(&board).status {
        SolveStatus::Solved { min_energy, .. } => assert_eq!(min_energy, 2),
        other => panic!("prism_relay expected solved, got {other:?}"),
    }
}

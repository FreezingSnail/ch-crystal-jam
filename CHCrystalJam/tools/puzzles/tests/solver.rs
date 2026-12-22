use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use coreward_puzzles::{
    apply_strike, enumerate_cuts, find_free_path, parse_fixture, preview_strike, reachable_mask,
    remaining_energy_lower_bound, replay_route, solve_board, solve_board_with_limit, state_rep,
    walk_step, Board, Dir, Mask, SolveResult, SolveStatus, State, Tile, DEFAULT_SEARCH_LIMIT,
    MASK_WORDS,
};

fn parse(text: &str) -> Board {
    Board::parse(text).expect("board parses")
}

fn solved_parts(result: &SolveResult) -> (u16, &str) {
    match &result.status {
        SolveStatus::Solved { min_energy, route } => (*min_energy, route.as_str()),
        other => panic!("expected solved, got {other:?}"),
    }
}

fn assert_minimal_replay(board: &Board, min_energy: u16, route: &str) {
    let replay = replay_route(board, min_energy, route, false)
        .unwrap_or_else(|err| panic!("route {route:?} failed at min energy {min_energy}: {err}"));
    assert!(replay.won, "route {route:?} did not win");
    assert!(replay.state.is_won(board));
    assert_eq!(replay.spent, min_energy);
    assert_eq!(replay.state.energy, 0);
    assert_eq!(replay.state.remaining_crystals(board), 0);
    assert_eq!(replay.state.pos, board.exit);
    if min_energy > 0 {
        match replay_route(board, min_energy - 1, route, false) {
            Ok(short) => assert!(
                !short.won,
                "route {route:?} won with {} energy although minimum is {min_energy}",
                min_energy - 1
            ),
            Err(_) => {}
        }
    }
}

/// Independent exhaustive oracle: explores one legal walk or strike at a time
/// with exact rig position, cleared mask and remaining energy. Raises the
/// initial budget one unit at a time. Uses only the rules primitives.
fn oracle_wins_with_budget(board: &Board, budget: u16) -> bool {
    let mut seen: HashSet<(u16, [u64; MASK_WORDS], u16)> = HashSet::new();
    let mut stack = vec![State::initial(board, budget)];
    while let Some(state) = stack.pop() {
        let key = (state.pos, *state.cleared.words(), state.energy);
        if !seen.insert(key) {
            continue;
        }
        if state.is_won(board) {
            return true;
        }
        for dir in Dir::ALL {
            let Some(neighbor) = board.neighbors(state.pos, dir) else {
                continue;
            };
            match board.tile(neighbor) {
                Some(Tile::Bedrock) | None => continue,
                _ => {}
            }
            if state.is_open(board, neighbor) {
                if let Ok(next) = walk_step(board, &state, dir) {
                    stack.push(next);
                }
            } else if let Ok(preview) = preview_strike(board, &state, dir) {
                if preview.cost <= state.energy {
                    if let Ok(outcome) = apply_strike(board, &state, dir) {
                        stack.push(outcome.state);
                    }
                }
            }
        }
    }
    false
}

fn oracle_min_energy(board: &Board) -> Option<u16> {
    let max_budget: u16 = board
        .tiles
        .iter()
        .filter_map(|tile| match tile {
            Tile::Start | Tile::Exit | Tile::Bedrock => None,
            other => other.cost(),
        })
        .sum();
    for budget in 0..=max_budget {
        if oracle_wins_with_budget(board, budget) {
            return Some(budget);
        }
    }
    None
}

#[test]
fn oracle_matches_solver_on_tiny_boards_including_disconnected_cavity() {
    let cases: [(&str, &str, Option<u16>); 5] = [
        (
            "dirt_and_sapphire_path",
            "######\n#@sdd#\n#do>d#\n######\n",
            Some(2),
        ),
        ("ruby_blast", "#####\n#@r##\n#ddd#\n##>##\n#####\n", Some(1)),
        (
            "emerald_direction_required",
            "######\n#@d###\n#dgd>#\n######\n",
            Some(2),
        ),
        (
            "impossible_walled_exit_and_crystal_behind_bedrock",
            "#####\n#@s##\n#####\n#>s##\n#####\n",
            None,
        ),
        (
            "ruby_blast_clears_disconnected_cavity",
            "######\n###s>#\n#@r#d#\n#dddd#\n######\n######\n",
            Some(3),
        ),
    ];

    for (name, text, expected) in cases {
        let board = parse(text);
        let oracle = oracle_min_energy(&board);
        assert_eq!(oracle, expected, "{name}: oracle mismatch");

        let result = solve_board(&board);
        match oracle {
            Some(expected_min) => {
                let (min_energy, route) = solved_parts(&result);
                assert_eq!(min_energy, expected_min, "{name}: solver min mismatch");
                assert!(!matches!(result.status, SolveStatus::Limit { .. }));
                assert_minimal_replay(&board, min_energy, route);
            }
            None => {
                assert_eq!(
                    result.status,
                    SolveStatus::Impossible,
                    "{name}: expected impossible"
                );
            }
        }
    }
}

#[test]
fn lower_bound_is_admissible_on_crystal_geometry_cases() {
    // Covers a remotely clearable target, a directional emerald, a chained
    // blast, a disconnected impossible pocket, and an ordinary path to exit.
    let cases = [
        "######\n#@sdd#\n#do>d#\n######\n",
        "######\n#@d###\n#dgd>#\n######\n",
        "######\n###s>#\n#@r#d#\n#dddd#\n######\n######\n",
        "#####\n#@s##\n#####\n#>s##\n#####\n",
        "#####\n#@sd#\n#d>d#\n#####\n",
    ];
    for (case_index, text) in cases.iter().enumerate() {
        let board = parse(text);
        let cleared = Mask::new();
        let rep = state_rep(&board, cleared, board.start);
        let bound = remaining_energy_lower_bound(&board, cleared, rep, None);
        let exact = solve_board(&board);
        match (bound, exact.status) {
            (
                coreward_puzzles::LowerBound::Energy(value),
                SolveStatus::Solved { min_energy, .. },
            ) => {
                assert!(
                    value <= min_energy,
                    "case {case_index}: bound {value} > exact {min_energy}"
                );
            }
            (coreward_puzzles::LowerBound::Impossible, SolveStatus::Impossible) => {}
            (bound, exact) => panic!("case {case_index}: bound {bound:?}, exact {exact:?}"),
        }
    }
}

#[test]
fn disconnected_cavity_is_never_treated_as_reachable() {
    let board = parse("######\n###s>#\n#@r#d#\n#dddd#\n######\n######\n");
    // After the ruby cut, the sapphire at row1 col3 is cleared by the blast
    // but sealed off by bedrock from the rig's component.
    let cleared = Mask::from_indices(&[9, 14, 19, 20, 21]);
    let reach = reachable_mask(&board, cleared, board.start);
    assert!(!reach.get(9), "pocket cell must not be reachable");
    assert!(
        !reach.get(board.exit),
        "exit beyond the pocket is not reachable"
    );
    assert_eq!(state_rep(&board, cleared, board.start), board.start);
    assert_eq!(
        find_free_path(&board, cleared, board.start, board.exit),
        None
    );

    let result = solve_board(&board);
    let (min_energy, route) = solved_parts(&result);
    assert_eq!(min_energy, 3);
    assert_minimal_replay(&board, min_energy, route);
}

#[test]
fn helpers_respect_connectivity_reachability_and_path_order() {
    let board = parse("#####\n#@d##\n#dgd#\n##>##\n#####\n");
    let cleared = Mask::from_indices(&[7, 11]);
    let reach = reachable_mask(&board, cleared, board.start);
    assert_eq!(reach.bits(), vec![6, 7, 11]);
    assert_eq!(state_rep(&board, cleared, 7), 6);
    assert_eq!(state_rep(&board, cleared, 11), 6);
    assert_eq!(reachable_mask(&board, cleared, board.exit).bits(), vec![17]);
    assert_eq!(state_rep(&board, cleared, board.exit), 17);

    assert_eq!(
        find_free_path(&board, cleared, board.start, 11),
        Some("D".to_string())
    );
    assert_eq!(
        find_free_path(&board, cleared, 7, 11),
        Some("LD".to_string())
    );
    assert_eq!(find_free_path(&board, cleared, 7, board.exit), None);
    assert_eq!(find_free_path(&board, cleared, 7, 7), Some(String::new()));

    let cuts = enumerate_cuts(&board, cleared, state_rep(&board, cleared, board.start), 1);
    assert_eq!(cuts.len(), 2);
    for cut in &cuts {
        assert_eq!(cut.origin, 12);
        assert_eq!(cut.cost, 1);
        assert_eq!(cut.new_rep, 6);
    }
    // Same origin, distinct beam directions preserved in Dir::ALL order: R then D.
    assert_eq!(cuts[0].dir, Dir::R);
    assert_eq!(cuts[0].firing_cell, 11);
    assert_eq!(cuts[0].reaction_size, 2);
    assert!(cuts[0].new_cleared.get(12));
    assert!(cuts[0].new_cleared.get(13));
    assert_eq!(cuts[1].dir, Dir::D);
    assert_eq!(cuts[1].firing_cell, 7);
    assert_eq!(cuts[1].reaction_size, 1);
    assert!(cuts[1].new_cleared.get(12));
    assert!(!cuts[1].new_cleared.get(13));
    assert_ne!(cuts[0].new_cleared, cuts[1].new_cleared);

    // exceeding the energy limit filters the cut out
    assert!(enumerate_cuts(&board, cleared, 6, 0).is_empty());
}

#[test]
fn emerald_direction_changes_outcome_and_solve_is_deterministic() {
    let board = parse("#####\n#@d##\n#dgd#\n##>##\n#####\n");
    assert_eq!(
        oracle_min_energy(&board),
        Some(2),
        "oracle sanity check for direction board"
    );
    let first = solve_board(&board);
    let second = solve_board(&board);
    assert_eq!(first, second, "repeated solve must be identical");
    let (min_energy, route) = solved_parts(&first);
    assert_eq!(min_energy, 2);
    assert_eq!(route, "RDD", "row-major origin and URDL order tie-break");
    assert_minimal_replay(&board, min_energy, route);
}

#[test]
fn solver_result_cases_solved_impossible_limit_and_invalid() {
    let simple = parse("######\n#@sdd#\n#do>d#\n######\n");

    let solved = solve_board(&simple);
    let (min_energy, route) = solved_parts(&solved);
    assert_eq!(min_energy, 2);
    assert_minimal_replay(&simple, min_energy, route);
    assert!(solved.insertions > 0);
    assert!(solved.expansions > 0);

    let impossible_board = parse("#####\n#@s##\n#####\n#>s##\n#####\n");
    let impossible = solve_board(&impossible_board);
    assert_eq!(impossible.status, SolveStatus::Impossible);
    assert!(impossible.insertions > 0);
    assert!(impossible.expansions > 0);

    // Limit is distinct from Impossible, even on a solvable board.
    let zero = solve_board_with_limit(&simple, 0);
    assert_eq!(zero.status, SolveStatus::Limit { limit: 0 });
    assert_eq!(zero.insertions, 0);
    assert_eq!(zero.expansions, 0);
    assert_eq!(zero.reinsertions, 0);

    let one = solve_board_with_limit(&simple, 1);
    assert_eq!(one.status, SolveStatus::Limit { limit: 1 });
    assert_eq!(one.insertions, 1);
    assert_eq!(one.expansions, 1);

    let two = solve_board_with_limit(&simple, 2);
    assert_eq!(two.status, SolveStatus::Limit { limit: 2 });
    assert_eq!(two.insertions, 2);
    assert_eq!(two.expansions, 2);
    let three = solve_board_with_limit(&simple, 3);
    assert!(matches!(three.status, SolveStatus::Solved { .. }));
    assert_eq!(three.insertions, 3);

    let large = solve_board_with_limit(&simple, 60_000);
    assert!(matches!(large.status, SolveStatus::Solved { .. }));

    // Invalid input is rejected by Board::parse.
    assert!(Board::parse("@@>\n").is_err());
    assert!(Board::parse("###\n#@#\n").is_err());
    assert!(Board::parse("").is_err());
}

#[test]
fn cli_solve_reports_solved_impossible_limit_and_invalid() {
    let bin = env!("CARGO_BIN_EXE_puzzles");

    let run = |args: &[&str], input: &str| {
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
    };

    let simple = "######\n#@sdd#\n#do>d#\n######\n";
    let solved = run(&["solve"], simple);
    assert!(
        solved.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&solved.stderr)
    );
    let stdout = String::from_utf8_lossy(&solved.stdout);
    assert!(stdout.contains("result=solved\n"), "{stdout}");
    assert!(stdout.contains("minimum_energy=2\n"), "{stdout}");
    assert!(stdout.contains("route=RRD\n"), "{stdout}");
    assert!(
        stdout.lines().any(|line| line.starts_with("insertions=")),
        "{stdout}"
    );
    assert!(
        stdout.lines().any(|line| line.starts_with("expansions=")),
        "{stdout}"
    );
    assert!(
        stdout.lines().any(|line| line.starts_with("reinsertions=")),
        "{stdout}"
    );

    let impossible = run(&["solve"], "#####\n#@s##\n#####\n#>s##\n#####\n");
    assert!(impossible.status.success());
    let stdout = String::from_utf8_lossy(&impossible.stdout);
    assert!(stdout.contains("result=impossible\n"), "{stdout}");
    assert!(!stdout.contains("minimum_energy="), "{stdout}");
    assert!(!stdout.contains("route="), "{stdout}");

    let limited = run(&["solve", "--limit", "0"], simple);
    assert!(limited.status.success());
    let stdout = String::from_utf8_lossy(&limited.stdout);
    assert!(stdout.contains("result=limit\n"), "{stdout}");
    assert!(stdout.contains("limit=0\n"), "{stdout}");
    assert!(stdout.contains("insertions=0\n"), "{stdout}");

    let invalid = run(&["solve"], "not a board\n");
    assert!(!invalid.status.success());
    let stdout = String::from_utf8_lossy(&invalid.stdout);
    assert!(stdout.contains("result=invalid\n"), "{stdout}");
    let stderr = String::from_utf8_lossy(&invalid.stderr);
    assert!(stderr.contains("error:"), "{stderr}");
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

#[test]
fn all_nine_fixtures_report_outcomes_and_replay_every_proof() {
    let paths = fixture_paths();
    assert_eq!(paths.len(), 9);
    for path in paths {
        let text = fs::read_to_string(&path).expect("read fixture");
        let fixture = parse_fixture(&text).expect("parse fixture");
        let result = solve_board(&fixture.board);
        assert!(result.insertions <= DEFAULT_SEARCH_LIMIT);
        match &result.status {
            SolveStatus::Solved { min_energy, route } => {
                println!(
                    "fixture {}: result=solved min_energy={} spent={} route={} insertions={} expansions={} reinsertions={}",
                    fixture.name,
                    min_energy,
                    fixture.spent,
                    route,
                    result.insertions,
                    result.expansions,
                    result.reinsertions
                );
                assert!(
                    *min_energy <= fixture.spent,
                    "{}: solver minimum {min_energy} exceeds reference spent {}",
                    fixture.name,
                    fixture.spent
                );
                assert_minimal_replay(&fixture.board, *min_energy, route);
            }
            SolveStatus::Limit { limit } => panic!("{} exceeded {limit} insertions", fixture.name),
            SolveStatus::Impossible => {
                panic!(
                    "{}: known winning reference route exists, solver reported Impossible",
                    fixture.name
                );
            }
        }
    }
}

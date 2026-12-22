use coreward_puzzles::{
    analyze_board, analyze_plans, apply_strike, preview_strike, replay_route, solve_board,
    solve_board_with_limit, validate_energy, AnalysisOptions, Board, Dir, RulesError, SolveStatus,
    State, Tile, MASK_WORDS, MAX_CELLS, MAX_ENERGY, MAX_HEIGHT, MAX_WIDTH,
};

fn make_board_with(fill: char, width: usize, height: usize, edits: &[(usize, char)]) -> Board {
    assert_eq!(width * height, MAX_CELLS as usize);
    let mut cells = vec![fill; width * height];
    for &(index, symbol) in edits {
        cells[index] = symbol;
    }
    let rows: Vec<String> = (0..height)
        .map(|row| cells[row * width..(row + 1) * width].iter().collect())
        .collect();
    Board::parse(&rows.join("\n")).expect("rectangular board parses")
}

#[test]
fn limits_are_widened_and_energy_validation_is_shared() {
    assert_eq!((MAX_WIDTH, MAX_HEIGHT, MAX_CELLS), (255, 255, 900));
    assert_eq!(MASK_WORDS, 15);
    assert_eq!(MAX_ENERGY, 254);
    assert!(validate_energy(0).is_err());
    assert!(validate_energy(1).is_ok());
    assert!(validate_energy(MAX_ENERGY).is_ok());
    assert!(validate_energy(255).is_err());
    assert_eq!(
        validate_energy(255).unwrap_err(),
        RulesError::EnergyOutOfRange { energy: 255 }
    );

    let board = Board::parse("@s>").unwrap();
    assert!(analyze_plans(&board, 0, 100).is_err());
    assert!(analyze_plans(&board, 255, 100).is_err());
    assert!(analyze_plans(&board, 254, 100).is_ok());
    let valid = analyze_board(&board, 254, None, &AnalysisOptions::default());
    assert_eq!(valid.minimum, Some(1));
    for budget in [0u16, 255] {
        let rejected = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            analyze_board(&board, budget, None, &AnalysisOptions::default())
        }));
        assert!(rejected.is_err(), "budget {budget} must be rejected");
    }
}

#[test]
fn board_30x30_reaction_crosses_287_288_and_reaches_exit() {
    // Row 9 starts at index 270: start/emerald at 286/287, exit at 299.
    let board = make_board_with('d', 30, 30, &[(286, '@'), (287, 'g'), (299, '>')]);
    assert_eq!(board.start, 286);
    assert_eq!(board.exit, 299);
    assert_eq!(board.tiles[287], Tile::Emerald);
    let state = State::initial(&board, 1);
    let preview = preview_strike(&board, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 287);
    assert_eq!(preview.affected.bits(), (287..=298).collect::<Vec<u16>>());
    assert!(preview.affected.get(287));
    assert!(preview.affected.get(288));
    assert_eq!(preview.affected.words()[4].count_ones(), 12);
    assert_eq!(preview.affected.words()[4] >> 31 & 1, 1);
    assert_eq!(preview.affected.words()[4] >> 32 & 1, 1);
    assert_eq!(preview.affected.words()[4] >> 43, 0);

    // Cut at 287 clears the row through 298; exit 299 was never closed.
    let route = format!("R{}", "R".repeat(12));
    let replay = replay_route(&board, 1, &route, true).unwrap();
    assert!(replay.won);
    assert_eq!(replay.state.pos, 299);
    assert_eq!(replay.state.energy, 0);
    assert_eq!(replay.changed.bits(), (287..=298).collect::<Vec<u16>>());
    assert_eq!(replay.changed.words()[3], 0);
    assert_eq!(replay.changed.words()[4], ((1u64 << 12) - 1) << 31);
    let out = apply_strike(&board, &state, Dir::R).unwrap();
    assert_eq!(out.cleared_new, preview.affected);
}

#[test]
fn board_30x30_bedrock_and_tunnel_across_127_128_word_boundary() {
    // Row 4 starts at 120: 126=start, 127=emerald, 128=tunnel, 129-130=dirt,
    // 131=bedrock. Word 1 ends at 127; word 2 begins at 128.
    let board = make_board_with(
        'd',
        30,
        30,
        &[(0, '>'), (126, '@'), (127, 'g'), (128, '.'), (131, '#')],
    );
    assert_eq!(board.start, 126);
    let state = State::initial(&board, 1);
    assert!(state.is_open(&board, 128), "tunnel is always open");
    assert!(!state.is_open(&board, 131), "bedrock is never open");
    let preview = preview_strike(&board, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 127);
    assert_eq!(preview.affected.bits(), vec![127, 129, 130]);
    assert!(
        !preview.affected.get(128),
        "tunnel is transparent, not cleared"
    );
    assert!(!preview.affected.get(131), "bedrock stops the beam");
    assert_eq!(preview.affected.words()[1] >> 63, 1);
    assert_eq!(preview.affected.words()[2], 0b110, "indices 129 and 130");
    assert_eq!(preview.affected.words()[2] >> 3, 0);

    let replay = replay_route(&board, 1, "RRRR", true).unwrap();
    assert_eq!(replay.state.pos, 130);
    assert_eq!(replay.changed.bits(), vec![127, 129, 130]);
    assert_eq!(board.tiles[131], Tile::Bedrock);
    assert_eq!(board.tiles[128], Tile::Tunnel);
}

#[test]
fn amethyst_first_incoming_direction_and_ray_stop_across_word_boundary() {
    // All-bedrock 30x30 pocket around the 127/128 boundary.
    // start=126, s=127, a=128; row 5: d=155,d=156,g=157,a=158.
    // A dirt probe at 188 must survive because amethyst 158 stops the ray.
    let board = make_board_with(
        '#',
        30,
        30,
        &[
            (125, '>'),
            (126, '@'),
            (127, 's'),
            (128, 'a'),
            (155, 'd'),
            (156, 'd'),
            (157, 'g'),
            (158, 'a'),
            (188, 'd'),
        ],
    );
    assert_eq!(board.start, 126);
    assert_eq!(board.exit, 125);
    let state = State::initial(&board, 1);
    let preview = preview_strike(&board, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 127);
    assert_eq!(preview.affected.bits(), vec![127, 128, 155, 156, 157, 158]);
    assert!(
        !preview.affected.get(188),
        "uncleared amethyst stops the ray"
    );
    assert_eq!(preview.cascade_depth, 3);

    let replay = replay_route(&board, 1, "RLL", true).unwrap();
    assert!(replay.won);
    assert_eq!(replay.spent, 1);
    assert_eq!(replay.changed.bits(), vec![127, 128, 155, 156, 157, 158]);
}

#[test]
fn board_90x10_boundaries_and_index_899_are_safe() {
    // Row 1 starts at 90; 127/128 is col 37/38.
    let b127 = make_board_with('d', 90, 10, &[(0, '>'), (126, '@'), (127, 'g')]);
    assert_eq!(b127.start, 126);
    let state = State::initial(&b127, 1);
    let preview = preview_strike(&b127, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 127);
    assert_eq!(preview.affected.bits(), (127..=179).collect::<Vec<u16>>());
    assert!(preview.affected.get(127));
    assert!(preview.affected.get(128));
    assert!(!preview.affected.get(180), "must not wrap into row 2");

    // Row 3 starts at 270; 287/288 is col 17/18.
    let b287 = make_board_with('d', 90, 10, &[(0, '>'), (286, '@'), (287, 'g')]);
    let state = State::initial(&b287, 1);
    let preview = preview_strike(&b287, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 287);
    assert_eq!(preview.affected.bits(), (287..=359).collect::<Vec<u16>>());
    assert!(preview.affected.get(287));
    assert!(preview.affected.get(288));
    assert_eq!(preview.affected.words()[3], 0);
    assert_eq!(preview.affected.words()[4] >> 32 & 1, 1);
    assert!(!preview.affected.get(360), "must not wrap into row 4");

    // Last cell 899 is row 9 col 89; exit is directly above at 809.
    let b899 = make_board_with('d', 90, 10, &[(809, '>'), (898, '@'), (899, 's')]);
    assert_eq!(b899.tiles.len(), MAX_CELLS as usize);
    let state = State::initial(&b899, 1);
    let preview = preview_strike(&b899, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 899);
    assert_eq!(preview.cost, 1);
    assert_eq!(preview.affected.bits(), vec![899]);
    assert_eq!(preview.affected.words()[MASK_WORDS - 1], 1 << 3);
    for word in &preview.affected.words()[..MASK_WORDS - 1] {
        assert_eq!(*word, 0);
    }
    let replay = replay_route(&b899, 1, "RU", true).unwrap();
    assert!(replay.won);
    assert_eq!(replay.state.pos, 809);
    assert_eq!(replay.changed.bits(), vec![899]);
    assert_eq!(
        solve_board(&b899).status,
        SolveStatus::Solved {
            min_energy: 1,
            route: "RU".into()
        }
    );

    // 30x30 last cell 899 behaves the same.
    let b899_30 = make_board_with('d', 30, 30, &[(869, '>'), (898, '@'), (899, 's')]);
    let state = State::initial(&b899_30, 1);
    assert_eq!(
        preview_strike(&b899_30, &state, Dir::R).unwrap().origin,
        899
    );
    assert!(replay_route(&b899_30, 1, "RU", false).unwrap().won);
}

#[test]
fn board_30x30_strict_exhaustion_distinguishes_impossible_and_limit() {
    // Start and exit are open but completely walled off from the crystal at 899.
    let impossible = make_board_with('#', 30, 30, &[(0, '@'), (1, '>'), (899, 's')]);
    let result = solve_board(&impossible);
    assert_eq!(result.status, SolveStatus::Impossible);
    assert_eq!(result.expansions, 1);

    // Same open geometry with an adjacent affordable cut; a tiny state cap
    // returns Limit distinct from Impossible and never panics.
    let capped = make_board_with('d', 30, 30, &[(0, '>'), (1, '@'), (2, 's')]);
    let limited = solve_board_with_limit(&capped, 1);
    assert_eq!(limited.status, SolveStatus::Limit { limit: 1 });
    assert_ne!(limited.status, SolveStatus::Impossible);
}

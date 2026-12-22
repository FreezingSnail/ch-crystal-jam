use coreward_puzzles::rules::PulseDir;
use coreward_puzzles::{
    apply_strike, preview_strike, preview_strike_with_disabled, replay_route, solve_board,
    walk_step, Board, BoardError, Dir, Mask, RulesError, SolveStatus, State, Tile, TraceAction,
    MASK_WORDS, MAX_CELLS,
};

fn board(rows: &[&str]) -> Board {
    Board::parse(&rows.join("\n")).expect("valid board")
}

fn state_at(pos: u16, energy: u16) -> State {
    State {
        pos,
        cleared: Mask::new(),
        energy,
    }
}

fn assert_route_matches_preview(board: &Board, budget: u16, route: &str) {
    let replay = replay_route(board, budget, route, true).expect("route replays");
    let mut state = State::initial(board, budget);
    let mut spent = 0u16;
    for (index, ch) in route.chars().enumerate() {
        let dir = Dir::from_route_char(ch).expect("route direction");
        let neighbor = board.neighbors(state.pos, dir).expect("in bounds");
        let trace = &replay.trace[index];
        if state.is_open(board, neighbor) {
            let next = walk_step(board, &state, dir).expect("open walk");
            assert_eq!(trace.action, TraceAction::Walk);
            assert_eq!(trace.from, state.pos);
            assert_eq!(trace.to, neighbor);
            assert_eq!(trace.cost, 0);
            state = next;
        } else {
            let preview = preview_strike(board, &state, dir).expect("valid preview");
            let outcome = apply_strike(board, &state, dir).expect("affordable strike");
            assert_eq!(outcome.cost, preview.cost);
            assert_eq!(outcome.cleared_new, preview.affected);
            assert_eq!(outcome.reaction_size, preview.hit_count);
            assert_eq!(outcome.state.pos, preview.origin);
            assert_eq!(outcome.state.energy, state.energy - preview.cost);
            assert_eq!(trace.action, TraceAction::Cut);
            assert_eq!(trace.from, state.pos);
            assert_eq!(trace.to, preview.origin);
            assert_eq!(trace.cost, preview.cost);
            assert_eq!(trace.cleared_new, preview.affected);
            assert_eq!(trace.cascade_depth, preview.cascade_depth);
            spent += preview.cost;
            state = outcome.state;
        }
    }
    assert_eq!(replay.trace.len(), route.chars().count());
    assert_eq!(replay.state, state);
    assert_eq!(replay.spent, spent);
    assert_eq!(replay.state.energy, budget - spent);
    assert_eq!(replay.won, state.is_won(board));
}

fn parse(rows: &[&str]) -> Result<Board, BoardError> {
    Board::parse(&rows.join("\n"))
}

#[test]
fn tile_table_order_codes_symbols_and_costs() {
    let table = [
        (Tile::Start, 0u8, '@', Some(0u16)),
        (Tile::Exit, 1, '>', Some(0)),
        (Tile::Dirt, 2, 'd', Some(1)),
        (Tile::Stone, 3, 'o', Some(2)),
        (Tile::Basalt, 4, '+', Some(3)),
        (Tile::Bedrock, 5, '#', None),
        (Tile::Sapphire, 6, 's', Some(1)),
        (Tile::Ruby, 7, 'r', Some(1)),
        (Tile::Emerald, 8, 'g', Some(1)),
    ];
    for (tile, code, symbol, cost) in table {
        assert_eq!(tile.code(), code);
        assert_eq!(tile.symbol(), symbol);
        assert_eq!(Tile::from_symbol(symbol), Some(tile));
        assert_eq!(Tile::try_from_code(code), Some(tile));
        assert_eq!(tile.cost(), cost);
    }
    assert_eq!(Tile::try_from_code(9), None);
    assert_eq!(Tile::try_from_code(10), None);
    assert_eq!(Tile::from_symbol('a'), Some(Tile::Amethyst));
    assert_eq!(Tile::from_symbol('.'), Some(Tile::Tunnel));
    assert_eq!(Tile::from_symbol('x'), None);
    assert_eq!(Tile::from_symbol('S'), None);
    assert!(Tile::Sapphire.is_crystal());
    assert!(Tile::Ruby.is_crystal());
    assert!(Tile::Emerald.is_crystal());
    assert!(Tile::Amethyst.is_crystal());
    assert!(!Tile::Tunnel.is_crystal());
    assert!(!Tile::Dirt.is_crystal());
    assert!(!Tile::Bedrock.is_crystal());
}

#[test]
fn new_tiles_preserve_legacy_pack_codes_and_tunnel_openness() {
    assert_eq!(Tile::Amethyst.code(), 9);
    assert_eq!(Tile::Amethyst.symbol(), 'a');
    assert_eq!(Tile::Amethyst.cost(), Some(1));
    assert_eq!(Tile::Tunnel.code(), 10);
    assert_eq!(Tile::Tunnel.symbol(), '.');
    assert_eq!(Tile::Tunnel.cost(), Some(0));
    for code in 9u8..=10 {
        assert_eq!(Tile::try_from_code(code), None);
    }

    let b = board(&["@g.d>"]);
    let state = State::initial(&b, 1);
    assert_eq!(b.tiles[2], Tile::Tunnel);
    assert!(state.is_open(&b, 2));
    assert!(!state.is_open(&b, 3));

    // A tunnel is transparent to rays and free to walk through.
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 1);
    assert_eq!(preview.affected.bits(), vec![1, 3]);
    assert!(!preview.affected.get(2));
    let out = apply_strike(&b, &state, Dir::R).unwrap();
    let through = walk_step(&b, &out.state, Dir::R).unwrap();
    assert_eq!(through.pos, 2);
    assert_eq!(through.energy, 0);
}

#[test]
fn dir_order_and_steps_do_not_wrap_any_width() {
    assert_eq!(Dir::ALL, [Dir::U, Dir::R, Dir::D, Dir::L]);
    let width = 9u16;
    let height = 8u16;
    assert_eq!(Dir::U.step(10, width, height), Some(1));
    assert_eq!(Dir::R.step(10, width, height), Some(11));
    assert_eq!(Dir::D.step(10, width, height), Some(19));
    assert_eq!(Dir::L.step(10, width, height), Some(9));
    // Row seams do not wrap.
    assert_eq!(Dir::R.step(8, width, height), None);
    assert_eq!(Dir::L.step(9, width, height), None);
    assert_eq!(Dir::U.step(3, width, height), None);
    assert_eq!(Dir::D.step(75, width, height), None);
    // Odd width seams.
    let width = 5u16;
    let height = 3u16;
    assert_eq!(Dir::R.step(4, width, height), None);
    assert_eq!(Dir::L.step(5, width, height), None);
    assert_eq!(Dir::U.step(2, width, height), None);
    assert_eq!(Dir::D.step(12, width, height), None);
    assert_eq!(Dir::D.step(14, width, height), None);
    assert_eq!(Dir::U.step(10, width, height), Some(5));
    assert_eq!(Dir::R.step(6, width, height), Some(7));
    // Out of range positions are rejected.
    assert_eq!(Dir::R.step(15, width, height), None);

    let b = board(&["@s>", "ddd", "ddd"]);
    assert_eq!(b.neighbors(2, Dir::R), None);
    assert_eq!(b.neighbors(2, Dir::D), Some(5));
    assert_eq!(b.neighbors(3, Dir::L), None);
}

#[test]
fn mask_bits_union_popcount_and_unused_bits() {
    let mut mask = Mask::new();
    assert!(mask.is_empty());
    assert_eq!(mask.popcount(), 0);
    for index in [
        0u16, 1, 63, 64, 65, 127, 128, 191, 192, 255, 256, 287, 288, 895, 896, 899,
    ] {
        assert!(!mask.get(index));
        mask.set(index);
        assert!(mask.get(index));
    }
    assert_eq!(mask.popcount(), 16);
    assert_eq!(
        mask.bits(),
        vec![0, 1, 63, 64, 65, 127, 128, 191, 192, 255, 256, 287, 288, 895, 896, 899]
    );
    let mut other = Mask::new();
    other.set(2);
    other.set(287);
    other.set(256);
    other.set(899);
    mask.union(&other);
    assert_eq!(mask.popcount(), 17);
    assert!(mask.get(2));
    assert!(mask.get(256));
    assert!(mask.get(287));
    assert!(mask.get(899));
    assert_eq!(mask.bits(), {
        let mut v = vec![
            0, 1, 2, 63, 64, 65, 127, 128, 191, 192, 255, 256, 287, 288, 895, 896, 899,
        ];
        v.sort_unstable();
        v
    });
    assert_eq!(mask.difference_popcount(&other), 13);
    assert_eq!(other.difference_popcount(&mask), 0);
    assert!(other.is_subset_of(&mask));
    assert!(!mask.is_subset_of(&other));

    let mut high = Mask::new();
    high.set(287);
    high.set(899);
    let words = high.words();
    assert_eq!(words.len(), MASK_WORDS);
    assert_eq!(words[MASK_WORDS - 1] >> 4, 0, "unused bits must stay zero");
    assert_eq!(words[MASK_WORDS - 1], 1 << 3);
    for (index, &word) in words.iter().enumerate() {
        if index == 4 {
            assert_eq!(word, 1 << 31);
        } else if index != MASK_WORDS - 1 {
            assert_eq!(word, 0);
        }
    }
    // Setting every valid bit leaves all unused bits zero.
    let mut full = Mask::new();
    for index in 0..MAX_CELLS {
        full.set(index);
    }
    assert_eq!(full.popcount(), MAX_CELLS as u32);
    assert_eq!(full.words()[..14], [u64::MAX; 14]);
    assert_eq!(full.words()[14], 0xF);
    assert_eq!(full.words()[MASK_WORDS - 1] >> 4, 0);
    let raw = [u64::MAX; MASK_WORDS];
    let cleaned = Mask::from_words(raw);
    assert_eq!(cleaned.bits(), (0..MAX_CELLS).collect::<Vec<u16>>());
    assert_eq!(cleaned.words()[..14], [u64::MAX; 14]);
    assert_eq!(cleaned.words()[MASK_WORDS - 1], 0xF);
}

#[test]
fn parse_rejects_invalid_boards_with_locations() {
    assert_eq!(parse(&[]).unwrap_err(), BoardError::Empty);
    let dot = parse(&["@s>", "dzd"]).unwrap_err();
    assert_eq!(
        dot,
        BoardError::InvalidSymbol {
            symbol: 'z',
            line: 2,
            col: 2
        }
    );
    let bad_char = parse(&["@s>", "dxd"]).unwrap_err();
    assert_eq!(
        bad_char,
        BoardError::InvalidSymbol {
            symbol: 'x',
            line: 2,
            col: 2
        }
    );
    let unequal = parse(&["@s>", "dd"]).unwrap_err();
    assert_eq!(
        unequal,
        BoardError::UnequalRowLength {
            line: 2,
            expected: 3,
            found: 2
        }
    );
    let wide_row = format!("@s{}", "d".repeat(254));
    let too_wide = Board::parse(&wide_row).unwrap_err();
    assert_eq!(too_wide, BoardError::WidthOutOfRange { width: 256 });
    let too_tall_rows = vec!["@sd".to_string(); 256];
    let too_tall = Board::parse(&too_tall_rows.join("\n")).unwrap_err();
    assert_eq!(too_tall, BoardError::HeightOutOfRange { height: 256 });
    let area_row = format!("@{}s>", "d".repeat(27));
    let area_rows = vec![area_row; 31];
    let area = Board::parse(&area_rows.join("\n")).unwrap_err();
    assert_eq!(
        area,
        BoardError::AreaOutOfRange {
            width: 30,
            height: 31
        }
    );
    assert_eq!(parse(&["sd>d"]).unwrap_err(), BoardError::MissingStart);
    assert_eq!(
        parse(&["@@s>"]).unwrap_err(),
        BoardError::DuplicateStart { line: 1, col: 2 }
    );
    assert_eq!(parse(&["@sd"]).unwrap_err(), BoardError::MissingExit);
    assert_eq!(
        parse(&["@s>>"]).unwrap_err(),
        BoardError::DuplicateExit { line: 1, col: 4 }
    );
    assert_eq!(parse(&["@d>"]).unwrap_err(), BoardError::NoCrystal);
    assert_eq!(parse(&[]).unwrap_err(), BoardError::Empty);
    assert_eq!(
        parse(&["@s>", "", ">"]).unwrap_err(),
        BoardError::EmptyRow { line: 2 }
    );

    let valid = board(&["@s>"]);
    assert_eq!(valid.width, 3);
    assert_eq!(valid.height, 1);
    assert_eq!(valid.start, 0);
    assert_eq!(valid.exit, 2);
    assert_eq!(valid.rows(), vec!["@s>".to_string()]);
    assert_eq!(valid.tiles.len(), 3);
    assert_eq!(valid.tiles[1], Tile::Sapphire);
    assert_eq!(valid.tile(0), Some(Tile::Start));
    assert_eq!(valid.tile(3), None);

    // Area limit accepts 30x30 and 90x10 (900 cells) and 255-axis boards.
    let mut rows_30 = vec![format!("@s{}>", "d".repeat(27))];
    rows_30.extend(vec!["d".repeat(30); 29]);
    let b30 = Board::parse(&rows_30.join("\n")).unwrap();
    assert_eq!((b30.width, b30.height, b30.tiles.len()), (30, 30, 900));
    let mut rows_90 = vec![format!("@s{}>", "d".repeat(87))];
    rows_90.extend(vec!["d".repeat(90); 9]);
    let b90 = Board::parse(&rows_90.join("\n")).unwrap();
    assert_eq!((b90.width, b90.height, b90.tiles.len()), (90, 10, 900));
    let row_255 = format!("@s{}>", "d".repeat(252));
    let b255w = Board::parse(&row_255).unwrap();
    assert_eq!(
        (b255w.width, b255w.height, b255w.tiles.len()),
        (255, 1, 255)
    );
    let mut tall = vec!["@".to_string(), "s".to_string()];
    tall.extend((0..252).map(|_| "d".to_string()));
    tall.push(">".to_string());
    let b255h = Board::parse(&tall.join("\n")).unwrap();
    assert_eq!(
        (b255h.width, b255h.height, b255h.tiles.len()),
        (1, 255, 255)
    );
    assert_eq!(b255h.exit, 254);

    // 1-wide and 2-wide boards parse and replay.
    let narrow = board(&["@", "s", ">"]);
    assert_eq!(narrow.width, 1);
    assert_eq!(narrow.height, 3);
    let replay = replay_route(&narrow, 1, "DD", true).unwrap();
    assert!(replay.won);
    assert_eq!(replay.spent, 1);
    let two_wide = board(&["@s", "d>"]);
    let replay = replay_route(&two_wide, 1, "RD", true).unwrap();
    assert!(replay.won);
}

#[test]
fn state_initial_open_crystals_and_win_conditions() {
    let b = board(&["@ds>o"]);
    let state = State::initial(&b, 4);
    assert_eq!(state.pos, 0);
    assert_eq!(state.energy, 4);
    assert!(state.cleared.is_empty());
    assert!(state.is_open(&b, 0));
    assert!(state.is_open(&b, 3));
    assert!(!state.is_open(&b, 1));
    assert!(!state.is_open(&b, 2));
    assert_eq!(state.remaining_crystals(&b), 1);
    assert!(!state.is_won(&b));

    let mut at_exit = state;
    at_exit.pos = b.exit;
    assert!(!at_exit.is_won(&b), "crystal remains");
    let mut cleared = Mask::new();
    cleared.set(2);
    at_exit.cleared = cleared;
    assert_eq!(at_exit.remaining_crystals(&b), 0);
    assert!(at_exit.is_won(&b));

    // Bedrock is never open, even if a bit is set accidentally.
    let bedrock_board = board(&["@#s>"]);
    let mut s = State::initial(&bedrock_board, 0);
    s.cleared.set(1);
    assert!(!s.is_open(&bedrock_board, 1));
}

#[test]
fn preview_rejects_out_of_bounds_bedrock_and_open_targets() {
    let b = board(&["@ds>", "o++d", "dddd"]);
    let state = State::initial(&b, 5);
    assert_eq!(
        preview_strike(&b, &state, Dir::U).unwrap_err(),
        RulesError::OutOfBounds
    );
    assert_eq!(
        preview_strike(&b, &state, Dir::L).unwrap_err(),
        RulesError::OutOfBounds
    );
    let b2 = board(&["@#s>", "o++d", "dddd"]);
    let s2 = State::initial(&b2, 5);
    assert_eq!(
        preview_strike(&b2, &s2, Dir::R).unwrap_err(),
        RulesError::Bedrock
    );
    let mut open = state;
    open.cleared.set(1);
    assert_eq!(
        preview_strike(&b, &open, Dir::R).unwrap_err(),
        RulesError::AlreadyOpen
    );
}

#[test]
fn preview_and_strike_agree_and_dirt_stone_basalt_costs_apply() {
    let b = board(&["@do+>", "sddd#", "ddddd"]);
    // Layout: index 1=d (1), 2=o (2), 3=+ (3), 4=> exit.
    let state = State::initial(&b, 10);
    let dirt_preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(dirt_preview.origin, 1);
    assert_eq!(dirt_preview.dir, Dir::R);
    assert_eq!(dirt_preview.cost, 1);
    assert_eq!(dirt_preview.hit_count, 1);
    assert_eq!(dirt_preview.affected.bits(), vec![1]);

    let outcome = apply_strike(&b, &state, Dir::R).unwrap();
    assert!(outcome.paid);
    assert_eq!(outcome.cost, dirt_preview.cost);
    assert_eq!(outcome.cleared_new, dirt_preview.affected);
    assert_eq!(outcome.reaction_size, dirt_preview.hit_count);
    assert_eq!(outcome.state.pos, dirt_preview.origin);
    assert_eq!(outcome.state.energy, 9);
    assert_eq!(outcome.state.cleared, dirt_preview.affected);
    assert!(outcome.state.is_open(&b, 1));

    let stone_preview = preview_strike(&b, &outcome.state, Dir::R).unwrap();
    assert_eq!(stone_preview.origin, 2);
    assert_eq!(stone_preview.cost, 2);
    let outcome2 = apply_strike(&b, &outcome.state, Dir::R).unwrap();
    assert_eq!(outcome2.cost, stone_preview.cost);
    assert_eq!(outcome2.state.energy, 7);

    let basalt_preview = preview_strike(&b, &outcome2.state, Dir::R).unwrap();
    assert_eq!(basalt_preview.origin, 3);
    assert_eq!(basalt_preview.cost, 3);
    let outcome3 = apply_strike(&b, &outcome2.state, Dir::R).unwrap();
    assert_eq!(outcome3.cost, basalt_preview.cost);
    assert_eq!(outcome3.state.energy, 4);
    assert_eq!(outcome3.state.pos, 3);

    // The exit is open; walking into it is free, not a strike.
    let walked = walk_step(&b, &outcome3.state, Dir::R).unwrap();
    assert_eq!(walked.pos, 4);
    assert_eq!(walked.energy, 4);
    assert!(!walked.is_won(&b), "crystal at index 5 remains");
    assert_eq!(
        preview_strike(&b, &outcome3.state, Dir::L).unwrap_err(),
        RulesError::AlreadyOpen
    );
}

#[test]
fn unaffordable_cut_is_atomic_and_does_not_move_spend_or_clear() {
    let b = board(&["@+s>"]);
    let state = State::initial(&b, 2);
    let before = state;
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 1);
    assert_eq!(preview.cost, 3);
    assert_eq!(
        apply_strike(&b, &state, Dir::R).unwrap_err(),
        RulesError::Unaffordable { cost: 3, energy: 2 }
    );
    assert_eq!(state, before);
    assert_eq!(state.pos, 0);
    assert_eq!(state.energy, 2);
    assert!(state.cleared.is_empty());
    // Replay returns the error and leaves the caller's board/state independent.
    assert_eq!(
        replay_route(&b, 2, "R", false).unwrap_err(),
        RulesError::Unaffordable { cost: 3, energy: 2 }
    );
    // Walking into closed material is blocked, not free.
    assert_eq!(
        walk_step(&b, &state, Dir::R).unwrap_err(),
        RulesError::Blocked
    );
    // Bedrock blocks both strike and walk.
    let bedrock = board(&["@#s>"]);
    let bs = State::initial(&bedrock, 10);
    assert_eq!(
        preview_strike(&bedrock, &bs, Dir::R).unwrap_err(),
        RulesError::Bedrock
    );
    assert_eq!(
        walk_step(&bedrock, &bs, Dir::R).unwrap_err(),
        RulesError::Bedrock
    );
    assert_eq!(
        replay_route(&bedrock, 10, "R", false).unwrap_err(),
        RulesError::Bedrock
    );
}

#[test]
fn zero_energy_walks_can_reach_exit_but_crystals_must_be_gone() {
    // Spend the last energy cutting the sapphire at index 1, then walk into exit.
    let b = board(&["@s>"]);
    let replay = replay_route(&b, 1, "RR", true).unwrap();
    assert_eq!(replay.spent, 1);
    assert_eq!(replay.state.energy, 0);
    assert_eq!(replay.paid_cuts, 1);
    assert_eq!(replay.free_steps, 1);
    assert_eq!(replay.state.pos, 2);
    assert_eq!(replay.state.remaining_crystals(&b), 0);
    assert!(replay.won);
    assert!(replay.state.is_won(&b));

    // Entering the exit with a crystal still present does not win.
    let b = board(&["@>s"]);
    let state = State::initial(&b, 1);
    let at_exit = walk_step(&b, &state, Dir::R).unwrap();
    assert_eq!(at_exit.pos, 1);
    assert_eq!(at_exit.energy, 1);
    assert_eq!(at_exit.remaining_crystals(&b), 1);
    assert!(!at_exit.is_won(&b));
    let zero = State {
        energy: 0,
        ..at_exit
    };
    assert_eq!(walk_step(&b, &zero, Dir::L).unwrap().pos, 0);
    // Route R (walk to exit), R (cut sapphire), L (walk back to exit) wins at zero energy.
    let replay = replay_route(&b, 1, "RRL", true).unwrap();
    assert!(replay.won);
    assert_eq!(replay.state.pos, 1);
    assert_eq!(replay.state.energy, 0);
    assert_eq!(replay.paid_cuts, 1);
    assert_eq!(replay.free_steps, 2);
    assert_eq!(replay.changed.bits(), vec![2]);
    assert_eq!(replay.trace[0].action, TraceAction::Walk);
    assert_eq!(replay.trace[1].action, TraceAction::Cut);
    assert_eq!(replay.trace[2].action, TraceAction::Walk);
}

#[test]
fn walking_multiple_cells_is_free_at_zero_energy() {
    let b = board(&["@ds>"]);
    let replay = replay_route(&b, 2, "RRRLLLRRR", true).unwrap();
    assert_eq!(replay.spent, 2);
    assert_eq!(replay.paid_cuts, 2);
    assert_eq!(replay.free_steps, 7);
    assert_eq!(replay.state.energy, 0);
    assert_eq!(replay.state.pos, 3);
    assert!(replay.won);
    assert_eq!(replay.changed.bits(), vec![1, 2]);
    assert_eq!(replay.trace.len(), 9);
    for step in &replay.trace[2..] {
        assert_eq!(step.action, TraceAction::Walk);
        assert_eq!(step.cost, 0);
        assert_eq!(step.energy_before, 0);
        assert_eq!(step.energy_after, 0);
    }
    assert_eq!(
        walk_step(&b, &replay.state, Dir::R).unwrap_err(),
        RulesError::OutOfBounds
    );
    assert_eq!(
        replay_route(&b, 2, "RRRX", false).unwrap_err(),
        RulesError::InvalidRouteChar { index: 3, ch: 'X' }
    );
    assert_eq!(
        replay_route(&b, 2, "rrrr", false).unwrap_err(),
        RulesError::InvalidRouteChar { index: 0, ch: 'r' }
    );
    assert_eq!(
        replay_route(&b, 2, "U", false).unwrap_err(),
        RulesError::OutOfBounds
    );
}

#[test]
fn corner_ruby_blast_clips_without_row_wrap() {
    // Ruby at top-right corner (0,2); 3x3 is clipped to cols 1..2, rows 0..1.
    let b = board(&["d@r", ">dd"]);
    let state = State::initial(&b, 3);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 2);
    assert_eq!(preview.cost, 1);
    // Correct cells: (0,2)=2, (1,1)=4, (1,2)=5. Wrapped (1,0)=3 must not be hit.
    assert_eq!(preview.affected.bits(), vec![2, 4, 5]);
    assert_eq!(preview.hit_count, 3);
    assert!(!preview.affected.get(3));
    let out = apply_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(out.cleared_new.bits(), vec![2, 4, 5]);
    assert_eq!(out.reaction_size, 3);
    assert_eq!(out.state.pos, 2);

    // Bottom-left corner too: ruby at (1,0) clipped to rows 0..1, cols 0..1.
    let b = board(&["dd>", "r@d"]);
    let s = State::initial(&b, 3);
    let p = preview_strike(&b, &s, Dir::L).unwrap();
    assert_eq!(p.origin, 3);
    assert_eq!(p.affected.bits(), vec![0, 1, 3]);
    assert!(!p.affected.get(5));
}

#[test]
fn two_overlapping_ruby_blasts_trigger_once_and_overlap() {
    let b = board(&["@rddd", "ddrdd", "dddd>"]);
    let state = State::initial(&b, 5);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 1);
    assert_eq!(preview.cost, 1);
    assert_eq!(
        preview.affected.bits(),
        vec![1, 2, 3, 5, 6, 7, 8, 11, 12, 13]
    );
    assert_eq!(preview.hit_count, 10);
    assert_eq!(state.remaining_crystals(&b), 2);
    let out = apply_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(out.state.remaining_crystals(&b), 0);
    assert_eq!(out.state.cleared, preview.affected);
    assert_eq!(out.reaction_size, 10);
    assert_eq!(out.cost, 1);
    assert_eq!(out.state.energy, 4);
}

#[test]
fn ruby_blast_hits_emerald_and_beam_uses_original_strike_direction() {
    // Start at (1,0) aims R at ruby (1,1); blast reaches emerald (1,2);
    // emerald fires R along row 1 (not diagonal/down).
    let b = board(&["dddddd>", "@rgdddd", "ddddddd"]);
    let state = State::initial(&b, 5);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 8);
    assert_eq!(preview.cost, 1);
    assert_eq!(
        preview.affected.bits(),
        vec![0, 1, 2, 8, 9, 10, 11, 12, 13, 14, 15, 16]
    );
    assert_eq!(preview.hit_count, 12);
    // Row 2 beyond col 2 and rows 0/2 beyond col 2 stay untouched.
    for index in [3u16, 4, 17, 18, 19, 20] {
        assert!(!preview.affected.get(index), "index {index}");
    }
    let out = apply_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(out.state.remaining_crystals(&b), 0);
    assert_eq!(out.state.cleared.bits(), preview.affected.bits());
}

#[test]
fn mixed_chain_sapphire_ruby_emerald_all_use_original_direction_and_trigger_once() {
    // Start (1,0) aims R at emerald (1,1).
    // Emerald beam R hits ruby (1,2) and row 1 dirt to the edge.
    // Ruby blast (center (1,2)) hits sapphire (2,1) [joined to (2,0)]
    // and emerald (2,3), which fires its own beam R along row 2.
    let b = board(&["dddddd>", "@grdddd", "ssdgddd"]);
    let state = State::initial(&b, 4);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 8);
    assert_eq!(preview.cost, 1);
    let expected = vec![1, 2, 3, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20];
    assert_eq!(preview.affected.bits(), expected);
    assert_eq!(preview.hit_count, 16);
    assert_eq!(state.remaining_crystals(&b), 5);
    let out = apply_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(out.state.remaining_crystals(&b), 0);
    assert_eq!(out.state.cleared.bits(), expected);
    assert_eq!(out.cost, 1);
    assert_eq!(out.reaction_size, 16);
    // Second emerald beam used R: row 2 cols 4..6 cleared; row 1 cols 4..6
    // came from the first emerald's beam, and row 0 col 4 was never hit.
    assert!(!out.state.is_open(&b, 4));
    assert!(out.state.is_open(&b, 18));
    assert!(out.state.is_open(&b, 20));
}

#[test]
fn sapphire_blasts_clear_edge_connected_group_only() {
    // Group of two; edge connected sapphires clear together.
    let b = board(&["@ss>"]);
    let state = State::initial(&b, 1);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.affected.bits(), vec![1, 2]);
    assert_eq!(preview.hit_count, 2);
    assert_eq!(preview.cost, 1);
    let out = apply_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(out.state.remaining_crystals(&b), 0);

    // Diagonal sapphires are not connected and do not chain.
    let b = board(&["@sd", "s>s"]);
    let state = State::initial(&b, 1);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 1);
    assert_eq!(preview.affected.bits(), vec![1]);
    assert_eq!(preview.hit_count, 1);
    let out = apply_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(out.state.remaining_crystals(&b), 2);
    assert!(out.state.is_open(&b, 1));
    assert!(!out.state.is_open(&b, 3));
    assert!(!out.state.is_open(&b, 5));

    // Row seam: index 2 and index 3 are adjacent in linear memory only.
    let b = board(&["d@s", "s>d"]);
    let state = State::initial(&b, 1);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 2);
    assert_eq!(preview.affected.bits(), vec![2]);
    assert!(!preview.affected.get(3));
}

#[test]
fn sapphire_group_ignores_already_cleared_sapphires_when_chaining() {
    // A-B-C in a row; A was cleared earlier. Striking B must not jump through
    // the open A to reach C (C is adjacent to A, not B).
    let b = board(&["@sss>"]);
    let state = State::initial(&b, 3);
    let first = apply_strike(&b, &state, Dir::R).unwrap();
    // First strike clears all three; now split them directly:
    let mut cleared = Mask::new();
    cleared.set(2); // middle sapphire already open
    let split = State {
        pos: 0,
        cleared,
        energy: 2,
    };
    // From pos 0 strike R targets index 1; closed group is only index 1
    // because open index 2 blocks the path to index 3.
    let preview = preview_strike(&b, &split, Dir::R).unwrap();
    assert_eq!(preview.origin, 1);
    assert_eq!(preview.affected.bits(), vec![1]);
    assert!(!preview.affected.get(3));
    assert_eq!(split.remaining_crystals(&b), 2);
    assert_eq!(first.state.remaining_crystals(&b), 0);
}

#[test]
fn emerald_beam_passes_through_exit_and_stays_intact() {
    let b = board(&["@g>d"]);
    let state = State::initial(&b, 3);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 1);
    assert_eq!(preview.cost, 1);
    // Emerald at 1, exit at 2 remains intact, dirt at 3 is cleared.
    assert_eq!(preview.affected.bits(), vec![1, 3]);
    assert!(!preview.affected.get(2));
    assert_eq!(preview.hit_count, 2);
    assert_eq!(b.tiles[2], Tile::Exit);
    let out = apply_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(out.state.remaining_crystals(&b), 0);
    assert!(out.state.is_open(&b, 2));
    assert_eq!(b.tiles[2], Tile::Exit);
    let at_exit = walk_step(&b, &out.state, Dir::R).unwrap();
    assert_eq!(at_exit.pos, 2);
    assert!(at_exit.is_won(&b));
}

#[test]
fn emerald_beam_stops_at_bedrock_and_at_row_edge() {
    // Bedrock at 2 stops the beam before 3 and 4.
    let b = board(&["@g#d>"]);
    let state = State::initial(&b, 3);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.affected.bits(), vec![1]);
    assert_eq!(preview.hit_count, 1);
    let out = apply_strike(&b, &state, Dir::R).unwrap();
    assert!(!out.state.is_open(&b, 3));
    assert!(out.state.is_open(&b, 4));
    assert_eq!(b.tiles[2], Tile::Bedrock);
    assert_eq!(b.tiles[4], Tile::Exit);

    // Emerald on the right edge fires R: stops at edge, does not wrap to next row.
    let b = board(&["d@g", ">dd"]);
    let state = State::initial(&b, 3);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 2);
    assert_eq!(preview.affected.bits(), vec![2]);
    assert!(!preview.affected.get(3));
}

#[test]
fn emerald_beam_continues_through_open_cells_and_triggers_crystals() {
    // Manually build state with dirt at 2 already cleared; beam R from emerald 1
    // passes through open cell 2, hits ruby at 3, which blasts downward/around.
    let b = board(&["@gdrd", "ddddd", ">dddd"]);
    let mut cleared = Mask::new();
    cleared.set(2);
    let state = State {
        pos: 0,
        cleared,
        energy: 4,
    };
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 1);
    // Beam R hits index 2 (open, ignored), ruby 3 (blast rows0..1 cols2..4),
    // and dirt 4 from the beam itself.
    let expected = vec![1, 3, 4, 7, 8, 9];
    // Ruby center index 3 row0 col3: rows 0..1, cols 2..4 -> indices 2,3,4,7,8,9.
    // Excluding already-open index2 and @ at 0: 1,3,4,7,8,9.
    assert_eq!(preview.affected.bits(), expected);
    assert!(!preview.affected.get(2));
    let out = apply_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(out.cleared_new.bits(), expected);
    assert_eq!(out.state.cleared.bits(), vec![1, 2, 3, 4, 7, 8, 9]);
}

#[test]
fn amethyst_turns_clockwise_and_rays_stop_after_uncleared_amethysts() {
    // Strike R hits amethyst at (0,1), which turns to D and clears below.
    let b = board(&["@add>", "ddddd", "ddddd"]);
    let state = State::initial(&b, 1);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 1);
    assert_eq!(preview.cost, 1);
    assert_eq!(preview.affected.bits(), vec![1, 6, 11]);
    assert!(!preview.affected.get(2));
    assert_eq!(preview.cascade_depth, 1);

    // Emerald beam R stops after hitting amethyst at 2. That amethyst turns
    // R->D and stops on a second amethyst, which turns D->L.
    let b = board(&["@gad", "ddad", "ddd>"]);
    let state = State::initial(&b, 1);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.affected.bits(), vec![1, 2, 4, 5, 6]);
    assert!(!preview.affected.get(3));
    assert!(!preview.affected.get(7));
    assert!(!preview.affected.get(10));
    assert_eq!(preview.cascade_depth, 3);
}

#[test]
fn cleared_and_disabled_amethyst_ray_semantics() {
    let b = board(&["@gad>"]);
    let mut cleared = Mask::new();
    cleared.set(2);
    let state = State {
        pos: 0,
        cleared,
        energy: 1,
    };
    // Cleared amethyst is transparent: the beam passes through to dirt at 3.
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.affected.bits(), vec![1, 3]);
    assert_eq!(preview.cascade_depth, 1);

    // Disabled amethyst is still hit and still stops the beam, but does not
    // turn and fire its own ray.
    let fresh = State::initial(&b, 1);
    let disabled = preview_strike_with_disabled(&b, &fresh, Dir::R, Some(Tile::Amethyst)).unwrap();
    assert_eq!(disabled.affected.bits(), vec![1, 2]);
    assert_eq!(disabled.cascade_depth, 1);

    // A disabled amethyst as the strike origin clears only itself.
    let origin = board(&["@add>"]);
    let state = State::initial(&origin, 1);
    let disabled =
        preview_strike_with_disabled(&origin, &state, Dir::R, Some(Tile::Amethyst)).unwrap();
    assert_eq!(disabled.affected.bits(), vec![1]);
    assert_eq!(disabled.hit_count, 1);
    assert_eq!(disabled.cascade_depth, 0);
}

#[test]
fn fifo_footprint_first_incoming_direction_wins() {
    // Sapphire at (2,2) propagates R to amethyst (2,3) then D to emerald
    // (3,2). The amethyst reaches (3,3) first with incoming R, turning D->L.
    // The emerald later reaches the same cell with R, but must not override it.
    let b = board(&["######", "######", ">@sa##", "ddga##", "######", "######"]);
    let state = State::initial(&b, 1);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 14);
    assert_eq!(preview.affected.bits(), vec![14, 15, 18, 19, 20, 21]);
    assert!(!preview.affected.get(27));
    assert_eq!(preview.cascade_depth, 3);
}

#[test]
fn lab_gems_parse_render_count_and_keep_legacy_codes_strict() {
    let table = [
        (Tile::Topaz, 11u8, 't'),
        (Tile::Quartz, 12, 'q'),
        (Tile::Aquamarine, 13, 'w'),
    ];
    for (tile, code, symbol) in table {
        assert_eq!(tile.code(), code);
        assert_eq!(tile.symbol(), symbol);
        assert_eq!(Tile::from_symbol(symbol), Some(tile));
        assert_eq!(tile.cost(), Some(2));
        assert!(tile.is_crystal());
    }
    // Legacy strict decoding still rejects every non-legacy code, including
    // the new tile codes.
    for code in 9u8..=15 {
        assert_eq!(Tile::try_from_code(code), None, "code {code}");
    }

    let b = board(&["@tqw>"]);
    assert_eq!(b.width, 5);
    assert_eq!(b.height, 1);
    assert_eq!(b.rows(), vec!["@tqw>".to_string()]);
    assert_eq!(
        b.tiles,
        vec![
            Tile::Start,
            Tile::Topaz,
            Tile::Quartz,
            Tile::Aquamarine,
            Tile::Exit
        ]
    );
    assert_eq!(b.crystal_count(), 3);
    assert_eq!(State::initial(&b, 4).remaining_crystals(&b), 3);

    for symbol in ['t', 'q', 'w'] {
        let single = Board::parse(&format!("@{symbol}>")).expect("lab gem parses");
        assert_eq!(single.crystal_count(), 1);
        assert_eq!(single.rows(), vec![format!("@{symbol}>")]);
    }

    let err = parse(&["@d>"]).unwrap_err();
    assert_eq!(err, BoardError::NoCrystal);
    assert_eq!(
        err.to_string(),
        "board has no crystal (s, r, g, a, t, q or w)"
    );
}

#[test]
fn pulse_direction_compass_order_rotation_and_edge_clipping() {
    assert_eq!(
        PulseDir::ALL,
        [
            PulseDir::Up,
            PulseDir::Ne,
            PulseDir::Right,
            PulseDir::Se,
            PulseDir::Down,
            PulseDir::Sw,
            PulseDir::Left,
            PulseDir::Nw,
        ]
    );
    assert_eq!(PulseDir::from_dir(Dir::U), PulseDir::Up);
    assert_eq!(PulseDir::from_dir(Dir::R), PulseDir::Right);
    assert_eq!(PulseDir::from_dir(Dir::D), PulseDir::Down);
    assert_eq!(PulseDir::from_dir(Dir::L), PulseDir::Left);
    assert_eq!(PulseDir::Up.rotate(1), PulseDir::Ne);
    assert_eq!(PulseDir::Up.rotate(2), PulseDir::Right);
    assert_eq!(PulseDir::Up.rotate(-1), PulseDir::Nw);
    assert_eq!(PulseDir::Up.rotate(-2), PulseDir::Left);
    assert_eq!(PulseDir::Left.rotate(2), PulseDir::Up);
    assert_eq!(PulseDir::Nw.rotate(3), PulseDir::Right);

    // 5x3 board: bottom-centre cell is row 2, col 2 (index 12).
    let (w, h) = (5u16, 3u16);
    assert_eq!(PulseDir::Up.step(12, w, h), Some(7));
    assert_eq!(PulseDir::Ne.step(12, w, h), Some(8));
    assert_eq!(PulseDir::Right.step(12, w, h), Some(13));
    assert_eq!(PulseDir::Se.step(12, w, h), None);
    assert_eq!(PulseDir::Down.step(12, w, h), None);
    assert_eq!(PulseDir::Sw.step(12, w, h), None);
    assert_eq!(PulseDir::Left.step(12, w, h), Some(11));
    assert_eq!(PulseDir::Nw.step(12, w, h), Some(6));
    // Row seams clip instead of wrapping.
    assert_eq!(PulseDir::Right.step(9, w, h), None);
    assert_eq!(PulseDir::Left.step(10, w, h), None);
    assert_eq!(PulseDir::Ne.step(14, w, h), None);
    assert_eq!(PulseDir::Nw.step(10, w, h), None);
    assert_eq!(PulseDir::Se.step(9, w, h), None);
    assert_eq!(PulseDir::Up.step(2, w, h), None);
    assert_eq!(PulseDir::Down.step(5, w, h), Some(10));
    assert_eq!(PulseDir::Down.step(10, w, h), None);
    assert_eq!(PulseDir::Right.step(15, w, h), None);
}

#[test]
fn topaz_emits_forward_minus_45_and_plus_45_on_every_strike_axis() {
    let b = board(&["o@ooo", "ooooo", "ootoo", "ooooo", "ooo>o"]);
    let cases = [
        (11u16, Dir::R, vec![4u16, 8, 12, 13, 14, 18, 24]),
        (17, Dir::U, vec![0, 2, 4, 6, 7, 8, 12]),
        (13, Dir::L, vec![0, 6, 10, 11, 12, 16, 20]),
        (7, Dir::D, vec![12, 16, 17, 18, 20, 22, 24]),
    ];
    for (pos, dir, expected) in cases {
        let state = state_at(pos, 2);
        let preview = preview_strike(&b, &state, dir).unwrap();
        assert_eq!(preview.origin, 12);
        assert_eq!(preview.dir, dir);
        assert_eq!(preview.cost, 2);
        assert_eq!(preview.affected.bits(), expected);
        assert_eq!(preview.hit_count, expected.len() as u32);
        assert_eq!(preview.cascade_depth, 1);
        let out = apply_strike(&b, &state, dir).unwrap();
        assert_eq!(out.state.pos, 12);
        assert_eq!(out.state.energy, 0);
        assert_eq!(out.cost, 2);
        assert_eq!(out.cleared_new.bits(), expected);
    }

    // Incoming Right must not emit a backward ray.
    let state = state_at(11, 2);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    for behind in [0u16, 2, 6, 7, 10, 11, 16, 17, 20, 22] {
        assert!(
            !preview.affected.get(behind),
            "backward cell {behind} must not be hit"
        );
    }
}

#[test]
fn quartz_emits_four_diagonals_on_every_strike_axis_independent_of_incoming() {
    let b = board(&["o@ooo", "ooooo", "ooqoo", "ooooo", "ooo>o"]);
    let expected = vec![0u16, 4, 6, 8, 12, 16, 18, 20, 24];
    for (pos, dir) in [(11u16, Dir::R), (17, Dir::U), (13, Dir::L), (7, Dir::D)] {
        let state = state_at(pos, 2);
        let preview = preview_strike(&b, &state, dir).unwrap();
        assert_eq!(preview.origin, 12);
        assert_eq!(preview.cost, 2);
        assert_eq!(preview.affected.bits(), expected, "{dir:?}");
        assert_eq!(preview.hit_count, 9);
        assert_eq!(preview.cascade_depth, 1);
        let out = apply_strike(&b, &state, dir).unwrap();
        assert_eq!(out.state.pos, 12);
        assert_eq!(out.state.energy, 0);
        assert_eq!(out.cleared_new.bits(), expected);
    }
}

#[test]
fn aquamarine_stops_source_and_emits_minus_90_then_plus_90_on_every_axis() {
    let b = board(&["o@ooo", "ooooo", "oowoo", "ooooo", "ooo>o"]);
    let vertical = vec![2u16, 7, 12, 17, 22];
    let horizontal = vec![10u16, 11, 12, 13, 14];
    let cases = [
        (11u16, Dir::R, vertical.clone()),
        (17, Dir::U, horizontal.clone()),
        (13, Dir::L, vertical),
        (7, Dir::D, horizontal),
    ];
    for (pos, dir, expected) in cases {
        let state = state_at(pos, 2);
        let preview = preview_strike(&b, &state, dir).unwrap();
        assert_eq!(preview.origin, 12);
        assert_eq!(preview.cost, 2);
        assert_eq!(preview.affected.bits(), expected, "{dir:?}");
        assert_eq!(preview.hit_count, 5);
        assert_eq!(preview.cascade_depth, 1);
        let out = apply_strike(&b, &state, dir).unwrap();
        assert_eq!(out.state.pos, 12);
        assert_eq!(out.state.energy, 0);
        assert_eq!(out.cleared_new.bits(), expected);
    }
}

#[test]
fn diagonal_chains_rotate_topaz_and_turn_amethyst_and_aquamarine_diagonals() {
    // Quartz SE diagonal hits topaz at (2,2) with incoming SE. Topaz keeps
    // its forward SE continuation and adds right and down rays.
    let b = board(&["o>ooo", "@qooo", "ootoo", "ooooo", "ooo#o"]);
    let state = state_at(5, 2);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 6);
    assert_eq!(preview.cost, 2);
    assert_eq!(
        preview.affected.bits(),
        vec![0u16, 2, 6, 10, 12, 13, 14, 17, 18, 22, 24]
    );
    assert_eq!(preview.cascade_depth, 2);

    // Quartz NE diagonal hits amethyst at (1,3); it turns +90 from NE to SE,
    // and the original NE ray stops at the uncleared amethyst (0,4 untouched).
    let b = board(&["o>ooo", "o#oao", "o@qoo", "ooooo", "ooooo"]);
    let state = state_at(11, 2);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 12);
    assert_eq!(preview.cost, 2);
    assert_eq!(preview.affected.bits(), vec![8u16, 12, 14, 16, 18, 20, 24]);
    assert!(
        !preview.affected.get(4),
        "source diagonal stops at amethyst"
    );
    assert!(!preview.affected.get(6), "bedrock is never hit");
    assert_eq!(preview.cascade_depth, 2);

    // Quartz NE diagonal hits aquamarine at (1,3). Aqua emits NW and SE,
    // stops the source NE ray, and never hits beyond it at (0,4).
    let b = board(&["o>ooo", "ooowo", "o@qoo", "ooooo", "ooooo"]);
    let state = state_at(11, 2);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 12);
    assert_eq!(
        preview.affected.bits(),
        vec![0u16, 2, 6, 8, 12, 14, 16, 18, 20, 24]
    );
    assert!(!preview.affected.get(4));
    assert_eq!(preview.cascade_depth, 2);
}

#[test]
fn simultaneous_rays_collide_by_first_incoming_direction_and_fire_once() {
    // Sapphire (2,2) relays R to amethyst (2,3) and emerald (3,2) in U,R,D,L
    // order. The amethyst turns R->D and reaches aquamarine (3,3) first with
    // incoming Down. Emerald later reaches it with incoming Right, but the
    // aquamarine must fire only once: with Down it emits right and left, not
    // the up/down rays of the later Right pulse. Dirt above and below the
    // aquamarine therefore stays closed.
    let b = board(&[
        "#######", "###d###", ">@sa###", "ddgwddd", "###d###", "#######",
    ]);
    let state = state_at(15, 1);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 16);
    assert_eq!(preview.cost, 1);
    assert_eq!(
        preview.affected.bits(),
        vec![16u16, 17, 21, 22, 23, 24, 25, 26, 27]
    );
    assert_eq!(preview.hit_count, 9);
    assert_eq!(preview.cascade_depth, 3);
    assert!(!preview.affected.get(10), "wrong incoming up ray");
    assert!(!preview.affected.get(31), "wrong incoming down ray");
    let out = apply_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(out.state.energy, 0);
    assert_eq!(out.state.remaining_crystals(&b), 0);
    assert_eq!(out.cleared_new.bits(), preview.affected.bits());
}

#[test]
fn redirects_terminate_when_a_loop_returns_to_an_already_hit_crystal() {
    // Emerald (1,2) fires Right into an amethyst loop:
    // right -> down -> left -> up. The upward ray returns to the origin
    // emerald, which is already hit and must not fire again; it continues to
    // the dirt above (0,2) once and stops at the edge.
    let b = board(&["ooooo", "o@gao", "ooaao", "ooooo", "oooo>"]);
    let state = state_at(6, 1);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 7);
    assert_eq!(preview.cost, 1);
    assert_eq!(preview.affected.bits(), vec![2u16, 7, 8, 12, 13]);
    assert_eq!(preview.hit_count, 5);
    assert_eq!(preview.cascade_depth, 4);
    let out = apply_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(out.state.remaining_crystals(&b), 0);
    assert_eq!(out.state.energy, 0);
}

#[test]
fn lab_gem_rays_clip_at_edges_and_stop_at_bedrock() {
    // Quartz on the top edge clips NE/NW immediately and clips SE/SW at the
    // row and column edges without wrapping.
    let b = board(&["@qooo", "ooooo", "ooooo", "ooo>o"]);
    let state = State::initial(&b, 2);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 1);
    assert_eq!(preview.cost, 2);
    assert_eq!(preview.affected.bits(), vec![1u16, 5, 7, 13, 19]);
    assert_eq!(preview.cascade_depth, 1);

    // Bedrock at (1,3) blocks the NE quartz ray; cells beyond it at (0,4)
    // stay closed while the other three diagonals clear normally.
    let b = board(&["ooooo", "ooo#o", "o@qoo", "ooooo", "oo>oo"]);
    let state = State::initial(&b, 2);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 12);
    assert_eq!(preview.affected.bits(), vec![0u16, 6, 12, 16, 18, 20, 24]);
    assert!(!preview.affected.get(4));
    assert!(!preview.affected.get(8));

    // Emerald hits aquamarine; the aqua up ray stops at bedrock (1,2), while
    // the down ray reaches the bottom edge and clips there.
    let b = board(&["ooooo", "oo#oo", "@gwoo", "ooooo", "oooo>"]);
    let state = State::initial(&b, 1);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 11);
    assert_eq!(preview.cost, 1);
    assert_eq!(preview.affected.bits(), vec![11u16, 12, 17, 22]);
    assert!(!preview.affected.get(7));
    assert!(!preview.affected.get(13));
    assert!(!preview.affected.get(14));
    assert_eq!(preview.cascade_depth, 2);
}

#[test]
fn lab_gems_cost_two_and_refuse_underfunded_strikes_without_mutation() {
    for symbol in ['t', 'q', 'w'] {
        let b = Board::parse(&format!("@{symbol}>")).unwrap();
        let state = State::initial(&b, 1);
        let before = state;
        let preview = preview_strike(&b, &state, Dir::R).unwrap();
        assert_eq!(preview.origin, 1);
        assert_eq!(preview.cost, 2);
        assert_eq!(preview.affected.bits(), vec![1]);
        assert_eq!(
            apply_strike(&b, &state, Dir::R).unwrap_err(),
            RulesError::Unaffordable { cost: 2, energy: 1 }
        );
        assert_eq!(state, before);
        assert_eq!(state.energy, 1);
        assert_eq!(state.pos, 0);
        assert!(state.cleared.is_empty());
        assert_eq!(
            replay_route(&b, 1, "R", false).unwrap_err(),
            RulesError::Unaffordable { cost: 2, energy: 1 }
        );
        let affordable = State::initial(&b, 2);
        let out = apply_strike(&b, &affordable, Dir::R).unwrap();
        assert_eq!(out.cost, 2);
        assert_eq!(out.state.energy, 0);
        assert_eq!(out.state.pos, 1);
        assert_eq!(out.state.remaining_crystals(&b), 0);
    }
}

#[test]
fn one_energy_sapphire_relay_triggers_lab_gems_for_free() {
    for symbol in ['t', 'q', 'w'] {
        let b = Board::parse(&format!("@s{symbol}>")).unwrap();
        let state = State::initial(&b, 1);
        let preview = preview_strike(&b, &state, Dir::R).unwrap();
        assert_eq!(preview.origin, 1);
        assert_eq!(preview.cost, 1);
        assert_eq!(preview.affected.bits(), vec![1u16, 2]);
        assert_eq!(preview.cascade_depth, 1);
        let out = apply_strike(&b, &state, Dir::R).unwrap();
        assert_eq!(out.cost, 1);
        assert_eq!(out.state.energy, 0);
        assert_eq!(out.state.remaining_crystals(&b), 0);
        let replay = replay_route(&b, 1, "RRR", true).unwrap();
        assert!(replay.won, "{symbol}");
        assert_eq!(replay.spent, 1, "{symbol}");
        assert_eq!(replay.state.energy, 0, "{symbol}");
    }
}

#[test]
fn disabled_lab_gems_are_inert_but_aquamarine_still_stops_rays() {
    // Emerald ray R reaches aquamarine at (1,3). Disabling aquamarine still
    // clears it and still stops the emerald ray before (1,4), but suppresses
    // the up/down aqua rays into column 3.
    let b = board(&["ooooo", "o@gwo", "ooooo", "ooooo", "oooo>"]);
    let fresh = State::initial(&b, 5);
    let normal = preview_strike(&b, &fresh, Dir::R).unwrap();
    assert_eq!(normal.origin, 7);
    assert_eq!(normal.cost, 1);
    assert_eq!(normal.affected.bits(), vec![3u16, 7, 8, 13, 18, 23]);
    assert_eq!(normal.cascade_depth, 2);

    let disabled =
        preview_strike_with_disabled(&b, &fresh, Dir::R, Some(Tile::Aquamarine)).unwrap();
    assert_eq!(disabled.cost, 1);
    assert_eq!(disabled.affected.bits(), vec![7u16, 8]);
    assert_eq!(disabled.cascade_depth, 1);
    assert!(!disabled.affected.get(9), "emerald ray stops at aqua");
    assert!(!disabled.affected.get(3));

    // A disabled lab gem struck directly still costs its normal tile cost and
    // fires no effect.
    for (symbol, tile) in [
        ('t', Tile::Topaz),
        ('q', Tile::Quartz),
        ('w', Tile::Aquamarine),
    ] {
        let b = Board::parse(&format!("@{symbol}>")).unwrap();
        let fresh = State::initial(&b, 2);
        let disabled = preview_strike_with_disabled(&b, &fresh, Dir::R, Some(tile)).unwrap();
        assert_eq!(disabled.cost, 2);
        assert_eq!(disabled.affected.bits(), vec![1]);
        assert_eq!(disabled.cascade_depth, 0);
    }
}

#[test]
fn canonical_lab_puzzles_replay_with_expected_spend_and_solver_minimum() {
    let topaz_fan = [
        "oo+oo+oo+",
        "+oo+oo+oo",
        "o+oo+og+o",
        "oo+oo+oo+",
        "ooodtoog>",
        "oo+@doo+o",
        "o+oo+og+o",
        "oo+oo+oo+",
    ];
    let aqua_split = [
        "oo+oo+oo+",
        "+oo+oo+oo",
        "o+oo+oo+o",
        "oo+oo+oo+",
        "ogodwoog>",
        "oo+@doo+o",
        "o+oo+oo+o",
        "oo+oo+oo+",
    ];
    let rose_windows = [
        "o>+oo+oo+",
        "+oo+oo+oo",
        "ooroo+roo",
        "oo+odo+oo",
        "o+ooqoo+o",
        "oo+o@o+oo",
        "ooroo+roo",
        "+oo+oo+oo",
    ];
    let prism_relay = [
        "oo+oo+oo+",
        "+o>dqo+oo",
        "o+oo+oo+o",
        "oo+oo+wo+",
        "+oosssooo",
        "ooo@toooo",
        "oo+oooo+o",
        "oo+oo+oo+",
    ];
    let cases = [
        ("Topaz fan", &topaz_fan, "URRRRR", 3u16, 3u16),
        ("Aqua split", &aqua_split, "RURRRR", 3, 3),
        ("Rose windows", &rose_windows, "UULLUULU", 3, 3),
        ("Prism relay", &prism_relay, "URUUULL", 2, 2),
    ];
    for (name, rows, route, expected_spend, expected_minimum) in cases {
        let b = board(rows);
        assert_route_matches_preview(&b, expected_spend, route);
        let replay = replay_route(&b, expected_spend, route, true).unwrap();
        assert!(replay.won, "{name}");
        assert_eq!(replay.spent, expected_spend, "{name}");
        assert_eq!(replay.state.energy, 0, "{name}");
        assert_eq!(replay.state.pos, b.exit, "{name}");
        assert_eq!(replay.state.remaining_crystals(&b), 0, "{name}");
        match solve_board(&b).status {
            SolveStatus::Solved {
                min_energy,
                route: optimal_route,
            } => {
                assert_eq!(min_energy, expected_minimum, "{name}");
                let optimal = replay_route(&b, min_energy, &optimal_route, false)
                    .unwrap_or_else(|e| panic!("{name} optimal replay: {e}"));
                assert!(optimal.won, "{name}");
                assert_eq!(optimal.spent, min_energy, "{name}");
            }
            other => panic!("{name}: expected solved, got {other:?}"),
        }
    }
}

#[test]
fn prism_relay_direct_right_spends_two_while_up_spends_one_before_the_extra_cut() {
    let b = board(&[
        "oo+oo+oo+",
        "+o>dqo+oo",
        "o+oo+oo+o",
        "oo+oo+wo+",
        "+oosssooo",
        "ooo@toooo",
        "oo+oooo+o",
        "oo+oo+oo+",
    ]);
    let fresh = State::initial(&b, 2);

    let right = preview_strike(&b, &fresh, Dir::R).unwrap();
    assert_eq!(right.origin, 49);
    assert_eq!(right.cost, 2);
    assert_eq!(
        right.affected.bits(),
        vec![3u16, 5, 13, 21, 23, 29, 33, 37, 39, 40, 41, 43, 45, 49, 50, 51, 52, 53, 59, 69]
    );
    let right_out = apply_strike(&b, &fresh, Dir::R).unwrap();
    assert_eq!(right_out.cost, 2);
    assert_eq!(right_out.state.energy, 0);
    assert_eq!(right_out.state.remaining_crystals(&b), 0);
    assert!(!right_out.state.is_open(&b, 12));

    let up = preview_strike(&b, &fresh, Dir::U).unwrap();
    assert_eq!(up.origin, 39);
    assert_eq!(up.cost, 1);
    assert_eq!(
        up.affected.bits(),
        vec![3u16, 4, 5, 9, 13, 19, 21, 22, 23, 29, 31, 33, 37, 39, 40, 41, 43, 45, 49, 53]
    );
    let up_out = apply_strike(&b, &fresh, Dir::U).unwrap();
    assert_eq!(up_out.cost, 1);
    assert_eq!(up_out.state.energy, 1);
    assert_eq!(up_out.state.remaining_crystals(&b), 0);
    assert!(!up_out.state.is_open(&b, 12));

    let replay = replay_route(&b, 2, "URUUULL", true).unwrap();
    assert!(replay.won);
    assert_eq!(replay.spent, 2);
    assert_eq!(replay.state.energy, 0);
    assert!(replay.state.is_open(&b, 12));
}

use coreward_puzzles::{apply_strike, preview_strike, replay_route, Board, Dir, State};

fn board(rows: &[&str]) -> Board {
    Board::parse(&rows.join("\n")).expect("valid board")
}

#[test]
fn max_board_clears_indices_255_256_287_across_mask_words() {
    let mut rows = Vec::new();
    rows.push(format!(">{}", "d".repeat(17))); // exit at index 0
    for _ in 1..13 {
        rows.push("d".repeat(18));
    }
    // row 13 (index 234): all dirt
    rows.push("d".repeat(18));
    // row 14 (index 252): col2 is start, col3 is ruby origin at index 255
    rows.push(format!("dd@r{}", "d".repeat(14)));
    // row 15 (index 270): cols 2..17 are one sapphire group ending at index 287
    rows.push(format!("dd{}", "s".repeat(16)));
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();
    let b = board(&refs);
    assert_eq!(b.width, 18);
    assert_eq!(b.height, 16);
    assert_eq!(b.tiles.len(), 288);
    assert_eq!(b.start, 254);
    assert_eq!(b.exit, 0);
    assert_eq!(b.tiles[255], coreward_puzzles::Tile::Ruby);
    assert_eq!(b.tiles[287], coreward_puzzles::Tile::Sapphire);

    let state = State::initial(&b, 1);
    assert_eq!(state.remaining_crystals(&b), 17);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 255);
    assert_eq!(preview.cost, 1);

    let mut expected = vec![236u16, 237, 238, 255, 256];
    expected.extend(272u16..=287);
    assert_eq!(preview.affected.bits(), expected);
    assert_eq!(preview.hit_count, 21);
    assert!(preview.affected.get(255), "last bit of word 3");
    assert!(preview.affected.get(256), "first bit of word 4");
    assert!(preview.affected.get(287), "last valid bit");
    assert_eq!(preview.affected.words()[3] >> 63, 1);
    assert_eq!(preview.affected.words()[4] & 1, 1);
    assert_eq!(preview.affected.words()[4] >> 31, 1);
    assert_eq!(preview.affected.words()[4] >> 32, 0);

    let replay = replay_route(&b, 1, "R", true).unwrap();
    assert_eq!(replay.spent, 1);
    assert_eq!(replay.state.energy, 0);
    assert_eq!(replay.state.pos, 255);
    assert_eq!(replay.state.remaining_crystals(&b), 0);
    assert_eq!(replay.changed.bits(), expected);
    assert!(!replay.won, "exit at index 0 is not reached yet");
    // Full mask words have zero unused bits.
    assert_eq!(replay.changed.words()[4] >> 32, 0);
    let out = apply_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(out.state.cleared, preview.affected);
    assert_eq!(out.reaction_size, 21);
}

#[test]
fn reactions_cross_9x8_viewport_seams_without_clipping() {
    let mut rows = vec!["d".repeat(18); 16];
    // exit at top-right, start at row7 col7 (index 7*18+7=133)
    let mut first: Vec<char> = rows[0].chars().collect();
    first[17] = '>';
    rows[0] = first.into_iter().collect();
    let mut start_row: Vec<char> = rows[7].chars().collect();
    start_row[7] = '@';
    // Sapphire group crosses col8->col9 (horizontal viewport seam) and
    // row7->row8 (vertical viewport seam).
    start_row[8] = 's';
    start_row[9] = 's';
    rows[7] = start_row.into_iter().collect();
    let mut below: Vec<char> = rows[8].chars().collect();
    below[8] = 's';
    below[9] = 's';
    rows[8] = below.into_iter().collect();
    let refs: Vec<&str> = rows.iter().map(String::as_str).collect();
    let b = board(&refs);
    assert_eq!(b.width, 18);
    assert_eq!(b.height, 16);
    assert_eq!(b.start, 133);
    let state = State::initial(&b, 1);
    let preview = preview_strike(&b, &state, Dir::R).unwrap();
    assert_eq!(preview.origin, 134);
    assert_eq!(
        preview.affected.bits(),
        vec![134, 135, 152, 153],
        "group crosses both 9-wide column and 8-tall row seams"
    );
    assert_eq!(preview.hit_count, 4);
    let replay = replay_route(&b, 1, "R", false).unwrap();
    assert_eq!(replay.changed.bits(), vec![134, 135, 152, 153]);
    assert_eq!(replay.state.remaining_crystals(&b), 0);
}

#[test]
fn half_open_row_seam_walk_and_strike_do_not_wrap() {
    // 3-wide board: row seams are between 2/3 and 5/6.
    let b = board(&["@ds", "sd>"]);
    assert_eq!(b.width, 3);
    assert_eq!(b.height, 2);
    let state = State::initial(&b, 1);
    // From start index0, Up/Left out of bounds.
    assert!(preview_strike(&b, &state, Dir::U).is_err());
    assert!(preview_strike(&b, &state, Dir::L).is_err());
    // Right is dirt index1; down is sapphire index3.
    assert_eq!(preview_strike(&b, &state, Dir::R).unwrap().origin, 1);
    assert_eq!(preview_strike(&b, &state, Dir::D).unwrap().origin, 3);
    // From index2 (top-right), Right is out of bounds not index3.
    let top_right = State { pos: 2, ..state };
    assert_eq!(
        preview_strike(&b, &top_right, Dir::R).unwrap_err(),
        coreward_puzzles::RulesError::OutOfBounds
    );
    // From index3 (bottom-left), Left is out of bounds not index2.
    let bottom_left = State { pos: 3, ..state };
    assert_eq!(
        preview_strike(&b, &bottom_left, Dir::L).unwrap_err(),
        coreward_puzzles::RulesError::OutOfBounds
    );
    // Ruby at top-right clips across row seam but not around the edge.
    let b = board(&["d@r", ">dd"]);
    let s = State::initial(&b, 1);
    let p = preview_strike(&b, &s, Dir::R).unwrap();
    assert_eq!(p.affected.bits(), vec![2, 4, 5]);
    assert!(!p.affected.get(3));
}

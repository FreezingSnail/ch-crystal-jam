use coreward_puzzles::{chambers::generate, replay_route, Region, SlotSpec};

#[test]
fn planned_candidate_has_replayable_route_and_stable_markers() {
    let spec = SlotSpec::from_profile(Region::Emerald, coreward_puzzles::Profile::Learn, 0);
    let first = generate(&spec, 2026, 0, 3).unwrap();
    let second = generate(&spec, 2026, 0, 3).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.connectors.len(), 2);
    let replay = replay_route(&first.board, first.route.len() as u16, &first.route, false).unwrap();
    assert!(replay.won);
}

#[test]
fn rejects_empty_chamber_plan() {
    let spec = SlotSpec::from_profile(Region::Sapphire, coreward_puzzles::Profile::Learn, 0);
    assert!(generate(&spec, 2026, 0, 0).is_err());
}

#[test]
fn real_connectors_cross_screen_seams_and_share_one_budget() {
    use coreward_puzzles::{solve_board, Profile, SolveStatus, Tile};
    let mut rows = std::collections::HashSet::new();
    for region in Region::ALL {
        let spec = SlotSpec::from_profile(region, Profile::Practice, 0).with_size(18, 16);
        let p = generate(&spec, 2026, 0, 2).unwrap();
        assert!(rows.insert(p.board.rows()));
        let replay = replay_route(&p.board, 255, &p.route, true).unwrap();
        assert!(replay.won && replay.changed.get(p.connectors[0]));
        assert!(replay_route(&p.board, replay.spent - 1, &p.route, false).is_err());
        let mut blocked = p.board.clone();
        blocked.tiles[p.connectors[0] as usize] = Tile::Bedrock;
        assert_eq!(solve_board(&blocked).status, SolveStatus::Impossible);
        let detour = if p.route.ends_with('D') { "UD" } else { "DU" };
        assert!(replay_route(
            &p.board,
            replay.spent + 1,
            &format!("{detour}{}", p.route),
            false
        )
        .is_err());
        assert!(generate(&spec, 2026, 0, 7).is_err());
        assert_ne!(p.board, generate(&spec, 2026, 1, 2).unwrap().board);
    }
}

#[test]
fn sapphire_strike_opens_both_sides_of_the_viewport_seam() {
    let spec = SlotSpec::from_profile(Region::Sapphire, coreward_puzzles::Profile::Practice, 0)
        .with_size(18, 16);
    let p = generate(&spec, 2026, 0, 2).unwrap();
    let mut s = p.board.initial_state(255);
    for step in p.route.chars() {
        let d = coreward_puzzles::Dir::from_route_char(step).unwrap();
        if let Ok(next) = coreward_puzzles::walk_step(&p.board, &s, d) {
            s = next;
            continue;
        }
        let cut = coreward_puzzles::apply_strike(&p.board, &s, d).unwrap();
        if cut.cleared_new.get(p.connectors[0]) {
            let cells = cut.cleared_new.bits();
            assert!(cells.iter().any(|i| i % 18 < 9) && cells.iter().any(|i| i % 18 >= 9));
            return;
        }
        s = cut.state;
    }
    panic!("connector was never cleared");
}

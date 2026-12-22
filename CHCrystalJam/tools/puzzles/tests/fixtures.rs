use std::fs;
use std::path::PathBuf;

use coreward_puzzles::{
    parse_fixture, replay_route, Board, Mask, RulesError, TraceAction, FIXTURE_COUNT,
};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

fn fixture_paths() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = fs::read_dir(fixtures_dir())
        .expect("fixtures directory")
        .map(|entry| entry.expect("dir entry").path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("txt"))
        .collect();
    paths.sort();
    paths
}

#[test]
fn fixture_files_are_present_and_sorted() {
    let paths = fixture_paths();
    assert_eq!(paths.len(), FIXTURE_COUNT);
    let names: Vec<String> = paths
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        vec![
            "r0_l0_blue_seam.txt",
            "r0_l1_dogleg.txt",
            "r0_l2_forked_vein.txt",
            "r1_l0_first_spark.txt",
            "r1_l1_crossfire.txt",
            "r1_l2_fuse_box.txt",
            "r2_l0_sightline.txt",
            "r2_l1_right_angle.txt",
            "r2_l2_prism_fault.txt",
        ]
    );
}

#[test]
fn fixture_files_are_language_neutral_key_value_text() {
    for path in fixture_paths() {
        let text = fs::read_to_string(&path).expect("read fixture");
        assert!(text.contains("name="));
        assert!(text.contains("region="));
        assert!(text.contains("level="));
        assert!(text.contains("budget="));
        assert!(text.contains("spent="));
        assert!(text.contains("route="));
        assert!(text.contains("changed="));
        assert!(text.contains("crystal_count="));
        assert!(text.contains("rows="));
        assert!(!text.contains(".json"));
        let fixture = parse_fixture(&text).expect("fixture parses");
        assert_eq!(fixture.board.height, 8);
        assert_eq!(fixture.board.width, 9);
        assert_eq!(fixture.rows.len(), 8);
        for row in &fixture.rows {
            assert!(!row.contains('.'));
            assert_eq!(row.len(), 9);
        }
    }
}

#[test]
fn all_nine_reference_routes_win_with_exact_energy_and_changed_cells() {
    let expected_names = [
        ("Blue seam", 0u8, 0u8, 12u16, 10u16, 11u32),
        ("Dogleg", 0, 1, 14, 13, 13),
        ("Forked vein", 0, 2, 16, 16, 15),
        ("First spark", 1, 0, 8, 6, 5),
        ("Crossfire", 1, 1, 13, 12, 8),
        ("Fuse box", 1, 2, 12, 12, 9),
        ("Sightline", 2, 0, 11, 10, 3),
        ("Right angle", 2, 1, 14, 14, 4),
        ("Prism fault", 2, 2, 19, 19, 11),
    ];

    for (path, expected) in fixture_paths().iter().zip(expected_names.iter()) {
        let text = fs::read_to_string(path).expect("read fixture");
        let fixture = parse_fixture(&text).expect("parse fixture");
        assert_eq!(fixture.name, expected.0);
        assert_eq!(fixture.region, expected.1);
        assert_eq!(fixture.level, expected.2);
        assert_eq!(fixture.budget, expected.3);
        assert_eq!(fixture.spent, expected.4);
        assert_eq!(fixture.crystal_count, expected.5);

        let board: Board = fixture.board.clone();
        let initial_crystals = board.tiles.iter().filter(|tile| tile.is_crystal()).count() as u32;
        assert_eq!(initial_crystals, fixture.crystal_count);
        assert!(fixture.budget >= fixture.spent);

        let replay = replay_route(&board, fixture.budget, &fixture.route, true)
            .unwrap_or_else(|err| panic!("{}: {err}", fixture.name));
        assert!(replay.won, "{}", fixture.name);
        assert!(replay.state.is_won(&board), "{}", fixture.name);
        assert_eq!(replay.state.pos, board.exit, "{}", fixture.name);
        assert_eq!(
            replay.state.remaining_crystals(&board),
            0,
            "{}",
            fixture.name
        );
        assert_eq!(replay.spent, fixture.spent, "{}", fixture.name);
        assert_eq!(
            replay.state.energy,
            fixture.budget - fixture.spent,
            "{}",
            fixture.name
        );
        assert_eq!(replay.changed.bits(), fixture.changed, "{}", fixture.name);
        assert_eq!(
            replay.changed,
            Mask::from_indices(&fixture.changed),
            "{}",
            fixture.name
        );
        assert_eq!(
            replay.paid_cuts + replay.free_steps,
            fixture.route.len() as u32
        );
        assert!(!replay.trace.is_empty());
        assert_eq!(replay.trace.len(), fixture.route.len());
        assert!(replay
            .trace
            .iter()
            .any(|step| step.action == TraceAction::Cut));
        let trace_cuts = replay
            .trace
            .iter()
            .filter(|step| step.action == TraceAction::Cut)
            .count() as u32;
        let trace_walks = replay
            .trace
            .iter()
            .filter(|step| step.action == TraceAction::Walk)
            .count() as u32;
        assert_eq!(trace_cuts, replay.paid_cuts);
        assert_eq!(trace_walks, replay.free_steps);

        let untraced = fixture.replay(false).expect("replay without trace");
        assert!(untraced.trace.is_empty());
        assert_eq!(untraced.changed, replay.changed);
        assert_eq!(untraced.state, replay.state);

        if fixture.spent > 0 {
            let short = replay_route(&board, fixture.spent - 1, &fixture.route, false);
            assert!(
                matches!(short, Err(RulesError::Unaffordable { .. })),
                "{} short budget result: {short:?}",
                fixture.name
            );
        }
    }
}

#[test]
fn fixture_replay_is_deterministic() {
    for path in fixture_paths() {
        let text = fs::read_to_string(&path).unwrap();
        let fixture = parse_fixture(&text).unwrap();
        let first = replay_route(&fixture.board, fixture.budget, &fixture.route, true).unwrap();
        let second = replay_route(&fixture.board, fixture.budget, &fixture.route, true).unwrap();
        assert_eq!(first, second);
    }
}

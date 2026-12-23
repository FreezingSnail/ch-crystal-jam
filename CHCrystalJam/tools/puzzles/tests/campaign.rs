//! Regression replay of the published 42-board Coreward campaign routes.
//!
//! The fixture is a language-neutral extract of the authored browser campaign:
//! `data/campaign42.txt`. Keeping the rows and routes here makes the
//! rewrite of the Rust rules and solver prove parity for every shipped board
//! without touching the firmware source pack.

use coreward_puzzles::{replay_route, Board};

struct CampaignLevel {
    id: String,
    source: String,
    index: u32,
    profile: String,
    limit: u16,
    route: String,
    name: String,
    rows: Vec<String>,
}

fn fixture() -> Vec<CampaignLevel> {
    let text = include_str!("data/campaign42.txt");
    let mut levels = Vec::new();
    for (line_no, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split('|').collect();
        assert_eq!(
            parts.len(),
            8,
            "line {} has {} fields",
            line_no + 1,
            parts.len()
        );
        levels.push(CampaignLevel {
            id: parts[0].to_string(),
            source: parts[1].to_string(),
            index: parts[2].parse().expect("source index"),
            profile: parts[3].to_string(),
            limit: parts[4].parse().expect("energy limit"),
            route: parts[5].to_string(),
            name: parts[6].to_string(),
            rows: parts[7].split('/').map(str::to_string).collect(),
        });
    }
    levels
}

#[test]
fn all_42_campaign_routes_replay_and_win() {
    let levels = fixture();
    assert_eq!(levels.len(), 42);
    let mut sources = std::collections::BTreeMap::new();
    for level in &levels {
        *sources.entry(level.source.as_str()).or_insert(0usize) += 1;
    }
    assert_eq!(
        sources,
        [
            ("CorewardHard", 16),
            ("CorewardLessons", 12),
            ("CorewardMedium", 14)
        ]
        .into_iter()
        .collect()
    );

    for level in &levels {
        let board = Board::parse(&level.rows.join("\n"))
            .unwrap_or_else(|err| panic!("{} ({}): invalid rows: {err}", level.id, level.name));
        let replay = replay_route(&board, level.limit, &level.route, true)
            .unwrap_or_else(|err| panic!("{} ({}): route failed: {err}", level.id, level.name));
        assert!(
            replay.won,
            "{} ({}) did not win at budget {}",
            level.id, level.name, level.limit
        );
        assert_eq!(replay.state.pos, board.exit, "{}", level.id);
        assert_eq!(replay.state.remaining_crystals(&board), 0, "{}", level.id);
        assert!(replay.spent <= level.limit, "{}", level.id);
        assert_eq!(
            replay.state.energy,
            level.limit - replay.spent,
            "{}",
            level.id
        );
    }
}

#[test]
fn campaign_fixture_has_unique_ids_and_layouts() {
    let levels = fixture();
    let mut ids = std::collections::HashSet::new();
    let mut layouts = std::collections::HashSet::new();
    for level in &levels {
        assert!(ids.insert(level.id.clone()), "duplicate id {}", level.id);
        assert!(
            layouts.insert(level.rows.join("\n")),
            "duplicate layout {}",
            level.id
        );
        if level.source == "CorewardLessons" {
            assert_eq!(level.profile, "Lesson");
        } else {
            assert_ne!(level.profile, "Lesson");
        }
        let _ = (level.index, level.source.as_str(), level.name.as_str());
    }
}

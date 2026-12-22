//! Reproducible, non-gating host diagnostics. Times never enter a manifest.
use coreward_puzzles::*;
use std::{fs, time::Instant};
fn main() {
    let mut paths = fs::read_dir("fixtures")
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("txt"))
        .collect::<Vec<_>>();
    paths.sort();
    for path in paths {
        let f = parse_fixture(&fs::read_to_string(path).unwrap()).unwrap();
        let b = &f.board;
        let start = Instant::now();
        let result = solve_board(b);
        let time = start.elapsed();
        let a = analysis::analyze_board_with_known_optimal(
            b,
            f.budget,
            Some(Region::ALL[f.region as usize].featured_tile()),
            &AnalysisOptions::default(),
            result.clone(),
        );
        let d = a.effect.disabled_result.unwrap();
        println!(
            "{} solve {}/{} {:?} states={} analysis {} disabled {} incomplete {:?}",
            f.name,
            result.insertions,
            result.expansions,
            time,
            result.insertions,
            a.analysis_pairs,
            d.insertions,
            a.incomplete_passes
        );
    }
}

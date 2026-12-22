use coreward_puzzles::*;
use std::collections::HashSet;

// Independent primitive-step exhaustive traversal. A walk may cycle, but
// marking exact positions prevents loops without merging free components.
fn visit(
    b: &Board,
    s: State,
    off: Option<Tile>,
    seen: &mut HashSet<(u16, [u64; MASK_WORDS], u16)>,
    mut f: impl FnMut(State),
) {
    let mut todo = vec![s];
    while let Some(s) = todo.pop() {
        if !seen.insert((s.pos, *s.cleared.words(), s.energy)) {
            continue;
        }
        f(s);
        for d in Dir::ALL {
            if let Ok(w) = walk_step(b, &s, d) {
                todo.push(w)
            } else if let Ok(c) = apply_strike_with_disabled(b, &s, d, off) {
                todo.push(c.state)
            }
        }
    }
}

// Independent boundary scan: full board scan with a fresh flood fill for each
// candidate firing cell. Uses only rules primitives, not the engine enumerator.
fn reference_cuts(
    b: &Board,
    cleared: Mask,
    rep: u16,
    energy_limit: u16,
    off: Option<Tile>,
) -> Vec<CutOption> {
    let open = |cell: u16| match b.tile(cell) {
        Some(Tile::Start) | Some(Tile::Exit) | Some(Tile::Tunnel) => true,
        Some(Tile::Bedrock) | None => false,
        Some(_) => cleared.get(cell),
    };
    let mut reach = Mask::new();
    if !open(rep) {
        return Vec::new();
    }
    let mut todo = vec![rep];
    reach.set(rep);
    while let Some(cell) = todo.pop() {
        for d in Dir::ALL {
            if let Some(n) = b.neighbors(cell, d) {
                if !reach.get(n) && open(n) {
                    reach.set(n);
                    todo.push(n);
                }
            }
        }
    }
    let mut out = Vec::new();
    for origin in 0..b.tiles.len() as u16 {
        let Some(tile) = b.tile(origin) else { continue };
        if matches!(
            tile,
            Tile::Start | Tile::Exit | Tile::Bedrock | Tile::Tunnel
        ) || open(origin)
        {
            continue;
        }
        for dir in Dir::ALL {
            let Some(firing_cell) = b.neighbors(
                origin,
                match dir {
                    Dir::U => Dir::D,
                    Dir::R => Dir::L,
                    Dir::D => Dir::U,
                    Dir::L => Dir::R,
                },
            ) else {
                continue;
            };
            if !reach.get(firing_cell) {
                continue;
            }
            let before = State {
                pos: firing_cell,
                cleared,
                energy: u16::MAX,
            };
            let Ok(preview) = preview_strike_with_disabled(b, &before, dir, off) else {
                continue;
            };
            if preview.cost > energy_limit {
                continue;
            }
            let mut new_cleared = cleared;
            new_cleared.union(&preview.affected);
            let new_rep = {
                // Smallest index of the open component containing the origin.
                let mut seen = Mask::new();
                let mut stack = vec![preview.origin];
                seen.set(preview.origin);
                while let Some(cell) = stack.pop() {
                    for step in Dir::ALL {
                        if let Some(n) = b.neighbors(cell, step) {
                            let open = match b.tile(n) {
                                Some(Tile::Start) | Some(Tile::Exit) | Some(Tile::Tunnel) => true,
                                Some(Tile::Bedrock) | None => false,
                                Some(_) => new_cleared.get(n),
                            };
                            if open && !seen.get(n) {
                                seen.set(n);
                                stack.push(n);
                            }
                        }
                    }
                }
                let mut rep = 0;
                for cell in 0..b.tiles.len() as u16 {
                    if seen.get(cell) {
                        rep = cell;
                        break;
                    }
                }
                rep
            };
            out.push(CutOption {
                origin: preview.origin,
                dir,
                firing_cell,
                cost: preview.cost,
                new_cleared,
                new_rep,
                reaction_size: preview.hit_count,
                cascade_depth: preview.cascade_depth,
            });
        }
    }
    out
}

#[test]
fn all_tiny_states_respect_exact_cost_and_enumeration() {
    let mut enumerator = CutEnumerator::new(16);
    for rows in [
        "@sg>\ndr##",
        "@ss>\ndodo",
        "@r#\n##s\ndd>",
        "@g+>\ndrsd",
        "@ro>\n#rs#",
        "@s#>",
        "@a.g\ndr.>",
        "@.s>\na#sr",
    ] {
        let b = Board::parse(rows).unwrap();
        for off in [
            None,
            Some(Tile::Ruby),
            Some(Tile::Sapphire),
            Some(Tile::Emerald),
        ] {
            visit(&b, b.initial_state(100), off, &mut HashSet::new(), |s| {
                let mut exact = None;
                visit(&b, s, off, &mut HashSet::new(), |t| {
                    if t.is_won(&b) {
                        exact = Some(exact.unwrap_or(100).min(s.energy - t.energy))
                    }
                });
                let lb = remaining_energy_lower_bound(&b, s.cleared, s.pos, off);
                if let Some(cost) = exact {
                    assert!(
                        matches!(lb,LowerBound::Energy(h) if h<=cost),
                        "{rows} {off:?} {s:?} bound {lb:?} > {cost}"
                    );
                }
                let cuts = reference_cuts(&b, s.cleared, s.pos, 100, off);
                for _ in 0..2 {
                    assert_eq!(enumerator.enumerate(&b, s.cleared, s.pos, 100, off), cuts);
                }
            });
        }
    }
    assert!(enumerator.cache_hits() > 0);
    assert!(enumerator.max_cache_entries() <= 16);
}

#[test]
fn hints_never_replace_proofs() {
    let b = Board::parse("@ssd>\nddddd").unwrap();
    let solved = solve_board(&b);
    for hint in ["DRRRRU", "RRRR", "INVALID"] {
        assert_eq!(
            solve_board_with_incumbent(&b, 60000, Some(hint)).status,
            solved.status
        );
    }
    assert!(matches!(
        solve_board_with_incumbent(&b, 1, Some("RRRR")).status,
        SolveStatus::Limit { .. }
    ));
    let disabled =
        solve_board_with_disabled_effect_and_incumbent(&b, Tile::Sapphire, 60000, Some("RRRR"));
    assert!(matches!(
        disabled.status,
        SolveStatus::Solved { min_energy: 3, .. }
    ));
}

#[test]
fn enumerate_all_two_by_three_mixed_fields() {
    let alphabet = ['d', 'o', '#', 's', 'r', 'g', 'a', '.'];
    for mut n in 0..8usize.pow(4) {
        let mut rows = String::from("@");
        for i in 0..4 {
            if i == 2 {
                rows.push('\n')
            }
            rows.push(alphabet[n % 8]);
            n /= 8;
        }
        rows.push('>');
        let Ok(b) = Board::parse(&rows) else { continue };
        for off in [
            None,
            Some(Tile::Ruby),
            Some(Tile::Emerald),
            Some(Tile::Sapphire),
        ] {
            let mut exact = None;
            visit(&b, b.initial_state(100), off, &mut HashSet::new(), |t| {
                if t.is_won(&b) {
                    exact = Some(exact.unwrap_or(100).min(100 - t.energy))
                }
            });
            let s = match off {
                None => solve_board(&b),
                Some(tile) => solve_board_with_disabled_effect(&b, tile, 60000),
            };
            let actual = match s.status {
                SolveStatus::Solved { min_energy, .. } => Some(min_energy),
                SolveStatus::Impossible => None,
                _ => panic!("unexpected cutoff"),
            };
            assert_eq!(actual, exact, "{rows} {off:?}");
        }
    }
}

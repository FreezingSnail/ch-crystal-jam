//! Dense, browser-only Super Expert mines. The solver evaluates the finished
//! field so players can choose where to excavate.
use crate::generator::Xorshift32;
use crate::rules::{replay_route, Board, Mask, Replay, Tile, TraceAction};
use crate::search::{enumerate_cuts, opening_routes};
use std::fmt::Write;

const FEATURES: [Tile; 3] = [Tile::Topaz, Tile::Quartz, Tile::Aquamarine];
const STATE_LIMIT: usize = 42_000;

fn shuffle<T>(items: &mut [T], rng: &mut Xorshift32) {
    for i in (1..items.len()).rev() {
        items.swap(i, rng.below((i + 1) as u32) as usize);
    }
}

fn layout(seed: u32, attempt: u32, band: usize) -> Board {
    let mut rng = Xorshift32::new(seed ^ attempt.wrapping_mul(0x9e3779b9));
    let sizes = [
        (9usize, 8usize),
        (10, 8),
        (10, 9),
        (11, 9),
        (12, 9),
        (13, 10),
    ];
    let (w, h) = sizes[rng.below(sizes.len() as u32) as usize];
    let mut cells: Vec<char> = (0..w * h)
        .map(|_| if rng.below(3) == 0 { 'o' } else { '+' })
        .collect();
    let x = 2 + rng.below((w - 4) as u32) as usize;
    let y = 2 + rng.below((h - 4) as u32) as usize;
    let start = y * w + x;
    cells[start] = '@';
    let mut near = [start - w, start + 1, start + w, start - 1];
    shuffle(&mut near, &mut rng);
    let mut places: Vec<_> = (0..w * h)
        .filter(|&i| i != start && !near.contains(&i))
        .collect();
    shuffle(&mut places, &mut rng);
    let exit = places
        .iter()
        .position(|&i| (i % w).abs_diff(x) + (i / w).abs_diff(y) >= w.div_ceil(2))
        .unwrap();
    cells[places.swap_remove(exit)] = '>';

    let mut gems: Vec<_> = "srrggaa".chars().collect();
    gems.extend([FEATURES[band].symbol(); 2]);
    for gem in &FEATURES[..band] {
        if rng.below(3) != 0 {
            gems.push(gem.symbol());
        }
    }
    if w >= 12 {
        gems.extend(['r', 'g']);
    }
    if rng.below(2) == 0 {
        gems.push('s');
    }
    shuffle(&mut gems, &mut rng);
    cells[near[0]] = gems.pop().unwrap();
    cells[near[1]] = if rng.below(2) == 0 {
        gems.pop().unwrap()
    } else {
        'd'
    };
    if rng.below(2) == 0 {
        cells[near[2]] = 'd';
    }
    for (i, c) in places
        .into_iter()
        .zip(gems.into_iter().chain(['.', '.', 'd', 'd']))
    {
        cells[i] = c;
    }
    let rows: Vec<String> = cells.chunks(w).map(|r| r.iter().collect()).collect();
    Board::parse(&rows.join("\n")).expect("fixed-size field with one start and exit")
}

// Changing only the walk or the first terrain cut is insufficient. Each
// route must pay for a gem that the other route collects through a chain.
fn distinct(board: &Board, a: &Replay, b: &Replay) -> bool {
    let first = |r: &Replay| {
        r.trace
            .iter()
            .find(|s| s.action == TraceAction::Cut)
            .map(|s| s.to)
    };
    let strikes = |r: &Replay| {
        let mut gems = Mask::new();
        for s in &r.trace {
            if s.action == TraceAction::Cut && board.tiles[s.to as usize].is_crystal() {
                gems.set(s.to);
            }
        }
        gems
    };
    let (x, y) = (strikes(a), strikes(b));
    first(a) != first(b) && !x.is_subset_of(&y) && !y.is_subset_of(&x)
}

fn decisions(board: &Board, replay: &Replay, featured: Tile) -> Option<usize> {
    let mut cleared = Mask::new();
    let mut choices = 0;
    let mut angles = 0;
    let mut chained = false;
    for step in replay.trace.iter().filter(|s| s.action == TraceAction::Cut) {
        let cuts = enumerate_cuts(board, cleared, step.from, step.energy_before);
        let gems: Vec<_> = cuts
            .iter()
            .filter(|c| board.tiles[c.origin as usize].is_crystal())
            .collect();
        // Count different gems, not multiple approaches to the same gem.
        if gems.windows(2).any(|p| p[0].origin != p[1].origin) {
            choices += 1;
        }
        if gems
            .windows(2)
            .any(|p| p[0].origin == p[1].origin && p[0].new_cleared != p[1].new_cleared)
        {
            angles += 1;
        }
        chained |= step
            .cleared_new
            .bits()
            .iter()
            .any(|&i| i != step.to && board.tile(i) == Some(featured));
        cleared.union(&step.cleared_new);
    }
    (choices >= 3 && angles >= 2 && chained).then_some(choices)
}

struct Solution {
    route: String,
    alternate: String,
    choices: usize,
    plans: u32,
}

fn select(
    board: &Board,
    featured: Tile,
    minimum: u16,
    spare: u16,
) -> Result<Option<Solution>, String> {
    let budget = minimum + spare;
    let (proof, routes) = opening_routes(board, budget, STATE_LIMIT)?;
    if proof.min_energy != minimum || !(2..=160).contains(&proof.plans) || routes.len() < 2 {
        return Ok(None);
    }
    let mut wins = Vec::new();
    for route in routes {
        let replay = replay_route(board, budget, &route, true).map_err(|e| e.to_string())?;
        if !replay.won {
            return Err("incomplete opening route".into());
        }
        wins.push((route, replay));
    }
    for (route, replay) in &wins {
        if replay.spent != proof.min_energy || replay.paid_cuts < 5 {
            continue;
        }
        let Some(choices) = decisions(board, replay, featured) else {
            continue;
        };
        if let Some((alternate, _)) = wins
            .iter()
            .find(|(_, other)| distinct(board, replay, other))
        {
            return Ok(Some(Solution {
                route: route.clone(),
                alternate: alternate.clone(),
                choices,
                plans: proof.plans,
            }));
        }
    }
    Ok(None)
}

/// Emit a complete JS collection or fail without publishing a partial batch.
pub fn generate(seed: u32, count: usize, max_attempts: usize) -> Result<String, String> {
    if !(1..=30).contains(&count) || max_attempts == 0 {
        return Err("super-expert requires 1..30 boards and a positive attempt limit".into());
    }
    let mut out = String::from("globalThis.CorewardSuperExpert = [\n");
    let mut seen = std::collections::HashSet::new();
    let mut capped = 0;
    for attempt in 0..max_attempts {
        let slot = seen.len();
        // Spread slots over the three unlock bands, starting at 50, 60 and 70.
        let band = slot * 3 / count;
        let level = 50 + band * 10 + slot - (band * count).div_ceil(3);
        // Every fourth mine is exact. Give shorter batches a tight finale too.
        let exact = (slot + 1) % 4 == 0 || (count > 1 && count < 4 && slot + 1 == count);
        let spare = u16::from(!exact);
        let minimum = 8 + (attempt % 2) as u16;
        let budget = minimum + spare;
        let board = layout(seed, attempt as u32, band);
        let solution = match select(&board, FEATURES[band], minimum, spare) {
            Ok(Some(s)) => s,
            Ok(None) => continue,
            Err(e) if e == "state limit exceeded" => {
                capped += 1;
                continue;
            }
            Err(e) => return Err(e),
        };
        let rows = board.rows();
        if !seen.insert(rows.clone()) {
            continue;
        }
        let gems: String = "srgatqw"
            .chars()
            .filter(|&c| rows.iter().any(|r| r.contains(c)))
            .collect();
        let Solution {
            route,
            alternate,
            choices,
            plans,
        } = solution;
        writeln!(out, r#"  {{name:"Super Expert {level}", profile:"Super Expert", mode:0, conductive:true,
    gems:"{gems}", rows:{rows:?}, minimum:{minimum}, limit:{budget},
    route:"{route}", alternate:"{alternate}", choices:{choices}, plans:{plans}, seed:{seed}, attempt:{attempt}}},"#).unwrap();
        if seen.len() == count {
            out.push_str("];\n");
            return Ok(out);
        }
    }
    Err(format!("exhausted {max_attempts} attempts; found {} of {count} Super Expert mines ({capped} searches capped)",seen.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepted_examples_cover_all_unlocks() {
        // Sample successful attempts directly to avoid thousands of rejects in CI.
        for (band, attempt, choices) in [(0, 77, 5), (1, 2398, 4), (2, 6070, 5)] {
            let board = layout(2026, attempt, band);
            let budget = 9 + (attempt % 2) as u16;
            let featured = FEATURES[band];
            assert!(!board.tiles.contains(&Tile::Bedrock));
            assert!(!FEATURES[band + 1..].iter().any(|t| board.tiles.contains(t)));
            let result = select(&board, featured, budget - 1, 1).unwrap().unwrap();
            let main = replay_route(&board, budget, &result.route, true).unwrap();
            let alt = replay_route(&board, budget, &result.alternate, true).unwrap();
            assert!(main.won && alt.won);
            assert_eq!(main.spent + 1, budget);
            assert_eq!(result.choices, choices);
            assert!(distinct(&board, &main, &alt));
            assert!(opening_routes(&board, budget, 1).is_err());
        }
    }

    #[test]
    fn exact_boards_need_two_minimum_routes() {
        for (band, attempt) in [(0, 1954), (1, 2999), (2, 5737)] {
            let board = layout(2026, attempt, band);
            let minimum = 8 + (attempt % 2) as u16;
            let solution = select(&board, FEATURES[band], minimum, 0).unwrap().unwrap();
            for route in [&solution.route, &solution.alternate] {
                let replay = replay_route(&board, minimum, route, false).unwrap();
                assert!(replay.won);
                assert_eq!(replay.spent, minimum);
            }
        }
    }

    #[test]
    fn alternate_terrain_without_different_gem_strikes_is_rejected() {
        let board = Board::parse("@d.\nd#s\n..>").unwrap();
        let a = replay_route(&board, 3, "RRDD", true).unwrap();
        let b = replay_route(&board, 3, "DDRRUD", true).unwrap();
        assert!(a.won && b.won);
        assert!(!distinct(&board, &a, &b));
    }
}

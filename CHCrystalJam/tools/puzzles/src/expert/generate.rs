use super::{analyze, Proof};
use crate::generator::Xorshift32;

const STATE_LIMIT: usize = 40_000;

fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}

fn layout(r: &mut Xorshift32, attempt: usize) -> Vec<String> {
    let (w, h) = match attempt % 3 {
        0 => (9, 8),
        1 => (10, 8),
        _ => (12, 9),
    };
    let mut a = vec![vec!['+'; w]; h];
    for row in &mut a {
        for cell in row {
            let v = r.below(100);
            *cell = if v < 55 {
                '+'
            } else if v < 96 {
                'o'
            } else {
                'd'
            };
        }
    }
    let (sx, sy) = (
        1 + r.below((w - 2) as u32) as usize,
        1 + r.below((h - 2) as u32) as usize,
    );
    a[sy][sx] = '@';
    let mut used = std::collections::HashSet::new();
    used.insert((sx, sy));
    let neighbors = [(0, 1), (0, -1), (1, 0), (-1, 0)];
    let mut order = [0, 1, 2, 3];
    for i in (1..4).rev() {
        let j = r.below((i + 1) as u32) as usize;
        order.swap(i, j);
    }
    let dirt_neighbors = [order[0], order[1]];
    let gem_neighbor = order[2];
    for (i, (dx, dy)) in neighbors.iter().copied().enumerate() {
        let (x, y) = ((sx as isize + dx) as usize, (sy as isize + dy) as usize);
        a[y][x] = if dirt_neighbors.contains(&i) {
            'd'
        } else if i == gem_neighbor {
            if r.below(2) == 0 {
                'g'
            } else {
                'a'
            }
        } else {
            'o'
        };
        used.insert((x, y));
    }
    let corners = [(1, 1), (w - 2, 1), (1, h - 2), (w - 2, h - 2)];
    let (ex, ey) = *corners
        .iter()
        .max_by_key(|&&(x, y)| x.abs_diff(sx) + y.abs_diff(sy))
        .unwrap();
    a[ey][ex] = '>';
    used.insert((ex, ey));
    // Reserve two horizontal openings away from the rig and exit.
    let mut pockets = 0;
    for _ in 0..w * h * 3 {
        if pockets == 2 {
            break;
        }
        let x = 1 + r.below((w - 2) as u32) as usize;
        let y = 1 + r.below((h - 2) as u32) as usize;
        let q = (x + 1, y);
        if !used.contains(&(x, y)) && !used.contains(&q) {
            a[y][x] = '.';
            a[y][x + 1] = '.';
            used.insert((x, y));
            used.insert(q);
            pockets += 1;
        }
    }
    if pockets != 2 {
        return Vec::new();
    }
    let mut places = Vec::new();
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            if !used.contains(&(x, y)) {
                places.push((x, y));
            }
        }
    }
    for i in (1..places.len()).rev() {
        let j = r.below((i + 1) as u32) as usize;
        places.swap(i, j);
    }
    let mut cluster = None;
    'find: for &(x, y) in &places {
        for (dx, dy) in [(1, 0), (0, 1)] {
            let ps = [(x, y), (x + dx, y + dy), (x + dx * 2, y + dy * 2)];
            if ps.iter().all(|p| places.contains(p) && !used.contains(p)) {
                cluster = Some(ps);
                break 'find;
            }
        }
    }
    let Some(cluster) = cluster else {
        return Vec::new();
    };
    for (p, c) in cluster.into_iter().zip(['s', 's', 'g']) {
        a[p.1][p.0] = c;
        used.insert(p);
    }
    let pair = places.iter().copied().find(|&(x, y)| {
        !used.contains(&(x, y))
            && [(x + 1, y), (x, y + 1)]
                .iter()
                .any(|p| p.0 < w - 1 && p.1 < h - 1 && places.contains(p) && !used.contains(p))
    });
    let Some((rx, ry)) = pair else {
        return Vec::new();
    };
    let rp = if places.contains(&(rx + 1, ry)) && !used.contains(&(rx + 1, ry)) {
        (rx + 1, ry)
    } else {
        (rx, ry + 1)
    };
    a[ry][rx] = 'r';
    a[rp.1][rp.0] = 'r';
    used.insert((rx, ry));
    used.insert(rp);
    for c in ['s', 'r', 'g', 'a', 's', 'r', 'g', 'a'] {
        if let Some(&(x, y)) = places.iter().find(|&&(x, y)| !used.contains(&(x, y))) {
            a[y][x] = c;
            used.insert((x, y));
        }
    }
    a.into_iter().map(|row| row.into_iter().collect()).collect()
}

pub fn generate(seed: u32, count: usize, max_attempts: usize) -> Result<String, String> {
    generate_with_gems(seed, count, max_attempts, None)
}

pub fn generate_with_gems(
    seed: u32,
    count: usize,
    max_attempts: usize,
    gems: Option<&str>,
) -> Result<String, String> {
    if count == 0 || count > 30 || max_attempts == 0 {
        return Err("count must be 1..=30 and max-attempts must be positive".into());
    }
    let sets: Vec<String> = match gems {
        None | Some("mixed") => [
            "ga", "srg", "g", "srga", "ra", "sga", "sr", "rga", "a", "sg", "srga", "sra", "rg",
            "srg", "sa", "srga",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect(),
        Some(value) => vec![canonical_gems(value)?],
    };
    let mut out = String::from("globalThis.CorewardGeneratedExpert=[\n");
    let mut found = 0;
    let mut seen = std::collections::HashSet::new();
    for attempt in 0..max_attempts {
        let target = &sets[found % sets.len()];
        let mut rng = Xorshift32::new(mix(seed ^ (attempt as u32).wrapping_mul(0x9e3779b9)));
        let mut rows = layout(&mut rng, attempt);
        if rows.is_empty() {
            continue;
        }
        if target != "srga" {
            remap_gems(&mut rows, target, &mut rng);
        }
        if !target.chars().all(|g| rows.iter().any(|r| r.contains(g))) {
            continue;
        }
        if seen.contains(&rows) {
            continue;
        }
        let proof = match analyze(&rows, STATE_LIMIT) {
            Ok(p) => p,
            Err(_) => continue,
        };
        if proof.min_energy != 9
            || proof.min_cuts < 7
            || proof.openings != 1
            || !(1..=5).contains(&proof.plans)
            || proof.miss.is_empty()
        {
            continue;
        }
        if found > 0 {
            out.push_str(",\n");
        }
        out.push_str(&item(&rows, &proof, seed, attempt, target));
        seen.insert(rows);
        found += 1;
        if found == count {
            out.push_str("\n];\n");
            return Ok(out);
        }
    }
    Err(format!(
        "exhausted {max_attempts} attempts; found {found} of {count} (next set {})",
        sets[found % sets.len()]
    ))
}
fn canonical_gems(value: &str) -> Result<String, String> {
    if value.is_empty() {
        return Err("gem set must be nonempty".into());
    }
    let mut out = String::new();
    for c in "srga".chars() {
        if value.contains(c) {
            out.push(c);
        }
    }
    if value.chars().any(|c| !"srga".contains(c)) {
        return Err(format!(
            "unsupported gem set {value:?}; use unique s/r/g/a letters"
        ));
    }
    if out.len() != value.len() {
        return Err("gem set must not contain duplicate letters".into());
    }
    Ok(out)
}
fn remap_gems(rows: &mut [String], target: &str, rng: &mut Xorshift32) {
    let allowed: Vec<char> = target.chars().collect();
    let width = rows[0].len();
    let mut cells: Vec<char> = rows.iter().flat_map(|r| r.chars()).collect();
    let mut positions: Vec<usize> = cells
        .iter()
        .enumerate()
        .filter_map(|(i, &c)| matches!(c, 's' | 'r' | 'g' | 'a').then_some(i))
        .collect();
    let protected: Vec<usize> = if target.contains('s') {
        positions
            .iter()
            .find_map(|&i| {
                if cells[i] == 's' {
                    [i + 1, i + width]
                        .into_iter()
                        .find(|&j| cells.get(j) == Some(&'s') && (j != i + 1 || j % width != 0))
                        .map(|j| vec![i, j])
                } else {
                    None
                }
            })
            .unwrap_or_default()
    } else {
        vec![]
    };
    let goal = if target.len() == 1 {
        6
    } else if target.len() == 2 && target.contains('s') {
        8
    } else {
        10
    };
    while positions.len() > goal {
        let removable: Vec<usize> = positions
            .iter()
            .enumerate()
            .filter(|(_, p)| !protected.contains(p))
            .map(|(i, _)| i)
            .collect();
        if removable.is_empty() {
            break;
        }
        let ix = removable[rng.below(removable.len() as u32) as usize];
        cells[positions.remove(ix)] = '+';
    }
    for &i in &positions {
        if !allowed.contains(&cells[i]) {
            cells[i] = allowed[rng.below(allowed.len() as u32) as usize];
        }
    }
    for i in 0..cells.len() {
        if matches!(cells[i], 's' | 'r' | 'g' | 'a') && !allowed.contains(&cells[i]) {
            cells[i] = '+';
        }
    }
    for (i, row) in rows.iter_mut().enumerate() {
        *row = cells[i * width..(i + 1) * width].iter().collect();
    }
}

fn item(rows: &[String], p: &Proof, seed: u32, attempt: usize, gems: &str) -> String {
    let direction = match p.route.as_bytes()[0] {
        b'U' => "up",
        b'D' => "down",
        b'L' => "left",
        b'R' => "right",
        _ => unreachable!(),
    };
    let number = attempt + 1;
    let plans = p.plans;
    let noun = if plans == 1 { "sequence" } else { "sequences" };
    format!(
        r#"  {{
    name: "Expert {number}", mode: 2, profile: "Expert", gems: {gems:?}, conductive: true, limit: 9,
    rows: {rows:?},
    route: {:?}, miss: {:?}, plans: {plans}, seed: {seed}, attempt: {number},
    hint: "Aim {direction} for the first cut. Check which crystals you can approach from more than one side.",
    insight: "Only one opening works. The solver found {plans} winning cut {noun}, ignoring free walks."
  }}"#,
        p.route, p.miss
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thousand_layouts_are_valid_and_non_overlapping() {
        for attempt in 0..1000 {
            let mut rng = Xorshift32::new(mix(12345 ^ (attempt as u32).wrapping_mul(0x9e3779b9)));
            let rows = layout(&mut rng, attempt);
            assert!(!rows.is_empty());
            let h = rows.len();
            let w = rows[0].len();
            assert!(matches!((w, h), (9, 8) | (10, 8) | (12, 9)));
            assert!(rows.iter().all(|r| r.len() == w));
            let cells: Vec<char> = rows.iter().flat_map(|r| r.chars()).collect();
            for c in ['@', '>', 'd', 'o', '+', '.', 's', 'r', 'g', 'a'] {
                assert!(cells.contains(&c), "missing {c}");
            }
            let start = cells.iter().position(|&c| c == '@').unwrap();
            for p in [start - w, start + w, start - 1, start + 1] {
                assert!(matches!(cells[p], 'd' | 'o' | 'g' | 'a'));
            }
            assert_eq!(
                [start - w, start + w, start - 1, start + 1]
                    .iter()
                    .filter(|&&p| cells[p] == 'd')
                    .count(),
                2
            );
            let horizontal = rows.iter().any(|r| r.contains("ssg"));
            let vertical = (0..cells.len() - 2 * w)
                .any(|i| [cells[i], cells[i + w], cells[i + 2 * w]] == ['s', 's', 'g']);
            assert!(horizontal || vertical);
            assert_eq!(cells.iter().filter(|&&c| c == '.').count(), 4);
            assert!(rows.iter().any(|r| r.contains("..")));
        }
    }
}

/// Generate the twelve-board Easy/Medium progression as a single JavaScript artifact.
pub fn progression(seed: u32, max_attempts: usize) -> Result<String, String> {
    const EASY: [&str; 6] = ["sr", "sg", "sa", "rg", "ra", "ga"];
    const MEDIUM: [&str; 6] = ["srg", "sra", "sga", "rga", "srga", "srga"];
    if max_attempts == 0 {
        return Err("max-attempts must be positive".into());
    }
    let mut output = String::from("globalThis.CorewardProgression=[\n");
    let mut first = true;
    for slot in 0..12 {
        let easy = slot < 6;
        let gems = if easy { EASY[slot] } else { MEDIUM[slot - 6] };
        let limit = if easy { 6 } else { 8 };
        let mut chosen: Option<(Vec<String>, Proof, usize)> = None;
        for attempt in 0..max_attempts {
            let stream_seed = mix(seed
                ^ (slot as u32).wrapping_mul(0x9e3779b9)
                ^ (attempt as u32).wrapping_mul(0x85ebca6b));
            let mut rng = Xorshift32::new(stream_seed);
            let mut rows = layout(&mut rng, if easy { 0 } else { (slot - 6) % 2 });
            if rows.is_empty() {
                continue;
            }
            let width = rows[0].len();
            let mut all: Vec<char> = rows.iter().flat_map(|r| r.chars()).collect();
            let allowed: Vec<char> = gems.chars().collect();
            for c in &mut all {
                if matches!(*c, 's' | 'r' | 'g' | 'a') && !allowed.contains(c) {
                    *c = allowed[rng.below(allowed.len() as u32) as usize];
                }
            }
            if easy {
                // Keep a compact set while preserving two copies of each requested type.
                let mut remaining = allowed
                    .iter()
                    .map(|&g| (g, 2usize))
                    .collect::<std::collections::HashMap<_, _>>();
                let mut kept = 0usize;
                for c in &mut all {
                    if allowed.contains(c) {
                        let n = remaining.get_mut(c).unwrap();
                        if *n > 0 {
                            *n -= 1;
                            kept += 1;
                        } else if kept < 9 && rng.below(2) == 0 {
                            kept += 1;
                        } else {
                            *c = '+';
                        }
                    }
                }
                if allowed.contains(&'s') {
                    let sidx: Vec<usize> = all
                        .iter()
                        .enumerate()
                        .filter_map(|(i, &c)| (c == 's').then_some(i))
                        .collect();
                    if sidx.len() >= 2
                        && !sidx.iter().any(|&i| {
                            (i % width + 1 < width && all[i + 1] == 's')
                                || (i + width < all.len() && all[i + width] == 's')
                        })
                    {
                        continue;
                    }
                }
            }
            let mut rebuilt = Vec::new();
            for row in all.chunks(width) {
                rebuilt.push(row.iter().collect());
            }
            rows = rebuilt;
            let proof = match super::analyze_budget(&rows, limit, STATE_LIMIT) {
                Ok(p) => p,
                Err(_) => continue,
            };
            if proof.min_energy != if easy { 4 } else { 7 }
                || (if easy {
                    proof.openings < 3
                } else {
                    proof.openings != 2 || !(6..=150).contains(&proof.plans)
                })
                || proof.min_cuts < if easy { 3 } else { 5 }
            {
                continue;
            }
            chosen = Some((rows, proof, attempt));
            break;
        }
        let Some((rows, proof, attempt)) = chosen else {
            return Err(format!(
                "exhausted {max_attempts} attempts for {} {} progression slot",
                if easy { "Easy" } else { "Medium" },
                slot + 1
            ));
        };
        if !first {
            output.push_str(",\n");
        }
        first = false;
        let name = [
            "First Pair",
            "Blue Current",
            "Blue Bend",
            "Ruby Echo",
            "Ruby Turn",
            "Final Pair",
            "Threefold Path",
            "Quiet Dawn",
            "Emerald Circuit",
            "Triple Gate",
            "Deep Signal",
            "Last Passage",
        ][slot];
        let jsrows = format!(
            "[{}]",
            rows.iter()
                .map(|r| format!("{:?}", r))
                .collect::<Vec<_>>()
                .join(",")
        );
        let hint = format!(
            "For a minimum-energy route, start by drilling {}.",
            match proof.route.chars().next().unwrap_or('U') {
                'U' => "up",
                'R' => "right",
                'D' => "down",
                _ => "left",
            }
        );
        output.push_str(&format!(
            "  {{\n    name: {name:?}, mode: 2, profile: {:?}, gems: {gems:?}, conductive: true, limit: {limit}, minimum: {}, minCuts: {},\n    plans: {}, openings: {}, rows: {jsrows}, route: {:?}, seed: {seed}, attempt: {},\n    hint: {:?}, insight: {:?}\n  }}",
            if easy {"Easy"} else {"Medium"}, proof.min_energy, proof.min_cuts, proof.plans,
            proof.openings, proof.route, attempt+1, hint,
            format!("{} winning cut sequences across {} openings.", proof.plans, proof.openings)
        ));
    }
    output.push_str("\n];\n");
    Ok(output)
}

#[cfg(test)]
mod gem_variant_tests {
    use super::*;
    #[test]
    fn mixed_schedule_and_remapped_symbol_sets_are_exact() {
        let schedule = [
            "ga", "srg", "g", "srga", "ra", "sga", "sr", "rga", "a", "sg", "srga", "sra", "rg",
            "srg", "sa", "srga",
        ];
        assert_eq!(schedule.len(), 16);
        for (n, target) in schedule.iter().enumerate() {
            let mut rng = Xorshift32::new(mix(n as u32 + 1));
            let mut rows = layout(&mut rng, n);
            assert!(!rows.is_empty());
            remap_gems(&mut rows, target, &mut rng);
            let symbols: std::collections::BTreeSet<char> = rows
                .iter()
                .flat_map(|r| r.chars())
                .filter(|c| matches!(c, 's' | 'r' | 'g' | 'a'))
                .collect();
            assert_eq!(symbols, target.chars().collect());
            if target.contains('s') {
                let w = rows[0].len();
                let cells: Vec<char> = rows.iter().flat_map(|r| r.chars()).collect();
                assert!((0..cells.len()).any(|i| cells[i] == 's'
                    && ((i % w + 1 < w && cells[i + 1] == 's')
                        || (i + w < cells.len() && cells[i + w] == 's'))));
            }
        }
    }
    #[test]
    fn gem_subsets_are_validated_and_canonicalized() {
        assert_eq!(canonical_gems("ags").unwrap(), "sga");
        assert!(canonical_gems("").is_err());
        assert!(canonical_gems("sx").is_err());
        assert!(canonical_gems("ss").is_err());
    }
}

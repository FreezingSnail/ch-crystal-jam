use coreward_puzzles::{
    generate_candidate, mix_seed, BedrockOptions, Board, GenerationError, GeneratorOptions, Region,
    RockWeights, Tile, Xorshift32, MIX_SEED_ATTEMPT, MIX_SEED_FINISH, MIX_SEED_INIT,
    MIX_SEED_REGION, MIX_SEED_SLOT, MIX_SEED_VERSION, RECIPE_VERSION, RULES_VERSION,
    ZERO_REPLACEMENT,
};

fn expect_board(seed: u32, region: Region, slot: u32, attempt: u32, expected: &str) -> Board {
    let options = region.default_options();
    let board = generate_candidate(seed, region, slot, attempt, &options).unwrap();
    assert_eq!(
        board.rows().join("\n"),
        expected,
        "snapshot mismatch for {region:?}"
    );
    assert_eq!(Board::parse(expected).unwrap(), board);
    board
}

fn default_with_size(region: Region, width: u8, height: u8) -> GeneratorOptions {
    let mut options = region.default_options();
    options.width = width;
    options.height = height;
    options
}

fn count_tile(board: &Board, tile: Tile) -> usize {
    board.tiles.iter().filter(|&&t| t == tile).count()
}

fn positions(board: &Board, tile: Tile) -> Vec<(i32, i32)> {
    let width = board.width as usize;
    board
        .tiles
        .iter()
        .enumerate()
        .filter_map(|(index, &t)| {
            if t == tile {
                Some(((index / width) as i32, (index % width) as i32))
            } else {
                None
            }
        })
        .collect()
}

fn manhattan(a: (i32, i32), b: (i32, i32)) -> usize {
    ((a.0 - b.0).unsigned_abs() + (a.1 - b.1).unsigned_abs()) as usize
}

fn chebyshev(a: (i32, i32), b: (i32, i32)) -> i32 {
    (a.0 - b.0).unsigned_abs().max((a.1 - b.1).unsigned_abs()) as i32
}

fn tile_at(board: &Board, row: i32, col: i32) -> Option<Tile> {
    if row < 0 || col < 0 || row >= board.height as i32 || col >= board.width as i32 {
        return None;
    }
    board.tile((row as usize * board.width as usize + col as usize) as u16)
}

fn orth_neighbors(pos: (i32, i32)) -> [(i32, i32); 4] {
    [
        (pos.0 - 1, pos.1),
        (pos.0, pos.1 + 1),
        (pos.0 + 1, pos.1),
        (pos.0, pos.1 - 1),
    ]
}

fn sapphire_components(cells: &[(i32, i32)]) -> Vec<Vec<(i32, i32)>> {
    let mut unvisited: Vec<(i32, i32)> = cells.to_vec();
    let mut components = Vec::new();
    while !unvisited.is_empty() {
        let start = unvisited.remove(0);
        let mut component = vec![start];
        let mut head = 0;
        while head < component.len() {
            let current = component[head];
            head += 1;
            for neighbor in orth_neighbors(current) {
                if let Some(index) = unvisited.iter().position(|&cell| cell == neighbor) {
                    unvisited.remove(index);
                    component.push(neighbor);
                }
            }
        }
        components.push(component);
    }
    components
}

fn check_sapphire_path(component: &[(i32, i32)], expected_size: usize) {
    assert_eq!(component.len(), expected_size);
    let degrees: Vec<usize> = component
        .iter()
        .map(|&cell| {
            orth_neighbors(cell)
                .iter()
                .filter(|&&neighbor| component.contains(&neighbor))
                .count()
        })
        .collect();
    let endpoints: Vec<(i32, i32)> = component
        .iter()
        .zip(degrees.iter())
        .filter_map(|(&cell, &degree)| if degree == 1 { Some(cell) } else { None })
        .collect();
    assert_eq!(endpoints.len(), 2, "bent vein must be a path");
    assert!(degrees.iter().all(|&degree| degree <= 2));
    assert!(degrees.iter().filter(|&&degree| degree == 2).count() + 2 == expected_size);

    let mut path = vec![endpoints[0]];
    let mut previous = None;
    let mut current = endpoints[0];
    loop {
        let next = orth_neighbors(current)
            .into_iter()
            .find(|&neighbor| component.contains(&neighbor) && Some(neighbor) != previous);
        let Some(next) = next else { break };
        previous = Some(current);
        current = next;
        path.push(current);
    }
    assert_eq!(path.len(), expected_size, "path must be self-avoiding");
    let mut turns = 0usize;
    let mut last_dir: Option<(i32, i32)> = None;
    for pair in path.windows(2) {
        let dir = (pair[1].0 - pair[0].0, pair[1].1 - pair[0].1);
        if let Some(prior) = last_dir {
            if prior != dir {
                turns += 1;
            }
        }
        last_dir = Some(dir);
    }
    assert_eq!(turns, 1, "bent vein must have exactly one 90-degree bend");
}

fn ruby_search(
    remaining: &[(i32, i32)],
    groups: &mut Vec<Vec<(i32, i32)>>,
    group_size: usize,
    group_count: usize,
    spacing: usize,
) -> Option<Vec<Vec<(i32, i32)>>> {
    if groups.len() == group_count {
        return if remaining.is_empty() {
            Some(groups.clone())
        } else {
            None
        };
    }
    if remaining.len() < group_size * (group_count - groups.len()) {
        return None;
    }
    let anchor = remaining[0];
    let pool: Vec<(i32, i32)> = remaining[1..]
        .iter()
        .copied()
        .filter(|&cell| chebyshev(anchor, cell) <= 1)
        .collect();

    fn choose(
        anchor: (i32, i32),
        pool: &[(i32, i32)],
        pool_start: usize,
        need: usize,
        chosen: &mut Vec<(i32, i32)>,
        remaining: &[(i32, i32)],
        groups: &mut Vec<Vec<(i32, i32)>>,
        group_size: usize,
        group_count: usize,
        spacing: usize,
    ) -> Option<Vec<Vec<(i32, i32)>>> {
        if need == 0 {
            let mut group = chosen.clone();
            group.push(anchor);
            for existing in groups.iter() {
                for &a in &group {
                    for &b in existing {
                        if manhattan(a, b) < spacing {
                            return None;
                        }
                    }
                }
            }
            let rest: Vec<(i32, i32)> = remaining
                .iter()
                .copied()
                .filter(|cell| !group.contains(cell))
                .collect();
            groups.push(group);
            if let Some(solution) = ruby_search(&rest, groups, group_size, group_count, spacing) {
                return Some(solution);
            }
            groups.pop();
            return None;
        }
        if pool.len() < pool_start + need {
            return None;
        }
        for index in pool_start..=pool.len() - need {
            chosen.push(pool[index]);
            if let Some(solution) = choose(
                anchor,
                pool,
                index + 1,
                need - 1,
                chosen,
                remaining,
                groups,
                group_size,
                group_count,
                spacing,
            ) {
                return Some(solution);
            }
            chosen.pop();
        }
        None
    }

    let mut chosen = Vec::new();
    choose(
        anchor,
        &pool,
        0,
        group_size - 1,
        &mut chosen,
        remaining,
        groups,
        group_size,
        group_count,
        spacing,
    )
}

fn emerald_line_cells(board: &Board, crystal: (i32, i32), line_len: usize) -> Vec<Vec<(i32, i32)>> {
    let mut lines = Vec::new();
    for (dr, dc) in [(-1, 0), (0, 1), (1, 0), (0, -1)] {
        let mut line = Vec::with_capacity(line_len);
        let mut row = crystal.0;
        let mut col = crystal.1;
        let mut valid = true;
        for _ in 0..line_len {
            row += dr;
            col += dc;
            if tile_at(board, row, col) == Some(Tile::Stone) {
                line.push((row, col));
            } else {
                valid = false;
                break;
            }
        }
        if valid {
            lines.push(line);
        }
    }
    lines
}

fn check_region_properties(region: Region, width: u8, height: u8) {
    let options = default_with_size(region, width, height);
    let board = generate_candidate(2026, region, 0, 0, &options).unwrap();
    assert_eq!(board.width, width as u16);
    assert_eq!(board.height, height as u16);
    let rows = board.rows();
    assert_eq!(rows.len(), height as usize);
    assert!(rows.iter().all(|row| row.chars().count() == width as usize));
    assert_eq!(Board::parse(&rows.join("\n")).unwrap(), board);

    assert_eq!(board.tile(board.start), Some(Tile::Start));
    assert_eq!(board.tile(board.exit), Some(Tile::Exit));
    assert_eq!(count_tile(&board, Tile::Start), 1);
    assert_eq!(count_tile(&board, Tile::Exit), 1);

    let count = options.formation_count as usize;
    let size = options.formation_size as usize;
    let spacing = options.formation_spacing as usize;
    let featured = region.featured_tile();
    let expected_featured = match region {
        Region::Emerald => count,
        Region::Sapphire | Region::Ruby => count * size,
    };
    assert_eq!(count_tile(&board, featured), expected_featured);
    for other in [Tile::Sapphire, Tile::Ruby, Tile::Emerald] {
        if other != featured {
            assert_eq!(count_tile(&board, other), 0);
        }
    }
    assert_eq!(board.crystal_count() as usize, expected_featured);
    assert_eq!(
        count_tile(&board, Tile::Bedrock),
        options.bedrock.blocks as usize
    );

    match region {
        Region::Sapphire => {
            let cells = positions(&board, Tile::Sapphire);
            let components = sapphire_components(&cells);
            assert_eq!(components.len(), count);
            for component in &components {
                check_sapphire_path(component, size);
            }
            for i in 0..components.len() {
                for j in i + 1..components.len() {
                    for &a in &components[i] {
                        for &b in &components[j] {
                            assert!(
                                manhattan(a, b) >= spacing,
                                "Sapphire veins closer than formation_spacing"
                            );
                        }
                    }
                }
            }
        }
        Region::Ruby => {
            let cells = positions(&board, Tile::Ruby);
            assert_eq!(cells.len(), count * size);
            let pockets = ruby_search(&cells, &mut Vec::new(), size, count, spacing)
                .expect("Ruby crystals must partition into separated Chebyshev-1 pockets");
            assert_eq!(pockets.len(), count);
            for pocket in &pockets {
                assert_eq!(pocket.len(), size);
                for i in 0..pocket.len() {
                    for j in i + 1..pocket.len() {
                        assert!(chebyshev(pocket[i], pocket[j]) <= 1);
                    }
                }
            }
            for i in 0..pockets.len() {
                for j in i + 1..pockets.len() {
                    for &a in &pockets[i] {
                        for &b in &pockets[j] {
                            assert!(
                                manhattan(a, b) >= spacing,
                                "Ruby pockets closer than formation_spacing"
                            );
                        }
                    }
                }
            }
            for pocket in &pockets {
                let near_basalt = pocket.iter().any(|&cell| {
                    orth_neighbors(cell).iter().any(|&neighbor| {
                        tile_at(&board, neighbor.0, neighbor.1) == Some(Tile::Basalt)
                    })
                });
                assert!(
                    near_basalt,
                    "each Ruby pocket should have adjacent Basalt when free"
                );
            }
            for &(row, col) in &positions(&board, Tile::Bedrock) {
                let near_formation = cells.iter().any(|&cell| chebyshev((row, col), cell) <= 1);
                assert!(
                    near_formation,
                    "Ruby bedrock should prefer formation proximity"
                );
            }
        }
        Region::Emerald => {
            let crystals = positions(&board, Tile::Emerald);
            assert_eq!(crystals.len(), count);
            for i in 0..crystals.len() {
                for j in i + 1..crystals.len() {
                    assert!(
                        manhattan(crystals[i], crystals[j]) >= spacing,
                        "Emerald crystals closer than formation_spacing"
                    );
                }
            }
            let mut formation_cells: Vec<(i32, i32)> = crystals.clone();
            for &crystal in &crystals {
                let lines = emerald_line_cells(&board, crystal, size);
                assert!(
                    !lines.is_empty(),
                    "Emerald crystal must have a straight Stone line of formation_size"
                );
                for line in &lines {
                    assert_eq!(line.len(), size);
                    formation_cells.extend(line.iter().copied());
                }
            }
            for &(row, col) in &positions(&board, Tile::Bedrock) {
                let near_formation = formation_cells
                    .iter()
                    .any(|&cell| chebyshev((row, col), cell) <= 1);
                assert!(
                    near_formation,
                    "Emerald bedrock should prefer formation proximity"
                );
            }
        }
    }
}

#[test]
fn frozen_constants_seed_mix_and_draw_vectors() {
    assert_eq!(RULES_VERSION, 1);
    assert_eq!(RECIPE_VERSION, 1);
    assert_eq!(ZERO_REPLACEMENT, 0x6D2B_79F5);
    assert_eq!(MIX_SEED_INIT, 0x9E37_79B9);
    assert_eq!(MIX_SEED_VERSION, 0x85EB_CA6B);
    assert_eq!(MIX_SEED_REGION, 0xC2B2_AE35);
    assert_eq!(MIX_SEED_SLOT, 0x27D4_EB2F);
    assert_eq!(MIX_SEED_ATTEMPT, 0x1656_67B1);
    assert_eq!(MIX_SEED_FINISH, 0x7FEB_352D);

    assert_eq!(Region::Sapphire.id(), 0);
    assert_eq!(Region::Ruby.id(), 1);
    assert_eq!(Region::Emerald.id(), 2);
    assert_eq!(Region::Sapphire.name(), "Sapphire Bay");
    assert_eq!(Region::Ruby.name(), "Ruby Ridge");
    assert_eq!(Region::Emerald.name(), "Emerald Vault");
    assert_eq!(Region::Sapphire.featured_tile(), Tile::Sapphire);
    assert_eq!(Region::Ruby.featured_tile(), Tile::Ruby);
    assert_eq!(Region::Emerald.featured_tile(), Tile::Emerald);

    assert_eq!(mix_seed(2026, Region::Sapphire, 0, 0), 4_289_517_572);
    assert_eq!(mix_seed(2026, Region::Ruby, 0, 0), 26_955_690);
    assert_eq!(mix_seed(2026, Region::Emerald, 0, 0), 466_394_761);
    assert_eq!(mix_seed(2026, Region::Sapphire, 1, 0), 2_919_941_622);
    assert_eq!(mix_seed(2026, Region::Ruby, 0, 1), 690_187_224);
    assert_eq!(
        mix_seed(u32::MAX, Region::Emerald, u32::MAX, u32::MAX),
        95_844_512
    );
    assert_eq!(mix_seed(0, Region::Sapphire, 0, 0), 1_362_691_535);

    let mut rng = Xorshift32::new(1);
    let mut raw = Vec::new();
    for _ in 0..8 {
        raw.push(rng.next_u32());
    }
    assert_eq!(
        raw,
        vec![
            270_369,
            67_634_689,
            2_647_435_461,
            307_599_695,
            2_398_689_233,
            745_495_504,
            632_435_482,
            435_756_210,
        ]
    );
    assert_eq!(rng.state(), 435_756_210);

    let mut rng = Xorshift32::new(mix_seed(2026, Region::Sapphire, 0, 0));
    let mut raw = Vec::new();
    for _ in 0..8 {
        raw.push(rng.next_u32());
    }
    assert_eq!(
        raw,
        vec![
            4_045_479_954,
            1_900_174_051,
            2_044_385_900,
            1_887_317_959,
            89_404_804,
            4_286_216_886,
            3_048_257_184,
            3_489_138_002,
        ]
    );

    let mut zero = Xorshift32::new(0);
    assert_eq!(zero.state(), ZERO_REPLACEMENT);
    let mut raw = Vec::new();
    for _ in 0..8 {
        raw.push(zero.next_u32());
    }
    assert_eq!(
        raw,
        vec![
            1_085_196_063,
            2_447_379_481,
            2_618_286_376,
            1_701_901_981,
            265_159_372,
            1_030_440_423,
            4_012_273_292,
            2_080_899_351,
        ]
    );

    let mut rng = Xorshift32::new(1);
    let mut vals = Vec::new();
    for _ in 0..12 {
        vals.push(rng.below(6));
    }
    assert_eq!(vals, vec![3, 1, 3, 5, 5, 4, 4, 0, 5, 4, 3, 5]);

    let mut rng = Xorshift32::new(1);
    let mut vals = Vec::new();
    for _ in 0..12 {
        vals.push(rng.below(10));
    }
    assert_eq!(vals, vec![9, 9, 1, 5, 3, 4, 2, 0, 9, 2, 9, 3]);

    let mut rng = Xorshift32::new(mix_seed(2026, Region::Ruby, 0, 0));
    let mut vals = Vec::new();
    for _ in 0..12 {
        vals.push(rng.below(6));
    }
    assert_eq!(vals, vec![1, 0, 5, 5, 5, 1, 2, 3, 1, 3, 4, 3]);
}

#[test]
fn frozen_candidate_snapshots_all_regions_and_sizes() {
    let sapphire_9x8 = "\
do++doodo
+ss++odod
d>s+++ddo
ddddo+os+
dod++o@ss
+++oododd
++o+ddodo
d+++oddd+";
    let sapphire_12x10 = "\
dodosooddddo
+ddssdd+@+od
ooddood+dodo
++doodo+++od
odd++++ddodd
ddoo+dod++o+
++oodod>d++o
+ddosdod+++o
dddss++do++d
++doddo+dodo";
    let sapphire_18x16 = "\
ssdoooddddo+dddd++
osdo+odsdood+dodo+
+doodo+ss++ododd++
+ddoddddoo+dod++o+
++oododd++o+ddodod
+++oddd++do++d++do
ddo+do@dooo+ooddo+
dodd+d+d+ddddd+d+o
odddo+ddd+dddddd+o
o>dododddddod+o++o
+++do+odoooddddo+o
d+od+++ododd+od++d
dodd++ododoodo+d+o
dd++ooddodo+++o+oo
o+oooddo+++ddoddod
ooooo+dddodod++odd";
    let ruby_9x8 = "\
++++r++o+
dr+o@rd+o
d+ro++#rd
+do#ddddr
o++od+>o+
+do++++o+
d+dddo+o+
+d+dd+o++";
    let ruby_12x10 = "\
+++++o+d+od+
o@do++d+dodd
ddo++od+o+do
++++o+d+dddo
+o++d+dd+o++
dd+doo>++doo
oo++rodd++do
d+d++r++++rd
++do+#+r+++r
dd+od+o+ro#+";
    let ruby_18x16 = "\
+r++r#+++o+d+od+r#
+ord+ro++d+doddddr
o++od+>o+do++++o+d
+dddo+o++d+dd+o++d
d+doo++doooo++odd+
+dod+d+++++d++do++
++dd+od+o+o+o++o+o
+d++d+o+o+o++doddo
++od+++d++ddo@o+d+
+++dd+++dd++++dd+o
od+do++o++d+do+++o
+ood++o+do++dod+d+
dd++++dod++o+ooood
d++d+o+++o+++oddod
od+dodd+do++dddo+o
+o+++odo+dod+d+dd+";
    let emerald_9x8 = "\
dodooddod
+ddd#dd>o
ddgooodoo
oood@oood
godooodo+
oddodgodd
o#ddooooo
o+oododoo";
    let emerald_12x10 = "\
#dodooddod+d
gddd>doddodo
ooooodoododo
oodo+ddododd
ddooooooo+oo
doo#doo+dd++
ddgdddd@dodo
o+oo+d+ododo
od+oododdd+o
oodooooogoo+";
    let emerald_18x16 = "\
dodooddod+ddddod>o
ddgooodooooodooodo
do#odo+ddododdgddo
ooooo+oododoo+dd++
dddddddodoo+oo+d+o
dodood+oododd@d+oo
odooooo+d+oooo+od+
dooo+oodddod++++dd
do+ddd+dodoo++oodo
o#do+oododd+d+oodo
god+oodod+dooododd
odoodo+o+dddoo+ooo
ooodooo+dddoo+dd+d
d+do++dodo+dodd+d+
ododododod+ooooood
ddoodo+ododddododo";

    for (region, width, height, expected) in [
        (Region::Sapphire, 9, 8, sapphire_9x8),
        (Region::Sapphire, 12, 10, sapphire_12x10),
        (Region::Sapphire, 18, 16, sapphire_18x16),
        (Region::Ruby, 9, 8, ruby_9x8),
        (Region::Ruby, 12, 10, ruby_12x10),
        (Region::Ruby, 18, 16, ruby_18x16),
        (Region::Emerald, 9, 8, emerald_9x8),
        (Region::Emerald, 12, 10, emerald_12x10),
        (Region::Emerald, 18, 16, emerald_18x16),
    ] {
        assert_eq!(
            width as usize * height as usize,
            expected.lines().map(|line| line.len()).sum::<usize>()
        );
        let options = default_with_size(region, width, height);
        let board = generate_candidate(2026, region, 0, 0, &options).unwrap();
        assert_eq!(board.width, width as u16);
        assert_eq!(board.height, height as u16);
        assert_eq!(
            board.rows().join("\n"),
            expected,
            "snapshot mismatch for {region:?} {width}x{height}"
        );
        assert_eq!(Board::parse(expected).unwrap(), board);
    }

    let sapphire_slot1 = "\
oos+d++o>
o@ss++dd+
dd+od++dd
+++oooodd
ddo+oodod
+dss+odod
o+soodddd
o+oodd+od";
    let ruby_slot1 = "\
dd+o+o+@r
d#++o++or
rr+d+dd++
>d#d+oo+o
o+o+dd+++
d++dodddo
dd+r+++o+
o++rd++o+";
    let emerald_slot1 = "\
odgodod#d
oooodoogd
+ood@ddod
d+ood++dd
dod#od>o+
ooodoodo+
ooddoodod
dd+dgdodd";
    expect_board(2026, Region::Sapphire, 1, 0, sapphire_slot1);
    expect_board(2026, Region::Ruby, 1, 0, ruby_slot1);
    expect_board(2026, Region::Emerald, 1, 0, emerald_slot1);
}

#[test]
fn dimensions_and_regional_formation_properties() {
    for region in Region::ALL {
        for (width, height) in [(9u8, 8u8), (12, 10), (18, 16)] {
            check_region_properties(region, width, height);
        }
    }
}

#[test]
fn sapphire_deterministic_midpoint_basalt_between_veins() {
    let mut options = Region::Sapphire.default_options();
    options.rock_weights = RockWeights {
        dirt: 1,
        stone: 0,
        basalt: 0,
    };
    let board = generate_candidate(2026, Region::Sapphire, 0, 0, &options).unwrap();
    assert_eq!(count_tile(&board, Tile::Stone), 0);
    let basalt = positions(&board, Tile::Basalt);
    assert!(
        !basalt.is_empty(),
        "dirt-only filler leaves midpoint Basalt as the only Basalt"
    );
    let cells = positions(&board, Tile::Sapphire);
    let components = sapphire_components(&cells);
    assert_eq!(components.len(), 2);
    let endpoints: Vec<Vec<(i32, i32)>> = components
        .iter()
        .map(|component| {
            component
                .iter()
                .copied()
                .filter(|&cell| {
                    orth_neighbors(cell)
                        .iter()
                        .filter(|&&neighbor| component.contains(&neighbor))
                        .count()
                        == 1
                })
                .collect()
        })
        .collect();
    let is_midpoint_between_endpoints = basalt.iter().any(|&(br, bc)| {
        endpoints[0].iter().any(|&a| {
            endpoints[1]
                .iter()
                .any(|&b| (a.0 + b.0) / 2 == br && (a.1 + b.1) / 2 == bc)
        })
    });
    assert!(
        is_midpoint_between_endpoints,
        "Basalt should mark a deterministic midpoint between vein starts"
    );
}

#[test]
fn rock_weights_control_filler_material() {
    for region in Region::ALL {
        let mut dirt_only = region.default_options();
        dirt_only.rock_weights = RockWeights {
            dirt: 1,
            stone: 0,
            basalt: 0,
        };
        let dirt_board = generate_candidate(2026, region, 0, 0, &dirt_only).unwrap();

        let mut basalt_only = region.default_options();
        basalt_only.rock_weights = RockWeights {
            dirt: 0,
            stone: 0,
            basalt: 1,
        };
        let basalt_board = generate_candidate(2026, region, 0, 0, &basalt_only).unwrap();
        assert_ne!(dirt_board, basalt_board);

        let size = dirt_only.formation_size as usize;
        let count = dirt_only.formation_count as usize;
        let line_cells = if region == Region::Emerald {
            count * size
        } else {
            0
        };

        assert!(count_tile(&dirt_board, Tile::Dirt) > 0);
        assert_eq!(count_tile(&dirt_board, Tile::Stone), line_cells);
        match region {
            Region::Sapphire => {
                assert!(count_tile(&dirt_board, Tile::Basalt) >= 1);
            }
            Region::Ruby => {
                assert!(count_tile(&dirt_board, Tile::Basalt) >= count);
            }
            Region::Emerald => {
                assert_eq!(count_tile(&dirt_board, Tile::Basalt), 0);
            }
        }

        assert_eq!(count_tile(&basalt_board, Tile::Dirt), 0);
        assert_eq!(count_tile(&basalt_board, Tile::Stone), line_cells);
        assert!(count_tile(&basalt_board, Tile::Basalt) > 0);

        // Default weights exercise all three filler materials.
        let default_board =
            generate_candidate(2026, region, 0, 0, &region.default_options()).unwrap();
        assert!(count_tile(&default_board, Tile::Dirt) > 0);
        assert!(count_tile(&default_board, Tile::Stone) > 0);
        assert!(count_tile(&default_board, Tile::Basalt) > 0);
    }
}

#[test]
fn invalid_options_return_invalid_options() {
    let cases: Vec<(&str, Region, GeneratorOptions)> = vec![
        (
            "zero width",
            Region::Sapphire,
            GeneratorOptions {
                width: 0,
                ..Region::Sapphire.default_options()
            },
        ),
        (
            "width beyond max",
            Region::Sapphire,
            GeneratorOptions {
                width: 19,
                ..Region::Sapphire.default_options()
            },
        ),
        (
            "zero height",
            Region::Ruby,
            GeneratorOptions {
                height: 0,
                ..Region::Ruby.default_options()
            },
        ),
        (
            "height beyond max",
            Region::Ruby,
            GeneratorOptions {
                height: 17,
                ..Region::Ruby.default_options()
            },
        ),
        (
            "zero weights",
            Region::Emerald,
            GeneratorOptions {
                rock_weights: RockWeights {
                    dirt: 0,
                    stone: 0,
                    basalt: 0,
                },
                ..Region::Emerald.default_options()
            },
        ),
        (
            "weight overflow",
            Region::Sapphire,
            GeneratorOptions {
                rock_weights: RockWeights {
                    dirt: u32::MAX,
                    stone: 1,
                    basalt: 0,
                },
                ..Region::Sapphire.default_options()
            },
        ),
        (
            "zero formation count",
            Region::Sapphire,
            GeneratorOptions {
                formation_count: 0,
                ..Region::Sapphire.default_options()
            },
        ),
        (
            "sapphire size below bend minimum",
            Region::Sapphire,
            GeneratorOptions {
                formation_size: 2,
                ..Region::Sapphire.default_options()
            },
        ),
        (
            "ruby zero formation size",
            Region::Ruby,
            GeneratorOptions {
                formation_size: 0,
                ..Region::Ruby.default_options()
            },
        ),
        (
            "ruby oversized pocket",
            Region::Ruby,
            GeneratorOptions {
                formation_size: 5,
                ..Region::Ruby.default_options()
            },
        ),
        (
            "emerald zero line",
            Region::Emerald,
            GeneratorOptions {
                formation_size: 0,
                ..Region::Emerald.default_options()
            },
        ),
    ];

    for (label, region, options) in cases {
        let result = generate_candidate(2026, region, 0, 0, &options);
        match result {
            Err(GenerationError::InvalidOptions { field, message }) => {
                assert!(!field.is_empty(), "{label}: field name");
                assert!(!message.is_empty(), "{label}: message");
                let rendered = format!("{}", GenerationError::InvalidOptions { field, message });
                assert!(rendered.contains(field), "{label}: Display includes field");
            }
            other => panic!("{label}: expected InvalidOptions, got {other:?}"),
        }
    }
}

#[test]
fn impossible_placements_return_placement_failed_without_panicking() {
    for region in Region::ALL {
        for (width, height) in [(1u8, 1u8), (2u8, 2u8)] {
            let options = default_with_size(region, width, height);
            let result = generate_candidate(2026, region, 0, 0, &options);
            match result {
                Err(GenerationError::PlacementFailed { stage }) => {
                    assert!(!stage.is_empty());
                    let rendered = GenerationError::PlacementFailed { stage };
                    assert!(format!("{}", rendered).contains(stage));
                }
                other => {
                    panic!("{region:?} {width}x{height}: expected PlacementFailed, got {other:?}")
                }
            }
        }

        let mut too_much_bedrock = region.default_options();
        too_much_bedrock.bedrock = BedrockOptions { blocks: 255 };
        match generate_candidate(2026, region, 0, 0, &too_much_bedrock) {
            Err(GenerationError::PlacementFailed { stage }) => assert_eq!(stage, "bedrock"),
            other => panic!("{region:?}: expected bedrock PlacementFailed, got {other:?}"),
        }
    }
}

#[test]
fn independent_retry_streams_and_slot_isolation() {
    let mix_tuples = [
        (2026u32, Region::Sapphire, 0u32, 0u32),
        (2027, Region::Sapphire, 0, 0),
        (2026, Region::Ruby, 0, 0),
        (2026, Region::Emerald, 0, 0),
        (2026, Region::Sapphire, 1, 0),
        (2026, Region::Sapphire, 0, 1),
        (u32::MAX, Region::Emerald, u32::MAX, u32::MAX),
    ];
    let mixes: Vec<u32> = mix_tuples
        .iter()
        .map(|&(seed, region, slot, attempt)| mix_seed(seed, region, slot, attempt))
        .collect();
    for i in 0..mixes.len() {
        for j in i + 1..mixes.len() {
            assert_ne!(mixes[i], mixes[j], "mix_seed inputs should be distinct");
        }
    }

    for region in Region::ALL {
        let options = region.default_options();
        let base = generate_candidate(2026, region, 0, 0, &options).unwrap();
        let attempt1 = generate_candidate(2026, region, 0, 1, &options).unwrap();
        let slot1 = generate_candidate(2026, region, 1, 0, &options).unwrap();
        let seed_change = generate_candidate(2027, region, 0, 0, &options).unwrap();
        assert_ne!(base, attempt1);
        assert_ne!(base, slot1);
        assert_ne!(base, seed_change);
        assert_ne!(attempt1, slot1);

        // A failed attempt does not perturb a later attempt of the same slot.
        let tiny = default_with_size(region, 2, 2);
        assert!(matches!(
            generate_candidate(2026, region, 0, 0, &tiny),
            Err(GenerationError::PlacementFailed { .. })
        ));
        let after_failure = generate_candidate(2026, region, 0, 1, &options).unwrap();
        let fresh_attempt1 = generate_candidate(2026, region, 0, 1, &options).unwrap();
        assert_eq!(after_failure, fresh_attempt1);

        // Generating or failing slot 0 does not perturb slot 1.
        assert!(matches!(
            generate_candidate(2026, region, 0, 0, &tiny),
            Err(GenerationError::PlacementFailed { .. })
        ));
        let after_slot0 = generate_candidate(2026, region, 1, 0, &options).unwrap();
        let fresh_slot1 = generate_candidate(2026, region, 1, 0, &options).unwrap();
        assert_eq!(after_slot0, fresh_slot1);
    }

    let sapphire = generate_candidate(
        2026,
        Region::Sapphire,
        0,
        0,
        &Region::Sapphire.default_options(),
    )
    .unwrap();
    let ruby =
        generate_candidate(2026, Region::Ruby, 0, 0, &Region::Ruby.default_options()).unwrap();
    let emerald = generate_candidate(
        2026,
        Region::Emerald,
        0,
        0,
        &Region::Emerald.default_options(),
    )
    .unwrap();
    assert_ne!(sapphire, ruby);
    assert_ne!(sapphire, emerald);
    assert_ne!(ruby, emerald);
}

#[test]
fn show_readable_candidate_rows() {
    for region in Region::ALL {
        let board = generate_candidate(2026, region, 0, 0, &region.default_options()).unwrap();
        println!(
            "Region {:?} ({}) 9x8 seed 2026 slot 0 attempt 0:",
            region,
            region.name()
        );
        for row in board.rows() {
            println!("{row}");
        }
    }
}

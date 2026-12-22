//! Recipe 2 reserves a bent drilling route before placing the regional
//! formation. A transverse bedrock wall has one traversable doorway per seam.
use crate::{mix_seed, replay_route, Board, Profile, Region, SlotSpec, Tile, Xorshift32};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planned {
    pub board: Board,
    pub route: String,
    pub connectors: Vec<u16>,
}

pub fn generate(spec: &SlotSpec, seed: u32, attempt: u32, chambers: u8) -> Result<Planned, String> {
    spec.validate().map_err(|e| e.to_string())?;
    let (w, h) = (
        spec.generator.width as usize,
        spec.generator.height as usize,
    );
    let rooms = chambers as usize;
    if rooms == 0 || w < 6 || h < 5 || w < rooms * 3 {
        return Err("need at least 6x5 and three columns per chamber".into());
    }
    let mut rng = Xorshift32::new(mix_seed(
        seed ^ 0x52ab_0002,
        spec.region,
        spec.slot,
        attempt,
    ));
    let mirror = rng.below(2) != 0;
    let flip = rng.below(2) != 0;
    let at = |x: usize, y: usize| {
        let row = if flip { h - 1 - y } else { y };
        row * w + if mirror { w - 1 - x } else { x }
    };
    let horizontal = if mirror { 'L' } else { 'R' };
    let vertical = if flip { 'U' } else { 'D' };
    let target = match spec.profile {
        Profile::Learn => 3,
        Profile::Practice => 5,
        Profile::Challenge => 7,
        Profile::Deep => 10,
    } + rng.below(2) as usize;
    // The seam-crossing segment ends at a bend. Emerald rays stop at
    // the edge. Sapphire chains and ruby pockets share this alignment.
    let rise = (target.saturating_sub(w - 3) + 1).max(2 + rng.below(2) as usize);
    if rise + 2 > h || rise >= target + 1 {
        return Err("field too short for this route".into());
    }
    let first = target + 1 - rise;
    let walls: Vec<_> = (1..rooms).map(|i| w * i / rooms).collect();
    // Vary the lane between rooms. A long vertical vein can turn while
    // a beam must be launched down the original unobstructed line.
    let bend = if spec.region != Region::Emerald && h > rise + 5 {
        (first + 1..w - 2).find(|x| !walls.contains(x))
    } else {
        None
    };
    let drop = if bend.is_some() {
        2 + rng.below((h - rise - 4) as u32) as usize
    } else {
        0
    };
    let y = 1 + rng.below((h - rise - drop - 1) as u32) as usize;
    let lane = |x| y + if bend.is_some_and(|b| x > b) { drop } else { 0 };
    if first < 1 || first + 1 >= w {
        return Err("no room for the formation".into());
    }
    let mut route = horizontal.to_string().repeat(w - 1);
    route.push_str(&vertical.to_string().repeat(rise));

    if let Some(x) = bend {
        route.insert_str(x, &vertical.to_string().repeat(drop));
    }
    let connectors = walls.iter().map(|&x| at(x, lane(x)) as u16).collect();
    let mut tiles = vec![Tile::Bedrock; w * h];
    tiles[at(0, y)] = Tile::Start;
    for x in 1..w {
        tiles[at(x, lane(x))] = if x < first {
            if x == 1 || rng.below(4) == 0 {
                Tile::Stone
            } else {
                Tile::Dirt
            }
        } else {
            match spec.region {
                Region::Sapphire => Tile::Sapphire,
                Region::Ruby if x == w - 1 => Tile::Basalt,
                Region::Ruby => Tile::Ruby,
                Region::Emerald if x == first => Tile::Emerald,
                Region::Emerald => {
                    if rng.below(3) == 0 {
                        Tile::Emerald
                    } else {
                        Tile::Basalt
                    }
                }
            }
        };
    }
    if let Some(x) = bend {
        for i in 1..=drop {
            tiles[at(x, y + i)] = spec.region.featured_tile()
        }
    }
    for i in 1..rise {
        tiles[at(w - 1, y + drop + i)] = Tile::Dirt
    }
    tiles[at(w - 1, y + drop + rise)] = Tile::Exit;

    // Tempting rock at the start matches the first strike's cost. Stone
    // exceeds Practice's one spare point. Later pockets may rejoin the route.
    let mut left = 0;
    for right in walls.iter().copied().chain(std::iter::once(w)) {
        let pocket = left + rng.below((right - left - 1) as u32) as usize;
        for x in pocket..=pocket + 1 {
            if tiles[at(x, lane(x) - 1)] != Tile::Bedrock {
                continue;
            }
            tiles[at(x, lane(x) - 1)] = if rng.below(2) == 0 {
                Tile::Stone
            } else {
                Tile::Basalt
            };
        }
        if lane(pocket) > 1 && tiles[at(pocket, lane(pocket) - 2)] == Tile::Bedrock {
            tiles[at(pocket, lane(pocket) - 2)] = Tile::Dirt
        }
        left = right + 1;
    }
    tiles[at(0, y - 1)] = Tile::Stone;
    // Some plans require visiting a separate lode and returning through
    // the first tunnel. Its two steps use the same budget as the main route.
    if attempt % 3 == 1 && first > 2 && y + 2 < h {
        tiles[at(1, y + 1)] = Tile::Dirt;
        tiles[at(1, y + 2)] = Tile::Sapphire;
        route.insert_str(1, if flip { "UUDD" } else { "DDUU" });
    }
    let rows = tiles
        .chunks(w)
        .map(|r| r.iter().map(|t| t.symbol()).collect::<String>())
        .collect::<Vec<_>>();
    let board = Board::parse(&rows.join("\n")).map_err(|e| e.to_string())?;
    if !replay_route(&board, u16::MAX, &route, false).is_ok_and(|r| r.won) {
        return Err("planned route failed replay".into());
    }
    Ok(Planned {
        board,
        route,
        connectors,
    })
}

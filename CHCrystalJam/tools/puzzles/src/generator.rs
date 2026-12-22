//! Deterministic, versioned candidate generation for Coreward excavation boards.
//!
//! Candidate identity is the tuple `(RULES_VERSION, RECIPE_VERSION,
//! campaign_seed, region, slot, attempt)`. Each tuple owns a fresh
//! [`Xorshift32`] stream seeded by [`mix_seed`]; a failed attempt never
//! perturbs another attempt or slot.
//!
//! ## Stable placement order
//!
//! 1. Validate options, then reserve start and exit with bounded RNG rejection:
//!    they must differ and have Manhattan separation of at least
//!    `max(2, min(width, height) / 2)`.
//! 2. Place the region's featured formations in order, with bounded retries:
//!    - Sapphire: self-avoiding one-bend orth paths of `formation_size` cells,
//!      straight then perpendicular. Consecutive vein starts then mark their
//!      integer midpoint as Basalt when that cell is free.
//!    - Ruby: compact pockets of `formation_size` Ruby cells within Chebyshev
//!      distance 1 of the pocket anchor (offset/diagonal pair, L, or 2x2),
//!      rotated/reflected by RNG. One free orthogonally adjacent Basalt cell
//!      is placed per pocket when available.
//!    - Emerald: one Emerald crystal plus a straight cardinal line of
//!      `formation_size` Stone cells, direction chosen by RNG.
//! 3. Place `bedrock.blocks` Bedrock cells. Ruby and Emerald prefer free cells
//!    within Chebyshev distance 1 of formation cells (row-major candidate list,
//!    RNG pick), falling back to any free cell; Sapphire draws random free
//!    cells with bounded retries and a deterministic free-cell fallback.
//! 4. Fill every remaining cell row-major by weighted RNG draw using
//!    `rock_weights` (zero weights allowed, total must be positive).
//! 5. Build and validate the final [`Board`].
//!
//! All arithmetic is unsigned `u32` wrapping arithmetic so debug and release
//! builds agree. Bounded rejection is deterministic; failures name their stage.

use std::fmt;

use crate::rules::{Board, Tile};

/// Historical recipe limits: 18x16 / 288 cells.
const GEN_MAX_WIDTH: u16 = 18;
const GEN_MAX_HEIGHT: u16 = 16;

/// Rules semantics version folded into candidate identity.
pub const RULES_VERSION: u32 = 1;
/// Generation recipe version folded into candidate identity.
pub const RECIPE_VERSION: u32 = 1;
/// Explicit nonzero state substituted for a zero xorshift seed.
pub const ZERO_REPLACEMENT: u32 = 0x6D2B_79F5;

/// Frozen seed-mixing constants (unsigned wrapping arithmetic only).
pub const MIX_SEED_INIT: u32 = 0x9E37_79B9;
pub const MIX_SEED_VERSION: u32 = 0x85EB_CA6B;
pub const MIX_SEED_REGION: u32 = 0xC2B2_AE35;
pub const MIX_SEED_SLOT: u32 = 0x27D4_EB2F;
pub const MIX_SEED_ATTEMPT: u32 = 0x1656_67B1;
pub const MIX_SEED_FINISH: u32 = 0x7FEB_352D;

const MAX_RESERVE_ATTEMPTS: usize = 256;
const MAX_FORMATION_ATTEMPTS: usize = 512;
const MAX_BEDROCK_ATTEMPTS: usize = 256;

/// Campaign regions in stable table-code order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Region {
    Sapphire = 0,
    Ruby = 1,
    Emerald = 2,
}

impl Region {
    pub const ALL: [Region; 3] = [Region::Sapphire, Region::Ruby, Region::Emerald];

    pub fn id(self) -> u8 {
        self as u8
    }

    pub fn name(self) -> &'static str {
        match self {
            Region::Sapphire => "Sapphire Bay",
            Region::Ruby => "Ruby Ridge",
            Region::Emerald => "Emerald Vault",
        }
    }

    /// Crystal type featured by this region's formations.
    pub fn featured_tile(self) -> Tile {
        match self {
            Region::Sapphire => Tile::Sapphire,
            Region::Ruby => Tile::Ruby,
            Region::Emerald => Tile::Emerald,
        }
    }

    /// Default generator options for the first review recipe.
    pub fn default_options(self) -> GeneratorOptions {
        match self {
            Region::Sapphire => GeneratorOptions {
                width: 9,
                height: 8,
                rock_weights: RockWeights {
                    dirt: 4,
                    stone: 3,
                    basalt: 3,
                },
                formation_spacing: 3,
                formation_count: 2,
                formation_size: 3,
                bedrock: BedrockOptions { blocks: 0 },
            },
            Region::Ruby => GeneratorOptions {
                width: 9,
                height: 8,
                rock_weights: RockWeights {
                    dirt: 3,
                    stone: 3,
                    basalt: 4,
                },
                formation_spacing: 2,
                formation_count: 3,
                formation_size: 2,
                bedrock: BedrockOptions { blocks: 2 },
            },
            Region::Emerald => GeneratorOptions {
                width: 9,
                height: 8,
                rock_weights: RockWeights {
                    dirt: 4,
                    stone: 4,
                    basalt: 2,
                },
                formation_spacing: 3,
                formation_count: 3,
                formation_size: 2,
                bedrock: BedrockOptions { blocks: 2 },
            },
        }
    }
}

/// Deterministic unsigned 32-bit seed mix for one candidate identity.
///
/// Folds rules/recipe versions, `region.id() + 1`, `slot + 1`, and
/// `attempt + 1` with XOR and wrapping multiplication using the frozen
/// `MIX_SEED_*` constants. A zero result is legal; [`Xorshift32::new`] replaces
/// it with [`ZERO_REPLACEMENT`].
pub fn mix_seed(campaign_seed: u32, region: Region, slot: u32, attempt: u32) -> u32 {
    let mut x = campaign_seed;
    x ^= RULES_VERSION;
    x = x.wrapping_mul(MIX_SEED_INIT);
    x ^= RECIPE_VERSION;
    x = x.wrapping_mul(MIX_SEED_VERSION);
    x ^= u32::from(region.id()).wrapping_add(1);
    x = x.wrapping_mul(MIX_SEED_REGION);
    x ^= slot.wrapping_add(1);
    x = x.wrapping_mul(MIX_SEED_SLOT);
    x ^= attempt.wrapping_add(1);
    x = x.wrapping_mul(MIX_SEED_ATTEMPT);
    x ^= x >> 16;
    x = x.wrapping_mul(MIX_SEED_FINISH);
    x ^= x >> 15;
    x
}

/// Frozen xorshift32 stream: left 13, right 17, left 5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Xorshift32 {
    state: u32,
}

impl Xorshift32 {
    /// Create a stream; a zero seed becomes [`ZERO_REPLACEMENT`].
    pub fn new(seed: u32) -> Self {
        Xorshift32 {
            state: if seed == 0 { ZERO_REPLACEMENT } else { seed },
        }
    }

    pub fn state(&self) -> u32 {
        self.state
    }

    /// Advance and return the next raw unsigned 32-bit value.
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        x
    }

    /// Uniform value in `0..bound` using rejection of the incomplete upper
    /// range before modulo. `bound` must be positive.
    pub fn below(&mut self, bound: u32) -> u32 {
        assert!(bound > 0, "Xorshift32::below bound must be positive");
        let threshold = 0u32.wrapping_sub(bound) % bound;
        loop {
            let value = self.next_u32();
            if value >= threshold {
                return value % bound;
            }
        }
    }
}

/// Relative material weights for filler placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RockWeights {
    pub dirt: u32,
    pub stone: u32,
    pub basalt: u32,
}

/// Bedrock layout control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BedrockOptions {
    pub blocks: u8,
}

/// Complete recipe options for one candidate. All fields are public so later
/// slots and profiles can override them independently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GeneratorOptions {
    pub width: u8,
    pub height: u8,
    pub rock_weights: RockWeights,
    pub formation_spacing: u8,
    pub formation_count: u8,
    pub formation_size: u8,
    pub bedrock: BedrockOptions,
}

impl Default for GeneratorOptions {
    fn default() -> Self {
        Region::Sapphire.default_options()
    }
}

/// Deterministic generation failure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GenerationError {
    InvalidOptions {
        field: &'static str,
        message: String,
    },
    PlacementFailed {
        stage: &'static str,
    },
}

impl fmt::Display for GenerationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GenerationError::InvalidOptions { field, message } => {
                write!(f, "invalid generator option {field}: {message}")
            }
            GenerationError::PlacementFailed { stage } => {
                write!(f, "candidate placement failed at stage {stage}")
            }
        }
    }
}

impl std::error::Error for GenerationError {}

fn invalid(field: &'static str, message: impl Into<String>) -> GenerationError {
    GenerationError::InvalidOptions {
        field,
        message: message.into(),
    }
}

/// Validate recipe options for a region with deterministic error fields.
pub fn validate_generator_options(
    region: Region,
    options: &GeneratorOptions,
) -> Result<(), GenerationError> {
    validate_options(region, options)
}

fn validate_options(region: Region, options: &GeneratorOptions) -> Result<(), GenerationError> {
    let width = options.width as usize;
    let height = options.height as usize;
    if !(1..=GEN_MAX_WIDTH as usize).contains(&width) {
        return Err(invalid(
            "width",
            format!("width {} is outside 1..={GEN_MAX_WIDTH}", options.width),
        ));
    }
    if !(1..=GEN_MAX_HEIGHT as usize).contains(&height) {
        return Err(invalid(
            "height",
            format!("height {} is outside 1..={GEN_MAX_HEIGHT}", options.height),
        ));
    }

    let weights = options.rock_weights;
    let sum = weights.dirt as u64 + weights.stone as u64 + weights.basalt as u64;
    if sum == 0 {
        return Err(invalid(
            "rock_weights",
            "rock weight sum must be positive (nonzero)",
        ));
    }
    if sum > u32::MAX as u64 {
        return Err(invalid("rock_weights", "rock weight sum overflows u32"));
    }

    if options.formation_count == 0 {
        return Err(invalid(
            "formation_count",
            "formation_count must be at least 1",
        ));
    }

    match region {
        Region::Sapphire => {
            if options.formation_size < 3 {
                return Err(invalid(
                    "formation_size",
                    "Sapphire bent veins require formation_size >= 3",
                ));
            }
        }
        Region::Ruby => {
            if !(1..=4).contains(&options.formation_size) {
                return Err(invalid(
                    "formation_size",
                    "Ruby pockets require formation_size in 1..=4",
                ));
            }
        }
        Region::Emerald => {
            if options.formation_size < 1 {
                return Err(invalid(
                    "formation_size",
                    "Emerald beams require formation_size >= 1",
                ));
            }
        }
    }
    Ok(())
}

fn coord(index: u16, width: usize) -> (i32, i32) {
    let index = index as usize;
    ((index / width) as i32, (index % width) as i32)
}

fn index_of(row: i32, col: i32, width: usize) -> u16 {
    (row as usize * width + col as usize) as u16
}

fn in_bounds(row: i32, col: i32, width: usize, height: usize) -> bool {
    row >= 0 && col >= 0 && row < height as i32 && col < width as i32
}

fn manhattan(a: u16, b: u16, width: usize) -> usize {
    let (ar, ac) = coord(a, width);
    let (br, bc) = coord(b, width);
    ((ar - br).unsigned_abs() + (ac - bc).unsigned_abs()) as usize
}

fn chebyshev_le_one(a: u16, b: u16, width: usize) -> bool {
    let (ar, ac) = coord(a, width);
    let (br, bc) = coord(b, width);
    (ar - br).unsigned_abs() <= 1 && (ac - bc).unsigned_abs() <= 1
}

const DIRS: [(i32, i32); 4] = [(-1, 0), (0, 1), (1, 0), (0, -1)];

fn reserve_start_exit(
    rng: &mut Xorshift32,
    grid: &mut [Option<Tile>],
    width: usize,
    height: usize,
) -> Result<(u16, u16), GenerationError> {
    let total = width * height;
    let min_sep = std::cmp::max(2, std::cmp::min(width, height) / 2);
    for _ in 0..MAX_RESERVE_ATTEMPTS {
        let start = rng.below(total as u32) as u16;
        let exit = rng.below(total as u32) as u16;
        if start == exit {
            continue;
        }
        if manhattan(start, exit, width) < min_sep {
            continue;
        }
        grid[start as usize] = Some(Tile::Start);
        grid[exit as usize] = Some(Tile::Exit);
        return Ok((start, exit));
    }
    Err(GenerationError::PlacementFailed {
        stage: "start_exit",
    })
}

fn bent_path(
    start: u16,
    dir_index: usize,
    turn_delta: usize,
    straight_steps: usize,
    perp_steps: usize,
    width: usize,
    height: usize,
) -> Option<Vec<u16>> {
    let (r0, c0) = coord(start, width);
    let (dr1, dc1) = DIRS[dir_index];
    let (dr2, dc2) = DIRS[(dir_index + turn_delta) % 4];
    let mut cells = Vec::with_capacity(1 + straight_steps + perp_steps);
    let mut row = r0;
    let mut col = c0;
    cells.push(index_of(row, col, width));
    for _ in 0..straight_steps {
        row += dr1;
        col += dc1;
        if !in_bounds(row, col, width, height) {
            return None;
        }
        cells.push(index_of(row, col, width));
    }
    for _ in 0..perp_steps {
        row += dr2;
        col += dc2;
        if !in_bounds(row, col, width, height) {
            return None;
        }
        cells.push(index_of(row, col, width));
    }
    Some(cells)
}

fn cells_free(grid: &[Option<Tile>], cells: &[u16]) -> bool {
    cells.iter().all(|&cell| grid[cell as usize].is_none())
}

fn spacing_ok(cells: &[u16], earlier: &[Vec<u16>], width: usize, spacing: usize) -> bool {
    for formation in earlier {
        for &new_cell in cells {
            for &old_cell in formation {
                if manhattan(new_cell, old_cell, width) < spacing {
                    return false;
                }
            }
        }
    }
    true
}

fn place_sapphire(
    rng: &mut Xorshift32,
    grid: &mut [Option<Tile>],
    options: &GeneratorOptions,
) -> Result<Vec<Vec<u16>>, GenerationError> {
    let width = options.width as usize;
    let height = options.height as usize;
    let total = width * height;
    let spacing = options.formation_spacing as usize;
    let count = options.formation_count as usize;
    let size = options.formation_size as usize;
    let mut formations: Vec<Vec<u16>> = Vec::with_capacity(count);

    for _ in 0..count {
        let mut placed = None;
        for _ in 0..MAX_FORMATION_ATTEMPTS {
            let start = rng.below(total as u32) as u16;
            let dir_index = rng.below(4) as usize;
            let turn_delta = if rng.below(2) == 0 { 1 } else { 3 };
            let straight_steps = 1 + rng.below((size as u32) - 2) as usize;
            let perp_steps = size - 1 - straight_steps;
            let Some(cells) = bent_path(
                start,
                dir_index,
                turn_delta,
                straight_steps,
                perp_steps,
                width,
                height,
            ) else {
                continue;
            };
            if !cells_free(grid, &cells) {
                continue;
            }
            if !spacing_ok(&cells, &formations, width, spacing) {
                continue;
            }
            for &cell in &cells {
                grid[cell as usize] = Some(Tile::Sapphire);
            }
            placed = Some(cells);
            break;
        }
        let cells = placed.ok_or(GenerationError::PlacementFailed {
            stage: "sapphire_vein",
        })?;
        formations.push(cells);
    }

    // Deterministic midpoint between consecutive vein starts: expensive rock
    // between the separated bending veins when the cell is still free.
    for pair in formations.windows(2) {
        let start_a = pair[0][0];
        let start_b = pair[1][0];
        let (ra, ca) = coord(start_a, width);
        let (rb, cb) = coord(start_b, width);
        let mid_row = (ra + rb) / 2;
        let mid_col = (ca + cb) / 2;
        if in_bounds(mid_row, mid_col, width, height) {
            let mid = index_of(mid_row, mid_col, width);
            if grid[mid as usize].is_none() {
                grid[mid as usize] = Some(Tile::Basalt);
            }
        }
    }
    Ok(formations)
}

fn transform_offset(offset: (i32, i32), rotation: u32, reflect: u32) -> (i32, i32) {
    let (dr, dc) = offset;
    let dc = if reflect != 0 { -dc } else { dc };
    match rotation % 4 {
        0 => (dr, dc),
        1 => (dc, -dr),
        2 => (-dr, -dc),
        _ => (-dc, dr),
    }
}

fn ruby_base_offsets(size: usize, rng: &mut Xorshift32) -> Vec<(i32, i32)> {
    match size {
        1 => vec![(0, 0)],
        2 => {
            if rng.below(2) == 0 {
                vec![(0, 0), (0, 1)]
            } else {
                vec![(0, 0), (1, 1)]
            }
        }
        3 => vec![(0, 0), (1, 0), (0, 1)],
        4 => vec![(0, 0), (0, 1), (1, 0), (1, 1)],
        _ => {
            // Unreachable after validation; keep deterministic if called.
            let mut offsets = Vec::new();
            for dr in -1..=1 {
                for dc in -1..=1 {
                    if offsets.len() < size {
                        offsets.push((dr, dc));
                    }
                }
            }
            offsets
        }
    }
}

fn place_ruby(
    rng: &mut Xorshift32,
    grid: &mut [Option<Tile>],
    options: &GeneratorOptions,
) -> Result<Vec<Vec<u16>>, GenerationError> {
    let width = options.width as usize;
    let height = options.height as usize;
    let total = width * height;
    let spacing = options.formation_spacing as usize;
    let count = options.formation_count as usize;
    let size = options.formation_size as usize;
    let mut formations: Vec<Vec<u16>> = Vec::with_capacity(count);

    for _ in 0..count {
        let mut placed = None;
        for _ in 0..MAX_FORMATION_ATTEMPTS {
            let anchor = rng.below(total as u32) as u16;
            let base = ruby_base_offsets(size, rng);
            let rotation = rng.below(4);
            let reflect = rng.below(2);
            let (ar, ac) = coord(anchor, width);
            let mut cells = Vec::with_capacity(size);
            let mut valid = true;
            for &offset in &base {
                let (dr, dc) = transform_offset(offset, rotation, reflect);
                let row = ar + dr;
                let col = ac + dc;
                if !in_bounds(row, col, width, height) {
                    valid = false;
                    break;
                }
                cells.push(index_of(row, col, width));
            }
            if !valid {
                continue;
            }
            if !cells_free(grid, &cells) {
                continue;
            }
            if !spacing_ok(&cells, &formations, width, spacing) {
                continue;
            }
            for &cell in &cells {
                grid[cell as usize] = Some(Tile::Ruby);
            }
            placed = Some(cells);
            break;
        }
        let cells = placed.ok_or(GenerationError::PlacementFailed {
            stage: "ruby_pocket",
        })?;
        formations.push(cells);
    }

    // One free orthogonal Basalt cell adjacent to each pocket when available.
    for pocket in &formations {
        let mut candidates = Vec::new();
        for index in 0..total {
            if grid[index].is_some() {
                continue;
            }
            let cell = index as u16;
            if pocket
                .iter()
                .any(|&pocket_cell| manhattan(cell, pocket_cell, width) == 1)
            {
                candidates.push(cell);
            }
        }
        if !candidates.is_empty() {
            let pick = rng.below(candidates.len() as u32) as usize;
            grid[candidates[pick] as usize] = Some(Tile::Basalt);
        }
    }
    Ok(formations)
}

fn place_emerald(
    rng: &mut Xorshift32,
    grid: &mut [Option<Tile>],
    options: &GeneratorOptions,
) -> Result<Vec<Vec<u16>>, GenerationError> {
    let width = options.width as usize;
    let height = options.height as usize;
    let total = width * height;
    let spacing = options.formation_spacing as usize;
    let count = options.formation_count as usize;
    let line_len = options.formation_size as usize;
    let mut formations: Vec<Vec<u16>> = Vec::with_capacity(count);
    let mut crystals: Vec<u16> = Vec::with_capacity(count);

    for _ in 0..count {
        let mut placed = None;
        for _ in 0..MAX_FORMATION_ATTEMPTS {
            let anchor = rng.below(total as u32) as u16;
            let dir_index = rng.below(4) as usize;
            if grid[anchor as usize].is_some() {
                continue;
            }
            if crystals
                .iter()
                .any(|&old| manhattan(anchor, old, width) < spacing)
            {
                continue;
            }
            let (dr, dc) = DIRS[dir_index];
            let (mut row, mut col) = coord(anchor, width);
            let mut cells = Vec::with_capacity(1 + line_len);
            cells.push(anchor);
            let mut valid = true;
            for _ in 0..line_len {
                row += dr;
                col += dc;
                if !in_bounds(row, col, width, height) {
                    valid = false;
                    break;
                }
                let cell = index_of(row, col, width);
                if grid[cell as usize].is_some() {
                    valid = false;
                    break;
                }
                cells.push(cell);
            }
            if !valid {
                continue;
            }
            grid[anchor as usize] = Some(Tile::Emerald);
            for &cell in &cells[1..] {
                grid[cell as usize] = Some(Tile::Stone);
            }
            crystals.push(anchor);
            placed = Some(cells);
            break;
        }
        let cells = placed.ok_or(GenerationError::PlacementFailed {
            stage: "emerald_crystal",
        })?;
        formations.push(cells);
    }
    Ok(formations)
}

fn formation_proximity_list(
    grid: &[Option<Tile>],
    formation_cells: &[u16],
    width: usize,
) -> Vec<u16> {
    let mut candidates = Vec::new();
    for (index, cell) in grid.iter().enumerate() {
        if cell.is_some() {
            continue;
        }
        let index = index as u16;
        if formation_cells
            .iter()
            .any(|&formation_cell| chebyshev_le_one(index, formation_cell, width))
        {
            candidates.push(index);
        }
    }
    candidates
}

fn place_bedrock(
    rng: &mut Xorshift32,
    grid: &mut [Option<Tile>],
    region: Region,
    options: &GeneratorOptions,
    formations: &[Vec<u16>],
) -> Result<(), GenerationError> {
    let width = options.width as usize;
    let height = options.height as usize;
    let total = width * height;
    let blocks = options.bedrock.blocks as usize;
    if blocks == 0 {
        return Ok(());
    }

    let formation_cells: Vec<u16> = formations.iter().flatten().copied().collect();
    for _ in 0..blocks {
        if matches!(region, Region::Sapphire) {
            let mut placed = false;
            for _ in 0..MAX_BEDROCK_ATTEMPTS {
                let index = rng.below(total as u32) as usize;
                if grid[index].is_none() {
                    grid[index] = Some(Tile::Bedrock);
                    placed = true;
                    break;
                }
            }
            if !placed {
                if let Some(index) = grid.iter().position(|cell| cell.is_none()) {
                    grid[index] = Some(Tile::Bedrock);
                } else {
                    return Err(GenerationError::PlacementFailed { stage: "bedrock" });
                }
            }
        } else {
            let candidates = formation_proximity_list(grid, &formation_cells, width);
            let pick = if !candidates.is_empty() {
                candidates[rng.below(candidates.len() as u32) as usize]
            } else {
                let free: Vec<u16> = grid
                    .iter()
                    .enumerate()
                    .filter_map(|(index, cell)| {
                        if cell.is_none() {
                            Some(index as u16)
                        } else {
                            None
                        }
                    })
                    .collect();
                if free.is_empty() {
                    return Err(GenerationError::PlacementFailed { stage: "bedrock" });
                }
                free[rng.below(free.len() as u32) as usize]
            };
            grid[pick as usize] = Some(Tile::Bedrock);
        }
    }
    Ok(())
}

fn fill_remaining(rng: &mut Xorshift32, grid: &mut [Option<Tile>], options: &GeneratorOptions) {
    let weights = options.rock_weights;
    let total_weight = (weights.dirt as u64 + weights.stone as u64 + weights.basalt as u64) as u32;
    let dirt = weights.dirt as u64;
    let stone = weights.stone as u64;
    for cell in grid.iter_mut() {
        if cell.is_some() {
            continue;
        }
        let roll = rng.below(total_weight) as u64;
        let tile = if roll < dirt {
            Tile::Dirt
        } else if roll < dirt + stone {
            Tile::Stone
        } else {
            Tile::Basalt
        };
        *cell = Some(tile);
    }
}

fn finish_board(
    grid: &[Option<Tile>],
    width: usize,
    height: usize,
    start: u16,
    exit: u16,
) -> Result<Board, GenerationError> {
    let mut tiles = Vec::with_capacity(grid.len());
    for cell in grid {
        let Some(tile) = cell else {
            return Err(GenerationError::PlacementFailed {
                stage: "final_validation",
            });
        };
        tiles.push(*tile);
    }
    if tiles.len() != width * height {
        return Err(GenerationError::PlacementFailed {
            stage: "final_validation",
        });
    }
    let start_count = tiles.iter().filter(|&&t| t == Tile::Start).count();
    let exit_count = tiles.iter().filter(|&&t| t == Tile::Exit).count();
    let crystal_count = tiles.iter().filter(|t| t.is_crystal()).count();
    if start_count != 1 || exit_count != 1 || crystal_count == 0 {
        return Err(GenerationError::PlacementFailed {
            stage: "final_validation",
        });
    }
    Ok(Board {
        width: width as u16,
        height: height as u16,
        tiles,
        start,
        exit,
    })
}

/// Generate one candidate for the identity `(campaign_seed, region, slot,
/// attempt)`. Stateless across calls: the same arguments and options always
/// return the same [`Board`] or the same [`GenerationError`]. Failed attempts
/// do not perturb other attempts or slots.
pub fn generate_candidate(
    campaign_seed: u32,
    region: Region,
    slot: u32,
    attempt: u32,
    options: &GeneratorOptions,
) -> Result<Board, GenerationError> {
    validate_options(region, options)?;
    let width = options.width as usize;
    let height = options.height as usize;
    let total = width * height;
    let mut grid: Vec<Option<Tile>> = vec![None; total];
    let mut rng = Xorshift32::new(mix_seed(campaign_seed, region, slot, attempt));

    let (start, exit) = reserve_start_exit(&mut rng, &mut grid, width, height)?;
    let formations = match region {
        Region::Sapphire => place_sapphire(&mut rng, &mut grid, options)?,
        Region::Ruby => place_ruby(&mut rng, &mut grid, options)?,
        Region::Emerald => place_emerald(&mut rng, &mut grid, options)?,
    };
    place_bedrock(&mut rng, &mut grid, region, options, &formations)?;
    fill_remaining(&mut rng, &mut grid, options);
    finish_board(&grid, width, height, start, exit)
}

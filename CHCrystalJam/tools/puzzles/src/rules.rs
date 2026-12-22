//! Pure, deterministic rules for Coreward excavation puzzles.
//!
//! A board has 1..=255 rows and columns with at most 900 cells. Positions are
//! row-major `u16` indices. Cleared cells are tracked in a fifteen-word
//! [`Mask`] whose bits at or above index 900 are always zero.

use std::collections::VecDeque;
use std::fmt;

pub const MAX_WIDTH: u16 = 255;
pub const MAX_HEIGHT: u16 = 255;
pub const MAX_CELLS: u16 = 900;
pub const MASK_WORDS: usize = 15;
/// Highest energy budget accepted by the shared search/analysis APIs.
pub const MAX_ENERGY: u16 = 254;

/// Tile symbols in table-code order. Codes match the packed record format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Tile {
    Start = 0,
    Exit = 1,
    Dirt = 2,
    Stone = 3,
    Basalt = 4,
    Bedrock = 5,
    Sapphire = 6,
    Ruby = 7,
    Emerald = 8,
    Amethyst = 9,
    Tunnel = 10,
    Topaz = 11,
    Quartz = 12,
    Aquamarine = 13,
}

impl Tile {
    pub fn from_symbol(symbol: char) -> Option<Tile> {
        match symbol {
            '@' => Some(Tile::Start),
            '>' => Some(Tile::Exit),
            'd' => Some(Tile::Dirt),
            'o' => Some(Tile::Stone),
            '+' => Some(Tile::Basalt),
            '#' => Some(Tile::Bedrock),
            's' => Some(Tile::Sapphire),
            'r' => Some(Tile::Ruby),
            'g' => Some(Tile::Emerald),
            'a' => Some(Tile::Amethyst),
            '.' => Some(Tile::Tunnel),
            't' => Some(Tile::Topaz),
            'q' => Some(Tile::Quartz),
            'w' => Some(Tile::Aquamarine),
            _ => None,
        }
    }

    pub fn symbol(self) -> char {
        match self {
            Tile::Start => '@',
            Tile::Exit => '>',
            Tile::Dirt => 'd',
            Tile::Stone => 'o',
            Tile::Basalt => '+',
            Tile::Bedrock => '#',
            Tile::Sapphire => 's',
            Tile::Ruby => 'r',
            Tile::Emerald => 'g',
            Tile::Amethyst => 'a',
            Tile::Tunnel => '.',
            Tile::Topaz => 't',
            Tile::Quartz => 'q',
            Tile::Aquamarine => 'w',
        }
    }

    pub fn code(self) -> u8 {
        self as u8
    }

    pub fn try_from_code(code: u8) -> Option<Tile> {
        match code {
            0 => Some(Tile::Start),
            1 => Some(Tile::Exit),
            2 => Some(Tile::Dirt),
            3 => Some(Tile::Stone),
            4 => Some(Tile::Basalt),
            5 => Some(Tile::Bedrock),
            6 => Some(Tile::Sapphire),
            7 => Some(Tile::Ruby),
            8 => Some(Tile::Emerald),
            _ => None,
        }
    }

    /// Drilling cost in energy. Bedrock is indestructible and has no cost.
    pub fn cost(self) -> Option<u16> {
        match self {
            Tile::Start | Tile::Exit | Tile::Tunnel => Some(0),
            Tile::Dirt => Some(1),
            Tile::Stone => Some(2),
            Tile::Basalt => Some(3),
            Tile::Bedrock => None,
            Tile::Sapphire | Tile::Ruby | Tile::Emerald | Tile::Amethyst => Some(1),
            Tile::Topaz | Tile::Quartz | Tile::Aquamarine => Some(2),
        }
    }

    pub fn is_crystal(self) -> bool {
        matches!(
            self,
            Tile::Sapphire
                | Tile::Ruby
                | Tile::Emerald
                | Tile::Amethyst
                | Tile::Topaz
                | Tile::Quartz
                | Tile::Aquamarine
        )
    }
}

/// Cardinal strike directions. Order is fixed: U, R, D, L.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Dir {
    U,
    R,
    D,
    L,
}

impl Dir {
    pub const ALL: [Dir; 4] = [Dir::U, Dir::R, Dir::D, Dir::L];

    pub fn from_route_char(ch: char) -> Option<Dir> {
        match ch {
            'U' => Some(Dir::U),
            'R' => Some(Dir::R),
            'D' => Some(Dir::D),
            'L' => Some(Dir::L),
            _ => None,
        }
    }

    pub fn route_char(self) -> char {
        match self {
            Dir::U => 'U',
            Dir::R => 'R',
            Dir::D => 'D',
            Dir::L => 'L',
        }
    }

    /// Step one cell on a row-major board of `width` x `height` cells.
    /// Never wraps across a row boundary. Returns `None` outside bounds.
    pub fn step(self, pos: u16, width: u16, height: u16) -> Option<u16> {
        let w = width as usize;
        let h = height as usize;
        let p = pos as usize;
        if w == 0 || h == 0 || p >= w * h {
            return None;
        }
        let row = p / w;
        let col = p % w;
        let (nr, nc) = match self {
            Dir::U => {
                if row == 0 {
                    return None;
                }
                (row - 1, col)
            }
            Dir::R => {
                if col + 1 >= w {
                    return None;
                }
                (row, col + 1)
            }
            Dir::D => {
                if row + 1 >= h {
                    return None;
                }
                (row + 1, col)
            }
            Dir::L => {
                if col == 0 {
                    return None;
                }
                (row, col - 1)
            }
        };
        Some((nr * w + nc) as u16)
    }
}

/// Eight-way pulse/ray direction. Compass order is fixed:
/// up, north-east, right, south-east, down, south-west, left, north-west.
/// One step is 45 degrees clockwise. Stepping clips at board edges and never
/// wraps across rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PulseDir {
    Up,
    Ne,
    Right,
    Se,
    Down,
    Sw,
    Left,
    Nw,
}

impl PulseDir {
    pub const ALL: [PulseDir; 8] = [
        PulseDir::Up,
        PulseDir::Ne,
        PulseDir::Right,
        PulseDir::Se,
        PulseDir::Down,
        PulseDir::Sw,
        PulseDir::Left,
        PulseDir::Nw,
    ];

    pub fn from_dir(dir: Dir) -> PulseDir {
        match dir {
            Dir::U => PulseDir::Up,
            Dir::R => PulseDir::Right,
            Dir::D => PulseDir::Down,
            Dir::L => PulseDir::Left,
        }
    }

    /// Rotate by `steps` 45-degree compass steps; positive is clockwise.
    pub fn rotate(self, steps: i32) -> PulseDir {
        let index = (self as i32 + steps).rem_euclid(8) as usize;
        PulseDir::ALL[index]
    }

    /// Step one cell on a row-major board of `width` x `height` cells.
    /// Returns `None` outside bounds. Never wraps across a row boundary.
    pub fn step(self, pos: u16, width: u16, height: u16) -> Option<u16> {
        let w = width as usize;
        let h = height as usize;
        let p = pos as usize;
        if w == 0 || h == 0 || p >= w * h {
            return None;
        }
        let row = (p / w) as isize;
        let col = (p % w) as isize;
        let (dr, dc): (isize, isize) = match self {
            PulseDir::Up => (-1, 0),
            PulseDir::Ne => (-1, 1),
            PulseDir::Right => (0, 1),
            PulseDir::Se => (1, 1),
            PulseDir::Down => (1, 0),
            PulseDir::Sw => (1, -1),
            PulseDir::Left => (0, -1),
            PulseDir::Nw => (-1, -1),
        };
        let nr = row + dr;
        let nc = col + dc;
        let (h_i, w_i) = (h as isize, w as isize);
        if nr < 0 || nr >= h_i || nc < 0 || nc >= w_i {
            return None;
        }
        Some((nr as usize * w + nc as usize) as u16)
    }
}

impl From<Dir> for PulseDir {
    fn from(dir: Dir) -> PulseDir {
        PulseDir::from_dir(dir)
    }
}

/// A set of up to 900 cell indices, stored in fifteen 64-bit words.
/// Unused high bits (900..960) are always zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Mask {
    words: [u64; MASK_WORDS],
}

impl Mask {
    pub const fn new() -> Mask {
        Mask {
            words: [0; MASK_WORDS],
        }
    }

    /// Build a mask from raw words, clearing unused bits at and above
    /// `MAX_CELLS` so the invariant is preserved.
    pub fn from_words(mut words: [u64; MASK_WORDS]) -> Mask {
        const FULL_WORDS: usize = MAX_CELLS as usize / 64;
        const LAST_BITS: u32 = MAX_CELLS as u32 % 64;
        if LAST_BITS == 0 {
            for word in words.iter_mut().skip(FULL_WORDS) {
                *word = 0;
            }
        } else {
            words[FULL_WORDS] &= (1u64 << LAST_BITS) - 1;
            for word in words.iter_mut().skip(FULL_WORDS + 1) {
                *word = 0;
            }
        }
        Mask { words }
    }

    pub fn from_indices(indices: &[u16]) -> Mask {
        let mut mask = Mask::new();
        for &index in indices {
            mask.set(index);
        }
        mask
    }

    fn word_bit(index: u16) -> (usize, u32) {
        assert!(
            index < MAX_CELLS,
            "mask index {index} is outside 0..{}",
            MAX_CELLS
        );
        let index = index as usize;
        (index / 64, (index % 64) as u32)
    }

    pub fn get(&self, index: u16) -> bool {
        let (word, bit) = Self::word_bit(index);
        (self.words[word] >> bit) & 1 != 0
    }

    pub fn set(&mut self, index: u16) {
        let (word, bit) = Self::word_bit(index);
        self.words[word] |= 1u64 << bit;
    }

    pub fn union(&mut self, other: &Mask) {
        for (dst, src) in self.words.iter_mut().zip(other.words.iter()) {
            *dst |= *src;
        }
    }

    pub fn popcount(&self) -> u32 {
        self.words.iter().map(|word| word.count_ones()).sum()
    }

    /// Number of set bits in `self` that are not set in `other`.
    pub fn difference_popcount(&self, other: &Mask) -> u32 {
        self.words
            .iter()
            .zip(other.words.iter())
            .map(|(a, b)| (a & !b).count_ones())
            .sum()
    }

    /// True when every bit set in `self` is also set in `other`.
    pub fn is_subset_of(&self, other: &Mask) -> bool {
        self.words
            .iter()
            .zip(other.words.iter())
            .all(|(a, b)| a & !b == 0)
    }

    pub fn is_empty(&self) -> bool {
        self.words.iter().all(|&word| word == 0)
    }

    /// Sorted list of set indices, low to high.
    pub fn bits(&self) -> Vec<u16> {
        let mut out = Vec::with_capacity(self.popcount() as usize);
        for (word_index, &word) in self.words.iter().enumerate() {
            let mut remaining = word;
            while remaining != 0 {
                let bit = remaining.trailing_zeros() as usize;
                let index = word_index * 64 + bit;
                if index < MAX_CELLS as usize {
                    out.push(index as u16);
                }
                remaining &= remaining - 1;
            }
        }
        out
    }

    /// Lowest set index, or `None` for an empty mask.
    pub fn first_bit(&self) -> Option<u16> {
        for (word_index, &word) in self.words.iter().enumerate() {
            if word != 0 {
                let bit = word.trailing_zeros() as usize;
                let index = word_index * 64 + bit;
                if index < MAX_CELLS as usize {
                    return Some(index as u16);
                }
            }
        }
        None
    }

    pub fn words(&self) -> &[u64; MASK_WORDS] {
        &self.words
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoardError {
    Empty,
    EmptyRow {
        line: usize,
    },
    TooManyRows {
        height: usize,
    },
    HeightOutOfRange {
        height: usize,
    },
    WidthOutOfRange {
        width: usize,
    },
    AreaOutOfRange {
        width: usize,
        height: usize,
    },
    UnequalRowLength {
        line: usize,
        expected: usize,
        found: usize,
    },
    InvalidSymbol {
        symbol: char,
        line: usize,
        col: usize,
    },
    MissingStart,
    DuplicateStart {
        line: usize,
        col: usize,
    },
    MissingExit,
    DuplicateExit {
        line: usize,
        col: usize,
    },
    NoCrystal,
}

impl fmt::Display for BoardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BoardError::Empty => write!(f, "board is empty"),
            BoardError::EmptyRow { line } => write!(f, "empty row at line {line}"),
            BoardError::TooManyRows { height } => {
                write!(f, "board has too many rows: {height}")
            }
            BoardError::HeightOutOfRange { height } => {
                write!(f, "height {height} is outside 1..={MAX_HEIGHT}")
            }
            BoardError::WidthOutOfRange { width } => {
                write!(f, "width {width} is outside 1..={MAX_WIDTH}")
            }
            BoardError::AreaOutOfRange { width, height } => write!(
                f,
                "board area {width}x{height} exceeds the {MAX_CELLS}-cell limit"
            ),
            BoardError::UnequalRowLength {
                line,
                expected,
                found,
            } => write!(
                f,
                "row length mismatch at line {line}: expected {expected}, found {found}"
            ),
            BoardError::InvalidSymbol { symbol, line, col } => {
                write!(f, "invalid symbol {symbol:?} at line {line}, col {col}")
            }
            BoardError::MissingStart => write!(f, "board has no start '@'"),
            BoardError::DuplicateStart { line, col } => {
                write!(f, "duplicate start '@' at line {line}, col {col}")
            }
            BoardError::MissingExit => write!(f, "board has no exit '>'"),
            BoardError::DuplicateExit { line, col } => {
                write!(f, "duplicate exit '>' at line {line}, col {col}")
            }
            BoardError::NoCrystal => {
                write!(f, "board has no crystal (s, r, g, a, t, q or w)")
            }
        }
    }
}

impl std::error::Error for BoardError {}

/// Parsed immutable board. `tiles` is row-major with `width * height` cells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    pub width: u16,
    pub height: u16,
    pub tiles: Vec<Tile>,
    pub start: u16,
    pub exit: u16,
}

impl Board {
    pub fn parse(text: &str) -> Result<Board, BoardError> {
        let lines: Vec<&str> = text
            .lines()
            .map(|line| line.strip_suffix('\r').unwrap_or(line))
            .collect();
        if lines.is_empty() {
            return Err(BoardError::Empty);
        }
        let height = lines.len();
        if height > MAX_HEIGHT as usize {
            return Err(BoardError::HeightOutOfRange { height });
        }
        if lines[0].is_empty() {
            return Err(BoardError::EmptyRow { line: 1 });
        }
        let width = lines[0].chars().count();
        if width == 0 || width > MAX_WIDTH as usize {
            return Err(BoardError::WidthOutOfRange { width });
        }
        if (width as u64) * (height as u64) > MAX_CELLS as u64 {
            return Err(BoardError::AreaOutOfRange { width, height });
        }
        for (row_index, line) in lines.iter().enumerate() {
            let line_no = row_index + 1;
            if line.is_empty() {
                return Err(BoardError::EmptyRow { line: line_no });
            }
            let found = line.chars().count();
            if found != width {
                return Err(BoardError::UnequalRowLength {
                    line: line_no,
                    expected: width,
                    found,
                });
            }
        }

        let mut tiles = Vec::with_capacity(width * height);
        let mut start = None;
        let mut exit = None;
        let mut crystal_count = 0usize;
        for (row_index, line) in lines.iter().enumerate() {
            let line_no = row_index + 1;
            for (col_index, symbol) in line.chars().enumerate() {
                let col_no = col_index + 1;
                let tile = Tile::from_symbol(symbol).ok_or(BoardError::InvalidSymbol {
                    symbol,
                    line: line_no,
                    col: col_no,
                })?;
                let index = (row_index * width + col_index) as u16;
                match tile {
                    Tile::Start => {
                        if start.is_some() {
                            return Err(BoardError::DuplicateStart {
                                line: line_no,
                                col: col_no,
                            });
                        }
                        start = Some(index);
                    }
                    Tile::Exit => {
                        if exit.is_some() {
                            return Err(BoardError::DuplicateExit {
                                line: line_no,
                                col: col_no,
                            });
                        }
                        exit = Some(index);
                    }
                    _ => {}
                }
                if tile.is_crystal() {
                    crystal_count += 1;
                }
                tiles.push(tile);
            }
        }
        let start = start.ok_or(BoardError::MissingStart)?;
        let exit = exit.ok_or(BoardError::MissingExit)?;
        if crystal_count == 0 {
            return Err(BoardError::NoCrystal);
        }
        Ok(Board {
            width: width as u16,
            height: height as u16,
            tiles,
            start,
            exit,
        })
    }

    pub fn rows(&self) -> Vec<String> {
        let width = self.width as usize;
        let mut rows = Vec::with_capacity(self.height as usize);
        for row in 0..self.height as usize {
            let start = row * width;
            let line: String = self.tiles[start..start + width]
                .iter()
                .map(|tile| tile.symbol())
                .collect();
            rows.push(line);
        }
        rows
    }

    pub fn tile(&self, index: u16) -> Option<Tile> {
        self.tiles.get(index as usize).copied()
    }

    pub fn neighbors(&self, index: u16, dir: Dir) -> Option<u16> {
        if (index as usize) >= self.tiles.len() {
            return None;
        }
        dir.step(index, self.width, self.height)
    }

    pub fn crystal_count(&self) -> u32 {
        self.tiles.iter().filter(|tile| tile.is_crystal()).count() as u32
    }

    pub fn initial_state(&self, energy: u16) -> State {
        State::initial(self, energy)
    }
}

/// Mutable puzzle position: rig cell, cleared cells and energy remaining.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub pos: u16,
    pub cleared: Mask,
    pub energy: u16,
}

impl State {
    pub fn initial(board: &Board, energy: u16) -> State {
        State {
            pos: board.start,
            cleared: Mask::new(),
            energy,
        }
    }

    /// Start, exit and tunnels are always open. Bedrock is never open. Other
    /// cells are open only once cleared.
    pub fn is_open(&self, board: &Board, index: u16) -> bool {
        match board.tile(index) {
            Some(Tile::Start) | Some(Tile::Exit) | Some(Tile::Tunnel) => true,
            Some(Tile::Bedrock) | None => false,
            Some(_) => self.cleared.get(index),
        }
    }

    pub fn remaining_crystals(&self, board: &Board) -> u32 {
        board
            .tiles
            .iter()
            .enumerate()
            .filter(|(index, tile)| tile.is_crystal() && !self.cleared.get(*index as u16))
            .count() as u32
    }

    pub fn is_won(&self, board: &Board) -> bool {
        self.pos == board.exit && self.remaining_crystals(board) == 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RulesError {
    OutOfBounds,
    Bedrock,
    AlreadyOpen,
    Blocked,
    Unaffordable { cost: u16, energy: u16 },
    InvalidRouteChar { index: usize, ch: char },
    EnergyOutOfRange { energy: u16 },
}

impl fmt::Display for RulesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RulesError::OutOfBounds => write!(f, "target is out of bounds"),
            RulesError::Bedrock => write!(f, "target is indestructible bedrock"),
            RulesError::AlreadyOpen => write!(f, "target cell is already open"),
            RulesError::Blocked => write!(f, "walk target is blocked"),
            RulesError::Unaffordable { cost, energy } => {
                write!(f, "cut costs {cost} energy but only {energy} remains")
            }
            RulesError::InvalidRouteChar { index, ch } => {
                write!(f, "invalid route character {ch:?} at index {index}")
            }
            RulesError::EnergyOutOfRange { energy } => {
                write!(f, "energy budget {energy} is outside 1..={MAX_ENERGY}")
            }
        }
    }
}

impl std::error::Error for RulesError {}

/// Validate a shared search/analysis energy budget: 1..=254 inclusive.
/// Replay and [`State`] remain permissive for internal zero-energy walks and
/// unlimited-budget replay.
pub fn validate_energy(energy: u16) -> Result<(), RulesError> {
    if (1..=MAX_ENERGY).contains(&energy) {
        Ok(())
    } else {
        Err(RulesError::EnergyOutOfRange { energy })
    }
}

/// Result of previewing one paid strike.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preview {
    pub origin: u16,
    pub dir: Dir,
    pub cost: u16,
    pub affected: Mask,
    pub hit_count: u32,
    /// Maximum crystal-trigger generation: 0 when no reaction propagated
    /// (including a non-crystal or effect-disabled origin), 1 for one effect
    /// wave, 2 when a crystal hit in wave one triggers another effect, etc.
    pub cascade_depth: u32,
}

/// Result of a successful paid strike. `reaction_size` is the number of
/// newly cleared cells (origin plus every reaction cell).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrikeOutcome {
    pub state: State,
    pub paid: bool,
    pub cost: u16,
    pub cleared_new: Mask,
    pub reaction_size: u32,
}

#[derive(Clone, Copy)]
struct Pulse {
    cell: u16,
    dir: PulseDir,
    generation: u32,
}

/// Queue one still-closed destructible cell hit by a pulse. Returns true when
/// this is the first hit, which fixes the cell's incoming direction and
/// generation. Start, exit, tunnel, bedrock and already-open cells are not
/// destructible targets.
#[allow(clippy::too_many_arguments)]
fn enqueue_hit(
    board: &Board,
    state: &State,
    cell: u16,
    dir: PulseDir,
    generation: u32,
    affected: &mut Mask,
    queue: &mut VecDeque<Pulse>,
    max_generation: &mut u32,
) -> bool {
    let Some(tile) = board.tile(cell) else {
        return false;
    };
    if matches!(
        tile,
        Tile::Start | Tile::Exit | Tile::Tunnel | Tile::Bedrock
    ) {
        return false;
    }
    if state.is_open(board, cell) || affected.get(cell) {
        return false;
    }
    affected.set(cell);
    *max_generation = (*max_generation).max(generation);
    queue.push_back(Pulse {
        cell,
        dir,
        generation,
    });
    true
}

/// Outgoing rays for one hit crystal, in browser emission order.
/// Returns the fixed array plus the active prefix length.
fn emit_rays(tile: Tile, dir: PulseDir) -> ([PulseDir; 4], usize) {
    match tile {
        Tile::Emerald => ([dir, dir, dir, dir], 1),
        Tile::Amethyst => ([dir.rotate(2), dir, dir, dir], 1),
        Tile::Topaz => ([dir, dir.rotate(-1), dir.rotate(1), dir], 3),
        Tile::Quartz => ([PulseDir::Ne, PulseDir::Se, PulseDir::Sw, PulseDir::Nw], 4),
        Tile::Aquamarine => ([dir.rotate(-2), dir.rotate(2), dir, dir], 2),
        _ => ([dir, dir, dir, dir], 0),
    }
}

/// Compute every cell cleared by one paid strike plus its cascade generation
/// depth. Pulses form a FIFO queue: each cell triggers at most once, in the
/// direction of the first pulse to reach it. Generation zero is the paid
/// origin; cells enqueued by an effect have generation one higher, and
/// `cascade_depth` is the largest generation newly hit by a crystal effect.
fn compute_affected_layered(
    board: &Board,
    state: &State,
    origin: u16,
    dir: Dir,
    disabled: Option<Tile>,
) -> (Mask, u32) {
    let mut affected = Mask::new();
    let mut queue = VecDeque::new();
    let mut max_generation = 0u32;
    enqueue_hit(
        board,
        state,
        origin,
        PulseDir::from_dir(dir),
        0,
        &mut affected,
        &mut queue,
        &mut max_generation,
    );

    while let Some(Pulse {
        cell,
        dir,
        generation,
    }) = queue.pop_front()
    {
        let Some(tile) = board.tile(cell) else {
            continue;
        };
        if disabled == Some(tile) && tile.is_crystal() {
            // A disabled featured crystal is ordinary material: it is hit
            // and stops rays, but its own effect does not fire.
            continue;
        }
        let next_generation = generation + 1;
        match tile {
            Tile::Sapphire => {
                // Group BFS uses U,D,L,R; propagation uses U,R,D,L.
                let mut seen = Mask::new();
                seen.set(cell);
                let mut group = VecDeque::from([cell]);
                while let Some(current) = group.pop_front() {
                    enqueue_hit(
                        board,
                        state,
                        current,
                        dir,
                        next_generation,
                        &mut affected,
                        &mut queue,
                        &mut max_generation,
                    );
                    for step_dir in [Dir::U, Dir::D, Dir::L, Dir::R] {
                        if let Some(neighbor) = board.neighbors(current, step_dir) {
                            if board.tile(neighbor) == Some(Tile::Sapphire)
                                && !state.is_open(board, neighbor)
                                && !seen.get(neighbor)
                            {
                                seen.set(neighbor);
                                group.push_back(neighbor);
                            }
                        }
                    }
                }
                for step_dir in Dir::ALL {
                    if let Some(neighbor) = board.neighbors(cell, step_dir) {
                        if board.tile(neighbor).is_some_and(Tile::is_crystal)
                            && !state.is_open(board, neighbor)
                        {
                            enqueue_hit(
                                board,
                                state,
                                neighbor,
                                dir,
                                next_generation,
                                &mut affected,
                                &mut queue,
                                &mut max_generation,
                            );
                        }
                    }
                }
            }
            Tile::Ruby => {
                let width = board.width as i32;
                let height = board.height as i32;
                let row = (cell / board.width) as i32;
                let col = (cell % board.width) as i32;
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let nr = row + dy;
                        let nc = col + dx;
                        if nr >= 0 && nr < height && nc >= 0 && nc < width {
                            let neighbor = (nr as u16) * board.width + nc as u16;
                            enqueue_hit(
                                board,
                                state,
                                neighbor,
                                dir,
                                next_generation,
                                &mut affected,
                                &mut queue,
                                &mut max_generation,
                            );
                        }
                    }
                }
            }
            Tile::Emerald | Tile::Amethyst | Tile::Topaz | Tile::Quartz | Tile::Aquamarine => {
                let (rays, count) = emit_rays(tile, dir);
                for &ray in &rays[..count] {
                    let mut current = cell;
                    while let Some(neighbor) = ray.step(current, board.width, board.height) {
                        let Some(neighbor_tile) = board.tile(neighbor) else {
                            break;
                        };
                        if neighbor_tile == Tile::Bedrock {
                            break;
                        }
                        enqueue_hit(
                            board,
                            state,
                            neighbor,
                            ray,
                            next_generation,
                            &mut affected,
                            &mut queue,
                            &mut max_generation,
                        );
                        if matches!(neighbor_tile, Tile::Amethyst | Tile::Aquamarine)
                            && !state.is_open(board, neighbor)
                        {
                            break;
                        }
                        current = neighbor;
                    }
                }
            }
            _ => {}
        }
    }
    (affected, max_generation)
}

/// Preview the paid strike aimed in `dir` from `state.pos` with an optional
/// featured crystal type disabled. A disabled crystal costs one energy and is
/// cleared like normal material, but its reaction does not trigger.
pub fn preview_strike_with_disabled(
    board: &Board,
    state: &State,
    dir: Dir,
    disabled: Option<Tile>,
) -> Result<Preview, RulesError> {
    let origin = board
        .neighbors(state.pos, dir)
        .ok_or(RulesError::OutOfBounds)?;
    let tile = board.tile(origin).ok_or(RulesError::OutOfBounds)?;
    if tile == Tile::Bedrock {
        return Err(RulesError::Bedrock);
    }
    if state.is_open(board, origin) {
        return Err(RulesError::AlreadyOpen);
    }
    let cost = tile.cost().ok_or(RulesError::Bedrock)?;
    let (affected, cascade_depth) = compute_affected_layered(board, state, origin, dir, disabled);
    Ok(Preview {
        origin,
        dir,
        cost,
        affected,
        hit_count: affected.popcount(),
        cascade_depth,
    })
}

/// Preview the paid strike aimed in `dir` from `state.pos`.
pub fn preview_strike(board: &Board, state: &State, dir: Dir) -> Result<Preview, RulesError> {
    preview_strike_with_disabled(board, state, dir, None)
}

/// Apply a strike atomically, optionally disabling one featured crystal type.
/// Rejected strikes leave `state` untouched.
pub fn apply_strike_with_disabled(
    board: &Board,
    state: &State,
    dir: Dir,
    disabled: Option<Tile>,
) -> Result<StrikeOutcome, RulesError> {
    let preview = preview_strike_with_disabled(board, state, dir, disabled)?;
    if state.energy < preview.cost {
        return Err(RulesError::Unaffordable {
            cost: preview.cost,
            energy: state.energy,
        });
    }
    let mut cleared = state.cleared;
    cleared.union(&preview.affected);
    let new_state = State {
        pos: preview.origin,
        cleared,
        energy: state.energy - preview.cost,
    };
    Ok(StrikeOutcome {
        state: new_state,
        paid: true,
        cost: preview.cost,
        cleared_new: preview.affected,
        reaction_size: preview.hit_count,
    })
}

/// Apply a strike atomically. Rejected strikes leave `state` untouched.
pub fn apply_strike(board: &Board, state: &State, dir: Dir) -> Result<StrikeOutcome, RulesError> {
    apply_strike_with_disabled(board, state, dir, None)
}

/// Walk one cell for free if the neighbor is in bounds and open.
pub fn walk_step(board: &Board, state: &State, dir: Dir) -> Result<State, RulesError> {
    let neighbor = board
        .neighbors(state.pos, dir)
        .ok_or(RulesError::OutOfBounds)?;
    match board.tile(neighbor) {
        Some(Tile::Bedrock) => Err(RulesError::Bedrock),
        _ if state.is_open(board, neighbor) => Ok(State {
            pos: neighbor,
            ..*state
        }),
        _ => Err(RulesError::Blocked),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraceAction {
    Walk,
    Cut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TraceStep {
    /// Zero-based position in the route.
    pub step: usize,
    pub letter: char,
    pub action: TraceAction,
    pub from: u16,
    pub to: u16,
    pub cost: u16,
    pub energy_before: u16,
    pub energy_after: u16,
    pub cleared_new: Mask,
    /// Crystal trigger generations for a cut (0 for ordinary cuts or walking).
    pub cascade_depth: u32,
    /// True when a free walk enters a cell already traversed earlier in the
    /// same replay, including the start cell.
    pub revisited: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replay {
    pub state: State,
    pub spent: u16,
    pub paid_cuts: u32,
    pub free_steps: u32,
    pub changed: Mask,
    pub won: bool,
    pub trace: Vec<TraceStep>,
    /// Number of free walk steps that revisited a previously traversed cell.
    pub revisit_steps: u32,
    /// Maximum cascade depth across paid cuts in this replay.
    pub max_cascade_depth: u32,
}

/// Replay a route of uppercase U/R/D/L letters from a fresh initial state.
/// Open neighbors are free walks; closed material/crystal cells are aimed and
/// cut; bedrock and out-of-bounds neighbors are errors.
pub fn replay_route(
    board: &Board,
    budget: u16,
    route: &str,
    trace: bool,
) -> Result<Replay, RulesError> {
    let mut state = State::initial(board, budget);
    let mut spent = 0u16;
    let mut paid_cuts = 0u32;
    let mut free_steps = 0u32;
    let mut revisit_steps = 0u32;
    let mut max_cascade_depth = 0u32;
    let mut visited = Mask::new();
    visited.set(state.pos);
    let mut steps = Vec::new();

    for (index, letter) in route.chars().enumerate() {
        let dir = Dir::from_route_char(letter)
            .ok_or(RulesError::InvalidRouteChar { index, ch: letter })?;
        let neighbor = board
            .neighbors(state.pos, dir)
            .ok_or(RulesError::OutOfBounds)?;
        let tile = board.tile(neighbor).ok_or(RulesError::OutOfBounds)?;
        if state.is_open(board, neighbor) {
            let before = state;
            let next = walk_step(board, &state, dir)?;
            let revisited = visited.get(neighbor);
            if revisited {
                revisit_steps += 1;
            }
            visited.set(neighbor);
            state = next;
            free_steps += 1;
            if trace {
                steps.push(TraceStep {
                    step: index,
                    letter,
                    action: TraceAction::Walk,
                    from: before.pos,
                    to: state.pos,
                    cost: 0,
                    energy_before: before.energy,
                    energy_after: state.energy,
                    cleared_new: Mask::new(),
                    cascade_depth: 0,
                    revisited,
                });
            }
        } else if tile == Tile::Bedrock {
            return Err(RulesError::Bedrock);
        } else {
            let before = state;
            let preview = preview_strike(board, &state, dir)?;
            let outcome = apply_strike(board, &state, dir)?;
            state = outcome.state;
            spent += outcome.cost;
            paid_cuts += 1;
            max_cascade_depth = max_cascade_depth.max(preview.cascade_depth);
            let revisited = visited.get(preview.origin);
            if revisited {
                revisit_steps += 1;
            }
            visited.set(preview.origin);
            if trace {
                steps.push(TraceStep {
                    step: index,
                    letter,
                    action: TraceAction::Cut,
                    from: before.pos,
                    to: preview.origin,
                    cost: outcome.cost,
                    energy_before: before.energy,
                    energy_after: state.energy,
                    cleared_new: outcome.cleared_new,
                    cascade_depth: preview.cascade_depth,
                    revisited,
                });
            }
        }
    }

    Ok(Replay {
        state,
        spent,
        paid_cuts,
        free_steps,
        changed: state.cleared,
        won: state.is_won(board),
        trace: steps,
        revisit_steps,
        max_cascade_depth,
    })
}

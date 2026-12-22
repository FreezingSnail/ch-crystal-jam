//! Deterministic bonus chamber generator on the shared conductive engine.
//!
//! A bonus board is a single-cell-wide bedrock corridor that runs along the
//! top row from start to the last column and then down the last column to the
//! exit. Every intermediate corridor cell is an always-open tunnel except for
//! a deterministic set of paid cuts. The last intermediate cell before the
//! exit is always a crystal; the other cuts are dirt (1), stone (2) or basalt
//! (3), chosen so that their costs sum exactly to the requested budget.
//! Deterministic single-cell dead-end tunnel alcoves beside straight open
//! corridor runs add chamber pockets without creating a bypass around cuts.
//!
//! There is no second rule or solver implementation here: construction uses
//! [`Board::parse`], replay uses [`replay_route`], and the proof uses
//! [`solve_board_with_limit`]. An attempt is publishable only when:
//!
//! 1. the planned corridor route wins and spends exactly the budget;
//! 2. the shared solver returns `Solved` with `min_energy == budget`; and
//! 3. replaying the solver's route at `min_energy` wins and spends `min_energy`.
//!
//! A capped search, a cheaper bypass, an over-budget route or a malformed
//! board is never published.

use std::fmt;
use std::fmt::Write as _;

use crate::generator::{Xorshift32, RULES_VERSION};
use crate::rules::{replay_route, validate_energy, Board, Tile, MAX_CELLS, MAX_HEIGHT, MAX_WIDTH};
use crate::search::{solve_board_with_limit, SolveStatus, SOLVER_VERSION};

/// Recipe identity written into every candidate's provenance.
pub const BONUS_RECIPE: &str = "bonus-chambers";
/// Version of the bonus construction recipe.
pub const BONUS_RECIPE_VERSION: u32 = 1;
/// Default attempt count for CLI bonus generation.
pub const DEFAULT_BONUS_ATTEMPTS: usize = 16;

const BONUS_MIX_SEED: u32 = 0x9E37_79B9;
const BONUS_MIX_WIDTH: u32 = 0x85EB_CA6B;
const BONUS_MIX_HEIGHT: u32 = 0xC2B2_AE35;
const BONUS_MIX_BUDGET: u32 = 0x27D4_EB2F;
const BONUS_MIX_ATTEMPT: u32 = 0x1656_67B1;
const BONUS_MIX_FINISH: u32 = 0x7FEB_352D;

/// Cleanly reported bonus option or generation error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BonusError {
    pub message: String,
}

impl BonusError {
    fn new(message: impl Into<String>) -> BonusError {
        BonusError {
            message: message.into(),
        }
    }
}

impl fmt::Display for BonusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for BonusError {}

/// Stable proof status labels shared by attempts, the JSON proof object and
/// deterministic CLI output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProofStatus {
    /// The shared solver proved a winning route spending at most the budget
    /// (the generator additionally requires an exact-budget tight proof).
    ProvenWin,
    /// The shared solver proved no win within the budget (over budget or
    /// unreachable/structurally impossible).
    NoWinWithinBudget,
    /// The shared solver reached its state cap before proving an answer.
    ResourceExhausted,
    /// Invalid options, board text, dimensions or an internal recipe failure.
    Malformed,
}

impl ProofStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            ProofStatus::ProvenWin => "proven_win",
            ProofStatus::NoWinWithinBudget => "no_win_within_budget",
            ProofStatus::ResourceExhausted => "resource_exhausted",
            ProofStatus::Malformed => "malformed",
        }
    }
}

/// Options for the bonus chamber generator and CLI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BonusOptions {
    pub width: u16,
    pub height: u16,
    pub budget: u16,
    pub seed: u32,
    pub attempts: usize,
    pub search_cap: usize,
}

impl BonusOptions {
    /// Validate axes, area, shared energy budget and positive caps.
    pub fn validate(&self) -> Result<(), BonusError> {
        if self.width == 0 || self.width > MAX_WIDTH {
            return Err(BonusError::new(format!(
                "width {} is outside 1..={MAX_WIDTH}",
                self.width
            )));
        }
        if self.height == 0 || self.height > MAX_HEIGHT {
            return Err(BonusError::new(format!(
                "height {} is outside 1..={MAX_HEIGHT}",
                self.height
            )));
        }
        if u32::from(self.width) * u32::from(self.height) > u32::from(MAX_CELLS) {
            return Err(BonusError::new(format!(
                "board area {}x{} exceeds {MAX_CELLS} cells",
                self.width, self.height
            )));
        }
        validate_energy(self.budget).map_err(|err| BonusError::new(err.to_string()))?;
        if self.attempts == 0 {
            return Err(BonusError::new("attempts must be at least 1"));
        }
        if self.search_cap == 0 {
            return Err(BonusError::new("search_cap must be at least 1"));
        }
        Ok(())
    }
}

/// Solver proof evidence for one candidate or failed attempt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proof {
    pub status: ProofStatus,
    pub min: Option<u16>,
    pub spent: Option<u16>,
    pub budget: u16,
    pub states: usize,
    pub expansions: usize,
    pub search_cap: usize,
    pub capped: bool,
}

impl Proof {
    fn malformed(budget: u16, search_cap: usize) -> Proof {
        Proof {
            status: ProofStatus::Malformed,
            min: None,
            spent: None,
            budget,
            states: 0,
            expansions: 0,
            search_cap,
            capped: false,
        }
    }

    fn no_win(budget: u16, search_cap: usize, states: usize, expansions: usize) -> Proof {
        Proof {
            status: ProofStatus::NoWinWithinBudget,
            min: None,
            spent: None,
            budget,
            states,
            expansions,
            search_cap,
            capped: false,
        }
    }

    fn exhausted(budget: u16, search_cap: usize, states: usize, expansions: usize) -> Proof {
        Proof {
            status: ProofStatus::ResourceExhausted,
            min: None,
            spent: None,
            budget,
            states,
            expansions,
            search_cap,
            capped: true,
        }
    }
}

/// Provenance block stored in candidate JSON.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provenance {
    pub generator: String,
    pub recipe_version: u32,
    pub solver_version: u32,
    pub rules_version: u32,
    pub width: u16,
    pub height: u16,
    pub budget: u16,
}

/// Candidate analysis metrics. All values are recomputed from the shared rules
/// replay and the shared solver result; no timings or host paths appear.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateAnalysis {
    pub minimum_energy: u16,
    pub route_spent: u16,
    pub paid_cuts: u32,
    pub free_steps: u32,
    pub changed_cells: u32,
    pub search_states: usize,
    pub search_expansions: usize,
}

/// Reviewable, data-only bonus candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BonusCandidate {
    pub name: String,
    pub rows: Vec<String>,
    pub route: String,
    pub limit: u16,
    pub conductive: bool,
    pub seed: u32,
    /// One-based attempt evidence used consistently in JSON, filename and CLI.
    pub attempt: u32,
    pub provenance: Provenance,
    pub analysis: CandidateAnalysis,
    pub proof: Proof,
}

fn push_json_string(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

impl BonusCandidate {
    /// Deterministic dependency-free JSON with fixed key order and newlines.
    /// The same candidate always produces byte-identical text.
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        out.push_str("{\n  \"name\": ");
        push_json_string(&mut out, &self.name);
        out.push_str(",\n  \"rows\": [\n");
        for (index, row) in self.rows.iter().enumerate() {
            out.push_str("    ");
            push_json_string(&mut out, row);
            if index + 1 < self.rows.len() {
                out.push(',');
            }
            out.push('\n');
        }
        out.push_str("  ],\n  \"route\": ");
        push_json_string(&mut out, &self.route);
        let _ = writeln!(out, ",\n  \"limit\": {},", self.limit);
        let _ = writeln!(
            out,
            "  \"conductive\": {},\n  \"seed\": {},\n  \"attempt\": {},",
            if self.conductive { "true" } else { "false" },
            self.seed,
            self.attempt
        );
        out.push_str("  \"provenance\": {\n");
        out.push_str("    \"generator\": ");
        push_json_string(&mut out, &self.provenance.generator);
        let _ = writeln!(out, ",");
        let _ = writeln!(
            out,
            "    \"recipe_version\": {},",
            self.provenance.recipe_version
        );
        let _ = writeln!(
            out,
            "    \"solver_version\": {},",
            self.provenance.solver_version
        );
        let _ = writeln!(
            out,
            "    \"rules_version\": {},",
            self.provenance.rules_version
        );
        let _ = writeln!(out, "    \"width\": {},", self.provenance.width);
        let _ = writeln!(out, "    \"height\": {},", self.provenance.height);
        let _ = writeln!(out, "    \"budget\": {}", self.provenance.budget);
        out.push_str("  },\n  \"analysis\": {\n");
        let _ = writeln!(
            out,
            "    \"minimum_energy\": {},",
            self.analysis.minimum_energy
        );
        let _ = writeln!(out, "    \"route_spent\": {},", self.analysis.route_spent);
        let _ = writeln!(out, "    \"paid_cuts\": {},", self.analysis.paid_cuts);
        let _ = writeln!(out, "    \"free_steps\": {},", self.analysis.free_steps);
        let _ = writeln!(
            out,
            "    \"changed_cells\": {},",
            self.analysis.changed_cells
        );
        let _ = writeln!(
            out,
            "    \"search_states\": {},",
            self.analysis.search_states
        );
        let _ = writeln!(
            out,
            "    \"search_expansions\": {}",
            self.analysis.search_expansions
        );
        out.push_str("  },\n  \"proof\": {\n");
        out.push_str("    \"status\": ");
        push_json_string(&mut out, self.proof.status.as_str());
        out.push_str(",\n");
        let _ = write_optional_u16(&mut out, "min", self.proof.min);
        let _ = write_optional_u16(&mut out, "spent", self.proof.spent);
        let _ = writeln!(out, "    \"budget\": {},", self.proof.budget);
        let _ = writeln!(out, "    \"states\": {},", self.proof.states);
        let _ = writeln!(out, "    \"expansions\": {},", self.proof.expansions);
        let _ = writeln!(out, "    \"search_cap\": {},", self.proof.search_cap);
        let _ = writeln!(
            out,
            "    \"capped\": {}",
            if self.proof.capped { "true" } else { "false" }
        );
        out.push_str("  }\n}\n");
        out
    }
}

fn write_optional_u16(out: &mut String, key: &str, value: Option<u16>) -> fmt::Result {
    match value {
        Some(v) => writeln!(out, "    \"{key}\": {v},"),
        None => writeln!(out, "    \"{key}\": null,"),
    }
}

/// Outcome of one zero-based attempt (reported with one-based evidence).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttemptOutcome {
    /// One-based attempt number.
    pub attempt: u32,
    pub proof: Proof,
    pub candidate: Option<BonusCandidate>,
}

/// Saturating audit counters. Counters never wrap: on overflow they stay at
/// `usize::MAX` and set the matching `*_saturated` flag. Capped searches are
/// identified by `rejected_resource_exhausted` and `capped_searches`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BonusCounters {
    pub attempts_used: usize,
    pub rejected_no_win: usize,
    pub rejected_resource_exhausted: usize,
    pub rejected_malformed: usize,
    pub total_states: usize,
    pub total_expansions: usize,
    pub capped_searches: usize,
    pub attempts_saturated: bool,
    pub rejections_saturated: bool,
    pub states_saturated: bool,
    pub expansions_saturated: bool,
    pub capped_saturated: bool,
}

fn sat_add(slot: &mut usize, value: usize, saturated: &mut bool) {
    match slot.checked_add(value) {
        Some(sum) => *slot = sum,
        None => {
            *slot = usize::MAX;
            *saturated = true;
        }
    }
}

impl BonusCounters {
    pub fn add_attempt(&mut self) {
        self.add_attempts(1);
    }

    pub fn add_attempts(&mut self, count: usize) {
        sat_add(&mut self.attempts_used, count, &mut self.attempts_saturated);
    }

    pub fn add_states(&mut self, count: usize) {
        sat_add(&mut self.total_states, count, &mut self.states_saturated);
    }

    pub fn add_expansions(&mut self, count: usize) {
        sat_add(
            &mut self.total_expansions,
            count,
            &mut self.expansions_saturated,
        );
    }

    pub fn add_capped_search(&mut self) {
        sat_add(&mut self.capped_searches, 1, &mut self.capped_saturated);
    }

    pub fn add_rejection(&mut self, status: ProofStatus) {
        match status {
            ProofStatus::NoWinWithinBudget => {
                sat_add(&mut self.rejected_no_win, 1, &mut self.rejections_saturated)
            }
            ProofStatus::ResourceExhausted => sat_add(
                &mut self.rejected_resource_exhausted,
                1,
                &mut self.rejections_saturated,
            ),
            ProofStatus::Malformed => sat_add(
                &mut self.rejected_malformed,
                1,
                &mut self.rejections_saturated,
            ),
            ProofStatus::ProvenWin => {}
        }
    }
}

/// Result of searching up to `attempts` attempts. `candidate` is `Some` only
/// on a `proven_win` attempt; failed attempts remain auditable in `attempts`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BonusReport {
    pub options: BonusOptions,
    pub candidate: Option<BonusCandidate>,
    pub attempts: Vec<AttemptOutcome>,
    pub counters: BonusCounters,
}

/// Evaluate an already parsed board on the shared solver for a budget and cap.
/// This is the same proof check the generator uses: a winning route is proven
/// only when the solver returns a route that replays at its minimum spend.
pub fn evaluate_board(board: &Board, budget: u16, search_cap: usize) -> Proof {
    if validate_energy(budget).is_err() || search_cap == 0 {
        return Proof::malformed(budget, search_cap);
    }
    let solve = solve_board_with_limit(board, search_cap);
    match &solve.status {
        SolveStatus::Limit { .. } => {
            Proof::exhausted(budget, search_cap, solve.insertions, solve.expansions)
        }
        SolveStatus::Impossible => {
            Proof::no_win(budget, search_cap, solve.insertions, solve.expansions)
        }
        SolveStatus::Solved { min_energy, route } => {
            let replay = replay_route(board, *min_energy, route, false);
            match replay {
                Ok(done) if done.won && done.spent == *min_energy => {
                    if *min_energy > budget {
                        Proof {
                            status: ProofStatus::NoWinWithinBudget,
                            min: Some(*min_energy),
                            spent: None,
                            budget,
                            states: solve.insertions,
                            expansions: solve.expansions,
                            search_cap,
                            capped: false,
                        }
                    } else {
                        Proof {
                            status: ProofStatus::ProvenWin,
                            min: Some(*min_energy),
                            spent: Some(done.spent),
                            budget,
                            states: solve.insertions,
                            expansions: solve.expansions,
                            search_cap,
                            capped: false,
                        }
                    }
                }
                _ => Proof {
                    status: ProofStatus::Malformed,
                    min: Some(*min_energy),
                    spent: None,
                    budget,
                    states: solve.insertions,
                    expansions: solve.expansions,
                    search_cap,
                    capped: false,
                },
            }
        }
    }
}

/// Evaluate board rows with validation first. Invalid shapes, symbols or
/// options yield an explicit `malformed` proof instead of a panic.
pub fn evaluate_rows(rows: &[String], budget: u16, search_cap: usize) -> Proof {
    if validate_energy(budget).is_err() || search_cap == 0 || rows.is_empty() {
        return Proof::malformed(budget, search_cap);
    }
    let width = rows[0].chars().count();
    if width == 0
        || rows.len() > MAX_HEIGHT as usize
        || width > MAX_WIDTH as usize
        || width * rows.len() > MAX_CELLS as usize
        || rows.iter().any(|row| row.chars().count() != width)
    {
        return Proof::malformed(budget, search_cap);
    }
    let board = match Board::parse(&rows.join("\n")) {
        Ok(board) => board,
        Err(_) => return Proof::malformed(budget, search_cap),
    };
    evaluate_board(&board, budget, search_cap)
}

fn mix_bonus_seed(seed: u32, width: u16, height: u16, budget: u16, attempt: u32) -> u32 {
    let mut x = seed;
    x ^= BONUS_RECIPE_VERSION;
    x = x.wrapping_mul(BONUS_MIX_SEED);
    x ^= u32::from(width);
    x = x.wrapping_mul(BONUS_MIX_WIDTH);
    x ^= u32::from(height);
    x = x.wrapping_mul(BONUS_MIX_HEIGHT);
    x ^= u32::from(budget);
    x = x.wrapping_mul(BONUS_MIX_BUDGET);
    x ^= attempt.wrapping_add(1);
    x = x.wrapping_mul(BONUS_MIX_ATTEMPT);
    x ^= x >> 16;
    x = x.wrapping_mul(BONUS_MIX_FINISH);
    x ^= x >> 15;
    x
}

fn path_cell(path_index: usize, width: usize) -> (usize, usize) {
    if path_index < width {
        (0, path_index)
    } else {
        (path_index - (width - 1), width - 1)
    }
}

fn malformed_proof(options: &BonusOptions, min: Option<u16>, spent: Option<u16>) -> Proof {
    let mut proof = Proof::malformed(options.budget, options.search_cap);
    proof.min = min;
    proof.spent = spent;
    proof
}

fn attempt_outcome(options: &BonusOptions, attempt_index: u32) -> AttemptOutcome {
    let attempt = attempt_index.saturating_add(1);
    let width = options.width as usize;
    let height = options.height as usize;
    let budget = options.budget as usize;

    // The L-shaped corridor has width + height - 1 cells including start and
    // exit, so width + height - 3 intermediate cells can host cuts. One must be
    // the crystal (cost 1); every additional cell costs at most 3.
    let path_cells = match width.checked_add(height).and_then(|n| n.checked_sub(1)) {
        Some(n) => n,
        None => {
            return AttemptOutcome {
                attempt,
                proof: malformed_proof(options, None, None),
                candidate: None,
            }
        }
    };
    if path_cells < 3 {
        return AttemptOutcome {
            attempt,
            proof: Proof::no_win(options.budget, options.search_cap, 0, 0),
            candidate: None,
        };
    }
    let intermediates = path_cells - 2;
    let max_budget = 1 + 3 * (intermediates - 1);
    if budget > max_budget {
        return AttemptOutcome {
            attempt,
            proof: Proof::no_win(options.budget, options.search_cap, 0, 0),
            candidate: None,
        };
    }

    let mut rng = Xorshift32::new(mix_bonus_seed(
        options.seed,
        options.width,
        options.height,
        options.budget,
        attempt_index,
    ));
    let crystals = [Tile::Sapphire, Tile::Ruby, Tile::Emerald, Tile::Amethyst];
    let crystal = crystals[rng.below(crystals.len() as u32) as usize];

    let mut cuts: Vec<(usize, Tile)> = Vec::new();
    let target = budget - 1;
    if target > 0 {
        let available = intermediates - 1;
        let k_min = (target + 2) / 3;
        let k_max = target.min(available);
        if k_min > k_max {
            return AttemptOutcome {
                attempt,
                proof: Proof::no_win(options.budget, options.search_cap, 0, 0),
                candidate: None,
            };
        }
        let k = k_min + rng.below((k_max - k_min + 1) as u32) as usize;
        let mut positions: Vec<usize> = (1..=available).collect();
        for i in 0..k {
            let span = (positions.len() - i) as u32;
            let j = i + rng.below(span) as usize;
            positions.swap(i, j);
        }
        let mut remaining = target - k;
        for &position in &positions[..k] {
            let extra = remaining.min(2);
            remaining -= extra;
            let tile = match 1 + extra {
                1 => Tile::Dirt,
                2 => Tile::Stone,
                _ => Tile::Basalt,
            };
            cuts.push((position, tile));
        }
    }

    let mut tiles = vec![Tile::Bedrock; width * height];
    let index_of = |path_index: usize| -> usize {
        let (row, col) = path_cell(path_index, width);
        row * width + col
    };
    let start = index_of(0);
    let exit_index = path_cells - 1;
    let exit = index_of(exit_index);
    tiles[start] = Tile::Start;
    tiles[exit] = Tile::Exit;
    for path_index in 1..=intermediates {
        tiles[index_of(path_index)] = Tile::Tunnel;
    }
    for &(position, tile) in &cuts {
        tiles[index_of(position)] = tile;
    }
    // The last intermediate cell before the exit is always the crystal.
    tiles[index_of(intermediates)] = crystal;

    // Carve small dead-end chamber pockets beside straight open corridor
    // cells. A pocket cell is adjacent only to its open parent corridor cell
    // and bedrock; it can never connect two sides of a paid cut.
    let mut on_path = vec![false; width * height];
    for path_index in 0..path_cells {
        on_path[index_of(path_index)] = true;
    }
    for path_index in 1..intermediates {
        let parent = index_of(path_index);
        if tiles[parent] != Tile::Tunnel || rng.below(3) != 0 {
            continue;
        }
        let (row, col) = path_cell(path_index, width);
        let candidate = if path_index < width {
            // Horizontal run on the top row: pocket one cell below.
            if height < 2 {
                None
            } else {
                Some((row + 1, col))
            }
        } else {
            // Vertical run on the last column: pocket one cell left.
            if width < 2 || row == 0 {
                None
            } else {
                Some((row, col - 1))
            }
        };
        let Some((nr, nc)) = candidate else {
            continue;
        };
        if nr >= height || nc >= width {
            continue;
        }
        let cell = nr * width + nc;
        if tiles[cell] != Tile::Bedrock || on_path[cell] {
            continue;
        }
        let mut isolated = true;
        for (dr, dc) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
            let ar = nr as i32 + dr;
            let ac = nc as i32 + dc;
            if ar < 0 || ac < 0 || ar >= height as i32 || ac >= width as i32 {
                continue;
            }
            let neighbor = ar as usize * width + ac as usize;
            if neighbor != parent && (tiles[neighbor] != Tile::Bedrock || on_path[neighbor]) {
                isolated = false;
                break;
            }
        }
        if isolated {
            tiles[cell] = Tile::Tunnel;
        }
    }

    let rows: Vec<String> = tiles
        .chunks(width)
        .map(|row| row.iter().map(|tile| tile.symbol()).collect::<String>())
        .collect();
    let board = match Board::parse(&rows.join("\n")) {
        Ok(board) => board,
        Err(_) => {
            return AttemptOutcome {
                attempt,
                proof: malformed_proof(options, None, None),
                candidate: None,
            }
        }
    };
    if board.width != options.width
        || board.height != options.height
        || rows.len() != height
        || rows.iter().any(|row| row.chars().count() != width)
    {
        return AttemptOutcome {
            attempt,
            proof: malformed_proof(options, None, None),
            candidate: None,
        };
    }

    let mut planned = String::new();
    planned.push_str(&"R".repeat(width - 1));
    planned.push_str(&"D".repeat(height - 1));
    match replay_route(&board, options.budget, &planned, false) {
        Ok(replay) if !replay.won => {
            let mut proof = Proof::no_win(options.budget, options.search_cap, 0, 0);
            proof.spent = Some(replay.spent);
            return AttemptOutcome {
                attempt,
                proof,
                candidate: None,
            };
        }
        Ok(replay) if replay.spent != options.budget => {
            return AttemptOutcome {
                attempt,
                proof: malformed_proof(options, None, Some(replay.spent)),
                candidate: None,
            };
        }
        Ok(_) => {}
        Err(_) => {
            return AttemptOutcome {
                attempt,
                proof: malformed_proof(options, None, None),
                candidate: None,
            }
        }
    }

    let solve = solve_board_with_limit(&board, options.search_cap);
    let proof = match &solve.status {
        SolveStatus::Limit { .. } => Proof::exhausted(
            options.budget,
            options.search_cap,
            solve.insertions,
            solve.expansions,
        ),
        SolveStatus::Impossible => Proof::no_win(
            options.budget,
            options.search_cap,
            solve.insertions,
            solve.expansions,
        ),
        SolveStatus::Solved { min_energy, route } => {
            if *min_energy > options.budget {
                Proof {
                    status: ProofStatus::NoWinWithinBudget,
                    min: Some(*min_energy),
                    spent: None,
                    budget: options.budget,
                    states: solve.insertions,
                    expansions: solve.expansions,
                    search_cap: options.search_cap,
                    capped: false,
                }
            } else {
                let replay = replay_route(&board, *min_energy, route, false);
                match replay {
                    Ok(done) if done.won && done.spent == *min_energy => {
                        if *min_energy != options.budget {
                            // Cheaper than the planned tight budget is an
                            // unexpected bypass and is never published.
                            Proof {
                                status: ProofStatus::Malformed,
                                min: Some(*min_energy),
                                spent: Some(done.spent),
                                budget: options.budget,
                                states: solve.insertions,
                                expansions: solve.expansions,
                                search_cap: options.search_cap,
                                capped: false,
                            }
                        } else {
                            let proof = Proof {
                                status: ProofStatus::ProvenWin,
                                min: Some(*min_energy),
                                spent: Some(done.spent),
                                budget: options.budget,
                                states: solve.insertions,
                                expansions: solve.expansions,
                                search_cap: options.search_cap,
                                capped: false,
                            };
                            let candidate = BonusCandidate {
                                name: format!(
                                    "Bonus Chamber {}x{} Seed {} Attempt {}",
                                    options.width, options.height, options.seed, attempt
                                ),
                                rows: rows.clone(),
                                route: route.clone(),
                                limit: options.budget,
                                conductive: true,
                                seed: options.seed,
                                attempt,
                                provenance: Provenance {
                                    generator: BONUS_RECIPE.to_string(),
                                    recipe_version: BONUS_RECIPE_VERSION,
                                    solver_version: SOLVER_VERSION,
                                    rules_version: RULES_VERSION,
                                    width: options.width,
                                    height: options.height,
                                    budget: options.budget,
                                },
                                analysis: CandidateAnalysis {
                                    minimum_energy: *min_energy,
                                    route_spent: done.spent,
                                    paid_cuts: done.paid_cuts,
                                    free_steps: done.free_steps,
                                    changed_cells: done.changed.popcount(),
                                    search_states: solve.insertions,
                                    search_expansions: solve.expansions,
                                },
                                proof: proof.clone(),
                            };
                            return AttemptOutcome {
                                attempt,
                                proof,
                                candidate: Some(candidate),
                            };
                        }
                    }
                    _ => Proof {
                        status: ProofStatus::Malformed,
                        min: Some(*min_energy),
                        spent: None,
                        budget: options.budget,
                        states: solve.insertions,
                        expansions: solve.expansions,
                        search_cap: options.search_cap,
                        capped: false,
                    },
                }
            }
        }
    };
    AttemptOutcome {
        attempt,
        proof,
        candidate: None,
    }
}

/// Build one zero-based attempt. Options are validated first; invalid options
/// return `Err` (malformed input is also represented as a `malformed` proof by
/// [`evaluate_rows`] and [`evaluate_board`]).
pub fn generate_attempt(
    options: &BonusOptions,
    attempt_index: u32,
) -> Result<AttemptOutcome, BonusError> {
    options.validate()?;
    Ok(attempt_outcome(options, attempt_index))
}

/// Search attempts `0..attempts` in order and return the first proven,
/// tight-budget candidate. All executed attempts and saturating counters are
/// retained in the report, including capped searches.
pub fn generate_bonus(options: &BonusOptions) -> Result<BonusReport, BonusError> {
    options.validate()?;
    let mut counters = BonusCounters::default();
    let mut attempts = Vec::new();
    let mut candidate = None;
    for attempt_index in 0..options.attempts {
        let index = u32::try_from(attempt_index).unwrap_or(u32::MAX);
        let outcome = attempt_outcome(options, index);
        counters.add_attempt();
        counters.add_states(outcome.proof.states);
        counters.add_expansions(outcome.proof.expansions);
        if outcome.proof.capped {
            counters.add_capped_search();
        }
        if outcome.proof.status != ProofStatus::ProvenWin {
            counters.add_rejection(outcome.proof.status);
        }
        let found = outcome.candidate.is_some();
        attempts.push(outcome);
        if found {
            candidate = attempts.last().and_then(|o| o.candidate.clone());
            break;
        }
    }
    Ok(BonusReport {
        options: options.clone(),
        candidate,
        attempts,
        counters,
    })
}

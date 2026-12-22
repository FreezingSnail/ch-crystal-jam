//! Single production conductive search engine.
//!
//! This module replaces the old A*/uniform-cost solver and the separate expert
//! plan counter. Every reaction footprint comes from the shared browser-
//! compatible [`preview_strike_with_disabled`] rules, so the search, the
//! device and the browser all agree on first-incoming-direction propagation.
//!
//! ## Conductive min-energy solver
//!
//! A search state is the canonical cleared [`Mask`]. Because walking inside
//! the start's open component is free, all cells in that component are
//! interchangeable firing positions and the future cost depends only on the
//! cleared mask. Every paid cut clears at least one new cell, so masks strictly
//! grow and a memoized exhaustive depth-first search is acyclic.
//!
//! [`remaining_energy_lower_bound`] is admissible for branch-and-bound pruning.
//! Each bound is proved in code comments; overlapping estimates combine by
//! maximum. Children are ordered deterministically by
//! `cut.cost + child_lower_bound` and then by original enumeration order, and
//! ties keep the earlier candidate (strict improvement only). Skipped branches
//! cannot beat the current best, so memoized values remain exact.
//!
//! ## Plan counting
//!
//! [`analyze_plans`] ports the expert plan counter verbatim in behaviour and
//! enumeration order, using the shared board/mask/preview model. It counts
//! distinct cut outcomes under an energy budget and can report both a shortest
//! witness route and a longest near-miss sequence.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

use crate::rules::{
    preview_strike_with_disabled, replay_route, validate_energy, Board, Dir, Mask, State, Tile,
    MASK_WORDS,
};

/// Default cap on accepted states for optimal search.
pub const DEFAULT_SEARCH_LIMIT: usize = 60_000;
/// Default solve-local preview cache capacity (entries).
pub const DEFAULT_PREVIEW_CACHE_CAPACITY: usize = 4_096;
/// Current solver version for new work.
pub const SOLVER_VERSION: u32 = 3;

/// Outcome of solving one board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SolveStatus {
    Solved { min_energy: u16, route: String },
    Impossible,
    Limit { limit: usize },
}

/// Solve outcome plus deterministic search counters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolveResult {
    pub status: SolveStatus,
    pub insertions: usize,
    pub expansions: usize,
    pub reinsertions: usize,
    pub bound_checks: usize,
    pub bound_pruned: usize,
    pub cache_hits: usize,
    pub cache_misses: usize,
    pub flood_fills: usize,
}

impl SolveResult {
    fn empty(status: SolveStatus) -> SolveResult {
        SolveResult {
            status,
            insertions: 0,
            expansions: 0,
            reinsertions: 0,
            bound_checks: 0,
            bound_pruned: 0,
            cache_hits: 0,
            cache_misses: 0,
            flood_fills: 0,
        }
    }
}

/// One affordable paid cut from a reachable component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CutOption {
    pub origin: u16,
    pub dir: Dir,
    pub firing_cell: u16,
    pub cost: u16,
    pub new_cleared: Mask,
    pub new_rep: u16,
    pub reaction_size: u32,
    /// Crystal trigger generations for this cut (see `Preview::cascade_depth`).
    pub cascade_depth: u32,
}

/// Admissible remaining-energy estimate for a state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LowerBound {
    /// No continuation can clear the remaining objectives even ignoring energy.
    Impossible,
    /// Every winning continuation costs at least this many further energy.
    Energy(u16),
}

/// Openness shared by every search and helper: start, exit and tunnel cells are
/// always open; bedrock and missing cells are never open; all other cells are
/// open only once cleared.
fn is_open(board: &Board, cleared: Mask, index: u16) -> bool {
    match board.tile(index) {
        Some(Tile::Start) | Some(Tile::Exit) | Some(Tile::Tunnel) => true,
        Some(Tile::Bedrock) | None => false,
        Some(_) => cleared.get(index),
    }
}

fn opposite(dir: Dir) -> Dir {
    match dir {
        Dir::U => Dir::D,
        Dir::R => Dir::L,
        Dir::D => Dir::U,
        Dir::L => Dir::R,
    }
}

/// Flood-fill open cells reachable from `from` using canonical cell order.
/// Start, exit and tunnel are open, cleared non-bedrock cells are open, closed
/// cells and bedrock are not. Returns an empty mask when `from` is not open.
pub fn reachable_mask(board: &Board, cleared: Mask, from: u16) -> Mask {
    let mut seen = Mask::new();
    if !is_open(board, cleared, from) {
        return seen;
    }
    let mut stack = vec![from];
    seen.set(from);
    while let Some(cell) = stack.pop() {
        for dir in Dir::ALL {
            if let Some(next) = board.neighbors(cell, dir) {
                if !seen.get(next) && is_open(board, cleared, next) {
                    seen.set(next);
                    stack.push(next);
                }
            }
        }
    }
    seen
}

/// Optimistic reachability: every non-bedrock cell is treated as potentially
/// open and Chebyshev neighbours are connected because a ruby blast can clear
/// a diagonal cell across a bedrock corner. Reactions never alter bedrock and
/// every movement/effect step is at most Chebyshev distance one, so cells
/// outside the start's 8-connected non-bedrock component can never be reached
/// or cleared.
pub fn optimistic_reachable_mask(board: &Board, from: u16) -> Mask {
    let mut seen = Mask::new();
    let Some(start_tile) = board.tile(from) else {
        return seen;
    };
    if start_tile == Tile::Bedrock {
        return seen;
    }
    let width = board.width as i32;
    let height = board.height as i32;
    let index_of =
        |row: i32, col: i32| -> u16 { (row as usize * width as usize + col as usize) as u16 };
    let mut stack = vec![from];
    seen.set(from);
    while let Some(cell) = stack.pop() {
        let index = cell as usize;
        let row = (index / width as usize) as i32;
        let col = (index % width as usize) as i32;
        for dr in -1..=1 {
            for dc in -1..=1 {
                if dr == 0 && dc == 0 {
                    continue;
                }
                let nr = row + dr;
                let nc = col + dc;
                if nr < 0 || nc < 0 || nr >= height || nc >= width {
                    continue;
                }
                let neighbor = index_of(nr, nc);
                if seen.get(neighbor) || board.tile(neighbor) == Some(Tile::Bedrock) {
                    continue;
                }
                seen.set(neighbor);
                stack.push(neighbor);
            }
        }
    }
    seen
}

/// Smallest cell index in the reachable component containing `pos`.
/// Returns `pos` when the component is empty.
pub fn state_rep(board: &Board, cleared: Mask, pos: u16) -> u16 {
    let reach = reachable_mask(board, cleared, pos);
    reach.first_bit().unwrap_or(pos)
}

/// Shortest free walk from `from` to `to` through open cells, using Dir order
/// U, R, D, L. Returns a U/R/D/L string, or `None` if either endpoint is not
/// open or no open path exists.
pub fn find_free_path(board: &Board, cleared: Mask, from: u16, to: u16) -> Option<String> {
    if !is_open(board, cleared, from) || !is_open(board, cleared, to) {
        return None;
    }
    if from == to {
        return Some(String::new());
    }
    let cells = board.width as usize * board.height as usize;
    let mut parent: Vec<Option<(u16, Dir)>> = vec![None; cells];
    let mut visited = vec![false; cells];
    let mut queue = VecDeque::new();
    visited[from as usize] = true;
    queue.push_back(from);
    while let Some(cell) = queue.pop_front() {
        for dir in Dir::ALL {
            let Some(next) = board.neighbors(cell, dir) else {
                continue;
            };
            let index = next as usize;
            if index < cells && !visited[index] && is_open(board, cleared, next) {
                visited[index] = true;
                parent[index] = Some((cell, dir));
                queue.push_back(next);
            }
        }
    }
    if !visited[to as usize] {
        return None;
    }
    let mut chars = Vec::new();
    let mut cursor = to;
    while cursor != from {
        let (prev, dir) = parent[cursor as usize]?;
        chars.push(dir.route_char());
        cursor = prev;
    }
    chars.reverse();
    Some(chars.into_iter().collect())
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct PreviewKey {
    cleared: [u64; MASK_WORDS],
    firing_cell: u16,
    dir: u8,
    disabled: u8,
}

/// Deterministic, bounded, solve-local preview cache and scratch context.
/// Dropping it releases all cache allocations; no state escapes a solve.
pub struct CutEnumerator {
    cached_board: Option<Board>,
    cache: HashMap<PreviewKey, crate::rules::Preview>,
    order: VecDeque<PreviewKey>,
    capacity: usize,
    preview_hits: usize,
    preview_misses: usize,
    max_cache_entries: usize,
    flood_fills: usize,
    stack: Vec<u16>,
    seeds: Vec<u16>,
}

impl Default for CutEnumerator {
    fn default() -> Self {
        CutEnumerator::new(DEFAULT_PREVIEW_CACHE_CAPACITY)
    }
}

impl CutEnumerator {
    pub fn new(capacity: usize) -> Self {
        CutEnumerator {
            cached_board: None,
            cache: HashMap::with_capacity(capacity.min(1024)),
            order: VecDeque::with_capacity(capacity.min(1024)),
            capacity,
            preview_hits: 0,
            preview_misses: 0,
            max_cache_entries: 0,
            flood_fills: 0,
            stack: Vec::with_capacity(64),
            seeds: Vec::with_capacity(16),
        }
    }

    pub fn cache_hits(&self) -> usize {
        self.preview_hits
    }

    pub fn cache_misses(&self) -> usize {
        self.preview_misses
    }

    pub fn flood_fills(&self) -> usize {
        self.flood_fills
    }

    pub fn cache_entries(&self) -> usize {
        self.cache.len()
    }

    pub fn cache_capacity(&self) -> usize {
        self.capacity
    }

    pub fn max_cache_entries(&self) -> usize {
        self.max_cache_entries
    }

    /// Conservative heap memory bound of the cached preview entries (bytes).
    pub fn cache_memory_bound_bytes(&self) -> usize {
        self.cache.len() * (std::mem::size_of::<(PreviewKey, crate::rules::Preview)>() + 16)
    }

    fn preview(
        &mut self,
        board: &Board,
        state: &State,
        dir: Dir,
        disabled: Option<Tile>,
    ) -> Option<crate::rules::Preview> {
        let key = PreviewKey {
            cleared: *state.cleared.words(),
            firing_cell: state.pos,
            dir: dir as u8,
            disabled: disabled.map(|tile| tile.code()).unwrap_or(u8::MAX),
        };
        if let Some(preview) = self.cache.get(&key) {
            self.preview_hits += 1;
            return Some(*preview);
        }
        self.preview_misses += 1;
        let preview = preview_strike_with_disabled(board, state, dir, disabled).ok()?;
        if self.capacity > 0 {
            if self.cache.len() >= self.capacity {
                if let Some(old) = self.order.pop_front() {
                    self.cache.remove(&old);
                }
            }
            self.cache.insert(key, preview);
            self.order.push_back(key);
            self.max_cache_entries = self.max_cache_entries.max(self.cache.len());
        }
        Some(preview)
    }

    /// Enumerate every affordable paid cut from the open component represented
    /// by `rep`, ordered by origin row-major then dir U, R, D, L. A bit-mask
    /// boundary limits origin inspection to cells adjacent to the reachable
    /// component; scratch buffers are reused across calls.
    pub fn enumerate(
        &mut self,
        board: &Board,
        cleared: Mask,
        rep: u16,
        energy_limit: u16,
        disabled: Option<Tile>,
    ) -> Vec<CutOption> {
        if self.capacity > 0 && self.cached_board.as_ref() != Some(board) {
            self.cache.clear();
            self.order.clear();
            self.cached_board = Some(board.clone());
        }
        let reach = reachable_mask(board, cleared, rep);
        self.flood_fills += 1;
        let mut boundary = Mask::new();
        for cell in reach.bits() {
            for dir in Dir::ALL {
                if let Some(origin) = board.neighbors(cell, dir) {
                    let Some(tile) = board.tile(origin) else {
                        continue;
                    };
                    // Start, exit and tunnel are always open; bedrock is never
                    // a strike origin. Every other closed cell is a boundary
                    // candidate.
                    if tile != Tile::Bedrock && !is_open(board, cleared, origin) {
                        boundary.set(origin);
                    }
                }
            }
        }
        let mut out = Vec::new();
        for origin in boundary.bits() {
            for dir in Dir::ALL {
                let Some(firing_cell) = board.neighbors(origin, opposite(dir)) else {
                    continue;
                };
                if !reach.get(firing_cell) {
                    continue;
                }
                let tmp = State {
                    pos: firing_cell,
                    cleared,
                    energy: u16::MAX,
                };
                let Some(preview) = self.preview(board, &tmp, dir, disabled) else {
                    continue;
                };
                if preview.cost > energy_limit {
                    continue;
                }
                let mut new_cleared = cleared;
                new_cleared.union(&preview.affected);
                let new_rep = component_after_clear(
                    board,
                    new_cleared,
                    reach,
                    &preview.affected,
                    preview.origin,
                    &mut self.stack,
                    &mut self.seeds,
                );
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
}

/// Incremental component representative after clearing `affected`: the old
/// reachable component plus any newly connected open cells via the cleared
/// cells. Avoids a full-board flood fill per candidate cut.
fn component_after_clear(
    board: &Board,
    new_cleared: Mask,
    old_reach: Mask,
    affected: &Mask,
    origin: u16,
    stack: &mut Vec<u16>,
    seeds: &mut Vec<u16>,
) -> u16 {
    let mut seen = old_reach;
    seeds.clear();
    for cell in affected.bits() {
        if cell == origin {
            if !seen.get(cell) {
                seeds.push(cell);
            }
            continue;
        }
        let mut touches = false;
        for dir in Dir::ALL {
            if let Some(neighbor) = board.neighbors(cell, dir) {
                if old_reach.get(neighbor) {
                    touches = true;
                    break;
                }
            }
        }
        if touches && !seen.get(cell) {
            seeds.push(cell);
        }
    }
    if !seen.get(origin) {
        // Origin is always adjacent to the old reachable firing cell, but keep
        // the fallback deterministic if called with unusual masks.
        seeds.push(origin);
    }
    stack.clear();
    for seed in seeds.drain(..) {
        if !seen.get(seed) {
            seen.set(seed);
            stack.push(seed);
        }
    }
    while let Some(cell) = stack.pop() {
        for dir in Dir::ALL {
            if let Some(next) = board.neighbors(cell, dir) {
                if !seen.get(next) && is_open(board, new_cleared, next) {
                    seen.set(next);
                    stack.push(next);
                }
            }
        }
    }
    seen.first_bit().unwrap_or(origin)
}

/// Enumerate cuts with an optional disabled featured crystal using a fresh
/// solve-local cache. This preserves the original public signature.
pub fn enumerate_cuts_with_disabled(
    board: &Board,
    cleared: Mask,
    rep: u16,
    energy_limit: u16,
    disabled: Option<Tile>,
) -> Vec<CutOption> {
    let mut enumerator = CutEnumerator::default();
    enumerator.enumerate(board, cleared, rep, energy_limit, disabled)
}

/// Enumerate every affordable paid cut from the open component represented by
/// `rep`, ordered by origin row-major then dir U, R, D, L. Distinct beam
/// directions aimed at the same origin are preserved.
pub fn enumerate_cuts(board: &Board, cleared: Mask, rep: u16, energy_limit: u16) -> Vec<CutOption> {
    enumerate_cuts_with_disabled(board, cleared, rep, energy_limit, None)
}

#[derive(Clone, Copy)]
struct EdgeCandidate {
    cost: u16,
    cell: u16,
}

impl PartialEq for EdgeCandidate {
    fn eq(&self, other: &Self) -> bool {
        self.cost == other.cost && self.cell == other.cell
    }
}
impl Eq for EdgeCandidate {}
impl PartialOrd for EdgeCandidate {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for EdgeCandidate {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.cost.cmp(&other.cost).then(self.cell.cmp(&other.cell))
    }
}

/// Static pure-sapphire graph topology reused across lower-bound queries on
/// one board. Weights and terminals still depend on the cleared mask.
struct SapphireTopology {
    cell_node: Vec<usize>,
    node_cells: Vec<Vec<u16>>,
    group_node: Vec<usize>,
    live_groups: Vec<usize>,
    adj: Vec<Vec<usize>>,
    exit_node: usize,
}

impl SapphireTopology {
    fn new(board: &Board) -> Option<SapphireTopology> {
        if !board
            .tiles
            .iter()
            .all(|t| !t.is_crystal() || *t == Tile::Sapphire)
        {
            return None;
        }
        let cells = board.width as usize * board.height as usize;
        let mut cell_node = vec![usize::MAX; cells];
        let mut node_cells: Vec<Vec<u16>> = Vec::new();
        let mut seen = Mask::new();
        let mut groups = Vec::<Vec<u16>>::new();
        for i in 0..cells as u16 {
            if board.tile(i) != Some(Tile::Sapphire) || seen.get(i) {
                continue;
            }
            let mut group = Vec::new();
            let mut queue = VecDeque::from([i]);
            seen.set(i);
            while let Some(at) = queue.pop_front() {
                group.push(at);
                for dir in Dir::ALL {
                    if let Some(next) = board.neighbors(at, dir) {
                        if board.tile(next) == Some(Tile::Sapphire) && !seen.get(next) {
                            seen.set(next);
                            queue.push_back(next);
                        }
                    }
                }
            }
            groups.push(group);
        }
        if groups.len() + 2 > 8 {
            return None;
        }
        let mut group_node = vec![usize::MAX; groups.len()];
        for (gi, group) in groups.iter().enumerate() {
            let node = node_cells.len();
            node_cells.push(group.clone());
            group_node[gi] = node;
            for &cell in group {
                cell_node[cell as usize] = node;
            }
        }
        for i in 0..cells as u16 {
            if board.tile(i) == Some(Tile::Sapphire) || board.tile(i) == Some(Tile::Bedrock) {
                continue;
            }
            cell_node[i as usize] = node_cells.len();
            node_cells.push(vec![i]);
        }
        let n = node_cells.len();
        let mut adj = vec![Vec::<usize>::new(); n];
        for i in 0..cells as u16 {
            let a = cell_node[i as usize];
            if a == usize::MAX {
                continue;
            }
            for dir in [Dir::R, Dir::D] {
                if let Some(j) = board.neighbors(i, dir) {
                    let b = cell_node[j as usize];
                    if b != usize::MAX && a != b {
                        adj[a].push(b);
                        adj[b].push(a);
                    }
                }
            }
        }
        for edges in &mut adj {
            edges.sort_unstable();
            edges.dedup();
        }
        let exit_node = cell_node[board.exit as usize];
        if exit_node == usize::MAX {
            return None;
        }
        let live_groups = (0..groups.len()).collect();
        Some(SapphireTopology {
            cell_node,
            node_cells,
            group_node,
            live_groups,
            adj,
            exit_node,
        })
    }
}

/// Reusable admissible lower-bound evaluator for one board. It precomputes
/// the pure-sapphire Steiner graph and reuses DP/heap scratch across states.
pub(crate) struct LowerBoundContext {
    crystals: Vec<u16>,
    steiner: Option<SapphireTopology>,
    dp: Vec<u32>,
    heap: BinaryHeap<Reverse<(u32, usize)>>,
    optimistic: HashMap<u16, Mask>,
    dist: Vec<u16>,
    dijkstra: BinaryHeap<Reverse<EdgeCandidate>>,
}

impl LowerBoundContext {
    pub(crate) fn new(board: &Board) -> LowerBoundContext {
        let crystals = board
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, tile)| tile.is_crystal())
            .map(|(index, _)| index as u16)
            .collect();
        LowerBoundContext {
            crystals,
            steiner: SapphireTopology::new(board),
            dp: Vec::new(),
            heap: BinaryHeap::new(),
            optimistic: HashMap::new(),
            dist: Vec::new(),
            dijkstra: BinaryHeap::new(),
        }
    }

    /// Fill `self.dist` with shortest closed-entry costs from `start_mask`.
    /// `allow_closed_crystals` controls whether uncleared crystal cells can be
    /// entered (used by the all-crystals-cleared exit path).
    fn fill_dist(
        &mut self,
        board: &Board,
        start_mask: Mask,
        cleared: Mask,
        allow_closed_crystals: bool,
    ) {
        let cells = board.width as usize * board.height as usize;
        self.dist.clear();
        self.dist.resize(cells, u16::MAX);
        self.dijkstra.clear();
        for cell in start_mask.bits() {
            let index = cell as usize;
            if index < cells && self.dist[index] != 0 {
                self.dist[index] = 0;
                self.dijkstra.push(Reverse(EdgeCandidate { cost: 0, cell }));
            }
        }
        while let Some(Reverse(edge)) = self.dijkstra.pop() {
            let index = edge.cell as usize;
            if edge.cost != self.dist[index] {
                continue;
            }
            for dir in Dir::ALL {
                let Some(next) = board.neighbors(edge.cell, dir) else {
                    continue;
                };
                let Some(tile) = board.tile(next) else {
                    continue;
                };
                if tile == Tile::Bedrock {
                    continue;
                }
                if !allow_closed_crystals && tile.is_crystal() && !cleared.get(next) {
                    continue;
                }
                let step_cost = if is_open(board, cleared, next) {
                    0
                } else {
                    tile.cost().unwrap_or(u16::MAX)
                };
                if step_cost == u16::MAX {
                    continue;
                }
                let candidate = edge.cost.saturating_add(step_cost);
                let next_index = next as usize;
                if candidate < self.dist[next_index] {
                    self.dist[next_index] = candidate;
                    self.dijkstra.push(Reverse(EdgeCandidate {
                        cost: candidate,
                        cell: next,
                    }));
                }
            }
        }
    }

    fn sapphire_steiner_bound(
        &mut self,
        board: &Board,
        cleared: Mask,
        actual: &Mask,
    ) -> Option<u16> {
        // Keep a mutable borrow split: copy the static topology reference out
        // by checking it exists, then work through the owned fields.
        let topology = self.steiner.as_ref()?;
        let n = topology.node_cells.len();
        let live_groups: Vec<usize> = topology
            .live_groups
            .iter()
            .copied()
            .filter(|&gi| {
                topology.node_cells[topology.group_node[gi]]
                    .iter()
                    .any(|&cell| !cleared.get(cell))
            })
            .collect();
        let k = live_groups.len() + 2;
        if k > 8 {
            return None;
        }
        let inf = u32::MAX / 4;
        let mut weight = vec![0u32; n];
        for (node, members) in topology.node_cells.iter().enumerate() {
            if board.tile(members[0]) == Some(Tile::Sapphire) {
                weight[node] = if members.iter().all(|&cell| cleared.get(cell)) {
                    0
                } else {
                    1
                };
            } else {
                let tile = board.tile(members[0])?;
                weight[node] = if is_open(board, cleared, members[0]) {
                    0
                } else {
                    tile.cost().unwrap_or(0) as u32
                };
            }
        }
        let mut terminals: Vec<Vec<usize>> = Vec::new();
        terminals.push(
            actual
                .bits()
                .into_iter()
                .filter_map(|i| {
                    let node = topology.cell_node[i as usize];
                    (node != usize::MAX).then_some(node)
                })
                .collect(),
        );
        for &gi in &live_groups {
            terminals.push(vec![topology.group_node[gi]]);
        }
        terminals.push(vec![topology.exit_node]);
        let states = 1usize << k;
        self.dp.clear();
        self.dp.resize(states * n, inf);
        for (t, nodes) in terminals.iter().enumerate() {
            let mask = 1usize << t;
            for &node in nodes {
                self.dp[mask * n + node] = weight[node];
            }
        }
        for mask in 1usize..states {
            if !mask.is_power_of_two() {
                let bit = mask & mask.wrapping_neg();
                let mut sub = (mask - 1) & mask;
                while sub != 0 {
                    if (sub & bit) != 0 {
                        let other = mask ^ sub;
                        if other != 0 {
                            let base = mask * n;
                            let a_base = sub * n;
                            let b_base = other * n;
                            for v in 0..n {
                                let value = self.dp[a_base + v]
                                    .saturating_add(self.dp[b_base + v])
                                    .saturating_sub(weight[v]);
                                if value < self.dp[base + v] {
                                    self.dp[base + v] = value;
                                }
                            }
                        }
                    }
                    sub = (sub - 1) & mask;
                }
            }
            // Multi-source shortest-path closure, charging the destination node.
            self.heap.clear();
            let base = mask * n;
            for v in 0..n {
                if self.dp[base + v] < inf {
                    self.heap.push(Reverse((self.dp[base + v], v)));
                }
            }
            while let Some(Reverse((cost, v))) = self.heap.pop() {
                if cost != self.dp[base + v] {
                    continue;
                }
                for &u in &topology.adj[v] {
                    let next = cost.saturating_add(weight[u]);
                    if next < self.dp[base + u] {
                        self.dp[base + u] = next;
                        self.heap.push(Reverse((next, u)));
                    }
                }
            }
        }
        let base = (states - 1) * n;
        self.dp[base..base + n]
            .iter()
            .copied()
            .min()
            .filter(|&v| v < inf)
            .map(|v| v.min(u16::MAX as u32) as u16)
    }

    /// Admissible remaining-energy lower bound for a state on `board`.
    pub(crate) fn bound(
        &mut self,
        board: &Board,
        cleared: Mask,
        rep: u16,
        disabled: Option<Tile>,
    ) -> LowerBound {
        let actual = reachable_mask(board, cleared, rep);
        if actual.is_empty() {
            return LowerBound::Impossible;
        }
        let cells = board.width as u16 * board.height as u16;
        let remaining_crystals: Vec<u16> = self
            .crystals
            .iter()
            .copied()
            .filter(|&index| index < cells && !cleared.get(index))
            .collect();
        let all_cleared = remaining_crystals.is_empty();

        // Goals score zero: every crystal is gone and the exit is already open in
        // the reachable component (a free walk finishes).
        if all_cleared && actual.get(board.exit) {
            return LowerBound::Energy(0);
        }

        let optimistic = if let Some(&cached) = self.optimistic.get(&rep) {
            cached
        } else {
            let computed = optimistic_reachable_mask(board, rep);
            self.optimistic.insert(rep, computed);
            computed
        };
        if !optimistic.get(board.exit) {
            return LowerBound::Impossible;
        }
        for &crystal in &remaining_crystals {
            if !optimistic.get(crystal) {
                return LowerBound::Impossible;
            }
        }

        // Cheapest legal next paid cut: origin must be a closed destructible cell
        // adjacent to the reachable component. If none exists and the state is not
        // already won, no action can change it.
        let mut first_cost: Option<u16> = None;
        for cell in actual.bits() {
            for dir in Dir::ALL {
                let Some(origin) = board.neighbors(cell, dir) else {
                    continue;
                };
                let Some(tile) = board.tile(origin) else {
                    continue;
                };
                if is_open(board, cleared, origin) {
                    continue;
                }
                let Some(cost) = tile.cost() else {
                    continue;
                };
                first_cost = Some(first_cost.map_or(cost, |best: u16| best.min(cost)));
            }
        }
        let Some(first_cost) = first_cost else {
            return LowerBound::Impossible;
        };
        let mut lower = first_cost.max(1);

        if disabled != Some(Tile::Sapphire)
            && board
                .tiles
                .iter()
                .all(|t| !t.is_crystal() || *t == Tile::Sapphire)
        {
            if let Some(steiner) = self.sapphire_steiner_bound(board, cleared, &actual) {
                lower = lower.max(steiner);
            }
        }

        // The directed connection relaxation is only proved admissible for
        // the original pulse directions. Boards with Topaz/Quartz/Aquamarine
        // use the conservative local bounds above until the relaxation models
        // all eight pulse directions. The connection module also rejects such
        // boards explicitly; an unsupported relaxation is never a proof of
        // impossibility.
        if !all_cleared
            && !board
                .tiles
                .iter()
                .any(|t| matches!(t, Tile::Topaz | Tile::Quartz | Tile::Aquamarine))
            && board
                .tiles
                .iter()
                .any(|t| matches!(t, Tile::Ruby | Tile::Emerald | Tile::Amethyst))
        {
            match crate::connection::bound(board, cleared, rep, &remaining_crystals, disabled) {
                crate::connection::ConnectionBound::Energy(cost) => lower = lower.max(cost),
                crate::connection::ConnectionBound::Impossible => return LowerBound::Impossible,
                crate::connection::ConnectionBound::Unsupported => {}
            }
        }
        if all_cleared {
            // With no crystals left no reaction can occur. Every closed cell on a
            // path to the exit must be paid for individually, so this shortest
            // path cost is exact and therefore admissible.
            self.fill_dist(board, actual, cleared, true);
            let exit_cost = self.dist[board.exit as usize];
            if exit_cost == u16::MAX {
                return LowerBound::Impossible;
            }
            return LowerBound::Energy(exit_cost.max(lower));
        }

        // Before the first crystal is cut, only non-crystal cells can be opened
        // (a reaction cannot start without a crystal origin). Compute the cheapest
        // orthogonal path through closed non-crystal cells until some remaining
        // crystal is adjacent to the reachable component, then pay one energy for
        // that first crystal. After it triggers, all other crystals are generously
        // assumed clearable remotely by the chain, which only weakens the bound.
        self.fill_dist(board, actual, cleared, false);
        let mut first_crystal_bound: Option<u16> = None;
        for &crystal in &remaining_crystals {
            let mut best_neighbor: Option<u16> = None;
            for dir in Dir::ALL {
                let Some(neighbor) = board.neighbors(crystal, dir) else {
                    continue;
                };
                let d = self.dist[neighbor as usize];
                if d == u16::MAX {
                    continue;
                }
                best_neighbor = Some(best_neighbor.map_or(d, |best| best.min(d)));
            }
            if let Some(d) = best_neighbor {
                let candidate = d.saturating_add(1);
                first_crystal_bound =
                    Some(first_crystal_bound.map_or(candidate, |best| best.min(candidate)));
            }
        }
        let Some(first_crystal_bound) = first_crystal_bound else {
            return LowerBound::Impossible;
        };
        lower = lower.max(first_crystal_bound);
        LowerBound::Energy(lower)
    }
}

/// Admissible remaining-energy lower bound for a state. Prefer a reusable
/// [`LowerBoundContext`] inside hot searches.
pub fn remaining_energy_lower_bound(
    board: &Board,
    cleared: Mask,
    rep: u16,
    disabled: Option<Tile>,
) -> LowerBound {
    let mut context = LowerBoundContext::new(board);
    context.bound(board, cleared, rep, disabled)
}

fn board_crystals(board: &Board) -> Vec<u16> {
    board
        .tiles
        .iter()
        .enumerate()
        .filter(|(_, tile)| tile.is_crystal())
        .map(|(index, _)| index as u16)
        .collect()
}

type StateKey = [u64; MASK_WORDS];

#[derive(Clone, Copy)]
enum MemoValue {
    /// Fully proved result: either an exact minimum cost plus its chosen cut,
    /// or proof that no continuation can win.
    Exact(Option<(u16, Option<CutOption>)>),
    /// Proved that the remaining cost is at least this value, but no exact
    /// result was established for the cap that discovered it.
    Lower(u16),
}

struct ConductiveSearch<'a> {
    board: &'a Board,
    disabled: Option<Tile>,
    limit: usize,
    crystals: Vec<u16>,
    memo: HashMap<StateKey, MemoValue>,
    bound_cache: HashMap<StateKey, LowerBound>,
    bounds: LowerBoundContext,
    enumerator: CutEnumerator,
    /// Representative cell of the root reachable component. Every descendant
    /// open component contains this cell, so bounds and cut enumeration use
    /// the same component as the memoized cleared mask.
    root_rep: u16,
    insertions: usize,
    expansions: usize,
    bound_checks: usize,
    bound_pruned: usize,
}

struct Candidate {
    index: usize,
    option: CutOption,
    total_lb: u32,
}

/// Exclusive root cap: every legal route on a bounded board costs less than
/// this, so a `None` at the root is a true impossibility proof.
const ROOT_CAP: u32 = u16::MAX as u32 + 1;

impl<'a> ConductiveSearch<'a> {
    fn all_crystals_cleared(&self, cleared: Mask) -> bool {
        self.crystals.iter().all(|&index| cleared.get(index))
    }

    fn lower_bound(&mut self, cleared: Mask) -> LowerBound {
        let key = *cleared.words();
        if let Some(&bound) = self.bound_cache.get(&key) {
            self.bound_checks += 1;
            return bound;
        }
        self.bound_checks += 1;
        let bound = self
            .bounds
            .bound(self.board, cleared, self.root_rep, self.disabled);
        self.bound_cache.insert(key, bound);
        bound
    }

    fn record_lower(&mut self, key: StateKey, bound: u16) {
        match self.memo.get_mut(&key) {
            Some(MemoValue::Lower(existing)) => {
                if bound > *existing {
                    *existing = bound;
                }
            }
            Some(MemoValue::Exact(_)) => {}
            None => {
                self.memo.insert(key, MemoValue::Lower(bound));
            }
        }
    }

    /// Returns the exact minimum continuation cost only when it is strictly
    /// below `cap`; otherwise proves the minimum is at least `cap` and returns
    /// `None`. `Err(())` means the state cap was reached and the whole solve
    /// must abort. Memoized exact values are independent of the caller's cap.
    fn dfs(&mut self, cleared: Mask, cap: u32) -> Result<Option<(u16, Option<CutOption>)>, ()> {
        let key = *cleared.words();
        let is_new = match self.memo.get(&key) {
            Some(MemoValue::Exact(value)) => return Ok(*value),
            Some(MemoValue::Lower(bound)) => {
                if u32::from(*bound) >= cap {
                    return Ok(None);
                }
                false
            }
            None => true,
        };
        if is_new {
            if self.insertions >= self.limit {
                return Err(());
            }
            self.insertions += 1;
        }
        self.expansions += 1;

        // Goal: every crystal cleared and the exit in the root component.
        if self.all_crystals_cleared(cleared)
            && reachable_mask(self.board, cleared, self.root_rep).get(self.board.exit)
        {
            let value = Some((0, None));
            self.memo.insert(key, MemoValue::Exact(value));
            return Ok(value);
        }

        let state_lb = match self.lower_bound(cleared) {
            LowerBound::Impossible => {
                self.memo.insert(key, MemoValue::Exact(None));
                return Ok(None);
            }
            LowerBound::Energy(cost) => cost,
        };
        if u32::from(state_lb) >= cap {
            if cap > u32::from(u16::MAX) {
                self.memo.insert(key, MemoValue::Exact(None));
            } else {
                self.record_lower(key, state_lb.max(cap as u16));
            }
            return Ok(None);
        }

        let options =
            self.enumerator
                .enumerate(self.board, cleared, self.root_rep, u16::MAX, self.disabled);
        // Use admissible child lower bounds for deterministic promising-first
        // ordering while the search is small. On long searches (large bounded
        // proofs or exhausted caps) fall back to cheap immediate-cost ordering
        // and rely on each child's own entry lower bound for pruning.
        const HEURISTIC_ORDER_STATES: usize = 6144;
        let heuristic_order = self.insertions <= HEURISTIC_ORDER_STATES;
        let mut candidates = Vec::new();
        for (index, option) in options.into_iter().enumerate() {
            let total_lb = if heuristic_order {
                let child_lb = match self.lower_bound(option.new_cleared) {
                    LowerBound::Impossible => {
                        self.bound_pruned += 1;
                        continue;
                    }
                    LowerBound::Energy(cost) => cost,
                };
                let total_lb = option.cost as u32 + child_lb as u32;
                if total_lb >= cap {
                    self.bound_pruned += 1;
                    continue;
                }
                total_lb
            } else {
                u32::from(option.cost)
            };
            candidates.push(Candidate {
                index,
                option,
                total_lb,
            });
        }
        candidates.sort_by(|a, b| {
            a.total_lb
                .cmp(&b.total_lb)
                .then_with(|| a.index.cmp(&b.index))
        });

        let mut best_cost = cap;
        let mut best_cut = None;
        for candidate in candidates {
            let cut_cost = u32::from(candidate.option.cost);
            if candidate.total_lb >= best_cost || cut_cost >= best_cost {
                self.bound_pruned += 1;
                continue;
            }
            let child_cap = best_cost - cut_cost;
            let child = self.dfs(candidate.option.new_cleared, child_cap)?;
            let Some((child_cost, _)) = child else {
                continue;
            };
            let total = cut_cost + u32::from(child_cost);
            if total < best_cost {
                best_cost = total;
                best_cut = Some(candidate.option);
            }
        }
        if best_cost < cap {
            let value = Some((best_cost as u16, best_cut));
            self.memo.insert(key, MemoValue::Exact(value));
            Ok(value)
        } else {
            if cap > u32::from(u16::MAX) {
                self.memo.insert(key, MemoValue::Exact(None));
            } else {
                self.record_lower(key, cap as u16);
            }
            Ok(None)
        }
    }
}

fn reconstruct_route(
    board: &Board,
    root_cleared: Mask,
    start_pos: u16,
    memo: &HashMap<StateKey, MemoValue>,
) -> String {
    let mut cleared = root_cleared;
    let mut pos = start_pos;
    let mut route = String::new();
    loop {
        let key = *cleared.words();
        let Some(MemoValue::Exact(Some((_, Some(cut))))) = memo.get(&key).copied() else {
            break;
        };
        let walk = find_free_path(board, cleared, pos, cut.firing_cell)
            .expect("chosen cut firing cell must be reachable");
        route.push_str(&walk);
        route.push(cut.dir.route_char());
        cleared = cut.new_cleared;
        pos = cut.origin;
    }
    let exit_walk =
        find_free_path(board, cleared, pos, board.exit).expect("winning exit walk must exist");
    route.push_str(&exit_walk);
    route
}

fn solve_conductive_from(
    board: &Board,
    disabled: Option<Tile>,
    limit: usize,
    root_cleared: Mask,
    start_pos: u16,
    root_rep: u16,
    _incumbent: Option<&str>,
) -> SolveResult {
    if limit == 0 {
        return SolveResult::empty(SolveStatus::Limit { limit });
    }
    let crystals = board_crystals(board);
    let mut search = ConductiveSearch {
        board,
        disabled,
        limit,
        crystals,
        memo: HashMap::new(),
        bound_cache: HashMap::new(),
        bounds: LowerBoundContext::new(board),
        enumerator: CutEnumerator::default(),
        root_rep,
        insertions: 0,
        expansions: 0,
        bound_checks: 0,
        bound_pruned: 0,
    };
    let outcome = search.dfs(root_cleared, ROOT_CAP);
    let status = match outcome {
        Err(()) => SolveStatus::Limit { limit },
        Ok(None) => SolveStatus::Impossible,
        Ok(Some((min_energy, _))) => {
            let route = reconstruct_route(board, root_cleared, start_pos, &search.memo);
            SolveStatus::Solved { min_energy, route }
        }
    };
    SolveResult {
        status,
        insertions: search.insertions,
        expansions: search.expansions,
        reinsertions: 0,
        bound_checks: search.bound_checks,
        bound_pruned: search.bound_pruned,
        cache_hits: search.enumerator.cache_hits(),
        cache_misses: search.enumerator.cache_misses(),
        flood_fills: search.enumerator.flood_fills(),
    }
}

fn solve_conductive(
    board: &Board,
    disabled: Option<Tile>,
    limit: usize,
    _incumbent: Option<&str>,
) -> SolveResult {
    let root = Mask::new();
    solve_conductive_from(
        board,
        disabled,
        limit,
        root,
        board.start,
        board.start,
        _incumbent,
    )
}

/// Solve the exact minimum additional energy needed to win from an arbitrary
/// cleared mask and open position. The root reachable component is
/// canonicalized with [`state_rep`]; the returned route is a continuation from
/// `pos` whose free steps assume `cleared` cells are already open. Hitting the
/// state cap returns [`SolveStatus::Limit`], never an approximate answer.
pub fn solve_from_cleared_with_limit(
    board: &Board,
    cleared: Mask,
    pos: u16,
    limit: usize,
) -> SolveResult {
    let rep = state_rep(board, cleared, pos);
    solve_conductive_from(board, None, limit, cleared, pos, rep, None)
}

/// Solve the minimum continuation from an arbitrary cleared state with the
/// default state cap.
pub fn solve_from_cleared(board: &Board, cleared: Mask, pos: u16) -> SolveResult {
    solve_from_cleared_with_limit(board, cleared, pos, DEFAULT_SEARCH_LIMIT)
}

/// Solve the minimum continuation from an arbitrary state, ignoring its
/// remaining-energy field and returning the extra energy needed from
/// `state.cleared` and `state.pos`.
pub fn solve_from_state_with_limit(board: &Board, state: &State, limit: usize) -> SolveResult {
    solve_from_cleared_with_limit(board, state.cleared, state.pos, limit)
}

/// Solve the minimum continuation from an arbitrary state with the default
/// state cap.
pub fn solve_from_state(board: &Board, state: &State) -> SolveResult {
    solve_from_state_with_limit(board, state, DEFAULT_SEARCH_LIMIT)
}

/// Replay a supplied route with an effectively unbounded budget to validate it
/// as an incumbent upper bound. Returns its exact spent energy when legal and
/// winning.
pub fn replay_incumbent(board: &Board, route: &str) -> Option<u16> {
    let replay = replay_route(board, u16::MAX, route, false).ok()?;
    if replay.won {
        Some(replay.spent)
    } else {
        None
    }
}

/// Solve a board with the default state cap.
pub fn solve_board(board: &Board) -> SolveResult {
    solve_board_with_limit(board, DEFAULT_SEARCH_LIMIT)
}

/// Solve a board with an explicit cap on accepted states.
pub fn solve_board_with_limit(board: &Board, limit: usize) -> SolveResult {
    solve_conductive(board, None, limit, None)
}

/// Solve a board with an optional incumbent route hint. The hint is currently
/// ignored so the returned result is always a complete proof.
pub fn solve_board_with_incumbent(
    board: &Board,
    limit: usize,
    incumbent_route: Option<&str>,
) -> SolveResult {
    solve_conductive(board, None, limit, incumbent_route)
}

/// Solve with one featured crystal type disabled.
pub fn solve_board_with_disabled_effect(
    board: &Board,
    disabled: Tile,
    limit: usize,
) -> SolveResult {
    solve_conductive(board, Some(disabled), limit, None)
}

/// Solve with one featured crystal type disabled and an optional incumbent.
pub fn solve_board_with_disabled_effect_and_incumbent(
    board: &Board,
    disabled: Tile,
    limit: usize,
    incumbent_route: Option<&str>,
) -> SolveResult {
    solve_conductive(board, Some(disabled), limit, incumbent_route)
}

// ---------------------------------------------------------------------------
// Plan counting for expert/progression analysis.
// ---------------------------------------------------------------------------

/// Result of counting distinct cut outcomes under an energy budget.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlanProof {
    pub plans: u32,
    pub openings: usize,
    pub min_energy: u16,
    pub min_cuts: u16,
    pub route: String,
    pub miss: String,
    pub states: usize,
}

#[derive(Clone, Copy, Default)]
struct Summary {
    count: u32,
    energy: u16,
    cuts: u16,
    first: Option<(u16, Dir)>,
    openings: usize,
    near: Option<(u16, Dir)>,
    near_depth: Option<u16>,
}

struct Search<'a> {
    board: &'a Board,
    start: u16,
    exit: u16,
    gems: Mask,
    budget: u16,
    limit: usize,
    states: usize,
    memo: HashMap<([u64; MASK_WORDS], u16), Summary>,
    winning_first: Vec<(u16, Dir)>,
    overflow: bool,
}

/// Authoritative origin-tile strike cost. Returns `None` only for
/// indestructible Bedrock; callers skip bedrock before invoking this helper.
fn plan_cost(tile: Tile) -> Option<u16> {
    tile.cost()
}

impl<'a> Search<'a> {
    fn flood(&self, mask: Mask) -> Mask {
        reachable_mask(self.board, mask, self.start)
    }

    // The rig never leaves the starting component. All reachable cells are
    // interchangeable firing positions, so walks do not multiply plan counts.
    fn solve(&mut self, mask: Mask, left: u16) -> Summary {
        let key = (*mask.words(), left);
        if let Some(v) = self.memo.get(&key) {
            return *v;
        }
        self.states += 1;
        if self.states > self.limit {
            self.overflow = true;
            return Summary::default();
        }
        let gems = self.gems.difference_popcount(&mask);
        if left == 0 && gems > 0 {
            let leaf = Summary {
                near_depth: (gems == 1).then_some(0),
                ..Summary::default()
            };
            self.memo.insert(key, leaf);
            return leaf;
        }
        let reach = self.flood(mask);
        if gems == 0 && reach.get(self.exit) {
            return Summary {
                count: 1,
                energy: 0,
                cuts: 0,
                ..Summary::default()
            };
        }
        let mut out = Summary::default();
        if left > 0 {
            // Equivalent cut outcomes share the resulting cleared mask AND
            // origin price. The same resulting mask can now be reached by a
            // direct cost-2 special gem or by a cheaper cost-1 crystal chain;
            // keep those distinct outcomes for plan counting and recovery
            // analysis instead of letting enumeration order drop one.
            let mut seen: Vec<(Mask, u16)> = Vec::new();
            for p in 0..self.board.tiles.len() as u16 {
                if !reach.get(p) {
                    continue;
                }
                for d in Dir::ALL {
                    let Some(i) = self.board.neighbors(p, d) else {
                        continue;
                    };
                    if mask.get(i) {
                        continue;
                    }
                    let Some(tile) = self.board.tile(i) else {
                        continue;
                    };
                    if is_open(self.board, mask, i) || tile == Tile::Bedrock {
                        continue;
                    }
                    let Some(price) = plan_cost(tile) else {
                        continue;
                    };
                    if price > left {
                        continue;
                    }
                    let next = if matches!(tile, Tile::Dirt | Tile::Stone | Tile::Basalt) {
                        let mut next = mask;
                        next.set(i);
                        next
                    } else {
                        let state = State {
                            pos: p,
                            cleared: mask,
                            energy: u16::MAX,
                        };
                        match preview_strike_with_disabled(self.board, &state, d, None) {
                            Ok(preview) => {
                                let mut next = mask;
                                next.union(&preview.affected);
                                next
                            }
                            Err(_) => continue,
                        }
                    };
                    if seen.contains(&(next, price)) {
                        continue;
                    }
                    seen.push((next, price));
                    let v = self.solve(next, left - price);
                    if self.overflow {
                        return Summary::default();
                    }
                    if v.count > 0 {
                        if mask.is_empty() {
                            self.winning_first.push((i, d));
                        }
                        out.openings += 1;
                        if out.count == 0 || price + v.energy < out.energy {
                            out.energy = price + v.energy;
                            out.first = Some((i, d));
                        }
                        if out.count == 0 || v.cuts + 1 < out.cuts {
                            out.cuts = v.cuts + 1;
                        }
                        out.count = out.count.saturating_add(v.count);
                    }
                    // Only the opening must rule out all wins. Subsequent choices
                    // maximize how long this branch can run before missing one gem.
                    if !mask.is_empty() || v.count == 0 {
                        if let Some(depth) = v.near_depth {
                            if Some(depth + 1) > out.near_depth {
                                out.near_depth = Some(depth + 1);
                                out.near = Some((i, d));
                            }
                        }
                    }
                }
            }
        }
        self.memo.insert(key, out);
        out
    }

    fn replay(&self, near: bool, mut opening: Option<(u16, Dir)>) -> String {
        let mut s = self.start;
        let mut mask = Mask::new();
        let mut left = self.budget;
        let mut out = String::new();
        loop {
            let val = *self
                .memo
                .get(&(*mask.words(), left))
                .unwrap_or(&Summary::default());
            let choice = opening.take().or(if near { val.near } else { val.first });
            let Some((target, d)) = choice else {
                break;
            };
            let origin = self
                .board
                .neighbors(target, opposite(d))
                .expect("strike has a firing cell");
            if let Some(path) = find_free_path(self.board, mask, s, origin) {
                out.push_str(&path);
            }
            out.push(d.route_char());
            s = target;
            let Some(tile) = self.board.tile(target) else {
                break;
            };
            let Some(price) = plan_cost(tile) else {
                break;
            };
            left = left.saturating_sub(price);
            if matches!(tile, Tile::Dirt | Tile::Stone | Tile::Basalt) {
                mask.set(target);
            } else {
                let state = State {
                    pos: origin,
                    cleared: mask,
                    energy: u16::MAX,
                };
                if let Ok(preview) = preview_strike_with_disabled(self.board, &state, d, None) {
                    mask.union(&preview.affected);
                }
            }
        }
        if !near {
            if let Some(path) = find_free_path(self.board, mask, s, self.exit) {
                out.push_str(&path);
            }
        }
        out
    }
}

/// Exhaustively count distinct cut outcomes under `budget` energy, failing
/// with `"state limit exceeded"` if the state budget is exceeded.
pub fn analyze_plans(board: &Board, budget: u16, state_limit: usize) -> Result<PlanProof, String> {
    search_plans(board, budget, state_limit).map(|(proof, _)| proof)
}

/// Recover the cheapest continuation of each winning first strike from the
/// completed plan table. The generator compares the actual drilled cells.
pub(crate) fn opening_routes(
    board: &Board,
    budget: u16,
    state_limit: usize,
) -> Result<(PlanProof, Vec<String>), String> {
    let (proof, search) = search_plans(board, budget, state_limit)?;
    let routes = search
        .winning_first
        .iter()
        .map(|&opening| search.replay(false, Some(opening)))
        .collect();
    Ok((proof, routes))
}

fn search_plans(
    board: &Board,
    budget: u16,
    state_limit: usize,
) -> Result<(PlanProof, Search<'_>), String> {
    if validate_energy(budget).is_err() {
        return Err("budget must be between 1 and 254".into());
    }
    let mut gems = Mask::new();
    for (index, tile) in board.tiles.iter().enumerate() {
        if tile.is_crystal() {
            gems.set(index as u16);
        }
    }
    let mut search = Search {
        board,
        start: board.start,
        exit: board.exit,
        gems,
        budget,
        limit: state_limit,
        states: 0,
        memo: HashMap::new(),
        winning_first: Vec::new(),
        overflow: false,
    };
    let initial = Mask::new();
    let budget = search.budget;
    let v = search.solve(initial, budget);
    if search.overflow {
        return Err("state limit exceeded".into());
    }
    let route = if v.count > 0 {
        search.replay(false, None)
    } else {
        String::new()
    };
    let miss = if v.near_depth.is_some_and(|depth| depth >= 6) {
        search.replay(true, None)
    } else {
        String::new()
    };
    Ok((
        PlanProof {
            plans: v.count,
            openings: v.openings,
            min_energy: v.energy,
            min_cuts: v.cuts,
            route,
            miss,
            states: search.states,
        },
        search,
    ))
}

// ---------------------------------------------------------------------------
// Distinct winning strategies and route witnesses.
// ---------------------------------------------------------------------------

/// Proof status for the board's minimum energy `M`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinimumStatus {
    /// Exhaustive proof completed with minimum energy `M`.
    Proven(u16),
    /// Exhaustive proof found no winning route.
    Impossible,
    /// The search limit interrupted the minimum proof; `M` is unknown.
    Unknown { limit: usize },
}

/// Completion status for canonical strategy counting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrategyStatus {
    /// The canonical strategy search completed within the playable budget.
    Complete,
    /// The state limit interrupted the search; counts are incomplete and
    /// must not be treated as a proof.
    Limit { limit: usize },
}

/// One canonical paid strategic outcome: the resulting cleared mask and
/// reachable component, reached at the cheapest cost among all equivalent
/// strikes. Free walking, aim-only inputs and equivalent strikes are collapsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StrategyOutcome {
    pub origin: u16,
    pub dir: Dir,
    pub firing_cell: u16,
    /// Cheapest cost among all cuts producing `(new_cleared, new_rep)`.
    pub cost: u16,
    pub new_cleared: Mask,
    pub new_rep: u16,
}

/// One reconstructed UDLR witness for a distinct canonical strategy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyRoute {
    /// Complete UDLR route from start through paid cuts and the final exit walk.
    pub route: String,
    /// Actual energy spent, verified by replaying `route` through shared rules.
    pub spend: u16,
    /// True when `spend` equals the proven minimum `M`.
    pub optimal: bool,
    /// Ordered paid outcomes giving this strategy its identity.
    pub outcomes: Vec<StrategyOutcome>,
}

/// Result of counting distinct canonical winning strategies within a playable
/// budget and reconstructing a minimum route plus up to three alternatives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyAnalysis {
    /// Proven minimum energy `M`, or an explicit impossible/unknown status.
    pub minimum: MinimumStatus,
    /// Playable budget `B` used for within-budget counting and witnesses.
    pub budget: u16,
    /// Whether the canonical search completed or hit its state limit.
    pub status: StrategyStatus,
    /// True when counting was interrupted or could not be proved complete.
    pub counts_incomplete: bool,
    /// True when any count saturated at `u32::MAX`.
    pub counts_saturated: bool,
    /// Number of distinct winning strategies with total spend `<= B`.
    pub within_budget_plans: u32,
    /// Number of distinct winning strategies with total spend `== M`.
    pub optimal_plans: u32,
    /// Distinct first paid outcomes leading to a win within `B`.
    pub winning_openings: u32,
    /// Distinct first paid outcomes leading to an optimal (spend `== M`) win.
    pub optimal_openings: u32,
    /// Accepted canonical `(state, remaining budget)` pairs explored.
    pub states: usize,
    /// Number of routes saved in `routes` (primary plus alternatives).
    pub routes_saved: usize,
    /// Primary minimum route followed by up to three distinct alternatives.
    pub routes: Vec<StrategyRoute>,
}

impl StrategyAnalysis {
    /// Number of routes actually saved, separate from the plan counts.
    pub fn routes_saved(&self) -> usize {
        self.routes.len()
    }

    /// The proven-minimum witness route, when one was reconstructed.
    pub fn primary(&self) -> Option<&StrategyRoute> {
        self.routes.first()
    }

    /// Up to three distinct alternative witnesses after the primary.
    pub fn alternatives(&self) -> &[StrategyRoute] {
        self.routes.get(1..).unwrap_or(&[])
    }
}

type OutcomeKey = ([u64; MASK_WORDS], u16);
type StrategyMemoKey = ([u64; MASK_WORDS], u16, u16);
type StrategySignature = Vec<OutcomeKey>;

fn outcome_key(outcome: &StrategyOutcome) -> OutcomeKey {
    (*outcome.new_cleared.words(), outcome.new_rep)
}

fn strategy_signature(outcomes: &[StrategyOutcome]) -> StrategySignature {
    outcomes.iter().map(outcome_key).collect()
}

#[derive(Clone, Copy, Default)]
struct StrategyCount {
    strategies: u32,
    saturated: bool,
}

struct StrategyCounter<'a> {
    board: &'a Board,
    crystals: Vec<u16>,
    limit: usize,
    states: usize,
    limit_hit: bool,
    memo: HashMap<StrategyMemoKey, StrategyCount>,
    enumerator: CutEnumerator,
}

impl<'a> StrategyCounter<'a> {
    fn new(board: &'a Board, limit: usize, crystals: Vec<u16>) -> StrategyCounter<'a> {
        StrategyCounter {
            board,
            crystals,
            limit,
            states: 0,
            limit_hit: false,
            memo: HashMap::new(),
            enumerator: CutEnumerator::default(),
        }
    }

    fn won(&self, cleared: Mask, rep: u16) -> bool {
        self.crystals.iter().all(|&cell| cleared.get(cell))
            && reachable_mask(self.board, cleared, rep).get(self.board.exit)
    }

    /// Canonical paid outcomes from a state: grouped by resulting cleared mask
    /// and reachable component, canonicalized to the cheapest cost, sorted in
    /// deterministic origin, direction, cost order.
    fn canonical_outcomes(
        &mut self,
        cleared: Mask,
        rep: u16,
        energy_limit: u16,
    ) -> Vec<StrategyOutcome> {
        let cuts = self
            .enumerator
            .enumerate(self.board, cleared, rep, energy_limit, None);
        let mut outcomes: Vec<StrategyOutcome> = Vec::new();
        let mut index: HashMap<OutcomeKey, usize> = HashMap::new();
        for cut in cuts {
            let outcome = StrategyOutcome {
                origin: cut.origin,
                dir: cut.dir,
                firing_cell: cut.firing_cell,
                cost: cut.cost,
                new_cleared: cut.new_cleared,
                new_rep: cut.new_rep,
            };
            let key = outcome_key(&outcome);
            match index.get(&key) {
                Some(&existing) => {
                    let slot = &mut outcomes[existing];
                    if outcome.cost < slot.cost {
                        *slot = outcome;
                    }
                }
                None => {
                    let position = outcomes.len();
                    index.insert(key, position);
                    outcomes.push(outcome);
                }
            }
        }
        outcomes.sort_by(|a, b| {
            a.origin
                .cmp(&b.origin)
                .then(a.dir.cmp(&b.dir))
                .then(a.cost.cmp(&b.cost))
                .then(a.new_rep.cmp(&b.new_rep))
                .then_with(|| a.new_cleared.words().cmp(b.new_cleared.words()))
        });
        outcomes
    }

    fn count(&mut self, cleared: Mask, rep: u16, left: u16) -> StrategyCount {
        if self.limit_hit {
            return StrategyCount::default();
        }
        let key = (*cleared.words(), rep, left);
        if let Some(&cached) = self.memo.get(&key) {
            return cached;
        }
        if self.states >= self.limit {
            self.limit_hit = true;
            return StrategyCount::default();
        }
        self.states += 1;

        if self.won(cleared, rep) {
            let value = StrategyCount {
                strategies: 1,
                saturated: false,
            };
            self.memo.insert(key, value);
            return value;
        }
        if left == 0 {
            let value = StrategyCount::default();
            self.memo.insert(key, value);
            return value;
        }

        let outcomes = self.canonical_outcomes(cleared, rep, left);
        let mut total = StrategyCount::default();
        for outcome in outcomes {
            if outcome.cost > left {
                continue;
            }
            let child = self.count(outcome.new_cleared, outcome.new_rep, left - outcome.cost);
            if self.limit_hit {
                return StrategyCount::default();
            }
            if child.saturated {
                total.saturated = true;
            }
            match total.strategies.checked_add(child.strategies) {
                Some(sum) => total.strategies = sum,
                None => {
                    total.strategies = u32::MAX;
                    total.saturated = true;
                }
            }
        }
        self.memo.insert(key, total);
        total
    }

    /// Count distinct first paid outcomes whose continuation wins within
    /// `left` energy. Saturated at `u32::MAX` with an explicit flag.
    fn count_openings(&mut self, cleared: Mask, rep: u16, left: u16) -> (u32, bool) {
        if self.limit_hit || self.won(cleared, rep) {
            return (0, false);
        }
        let outcomes = self.canonical_outcomes(cleared, rep, left);
        let mut openings = 0u32;
        let mut saturated = false;
        for outcome in outcomes {
            if outcome.cost > left {
                continue;
            }
            let child = self.count(outcome.new_cleared, outcome.new_rep, left - outcome.cost);
            if self.limit_hit {
                return (openings, saturated);
            }
            if child.saturated {
                saturated = true;
            }
            if child.strategies > 0 {
                match openings.checked_add(1) {
                    Some(next) => openings = next,
                    None => {
                        openings = u32::MAX;
                        saturated = true;
                    }
                }
            }
        }
        (openings, saturated)
    }
}

/// Deterministic true when all crystals are cleared and the exit is reachable
/// from the canonical component `rep`.
fn strategy_won(board: &Board, cleared: Mask, rep: u16) -> bool {
    board
        .tiles
        .iter()
        .enumerate()
        .filter(|(_, tile)| tile.is_crystal())
        .all(|(index, _)| cleared.get(index as u16))
        && reachable_mask(board, cleared, rep).get(board.exit)
}

/// Build a verified route that starts with `forced` canonical outcomes and
/// then follows the first deterministic winning continuation. `spend_cap` is
/// the maximum energy the continuation may spend (the minimum `M` for the
/// primary route, the playable budget `B` for alternatives). `playable_budget`
/// is used to replay and verify the finished route.
fn construct_winning_with_prefix(
    counter: &mut StrategyCounter<'_>,
    playable_budget: u16,
    spend_cap: u16,
    forced: &[StrategyOutcome],
) -> Option<StrategyRoute> {
    let board = counter.board;
    let mut cleared = Mask::new();
    let mut rep = state_rep(board, cleared, board.start);
    let mut pos = board.start;
    let mut spent = 0u16;
    let mut route = String::new();
    let mut outcomes: Vec<StrategyOutcome> = Vec::with_capacity(forced.len());

    for &outcome in forced {
        spent = spent.checked_add(outcome.cost)?;
        if spent > spend_cap || spent > playable_budget {
            return None;
        }
        let walk = find_free_path(board, cleared, pos, outcome.firing_cell)?;
        route.push_str(&walk);
        route.push(outcome.dir.route_char());
        cleared = outcome.new_cleared;
        rep = outcome.new_rep;
        pos = outcome.origin;
        outcomes.push(outcome);
    }

    while !strategy_won(board, cleared, rep) {
        let remaining = spend_cap.checked_sub(spent)?;
        let options = counter.canonical_outcomes(cleared, rep, remaining);
        let mut chosen = None;
        for outcome in options {
            if outcome.cost > remaining {
                continue;
            }
            let child = counter.count(
                outcome.new_cleared,
                outcome.new_rep,
                remaining - outcome.cost,
            );
            if counter.limit_hit {
                return None;
            }
            if child.strategies > 0 {
                chosen = Some(outcome);
                break;
            }
        }
        let outcome = chosen?;
        let walk = find_free_path(board, cleared, pos, outcome.firing_cell)?;
        route.push_str(&walk);
        route.push(outcome.dir.route_char());
        spent = spent.checked_add(outcome.cost)?;
        cleared = outcome.new_cleared;
        rep = outcome.new_rep;
        pos = outcome.origin;
        outcomes.push(outcome);
    }

    let exit_walk = find_free_path(board, cleared, pos, board.exit)?;
    route.push_str(&exit_walk);
    let replay = replay_route(board, playable_budget, &route, false).ok()?;
    if !replay.won || replay.spent != spent {
        return None;
    }
    Some(StrategyRoute {
        route,
        spend: replay.spent,
        optimal: false,
        outcomes,
    })
}

fn prefix_state(board: &Board, outcomes: &[StrategyOutcome]) -> (Mask, u16, u16) {
    let mut cleared = Mask::new();
    let mut rep = state_rep(board, cleared, board.start);
    let mut spent = 0u16;
    for outcome in outcomes {
        cleared = outcome.new_cleared;
        rep = outcome.new_rep;
        spent = spent.saturating_add(outcome.cost);
    }
    (cleared, rep, spent)
}

/// Choose one alternative distinct strategy within `budget`. Prefer a first
/// paid outcome not used by any already-saved route, then the deepest
/// divergence (longest shared outcome prefix) from a saved route, with
/// deterministic tie-breaking.
fn pick_alternative(
    counter: &mut StrategyCounter<'_>,
    budget: u16,
    saved: &[StrategyRoute],
) -> Option<StrategyRoute> {
    let board = counter.board;
    let saved_signatures: HashSet<StrategySignature> = saved
        .iter()
        .map(|route| strategy_signature(&route.outcomes))
        .collect();
    let saved_firsts: HashSet<OutcomeKey> = saved
        .iter()
        .filter_map(|route| route.outcomes.first().map(outcome_key))
        .collect();

    // 1. Prefer a different first paid outcome from every saved route.
    let root_rep = state_rep(board, Mask::new(), board.start);
    let root_outcomes = counter.canonical_outcomes(Mask::new(), root_rep, budget);
    for outcome in root_outcomes {
        if saved_firsts.contains(&outcome_key(&outcome)) {
            continue;
        }
        if outcome.cost > budget {
            continue;
        }
        let child = counter.count(outcome.new_cleared, outcome.new_rep, budget - outcome.cost);
        if counter.limit_hit {
            return None;
        }
        if child.strategies == 0 {
            continue;
        }
        let Some(candidate) = construct_winning_with_prefix(counter, budget, budget, &[outcome])
        else {
            continue;
        };
        if !saved_signatures.contains(&strategy_signature(&candidate.outcomes)) {
            return Some(candidate);
        }
    }

    // 2. No novel first outcome: prefer the deepest divergence, i.e. the
    // longest shared outcome prefix before differing from a saved route.
    let max_outcomes = saved
        .iter()
        .map(|route| route.outcomes.len())
        .max()
        .unwrap_or(0);
    for depth in (0..max_outcomes).rev() {
        for route in saved {
            if depth >= route.outcomes.len() {
                continue;
            }
            let prefix = &route.outcomes[..depth];
            let (cleared, rep, spent) = prefix_state(board, prefix);
            if spent > budget {
                continue;
            }
            let remaining = budget - spent;
            let saved_key = outcome_key(&route.outcomes[depth]);
            let outcomes = counter.canonical_outcomes(cleared, rep, remaining);
            for outcome in outcomes {
                if outcome_key(&outcome) == saved_key {
                    continue;
                }
                if outcome.cost > remaining {
                    continue;
                }
                let child = counter.count(
                    outcome.new_cleared,
                    outcome.new_rep,
                    remaining - outcome.cost,
                );
                if counter.limit_hit {
                    return None;
                }
                if child.strategies == 0 {
                    continue;
                }
                let mut forced = prefix.to_vec();
                forced.push(outcome);
                let Some(candidate) =
                    construct_winning_with_prefix(counter, budget, budget, &forced)
                else {
                    continue;
                };
                if !saved_signatures.contains(&strategy_signature(&candidate.outcomes)) {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

/// Count distinct canonical winning strategies within `budget` energy and
/// reconstruct a proven minimum route plus up to three distinct alternatives.
///
/// Strategic identity is the ordered sequence of paid outcomes where each
/// outcome is its resulting cleared tiles and reachable component. Free
/// walking, aim-only inputs, equivalent strikes and more expensive ways to
/// produce the same outcome state are collapsed. Intermediate results are
/// preserved even when later paths converge.
///
/// Returns `Err` only for an invalid energy budget. A state-limit interruption
/// is reported through [`StrategyAnalysis::status`] and
/// [`StrategyAnalysis::counts_incomplete`], never as a complete proof.
pub fn analyze_strategies(
    board: &Board,
    budget: u16,
    state_limit: usize,
) -> Result<StrategyAnalysis, String> {
    if validate_energy(budget).is_err() {
        return Err("budget must be between 1 and 254".into());
    }

    let optimal_solve = solve_board_with_limit(board, state_limit);
    let minimum = match &optimal_solve.status {
        SolveStatus::Solved { min_energy, .. } => MinimumStatus::Proven(*min_energy),
        SolveStatus::Impossible => MinimumStatus::Impossible,
        SolveStatus::Limit { limit } => MinimumStatus::Unknown { limit: *limit },
    };
    let minimum_limit = match minimum {
        MinimumStatus::Unknown { limit } => Some(limit),
        _ => None,
    };

    let crystals = board_crystals(board);
    let mut counter = StrategyCounter::new(board, state_limit, crystals);
    let root_cleared = Mask::new();
    let root_rep = state_rep(board, root_cleared, board.start);

    let budget_summary = counter.count(root_cleared, root_rep, budget);
    let mut counts_incomplete = counter.limit_hit;
    let mut counts_saturated = budget_summary.saturated;
    let within_budget_plans = budget_summary.strategies;

    let mut winning_openings = 0u32;
    if !counter.limit_hit {
        let (openings, saturated) = counter.count_openings(root_cleared, root_rep, budget);
        winning_openings = openings;
        counts_saturated |= saturated;
        if counter.limit_hit {
            counts_incomplete = true;
        }
    }

    let mut optimal_plans = 0u32;
    let mut optimal_openings = 0u32;
    if let MinimumStatus::Proven(min_energy) = minimum {
        if min_energy <= budget && !counts_incomplete {
            if min_energy == budget {
                optimal_plans = within_budget_plans;
                optimal_openings = winning_openings;
            } else {
                let optimal_summary = counter.count(root_cleared, root_rep, min_energy);
                counts_saturated |= optimal_summary.saturated;
                if counter.limit_hit {
                    counts_incomplete = true;
                } else {
                    optimal_plans = optimal_summary.strategies;
                    let (openings, saturated) =
                        counter.count_openings(root_cleared, root_rep, min_energy);
                    counts_saturated |= saturated;
                    if counter.limit_hit {
                        counts_incomplete = true;
                    } else {
                        optimal_openings = openings;
                    }
                }
            }
        }
    }

    if minimum_limit.is_some() {
        counts_incomplete = true;
    }
    let pre_status = if counts_incomplete {
        StrategyStatus::Limit {
            limit: minimum_limit.unwrap_or(state_limit),
        }
    } else {
        StrategyStatus::Complete
    };

    let mut routes: Vec<StrategyRoute> = Vec::new();
    if pre_status == StrategyStatus::Complete {
        if let MinimumStatus::Proven(min_energy) = minimum {
            if min_energy <= budget && optimal_plans > 0 {
                if let Some(mut primary) =
                    construct_winning_with_prefix(&mut counter, budget, min_energy, &[])
                {
                    primary.optimal = primary.spend == min_energy;
                    routes.push(primary);
                    while routes.len() < 4 {
                        let Some(mut alternative) = pick_alternative(&mut counter, budget, &routes)
                        else {
                            break;
                        };
                        alternative.optimal = alternative.spend == min_energy;
                        routes.push(alternative);
                    }
                }
            }
        }
    }

    // If reconstruction somehow consumed new states, reflect the interruption
    // instead of claiming a complete proof.
    if counter.limit_hit {
        counts_incomplete = true;
        routes.clear();
    }
    let status = if counts_incomplete {
        StrategyStatus::Limit {
            limit: minimum_limit.unwrap_or(state_limit),
        }
    } else {
        StrategyStatus::Complete
    };

    Ok(StrategyAnalysis {
        minimum,
        budget,
        status,
        counts_incomplete,
        counts_saturated,
        within_budget_plans,
        optimal_plans,
        winning_openings,
        optimal_openings,
        states: counter.states,
        routes_saved: routes.len(),
        routes,
    })
}

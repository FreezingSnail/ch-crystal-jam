//! Exact difficulty analysis within an energy budget.
//!
//! The analysis traverses every affordable cut from the canonical solver
//! component, grouping equivalent outcomes by resulting canonical state and
//! price. Memoization is keyed by `(cleared mask, reachable representative,
//! remaining energy)`. Each cut clears at least one new cell and spends at
//! least one energy, so the recursion is acyclic.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use crate::rules::{
    apply_strike_with_disabled, preview_strike_with_disabled, replay_route, validate_energy,
    walk_step, Board, Dir, Mask, State, Tile, TraceAction, MASK_WORDS,
};
use crate::search::{
    find_free_path, reachable_mask, solve_board_with_disabled_effect, solve_board_with_limit,
    state_rep, CutEnumerator, LowerBound, LowerBoundContext, SolveResult, SolveStatus,
    DEFAULT_SEARCH_LIMIT,
};
pub mod recovery;

pub use crate::search::{
    MinimumStatus, StrategyAnalysis, StrategyOutcome, StrategyRoute, StrategyStatus,
};
pub use recovery::{
    analyze_recoveries, analyze_recoveries_with_options, RecoveryDecision, RecoveryExample,
    RecoveryOptions, RecoveryReport, RecoveryStatus, DEFAULT_RECOVERY_LIMIT,
};

/// Default insertion cap for the optimal minimum-energy pass.
pub const DEFAULT_OPTIMAL_LIMIT: usize = DEFAULT_SEARCH_LIMIT;
/// Default cap on distinct `(state, remaining energy)` analysis pairs.
pub const DEFAULT_ANALYSIS_LIMIT: usize = 60_000;
/// Default insertion cap for the disabled-feature solve.
pub const DEFAULT_DISABLED_LIMIT: usize = 60_000;

/// Independent search limits for each branch of the analysis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnalysisOptions {
    pub optimal_limit: usize,
    pub analysis_limit: usize,
    pub disabled_limit: usize,
    /// When set, prove an exact/bounded minimum revisit count across all
    /// budget-winning routes using explicit position and visitation state.
    pub backtracking_limit: Option<usize>,
}

impl Default for AnalysisOptions {
    fn default() -> Self {
        AnalysisOptions {
            optimal_limit: DEFAULT_OPTIMAL_LIMIT,
            analysis_limit: DEFAULT_ANALYSIS_LIMIT,
            disabled_limit: DEFAULT_DISABLED_LIMIT,
            backtracking_limit: None,
        }
    }
}

/// Which proof pass hit its limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProofPass {
    Optimal,
    Analysis,
    Disabled,
}

/// Aggregate metrics for one winning canonical state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NodeMetrics {
    pub min_cuts: u32,
    pub max_cuts: u32,
    pub critical_min: u32,
    pub longest_forced_prefix: u32,
    pub longest_forced_run: u32,
    pub viable_outcomes: u32,
    pub total_outcomes: u32,
    pub equivalent_cuts: u32,
    pub local_critical: bool,
    pub local_forced: bool,
}

/// Root outcome of the exact budget analysis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootStatus {
    Win(NodeMetrics),
    Lose,
    Unknown,
}

/// Status of one root child outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChildStatus {
    Win,
    Lose,
    Unknown,
}

/// One grouped affordable outcome from the root state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BranchSummary {
    pub origin: u16,
    pub dir: Dir,
    pub firing_cell: u16,
    pub cost: u16,
    pub equivalent_count: u32,
    pub viable: bool,
    pub child_status: ChildStatus,
    pub child_min_cuts: Option<u32>,
    pub child_critical_min: Option<u32>,
    /// For a proven losing root alternative priced no higher than the
    /// cheapest viable cut, the maximum number of additional affordable cuts
    /// that can follow it before no cut remains.
    pub losing_decision_depth: Option<u32>,
    /// True when this losing root alternative is priced no higher than the
    /// cheapest viable root cut.
    pub false_route_qualified: bool,
}

/// Canonical replay counts looked up from the cached analysis states.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CanonicalCounts {
    pub critical_choices: u32,
    pub forced_cuts: u32,
    pub paid_cuts: u32,
    pub flexible_choices: u32,
}

/// Easiest winning witness route and its accounting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Witness {
    pub route: String,
    pub critical_choices: u32,
    pub paid_cuts: u32,
    pub remaining_energy: u16,
}

/// First visible example of the featured regional reaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisibleExample {
    pub step: usize,
    pub origin: u16,
    pub dir: Dir,
    pub cleared_count: u32,
}

/// Result of disabling the featured crystal effect globally.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectStatus {
    NotRequested,
    Optional { min_energy: u16 },
    Required,
    Inconclusive { limit: usize },
}

/// Regional mechanic visibility and disabled-effect proof.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectReport {
    pub featured: Option<Tile>,
    pub visible: bool,
    pub visible_example: Option<VisibleExample>,
    pub status: EffectStatus,
    pub disabled_min_energy: Option<u16>,
    pub disabled_limit: Option<usize>,
    pub disabled_result: Option<SolveResult>,
}

/// Canonical replay diagnostics. These are descriptive facts about one
/// replay, not route-wide proofs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayDiagnostics {
    pub route: String,
    pub paid_cuts: u32,
    pub free_steps: u32,
    pub revisit_steps: u32,
    pub max_cascade_depth: u32,
    pub total_tiles_hit: u32,
}

/// Witness showing a proven losing alternative and the maximum affordable
/// cuts that can follow it before no cut remains.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrapWitness {
    pub origin: u16,
    pub dir: Dir,
    pub firing_cell: u16,
    pub cost: u16,
    /// Additional affordable paid cuts after taking this mistake.
    pub extra_cuts: u32,
    /// Energy left when no affordable cut remains.
    pub remaining_energy: u16,
    /// Complete playable route from the root through the mistake and the
    /// deterministic exhaustion tail.
    pub route: String,
}

/// Planning proxies for human difficulty. Local values describe one state,
/// route-wide values are proven minima/maxima across every budget-winning
/// route, and canonical values are descriptive replay counts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlanningMetrics {
    pub root_false_routes: u32,
    pub root_false_route_cuts: u32,
    pub root_decision_depth: u32,
    pub root_trap_witness: Option<TrapWitness>,
    pub root_false_route_witnesses: Vec<TrapWitness>,
    pub false_routes_min: u32,
    pub false_routes_max: u32,
    pub decision_depth_min: u32,
    pub decision_depth_max: u32,
    pub cascade_depth_min: u32,
    pub cascade_depth_max: u32,
    pub canonical_false_routes: u32,
    pub canonical_decision_depth: u32,
}

/// Result of proving required free-walk revisits across all budget-winning
/// routes with explicit position and visitation history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BacktrackProof {
    NotRequested,
    /// Exact minimum revisit steps among every budget-winning route.
    ProvenMin(u32),
    /// No budget-winning route exists.
    NoWin,
    /// The bounded proof did not finish; unknown never implies a requirement.
    Unknown {
        limit: usize,
    },
}

/// Complete budget analysis report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DifficultyAnalysis {
    pub minimum: Option<u16>,
    pub budget: u16,
    pub shortfall: bool,
    pub optimal_status: SolveStatus,
    pub optimal_incomplete: bool,
    pub root_status: RootStatus,
    pub metrics: Option<NodeMetrics>,
    pub root_branches: Vec<BranchSummary>,
    pub canonical: Option<CanonicalCounts>,
    pub canonical_route: Option<String>,
    pub witness: Option<Witness>,
    pub effect: EffectReport,
    pub incomplete_passes: Vec<ProofPass>,
    pub analysis_pairs: usize,
    pub planning: PlanningMetrics,
    pub replay_diagnostics: Option<ReplayDiagnostics>,
    pub required_backtracking: BacktrackProof,
    pub enumeration_cache_hits: usize,
    pub enumeration_cache_misses: usize,
    pub enumeration_flood_fills: usize,
}

type MemoKey = ([u64; MASK_WORDS], u16, u16);

fn memo_key(cleared: Mask, rep: u16, energy: u16) -> MemoKey {
    (*cleared.words(), rep, energy)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NodeStatus {
    Win,
    Lose,
    Unknown,
}

#[derive(Clone, Copy, Debug, Default)]
struct LocalInfo {
    viable_outcomes: u32,
    #[allow(dead_code)]
    total_outcomes: u32,
    #[allow(dead_code)]
    equivalent_cuts: u32,
    local_critical: bool,
    local_forced: bool,
}

#[derive(Clone, Copy, Debug)]
struct WitnessAction {
    origin: u16,
    dir: Dir,
    firing_cell: u16,
    cost: u16,
    new_cleared: Mask,
}

#[derive(Clone, Copy, Debug, Default)]
struct PlanInfo {
    local_false_routes: u32,
    local_false_route_cuts: u32,
    local_decision_depth: u32,
    false_routes_min: u32,
    false_routes_max: u32,
    decision_depth_min: u32,
    decision_depth_max: u32,
    cascade_depth_min: u32,
    cascade_depth_max: u32,
}

#[derive(Clone, Debug)]
struct NodeEval {
    status: NodeStatus,
    metrics: NodeMetrics,
    local: LocalInfo,
    chosen: Option<WitnessAction>,
    chosen_child: Option<MemoKey>,
    plan: PlanInfo,
    /// Maximum number of affordable paid cuts that can still be made before
    /// no cut remains, from this state. `None` only for unknown states.
    max_cut_chain: Option<u32>,
}

impl NodeEval {
    fn unknown(local: LocalInfo) -> NodeEval {
        NodeEval {
            status: NodeStatus::Unknown,
            metrics: NodeMetrics::default(),
            local,
            chosen: None,
            chosen_child: None,
            plan: PlanInfo::default(),
            max_cut_chain: None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct CutGroup {
    origin: u16,
    dir: Dir,
    firing_cell: u16,
    cost: u16,
    new_cleared: Mask,
    new_rep: u16,
    equivalent_count: u32,
    min_cascade_depth: u32,
    cascade_depth: u32,
}

struct Analyzer {
    limit: usize,
    memo: HashMap<MemoKey, Option<NodeEval>>,

    crystals: Vec<u16>,
    incomplete: bool,
    use_bounds: bool,
    enumerator: CutEnumerator,
    bounds: LowerBoundContext,
}

impl Analyzer {
    fn new(board: &Board, limit: usize, use_bounds: bool) -> Analyzer {
        let crystals = board
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, tile)| tile.is_crystal())
            .map(|(index, _)| index as u16)
            .collect();
        Analyzer {
            limit,
            memo: HashMap::new(),

            crystals,
            incomplete: false,
            use_bounds,
            enumerator: CutEnumerator::default(),
            bounds: LowerBoundContext::new(board),
        }
    }

    fn all_crystals_cleared(&self, cleared: Mask) -> bool {
        self.crystals.iter().all(|&index| cleared.get(index))
    }

    fn group_cuts(&mut self, board: &Board, cleared: Mask, rep: u16, energy: u16) -> Vec<CutGroup> {
        let cuts = self.enumerator.enumerate(board, cleared, rep, energy, None);
        let mut groups: Vec<CutGroup> = Vec::new();
        let mut index: HashMap<([u64; MASK_WORDS], u16, u16), usize> = HashMap::new();
        for cut in cuts {
            let key = (*cut.new_cleared.words(), cut.new_rep, cut.cost);
            if let Some(&existing) = index.get(&key) {
                groups[existing].equivalent_count += 1;
                groups[existing].min_cascade_depth =
                    groups[existing].min_cascade_depth.min(cut.cascade_depth);
                groups[existing].cascade_depth =
                    groups[existing].cascade_depth.max(cut.cascade_depth);
            } else {
                let position = groups.len();
                index.insert(key, position);
                groups.push(CutGroup {
                    origin: cut.origin,
                    dir: cut.dir,
                    firing_cell: cut.firing_cell,
                    cost: cut.cost,
                    new_cleared: cut.new_cleared,
                    new_rep: cut.new_rep,
                    equivalent_count: 1,
                    min_cascade_depth: cut.cascade_depth,
                    cascade_depth: cut.cascade_depth,
                });
            }
        }
        groups
    }

    /// Maximum number of additional affordable cuts along any losing
    /// continuation until no affordable cut remains. Used only for states
    /// already proved losing by an admissible bound.
    fn losing_tail(&mut self, board: &Board, cleared: Mask, rep: u16, energy: u16) -> NodeEval {
        let mut depth = 0;
        for group in self.group_cuts(board, cleared, rep, energy) {
            let next = energy - group.cost;
            let key = memo_key(group.new_cleared, group.new_rep, next);
            // Every descendant of a proven loss is a loss too. Reserve the
            // same state-budget key as normal analysis before recursing so
            // trap measurements cannot silently escape the proof limit.
            if !self.memo.contains_key(&key) {
                if self.memo.len() >= self.limit {
                    self.incomplete = true;
                    return NodeEval::unknown(LocalInfo::default());
                }
                self.memo.insert(key, None);
                let child = self.losing_tail(board, group.new_cleared, group.new_rep, next);
                self.memo.insert(key, Some(child));
            }
            let Some(d) = self.memo[&key].as_ref().and_then(|e| e.max_cut_chain) else {
                return NodeEval::unknown(LocalInfo::default());
            };
            depth = depth.max(1 + d);
        }
        NodeEval {
            status: NodeStatus::Lose,
            metrics: NodeMetrics::default(),
            local: LocalInfo::default(),
            chosen: None,
            chosen_child: None,
            plan: PlanInfo::default(),
            max_cut_chain: Some(depth),
        }
    }

    fn eval(&mut self, board: &Board, cleared: Mask, rep: u16, energy: u16) -> NodeEval {
        let key = memo_key(cleared, rep, energy);
        if let Some(entry) = self.memo.get(&key) {
            return match entry {
                Some(eval) => eval.clone(),
                None => {
                    // The transition graph is acyclic; this is only a guard.
                    self.incomplete = true;
                    NodeEval::unknown(LocalInfo::default())
                }
            };
        }
        if self.memo.len() >= self.limit {
            self.incomplete = true;
            return NodeEval::unknown(LocalInfo::default());
        }
        self.memo.insert(key, None);
        let eval = self.eval_new(board, cleared, rep, energy);
        self.memo.insert(key, Some(eval.clone()));
        eval
    }

    fn eval_new(&mut self, board: &Board, cleared: Mask, rep: u16, energy: u16) -> NodeEval {
        if self.all_crystals_cleared(cleared) {
            let reach = reachable_mask(board, cleared, rep);
            if reach.get(board.exit) {
                return NodeEval {
                    status: NodeStatus::Win,
                    metrics: NodeMetrics::default(),
                    local: LocalInfo::default(),
                    chosen: None,
                    chosen_child: None,
                    plan: PlanInfo::default(),
                    max_cut_chain: Some(0),
                };
            }
        }

        if self.use_bounds {
            match self.bounds.bound(board, cleared, rep, None) {
                LowerBound::Impossible => return self.losing_tail(board, cleared, rep, energy),
                LowerBound::Energy(bound) if bound > energy => {
                    return self.losing_tail(board, cleared, rep, energy)
                }
                LowerBound::Energy(_) => {}
            }
        }

        let groups = self.group_cuts(board, cleared, rep, energy);
        if groups.is_empty() {
            return NodeEval {
                status: NodeStatus::Lose,
                metrics: NodeMetrics::default(),
                local: LocalInfo::default(),
                chosen: None,
                chosen_child: None,
                plan: PlanInfo::default(),
                max_cut_chain: Some(0),
            };
        }
        let total_outcomes = groups.len() as u32;
        let equivalent_cuts: u32 = groups.iter().map(|group| group.equivalent_count).sum();
        let local_forced = total_outcomes == 1;

        let mut evaluated: Vec<(CutGroup, NodeEval, MemoKey)> = Vec::with_capacity(groups.len());
        let mut max_chain_children = 0u32;
        for group in groups {
            let child_energy = energy - group.cost;
            let child = self.eval(board, group.new_cleared, group.new_rep, child_energy);
            if child.status == NodeStatus::Unknown {
                let local = LocalInfo {
                    viable_outcomes: 0,
                    total_outcomes,
                    equivalent_cuts,
                    local_critical: false,
                    local_forced: false,
                };
                return NodeEval::unknown(local);
            }
            if let Some(chain) = child.max_cut_chain {
                max_chain_children = max_chain_children.max(chain);
            }
            let child_key = memo_key(group.new_cleared, group.new_rep, child_energy);
            evaluated.push((group, child, child_key));
        }
        let max_cut_chain = Some(1 + max_chain_children);

        let viable_count = evaluated
            .iter()
            .filter(|(_, child, _)| child.status == NodeStatus::Win)
            .count() as u32;

        let local = LocalInfo {
            viable_outcomes: viable_count,
            total_outcomes,
            equivalent_cuts,
            local_critical: false,
            local_forced,
        };

        if viable_count == 0 {
            // Every child is known Lose here, so local planning counts are
            // left zero; losing states only supply their affordable chain.
            let plan = PlanInfo {
                cascade_depth_min: evaluated
                    .iter()
                    .map(|(group, _, _)| group.cascade_depth)
                    .min()
                    .unwrap_or(0),
                cascade_depth_max: evaluated
                    .iter()
                    .map(|(group, _, _)| group.cascade_depth)
                    .max()
                    .unwrap_or(0),
                ..PlanInfo::default()
            };
            return NodeEval {
                status: NodeStatus::Lose,
                metrics: NodeMetrics::default(),
                local,
                chosen: None,
                chosen_child: None,
                plan,
                max_cut_chain,
            };
        }

        let sole_viable_cost = if viable_count == 1 {
            evaluated
                .iter()
                .find(|(_, child, _)| child.status == NodeStatus::Win)
                .map(|(group, _, _)| group.cost)
        } else {
            None
        };
        let local_critical = match sole_viable_cost {
            Some(cost) => evaluated
                .iter()
                .any(|(group, child, _)| child.status == NodeStatus::Lose && group.cost <= cost),
            None => false,
        };

        let cheapest_viable_cost = evaluated
            .iter()
            .filter(|(_, child, _)| child.status == NodeStatus::Win)
            .map(|(group, _, _)| group.cost)
            .min()
            .expect("winning state has a winning child");
        let mut local_false_routes = 0u32;
        let mut local_false_route_cuts = 0u32;
        let mut local_decision_depth = 0u32;
        for (group, child, _) in &evaluated {
            if child.status == NodeStatus::Lose && group.cost <= cheapest_viable_cost {
                local_false_routes += 1;
                local_false_route_cuts += group.equivalent_count;
                local_decision_depth = local_decision_depth.max(child.max_cut_chain.unwrap_or(0));
            }
        }

        let mut min_child_cuts = u32::MAX;
        let mut max_child_cuts = 0u32;
        let mut min_child_critical = u32::MAX;
        let mut max_child_prefix = 0u32;
        let mut max_child_run = 0u32;
        let mut best_tuple: Option<(u32, u32)> = None;
        let mut chosen: Option<WitnessAction> = None;
        let mut chosen_child: Option<MemoKey> = None;

        let mut false_min = u32::MAX;
        let mut false_max = 0u32;
        let mut decision_min = u32::MAX;
        let mut decision_max = 0u32;
        let mut cascade_min = u32::MAX;
        let mut cascade_max = 0u32;

        for (group, child, child_key) in &evaluated {
            if child.status != NodeStatus::Win {
                continue;
            }
            min_child_cuts = min_child_cuts.min(child.metrics.min_cuts);
            max_child_cuts = max_child_cuts.max(child.metrics.max_cuts);
            min_child_critical = min_child_critical.min(child.metrics.critical_min);
            max_child_prefix = max_child_prefix.max(child.metrics.longest_forced_prefix);
            max_child_run = max_child_run.max(child.metrics.longest_forced_run);

            let candidate = (
                (local_critical as u32) + child.metrics.critical_min,
                1 + child.metrics.min_cuts,
            );
            if best_tuple.map_or(true, |best| candidate < best) {
                best_tuple = Some(candidate);
                chosen = Some(WitnessAction {
                    origin: group.origin,
                    dir: group.dir,
                    firing_cell: group.firing_cell,
                    cost: group.cost,
                    new_cleared: group.new_cleared,
                });
                chosen_child = Some(*child_key);
            }

            false_min = false_min.min(child.plan.false_routes_min);
            false_max = false_max.max(child.plan.false_routes_max);
            decision_min = decision_min.min(child.plan.decision_depth_min);
            decision_max = decision_max.max(child.plan.decision_depth_max);
            cascade_min =
                cascade_min.min(child.plan.cascade_depth_min.max(group.min_cascade_depth));
            cascade_max = cascade_max.max(child.plan.cascade_depth_max.max(group.cascade_depth));
        }

        let metrics = NodeMetrics {
            min_cuts: 1 + min_child_cuts,
            max_cuts: 1 + max_child_cuts,
            critical_min: (local_critical as u32) + min_child_critical,
            longest_forced_prefix: if local_forced {
                1 + max_child_prefix
            } else {
                0
            },
            longest_forced_run: if local_forced {
                std::cmp::max(1 + max_child_prefix, max_child_run)
            } else {
                max_child_run
            },
            viable_outcomes: viable_count,
            total_outcomes,
            equivalent_cuts,
            local_critical,
            local_forced,
        };

        let plan = PlanInfo {
            local_false_routes,
            local_false_route_cuts,
            local_decision_depth,
            false_routes_min: local_false_routes + false_min,
            false_routes_max: local_false_routes + false_max,
            decision_depth_min: local_decision_depth.max(decision_min),
            decision_depth_max: local_decision_depth.max(decision_max),
            cascade_depth_min: cascade_min,
            cascade_depth_max: cascade_max,
        };

        NodeEval {
            status: NodeStatus::Win,
            metrics,
            local: LocalInfo {
                local_critical,
                ..local
            },
            chosen,
            chosen_child,
            plan,
            max_cut_chain,
        }
    }

    fn root_branches(
        &mut self,
        board: &Board,
        cleared: Mask,
        rep: u16,
        budget: u16,
    ) -> Vec<BranchSummary> {
        let groups = self.group_cuts(board, cleared, rep, budget);
        let mut child_data = Vec::with_capacity(groups.len());
        for group in &groups {
            let child_key = memo_key(group.new_cleared, group.new_rep, budget - group.cost);
            let entry = self.memo.get(&child_key).and_then(|value| value.as_ref());
            let data = match entry {
                Some(eval) if eval.status == NodeStatus::Win => Some((
                    ChildStatus::Win,
                    true,
                    Some(eval.metrics.min_cuts),
                    Some(eval.metrics.critical_min),
                    None,
                )),
                Some(eval) if eval.status == NodeStatus::Lose => {
                    Some((ChildStatus::Lose, false, None, None, eval.max_cut_chain))
                }
                _ => Some((ChildStatus::Unknown, false, None, None, None)),
            };
            child_data.push(data);
        }
        let cheapest_viable_cost = groups
            .iter()
            .zip(child_data.iter())
            .filter(|(_, data)| data.map_or(false, |d| d.0 == ChildStatus::Win))
            .map(|(group, _)| group.cost)
            .min();
        groups
            .into_iter()
            .zip(child_data.into_iter())
            .map(|(group, data)| {
                let (child_status, viable, child_min_cuts, child_critical_min, chain) =
                    data.expect("child key evaluated");
                let false_route_qualified = child_status == ChildStatus::Lose
                    && cheapest_viable_cost.map_or(false, |cost| group.cost <= cost);
                BranchSummary {
                    origin: group.origin,
                    dir: group.dir,
                    firing_cell: group.firing_cell,
                    cost: group.cost,
                    equivalent_count: group.equivalent_count,
                    viable,
                    child_status,
                    child_min_cuts,
                    child_critical_min,
                    losing_decision_depth: if false_route_qualified { chain } else { None },
                    false_route_qualified,
                }
            })
            .collect()
    }

    fn state_max_chain(
        &mut self,
        _board: &Board,
        cleared: Mask,
        rep: u16,
        energy: u16,
    ) -> Option<u32> {
        let key = memo_key(cleared, rep, energy);
        if let Some(entry) = self.memo.get(&key) {
            return match entry {
                Some(eval) => eval.max_cut_chain,
                None => None,
            };
        }
        None
    }

    fn build_trap_witnesses(
        &mut self,
        board: &Board,
        budget: u16,
    ) -> (Vec<TrapWitness>, Option<TrapWitness>) {
        let cleared = Mask::new();
        let root_rep = state_rep(board, cleared, board.start);
        let groups = self.group_cuts(board, cleared, root_rep, budget);
        let mut evaluated = Vec::new();
        for group in &groups {
            let child_key = memo_key(group.new_cleared, group.new_rep, budget - group.cost);
            let status = self
                .memo
                .get(&child_key)
                .and_then(|entry| entry.as_ref())
                .map(|eval| eval.status);
            evaluated.push((*group, child_key, status));
        }
        let cheapest_viable_cost = evaluated
            .iter()
            .filter(|(_, _, status)| *status == Some(NodeStatus::Win))
            .map(|(group, _, _)| group.cost)
            .min();
        let mut witnesses = Vec::new();
        for (group, _child_key, status) in evaluated {
            if status != Some(NodeStatus::Lose) {
                continue;
            }
            if cheapest_viable_cost.map_or(true, |cost| group.cost > cost) {
                continue;
            }
            let mut route = String::new();
            let Some(walk) = find_free_path(board, cleared, board.start, group.firing_cell) else {
                continue;
            };
            route.push_str(&walk);
            route.push(group.dir.route_char());
            let mut energy = budget;
            if energy < group.cost {
                continue;
            }
            energy -= group.cost;
            let mut current_cleared = group.new_cleared;
            let mut current_rep = group.new_rep;
            let mut pos = group.origin;
            let mut extra_cuts = 0u32;
            loop {
                let Some(chain) = self.state_max_chain(board, current_cleared, current_rep, energy)
                else {
                    break;
                };
                if chain == 0 {
                    break;
                }
                let groups = self.group_cuts(board, current_cleared, current_rep, energy);
                let mut chosen = None;
                for option in groups {
                    if option.cost > energy {
                        continue;
                    }
                    let child_chain = self.state_max_chain(
                        board,
                        option.new_cleared,
                        option.new_rep,
                        energy - option.cost,
                    );
                    if child_chain.map_or(false, |depth| 1 + depth == chain) {
                        chosen = Some(option);
                        break;
                    }
                }
                let Some(option) = chosen else {
                    break;
                };
                let Some(walk) = find_free_path(board, current_cleared, pos, option.firing_cell)
                else {
                    break;
                };
                route.push_str(&walk);
                route.push(option.dir.route_char());
                energy -= option.cost;
                extra_cuts += 1;
                current_cleared = option.new_cleared;
                current_rep = option.new_rep;
                pos = option.origin;
            }
            witnesses.push(TrapWitness {
                origin: group.origin,
                dir: group.dir,
                firing_cell: group.firing_cell,
                cost: group.cost,
                extra_cuts,
                remaining_energy: energy,
                route,
            });
        }
        let best = witnesses
            .iter()
            .max_by_key(|witness| witness.extra_cuts)
            .cloned();
        (witnesses, best)
    }

    fn build_witness(&self, board: &Board, budget: u16) -> Option<Witness> {
        let cleared = Mask::new();
        let root_rep = state_rep(board, cleared, board.start);
        let mut key = memo_key(cleared, root_rep, budget);
        let mut current_cleared = cleared;
        let mut pos = board.start;
        let mut energy = budget;
        let mut route = String::new();
        let mut critical_choices = 0u32;
        let mut paid_cuts = 0u32;

        loop {
            let entry = self.memo.get(&key)?.as_ref()?;
            if entry.status != NodeStatus::Win {
                return None;
            }
            match entry.chosen {
                None => {
                    let walk = find_free_path(board, current_cleared, pos, board.exit)?;
                    route.push_str(&walk);
                    break;
                }
                Some(action) => {
                    let walk = find_free_path(board, current_cleared, pos, action.firing_cell)?;
                    route.push_str(&walk);
                    route.push(action.dir.route_char());
                    if entry.local.local_critical {
                        critical_choices += 1;
                    }
                    paid_cuts += 1;
                    if energy < action.cost {
                        return None;
                    }
                    energy -= action.cost;
                    current_cleared = action.new_cleared;
                    pos = action.origin;
                    key = entry.chosen_child?;
                }
            }
        }

        Some(Witness {
            route,
            critical_choices,
            paid_cuts,
            remaining_energy: energy,
        })
    }

    fn canonical_counts(
        &self,
        board: &Board,
        budget: u16,
        route: &str,
        root_status: &RootStatus,
    ) -> Option<CanonicalCounts> {
        if !matches!(root_status, RootStatus::Win(_)) {
            return None;
        }
        let replay = replay_route(board, budget, route, true).ok()?;
        if !replay.won {
            return None;
        }
        let mut cleared = Mask::new();
        let mut counts = CanonicalCounts::default();
        for step in &replay.trace {
            if step.action != TraceAction::Cut {
                continue;
            }
            let rep = state_rep(board, cleared, step.from);
            let key = memo_key(cleared, rep, step.energy_before);
            let eval = self.memo.get(&key)?.as_ref()?;
            if eval.status != NodeStatus::Win {
                return None;
            }
            if eval.local.local_critical {
                counts.critical_choices += 1;
            }
            if eval.local.local_forced {
                counts.forced_cuts += 1;
            }
            if eval.local.viable_outcomes > 1 {
                counts.flexible_choices += 1;
            }
            counts.paid_cuts += 1;
            let mut next = cleared;
            next.union(&step.cleared_new);
            cleared = next;
        }
        Some(counts)
    }

    fn canonical_planning(
        &self,
        board: &Board,
        budget: u16,
        route: &str,
        root_status: &RootStatus,
    ) -> Option<(u32, u32)> {
        if !matches!(root_status, RootStatus::Win(_)) {
            return None;
        }
        let replay = replay_route(board, budget, route, true).ok()?;
        if !replay.won {
            return None;
        }
        let mut cleared = Mask::new();
        let mut sum_false = 0u32;
        let mut max_depth = 0u32;
        for step in &replay.trace {
            if step.action != TraceAction::Cut {
                continue;
            }
            let rep = state_rep(board, cleared, step.from);
            let key = memo_key(cleared, rep, step.energy_before);
            let eval = self.memo.get(&key)?.as_ref()?;
            if eval.status != NodeStatus::Win {
                return None;
            }
            sum_false += eval.plan.local_false_routes;
            max_depth = max_depth.max(eval.plan.local_decision_depth);
            let mut next = cleared;
            next.union(&step.cleared_new);
            cleared = next;
        }
        Some((sum_false, max_depth))
    }
}

fn replay_diagnostics(board: &Board, budget: u16, route: &str) -> Option<ReplayDiagnostics> {
    let replay = replay_route(board, budget, route, true).ok()?;
    let mut total_tiles_hit = 0u32;
    for step in &replay.trace {
        if step.action == TraceAction::Cut {
            total_tiles_hit += step.cleared_new.popcount();
        }
    }
    Some(ReplayDiagnostics {
        route: route.to_string(),
        paid_cuts: replay.paid_cuts,
        free_steps: replay.free_steps,
        revisit_steps: replay.revisit_steps,
        max_cascade_depth: replay.max_cascade_depth,
        total_tiles_hit,
    })
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct BacktrackKey {
    cleared: [u64; MASK_WORDS],
    visited: [u64; MASK_WORDS],
    pos: u16,
    energy: u16,
}

/// Prove the exact minimum number of free-walk revisits among all
/// budget-winning routes, exploring every legal walk and strike with explicit
/// position and visitation history. Bounded by `limit` accepted states;
/// hitting the bound returns `Unknown`, never a claimed trap.
pub fn prove_required_backtracking(board: &Board, budget: u16, limit: usize) -> BacktrackProof {
    require_valid_energy(budget);
    if limit == 0 {
        return BacktrackProof::Unknown { limit };
    }
    let start_state = State::initial(board, budget);
    let mut visited = Mask::new();
    visited.set(start_state.pos);
    let root_key = BacktrackKey {
        cleared: *start_state.cleared.words(),
        visited: *visited.words(),
        pos: start_state.pos,
        energy: start_state.energy,
    };
    let mut best: HashMap<BacktrackKey, u32> = HashMap::new();
    let mut heap: BinaryHeap<Reverse<(u32, usize, BacktrackKey)>> = BinaryHeap::new();
    best.insert(root_key, 0);
    heap.push(Reverse((0, 0, root_key)));
    let mut seq = 1usize;
    let mut accepted = 0usize;
    while let Some(Reverse((revisits, _, key))) = heap.pop() {
        if best.get(&key).copied() != Some(revisits) {
            continue;
        }
        accepted += 1;
        if accepted > limit {
            return BacktrackProof::Unknown { limit };
        }
        let cleared = Mask::from_words(key.cleared);
        let visited = Mask::from_words(key.visited);
        let state = State {
            pos: key.pos,
            cleared,
            energy: key.energy,
        };
        if state.pos == board.exit && state.remaining_crystals(board) == 0 {
            return BacktrackProof::ProvenMin(revisits);
        }
        // Free walk transitions.
        for dir in Dir::ALL {
            let Some(neighbor) = board.neighbors(state.pos, dir) else {
                continue;
            };
            if !state.is_open(board, neighbor) {
                continue;
            }
            let Ok(next_state) = walk_step(board, &state, dir) else {
                continue;
            };
            let mut next_visited = visited;
            let added = if next_visited.get(neighbor) { 1 } else { 0 };
            next_visited.set(neighbor);
            let next_key = BacktrackKey {
                cleared: *next_state.cleared.words(),
                visited: *next_visited.words(),
                pos: next_state.pos,
                energy: next_state.energy,
            };
            let cost = revisits.saturating_add(added);
            if best.get(&next_key).map_or(true, |&old| cost < old) {
                if best.len() >= limit {
                    return BacktrackProof::Unknown { limit };
                }
                best.insert(next_key, cost);
                heap.push(Reverse((cost, seq, next_key)));
                seq += 1;
            }
        }
        // Paid cut transitions.
        for dir in Dir::ALL {
            let Some(neighbor) = board.neighbors(state.pos, dir) else {
                continue;
            };
            let Some(tile) = board.tile(neighbor) else {
                continue;
            };
            if matches!(tile, Tile::Start | Tile::Exit | Tile::Bedrock)
                || state.is_open(board, neighbor)
            {
                continue;
            }
            let Ok(preview) = preview_strike_with_disabled(board, &state, dir, None) else {
                continue;
            };
            if preview.cost > state.energy {
                continue;
            }
            let Ok(outcome) = apply_strike_with_disabled(board, &state, dir, None) else {
                continue;
            };
            let mut next_visited = visited;
            let added = if next_visited.get(preview.origin) {
                1
            } else {
                0
            };
            next_visited.set(preview.origin);
            let next_key = BacktrackKey {
                cleared: *outcome.state.cleared.words(),
                visited: *next_visited.words(),
                pos: outcome.state.pos,
                energy: outcome.state.energy,
            };
            let cost = revisits.saturating_add(added);
            if best.get(&next_key).map_or(true, |&old| cost < old) {
                if best.len() >= limit {
                    return BacktrackProof::Unknown { limit };
                }
                best.insert(next_key, cost);
                heap.push(Reverse((cost, seq, next_key)));
                seq += 1;
            }
        }
    }
    BacktrackProof::NoWin
}

fn effect_visibility(
    board: &Board,
    min_energy: u16,
    route: &str,
    featured: Tile,
) -> (bool, Option<VisibleExample>) {
    let Ok(replay) = replay_route(board, min_energy, route, true) else {
        return (false, None);
    };
    if !replay.won {
        return (false, None);
    }
    for step in &replay.trace {
        if step.action != TraceAction::Cut {
            continue;
        }
        let cleared_count = step.cleared_new.popcount();
        if cleared_count <= 1 {
            continue;
        }
        let includes_featured = step
            .cleared_new
            .bits()
            .iter()
            .any(|&index| board.tile(index) == Some(featured));
        if !includes_featured {
            continue;
        }
        let Some(dir) = Dir::from_route_char(step.letter) else {
            continue;
        };
        return (
            true,
            Some(VisibleExample {
                step: step.step,
                origin: step.to,
                dir,
                cleared_count,
            }),
        );
    }
    (false, None)
}

fn require_valid_energy(budget: u16) {
    if let Err(err) = validate_energy(budget) {
        panic!("{err}");
    }
}

/// Adapter exposing canonical strategy counting and witness reconstruction
/// alongside the existing difficulty analysis. Preserves [`DifficultyAnalysis`]
/// behavior and outputs; state-limit interruptions are explicit statuses.
pub fn analyze_strategies(
    board: &Board,
    budget: u16,
    state_limit: usize,
) -> Result<StrategyAnalysis, String> {
    crate::search::analyze_strategies(board, budget, state_limit)
}

/// Run the existing difficulty/planning analysis together with bounded
/// one-energy recovery analysis. Existing analysis outputs and structs are
/// unchanged.
pub fn analyze_board_with_recovery(
    board: &Board,
    budget: u16,
    featured: Option<Tile>,
    options: &AnalysisOptions,
    recovery_options: RecoveryOptions,
) -> Result<(DifficultyAnalysis, RecoveryReport), String> {
    let recovery = recovery::analyze_recoveries_with_options(board, budget, recovery_options)?;
    let analysis = analyze_board(board, budget, featured, options);
    Ok((analysis, recovery))
}

/// Analyze a board at `budget` with the default search limits.
pub fn analyze_budget(board: &Board, budget: u16, featured: Option<Tile>) -> DifficultyAnalysis {
    analyze_board(board, budget, featured, &AnalysisOptions::default())
}

/// Analyze a board at `budget` with explicit per-pass limits.
pub fn analyze_board(
    board: &Board,
    budget: u16,
    featured: Option<Tile>,
    options: &AnalysisOptions,
) -> DifficultyAnalysis {
    require_valid_energy(budget);
    let optimal = solve_board_with_limit(board, options.optimal_limit);
    analyze_board_with_known_optimal(board, budget, featured, options, optimal)
}

/// Analyze a board at `budget` reusing an already computed optimal solve with
/// the same `options.optimal_limit`. The reported optimal status and minimum
/// are taken from `optimal` instead of solving the minimum pass twice.
pub fn analyze_board_with_known_optimal(
    board: &Board,
    budget: u16,
    featured: Option<Tile>,
    options: &AnalysisOptions,
    optimal: SolveResult,
) -> DifficultyAnalysis {
    require_valid_energy(budget);
    let (minimum, canonical_route, optimal_incomplete) = match &optimal.status {
        SolveStatus::Solved { min_energy, route } => {
            (Some(*min_energy), Some(route.clone()), false)
        }
        SolveStatus::Limit { .. } => (None, None, true),
        SolveStatus::Impossible => (None, None, false),
    };
    let shortfall = minimum.map_or(false, |min| min > budget);

    let mut analyzer = Analyzer::new(board, options.analysis_limit, true);
    let root_cleared = Mask::new();
    let root_rep = state_rep(board, root_cleared, board.start);
    let root_eval = analyzer.eval(board, root_cleared, root_rep, budget);
    let root_plan = root_eval.plan;
    let analysis_pairs = analyzer.memo.len();
    let root_status = match root_eval.status {
        NodeStatus::Win => RootStatus::Win(root_eval.metrics),
        NodeStatus::Lose => RootStatus::Lose,
        NodeStatus::Unknown => RootStatus::Unknown,
    };
    let metrics = match root_status {
        RootStatus::Win(node_metrics) => Some(node_metrics),
        RootStatus::Lose | RootStatus::Unknown => None,
    };
    let root_branches = analyzer.root_branches(board, root_cleared, root_rep, budget);
    let witness = if matches!(root_status, RootStatus::Win(_)) {
        analyzer.build_witness(board, budget)
    } else {
        None
    };
    let canonical = match &canonical_route {
        Some(route) => analyzer.canonical_counts(board, budget, route, &root_status),
        None => None,
    };
    let canonical_planning = match &canonical_route {
        Some(route) => analyzer.canonical_planning(board, budget, route, &root_status),
        None => None,
    };
    let planning = if matches!(root_status, RootStatus::Win(_)) {
        let (root_false_route_witnesses, root_trap_witness) =
            analyzer.build_trap_witnesses(board, budget);
        PlanningMetrics {
            root_false_routes: root_plan.local_false_routes,
            root_false_route_cuts: root_plan.local_false_route_cuts,
            root_decision_depth: root_trap_witness
                .as_ref()
                .map_or(root_plan.local_decision_depth, |w| w.extra_cuts),
            root_trap_witness,
            root_false_route_witnesses,
            false_routes_min: root_plan.false_routes_min,
            false_routes_max: root_plan.false_routes_max,
            decision_depth_min: root_plan.decision_depth_min,
            decision_depth_max: root_plan.decision_depth_max,
            cascade_depth_min: root_plan.cascade_depth_min,
            cascade_depth_max: root_plan.cascade_depth_max,
            canonical_false_routes: canonical_planning.map_or(0, |(f, _)| f),
            canonical_decision_depth: canonical_planning.map_or(0, |(_, d)| d),
        }
    } else {
        PlanningMetrics::default()
    };
    let replay_diag = match &canonical_route {
        Some(route) => replay_diagnostics(board, budget, route),
        None => None,
    };
    let required_backtracking = match options.backtracking_limit {
        Some(limit) => prove_required_backtracking(board, budget, limit),
        None => BacktrackProof::NotRequested,
    };
    let cache_hits = analyzer.enumerator.cache_hits();
    let cache_misses = analyzer.enumerator.cache_misses();
    let flood_fills = analyzer.enumerator.flood_fills();

    let (visible, visible_example) = match (featured, minimum, canonical_route.as_deref()) {
        (Some(tile), Some(min_energy), Some(route)) => {
            effect_visibility(board, min_energy, route, tile)
        }
        _ => (false, None),
    };

    let mut incomplete_passes = Vec::new();
    if optimal_incomplete {
        incomplete_passes.push(ProofPass::Optimal);
    }
    if analyzer.incomplete {
        incomplete_passes.push(ProofPass::Analysis);
    }

    let effect = match featured {
        None => EffectReport {
            featured: None,
            visible,
            visible_example,
            status: EffectStatus::NotRequested,
            disabled_min_energy: None,
            disabled_limit: None,
            disabled_result: None,
        },
        Some(tile) => {
            let disabled_result =
                solve_board_with_disabled_effect(board, tile, options.disabled_limit);
            let (status, disabled_min_energy, disabled_limit) = match &disabled_result.status {
                SolveStatus::Solved { min_energy, .. } => {
                    if *min_energy <= budget {
                        (
                            EffectStatus::Optional {
                                min_energy: *min_energy,
                            },
                            Some(*min_energy),
                            None,
                        )
                    } else {
                        (EffectStatus::Required, Some(*min_energy), None)
                    }
                }
                SolveStatus::Impossible => (EffectStatus::Required, None, None),
                SolveStatus::Limit { limit } => (
                    EffectStatus::Inconclusive { limit: *limit },
                    None,
                    Some(*limit),
                ),
            };
            if matches!(status, EffectStatus::Inconclusive { .. }) {
                incomplete_passes.push(ProofPass::Disabled);
            }
            EffectReport {
                featured: Some(tile),
                visible,
                visible_example,
                status,
                disabled_min_energy,
                disabled_limit,
                disabled_result: Some(disabled_result),
            }
        }
    };

    DifficultyAnalysis {
        minimum,
        budget,
        shortfall,
        optimal_status: optimal.status,
        optimal_incomplete,
        root_status,
        metrics,
        root_branches,
        canonical,
        canonical_route,
        witness,
        effect,
        incomplete_passes,
        analysis_pairs,
        planning,
        replay_diagnostics: replay_diag,
        required_backtracking,
        enumeration_cache_hits: cache_hits,
        enumeration_cache_misses: cache_misses,
        enumeration_flood_fills: flood_fills,
    }
}

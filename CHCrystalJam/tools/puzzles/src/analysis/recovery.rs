//! Bounded one-energy recovery analysis.
//!
//! Along the canonical minimum-energy route, inspect every legal paid cut
//! from each paid-decision state (including strike origins reached by free
//! walking inside the current component). A deviation is a proven recoverable
//! one-energy mistake only when its prefix spend `P`, deviation cost `C`, and
//! exact minimum continuation `R` satisfy `P + C + R == M + 1` and the total
//! fits the playable budget `B`.
//!
//! Continuation proofs are bounded shared-solver searches cached by canonical
//! resulting state `(cleared mask, reachable component representative)`.
//! Any capped continuation is excluded and reported as partial coverage; it is
//! never counted as a recovery.

use std::collections::HashMap;

use crate::rules::{replay_route, validate_energy, Board, Dir, Mask, TraceAction, MASK_WORDS};
use crate::search::{
    solve_board_with_limit, solve_from_cleared_with_limit, state_rep, CutEnumerator, SolveStatus,
    DEFAULT_SEARCH_LIMIT,
};

/// Default cap on accepted states for the optimal proof and each cached suffix
/// continuation proof.
pub const DEFAULT_RECOVERY_LIMIT: usize = DEFAULT_SEARCH_LIMIT;

/// Options for bounded recovery analysis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveryOptions {
    /// State cap applied to the canonical optimal solve and to each distinct
    /// suffix continuation proof. Hitting it yields partial coverage.
    pub state_limit: usize,
}

impl Default for RecoveryOptions {
    fn default() -> Self {
        RecoveryOptions {
            state_limit: DEFAULT_RECOVERY_LIMIT,
        }
    }
}

/// Explicit coverage status for the recovery analysis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryStatus {
    /// The canonical minimum was proved and every inspected choice's suffix
    /// continuation was resolved exactly (solved or proved impossible).
    Complete,
    /// At least one bounded optimal or continuation search hit the state cap.
    /// Capped choices are unproven and excluded from recoveries.
    Partial { limit: usize },
}

/// One canonical paid-cut decision state along the proven optimal route.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryDecision {
    /// Zero-based index of the canonical paid cut (0 = first cut).
    pub index: usize,
    /// Canonical route prefix ending at `position` before the canonical cut.
    pub prefix_route: String,
    /// Energy spent by `prefix_route`.
    pub prefix_spend: u16,
    /// Cleared mask before the canonical cut.
    pub cleared: Mask,
    /// Position after replaying `prefix_route`.
    pub position: u16,
    /// Origin tile of the canonical paid cut.
    pub canonical_origin: u16,
    /// Direction of the canonical paid cut.
    pub canonical_dir: Dir,
    /// Energy cost of the canonical paid cut.
    pub canonical_cost: u16,
    /// Unique legal paid choices inspected at this decision.
    pub choices_checked: usize,
    /// Proven one-energy recoveries counted at this decision.
    pub recoveries: usize,
    /// Choices whose continuation proof hit the state cap.
    pub capped_choices: usize,
}

/// One proven one-energy mistake that can still win within the budget.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryExample {
    /// Zero-based canonical decision index where the deviation occurs.
    pub decision: usize,
    /// Canonical prefix route before the deviating paid cut.
    pub prefix_route: String,
    /// Energy spent by `prefix_route`.
    pub prefix_spend: u16,
    /// Canonical state before the deviating cut.
    pub cleared_before: Mask,
    /// Position after replaying `prefix_route`.
    pub position: u16,
    /// Origin cell of the deviating paid cut.
    pub origin: u16,
    /// Direction of the deviating paid cut.
    pub dir: Dir,
    /// Free-walk-reachable firing cell used for the deviating strike.
    pub firing_cell: u16,
    /// Energy cost of the deviation.
    pub deviation_cost: u16,
    /// Resulting canonical cleared mask after the deviation.
    pub result_cleared: Mask,
    /// Canonical representative of the resulting reachable component.
    pub result_rep: u16,
    /// Proven exact minimum continuation energy from the resulting state.
    pub continuation_cost: u16,
    /// Proven minimum continuation route from the deviation's resulting
    /// position (`origin`) to the exit.
    pub continuation_route: String,
    /// Complete replayable UDLR route from the start.
    pub route: String,
    /// Exact total spend verified by replay, equal to `M + 1`.
    pub total_spend: u16,
}

/// Result of bounded one-energy recovery analysis.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryReport {
    /// Playable budget `B`.
    pub budget: u16,
    /// Proven minimum energy `M`, when the optimal proof completed.
    pub minimum: Option<u16>,
    /// Status of the canonical optimal solve.
    pub optimal_status: SolveStatus,
    /// Canonical optimal route when `optimal_status` is solved.
    pub canonical_route: Option<String>,
    /// Canonical paid-decision states inspected along that route.
    pub decisions: Vec<RecoveryDecision>,
    /// Number of canonical paid decisions inspected.
    pub decisions_checked: usize,
    /// Number of distinct legal paid choices inspected across decisions.
    pub choices_checked: usize,
    /// Proven recoverable one-energy mistakes.
    pub recoveries: Vec<RecoveryExample>,
    /// Choices excluded because their continuation proof hit the state cap.
    pub unproven_choices: usize,
    /// Distinct suffix states whose continuation proof hit the state cap.
    pub capped_suffixes: usize,
    /// Cached suffix continuation proof hits.
    pub suffix_cache_hits: usize,
    /// Cached suffix continuation proof misses.
    pub suffix_cache_misses: usize,
    /// Explicit complete/partial coverage status.
    pub status: RecoveryStatus,
}

impl RecoveryReport {
    /// True only when every proof needed for the report completed within cap.
    pub fn is_complete(&self) -> bool {
        matches!(self.status, RecoveryStatus::Complete)
    }

    /// Number of proven recoverable examples.
    pub fn recovery_count(&self) -> usize {
        self.recoveries.len()
    }
}

type SuffixKey = ([u64; MASK_WORDS], u16);
type ChoiceKey = ([u64; MASK_WORDS], u16, u16);

#[derive(Clone, Debug, PartialEq, Eq)]
enum SuffixProof {
    Solved { min_energy: u16, route: String },
    Impossible,
    Limit,
}

fn prove_suffix(
    board: &Board,
    cleared: Mask,
    rep: u16,
    limit: usize,
    cache: &mut HashMap<SuffixKey, SuffixProof>,
    cache_hits: &mut usize,
    cache_misses: &mut usize,
) -> SuffixProof {
    let key = (*cleared.words(), rep);
    if let Some(cached) = cache.get(&key) {
        *cache_hits += 1;
        return cached.clone();
    }
    *cache_misses += 1;
    let proof = match solve_from_cleared_with_limit(board, cleared, rep, limit).status {
        SolveStatus::Solved { min_energy, route } => SuffixProof::Solved { min_energy, route },
        SolveStatus::Impossible => SuffixProof::Impossible,
        SolveStatus::Limit { .. } => SuffixProof::Limit,
    };
    cache.insert(key, proof.clone());
    proof
}

fn empty_report(
    budget: u16,
    minimum: Option<u16>,
    optimal_status: SolveStatus,
    canonical_route: Option<String>,
    status: RecoveryStatus,
) -> RecoveryReport {
    RecoveryReport {
        budget,
        minimum,
        optimal_status,
        canonical_route,
        decisions: Vec::new(),
        decisions_checked: 0,
        choices_checked: 0,
        recoveries: Vec::new(),
        unproven_choices: 0,
        capped_suffixes: 0,
        suffix_cache_hits: 0,
        suffix_cache_misses: 0,
        status,
    }
}

/// Analyze bounded one-energy recoverable mistakes along the canonical
/// optimal route using a single state cap for the optimal and suffix proofs.
pub fn analyze_recoveries(
    board: &Board,
    budget: u16,
    state_limit: usize,
) -> Result<RecoveryReport, String> {
    analyze_recoveries_with_options(board, budget, RecoveryOptions { state_limit })
}

/// Analyze bounded one-energy recoverable mistakes along the canonical
/// optimal route.
pub fn analyze_recoveries_with_options(
    board: &Board,
    budget: u16,
    options: RecoveryOptions,
) -> Result<RecoveryReport, String> {
    if validate_energy(budget).is_err() {
        return Err("budget must be between 1 and 254".into());
    }
    let limit = options.state_limit;
    let optimal = solve_board_with_limit(board, limit);
    let optimal_status = optimal.status.clone();
    let (minimum, canonical_route) = match &optimal.status {
        SolveStatus::Solved { min_energy, route } => (Some(*min_energy), Some(route.clone())),
        SolveStatus::Impossible => {
            return Ok(empty_report(
                budget,
                None,
                optimal_status,
                None,
                RecoveryStatus::Complete,
            ));
        }
        SolveStatus::Limit { limit } => {
            return Ok(empty_report(
                budget,
                None,
                optimal_status,
                None,
                RecoveryStatus::Partial { limit: *limit },
            ));
        }
    };
    let min_energy = minimum.expect("solved minimum");
    let canonical_route = canonical_route.expect("solved route");
    // A one-energy mistake spends M + 1, so a budget of at most M can never
    // fit one, regardless of how much spare energy a heuristic might imagine.
    if budget <= min_energy {
        return Ok(empty_report(
            budget,
            minimum,
            optimal_status,
            Some(canonical_route),
            RecoveryStatus::Complete,
        ));
    }

    let canonical_replay = replay_route(board, u16::MAX, &canonical_route, true)
        .map_err(|err| format!("canonical optimal route failed to replay: {err}"))?;
    if !canonical_replay.won || canonical_replay.spent != min_energy {
        return Err("canonical optimal route did not verify".into());
    }

    let target_total = min_energy + 1;
    let mut partial = false;
    let mut decisions = Vec::new();
    let mut recoveries = Vec::new();
    let mut choices_checked = 0usize;
    let mut unproven_choices = 0usize;
    let mut suffix_cache: HashMap<SuffixKey, SuffixProof> = HashMap::new();
    let mut suffix_cache_hits = 0usize;
    let mut suffix_cache_misses = 0usize;
    let mut enumerator = CutEnumerator::default();

    let mut cleared = Mask::new();
    let mut spent = 0u16;
    for step in &canonical_replay.trace {
        if step.action != TraceAction::Cut {
            continue;
        }
        let decision_index = decisions.len();
        let prefix_route: String = canonical_route.chars().take(step.step).collect();
        let position = step.from;
        let canonical_dir = Dir::from_route_char(step.letter)
            .ok_or_else(|| "canonical route contained an invalid direction".to_string())?;
        let rep = state_rep(board, cleared, position);
        let max_deviation_cost = target_total - spent;
        let cuts = enumerator.enumerate(board, cleared, rep, max_deviation_cost, None);

        // Equivalent choices at the same decision share resulting canonical
        // state and cost. Keep the first deterministic enumeration order, but
        // never collapse cost-distinct ways to reach the same outcome.
        let mut seen: HashMap<ChoiceKey, usize> = HashMap::new();
        let mut choices = Vec::new();
        for cut in cuts {
            let key = (*cut.new_cleared.words(), cut.new_rep, cut.cost);
            if let std::collections::hash_map::Entry::Vacant(entry) = seen.entry(key) {
                entry.insert(choices.len());
                choices.push(cut);
            }
        }

        let mut decision_recoveries = 0usize;
        let mut decision_capped = 0usize;
        for choice in &choices {
            choices_checked += 1;
            let target_continuation = target_total - spent - choice.cost;
            let proof = prove_suffix(
                board,
                choice.new_cleared,
                choice.new_rep,
                limit,
                &mut suffix_cache,
                &mut suffix_cache_hits,
                &mut suffix_cache_misses,
            );
            match proof {
                SuffixProof::Limit => {
                    partial = true;
                    unproven_choices += 1;
                    decision_capped += 1;
                }
                SuffixProof::Impossible => {}
                SuffixProof::Solved {
                    min_energy: continuation_cost,
                    route: suffix_route,
                } => {
                    if continuation_cost != target_continuation {
                        continue;
                    }
                    let total_spend = spent + choice.cost + continuation_cost;
                    if total_spend != target_total || total_spend > budget {
                        continue;
                    }
                    let Some(walk_to_firing) =
                        crate::search::find_free_path(board, cleared, position, choice.firing_cell)
                    else {
                        continue;
                    };
                    let Some(origin_to_rep) = crate::search::find_free_path(
                        board,
                        choice.new_cleared,
                        choice.origin,
                        choice.new_rep,
                    ) else {
                        continue;
                    };
                    let mut continuation_route =
                        String::with_capacity(origin_to_rep.len() + suffix_route.len());
                    continuation_route.push_str(&origin_to_rep);
                    continuation_route.push_str(&suffix_route);
                    let mut route = String::with_capacity(
                        prefix_route.len() + walk_to_firing.len() + 1 + continuation_route.len(),
                    );
                    route.push_str(&prefix_route);
                    route.push_str(&walk_to_firing);
                    route.push(choice.dir.route_char());
                    route.push_str(&continuation_route);
                    let Ok(replay) = replay_route(board, budget, &route, true) else {
                        continue;
                    };
                    if !replay.won || replay.spent != total_spend {
                        continue;
                    }
                    recoveries.push(RecoveryExample {
                        decision: decision_index,
                        prefix_route: prefix_route.clone(),
                        prefix_spend: spent,
                        cleared_before: cleared,
                        position,
                        origin: choice.origin,
                        dir: choice.dir,
                        firing_cell: choice.firing_cell,
                        deviation_cost: choice.cost,
                        result_cleared: choice.new_cleared,
                        result_rep: choice.new_rep,
                        continuation_cost,
                        continuation_route,
                        route,
                        total_spend,
                    });
                    decision_recoveries += 1;
                }
            }
        }

        decisions.push(RecoveryDecision {
            index: decision_index,
            prefix_route,
            prefix_spend: spent,
            cleared,
            position,
            canonical_origin: step.to,
            canonical_dir,
            canonical_cost: step.cost,
            choices_checked: choices.len(),
            recoveries: decision_recoveries,
            capped_choices: decision_capped,
        });

        cleared.union(&step.cleared_new);
        spent += step.cost;
    }

    let capped_suffixes = suffix_cache
        .values()
        .filter(|proof| matches!(proof, SuffixProof::Limit))
        .count();
    let decisions_checked = decisions.len();
    let status = if partial {
        RecoveryStatus::Partial { limit }
    } else {
        RecoveryStatus::Complete
    };
    Ok(RecoveryReport {
        budget,
        minimum,
        optimal_status,
        canonical_route: Some(canonical_route),
        decisions,
        decisions_checked,
        choices_checked,
        recoveries,
        unproven_choices,
        capped_suffixes,
        suffix_cache_hits,
        suffix_cache_misses,
        status,
    })
}

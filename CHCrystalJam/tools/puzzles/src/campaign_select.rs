//! Deterministic late-game selection and recipe adapter.
//!
//! This module consumes the opt-in late-game campaign construction and proves
//! every emitted board independently before setting its playable budget:
//!
//! 1. [`solve_board_with_limit`] proves the minimum `M` at an explicit cap.
//! 2. [`CampaignPolicy::budget_for_minimum`] computes `B = M + spare`.
//! 3. [`analyze_strategies`] and [`analyze_recoveries`] run against `B` with
//!    explicit state caps.
//! 4. Every accepted witness route replays on the emitted board through the
//!    shared rules and matches its reported spend.
//!
//! The legacy Expert, Bonus, chambers, scaling and selection recipes are not
//! changed. For Standard/Strict selection the adapter can make a minimal
//! deterministic dead-end augmentation to a campaign candidate (a Bedrock or
//! Tunnel cell adjacent to the planned corridor becomes an optional Dirt cut)
//! and then re-proves the augmented board from scratch. Raw candidates and
//! augmented candidates obey exactly the same qualification rules; a raw
//! misleading-spare candidate is still rejected by [`qualify_board`] and
//! [`qualify_candidate`].

use std::collections::{BTreeMap, HashSet};
use std::fmt;

use crate::analysis::recovery::{analyze_recoveries, RecoveryExample, RecoveryStatus};
use crate::analysis::{analyze_board_with_known_optimal, AnalysisOptions, ProofPass, RootStatus};
use crate::campaign::{
    generate_attempts, CampaignAttemptOutcome, CampaignCandidate, CampaignError,
    CampaignProofStatus, CampaignSpec, ChainEvidence, ConstructionReason, CAMPAIGN_SEARCH_CAP,
};
use crate::pack::fnv1a64;
use crate::policy::{
    CampaignBand, CampaignPolicy, Gem, GemSet, PolicyError, SelectionMode, StrategyBand,
};
use crate::rules::{
    preview_strike, replay_route, Board, BoardError, Dir, State, Tile, TraceAction, MAX_ENERGY,
};
use crate::search::{
    analyze_strategies, solve_board_with_limit, MinimumStatus, SolveResult, SolveStatus,
    StrategyStatus, DEFAULT_SEARCH_LIMIT,
};
use crate::selection::canonical_board_key;

/// Stable identity of the late-game selection recipe.
pub const LATE_SELECTION_RECIPE: &str = "late-selection";
/// Version of the late-game selection recipe and evidence shapes.
pub const LATE_SELECTION_RECIPE_VERSION: u32 = 1;
/// Default state cap for independent minimum proofs.
pub const DEFAULT_LATE_PROOF_LIMIT: usize = CAMPAIGN_SEARCH_CAP;
/// Default state cap for canonical strategy counting and reconstruction.
pub const DEFAULT_LATE_STRATEGY_LIMIT: usize = 200_000;
/// Default state cap for bounded one-energy recovery analysis.
pub const DEFAULT_LATE_RECOVERY_LIMIT: usize = 200_000;
/// Default state cap for the optional bounded difficulty analysis pass.
pub const DEFAULT_LATE_ANALYSIS_LIMIT: usize = 60_000;
/// Default state cap for the optional disabled-effect pass (not requested by
/// default; kept explicit in options).
pub const DEFAULT_LATE_DISABLED_LIMIT: usize = DEFAULT_SEARCH_LIMIT;
/// Default bound on deterministic augmentation placements tried per attempt.
pub const DEFAULT_MAX_ADAPTATION_TRIALS: usize = 64;

/// Explicit search limits and recipe switches for late-game selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LateSelectionOptions {
    /// State cap for the independent `M` proof.
    pub proof_limit: usize,
    /// State cap for strategy counting and witness reconstruction.
    pub strategy_limit: usize,
    /// State cap for bounded recovery analysis (optimal and suffix proofs).
    pub recovery_limit: usize,
    /// State cap for the optional bounded difficulty analysis pass.
    pub analysis_limit: usize,
    /// State cap for the disabled-effect pass if ever requested (reserved).
    pub disabled_limit: usize,
    /// Whether to run the optional bounded difficulty analysis pass.
    pub include_difficulty_analysis: bool,
    /// Whether Standard/Strict selection may derive a deterministic augmented
    /// candidate from a purely misleading-spare campaign candidate.
    pub allow_recipe_adaptation: bool,
    /// Maximum augmentation placements tried per attempt.
    pub max_adaptation_trials: usize,
}

impl Default for LateSelectionOptions {
    fn default() -> Self {
        LateSelectionOptions {
            proof_limit: DEFAULT_LATE_PROOF_LIMIT,
            strategy_limit: DEFAULT_LATE_STRATEGY_LIMIT,
            recovery_limit: DEFAULT_LATE_RECOVERY_LIMIT,
            analysis_limit: DEFAULT_LATE_ANALYSIS_LIMIT,
            disabled_limit: DEFAULT_LATE_DISABLED_LIMIT,
            include_difficulty_analysis: true,
            allow_recipe_adaptation: true,
            max_adaptation_trials: DEFAULT_MAX_ADAPTATION_TRIALS,
        }
    }
}

/// Stable selection rejection reasons in deterministic count order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum SelectionRejectionReason {
    InvalidBoard = 0,
    UnsupportedBand,
    InvalidPolicy,
    BoardPolicyMismatch,
    ProofLimit,
    ProofImpossible,
    ProofMismatch,
    CandidateProofStatus,
    CandidateMismatch,
    BudgetOverflow,
    BudgetMismatch,
    StrategyLimit,
    StrategyIncomplete,
    RecoveryLimit,
    RecoveryIncomplete,
    RecoveryMismatch,
    Unqualified,
    MissingBandSpecial,
    ExpertSpecialPresent,
    ChainMissing,
    ChainMismatch,
    WitnessMissing,
    WitnessReplayFailed,
    Duplicate,
    AdaptationFailed,
}

impl SelectionRejectionReason {
    pub const ALL: [SelectionRejectionReason; 25] = [
        SelectionRejectionReason::InvalidBoard,
        SelectionRejectionReason::UnsupportedBand,
        SelectionRejectionReason::InvalidPolicy,
        SelectionRejectionReason::BoardPolicyMismatch,
        SelectionRejectionReason::ProofLimit,
        SelectionRejectionReason::ProofImpossible,
        SelectionRejectionReason::ProofMismatch,
        SelectionRejectionReason::CandidateProofStatus,
        SelectionRejectionReason::CandidateMismatch,
        SelectionRejectionReason::BudgetOverflow,
        SelectionRejectionReason::BudgetMismatch,
        SelectionRejectionReason::StrategyLimit,
        SelectionRejectionReason::StrategyIncomplete,
        SelectionRejectionReason::RecoveryLimit,
        SelectionRejectionReason::RecoveryIncomplete,
        SelectionRejectionReason::RecoveryMismatch,
        SelectionRejectionReason::Unqualified,
        SelectionRejectionReason::MissingBandSpecial,
        SelectionRejectionReason::ExpertSpecialPresent,
        SelectionRejectionReason::ChainMissing,
        SelectionRejectionReason::ChainMismatch,
        SelectionRejectionReason::WitnessMissing,
        SelectionRejectionReason::WitnessReplayFailed,
        SelectionRejectionReason::Duplicate,
        SelectionRejectionReason::AdaptationFailed,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SelectionRejectionReason::InvalidBoard => "invalid-board",
            SelectionRejectionReason::UnsupportedBand => "unsupported-band",
            SelectionRejectionReason::InvalidPolicy => "invalid-policy",
            SelectionRejectionReason::BoardPolicyMismatch => "board-policy-mismatch",
            SelectionRejectionReason::ProofLimit => "proof-limit",
            SelectionRejectionReason::ProofImpossible => "proof-impossible",
            SelectionRejectionReason::ProofMismatch => "proof-mismatch",
            SelectionRejectionReason::CandidateProofStatus => "candidate-proof-status",
            SelectionRejectionReason::CandidateMismatch => "candidate-mismatch",
            SelectionRejectionReason::BudgetOverflow => "budget-overflow",
            SelectionRejectionReason::BudgetMismatch => "budget-mismatch",
            SelectionRejectionReason::StrategyLimit => "strategy-limit",
            SelectionRejectionReason::StrategyIncomplete => "strategy-incomplete",
            SelectionRejectionReason::RecoveryLimit => "recovery-limit",
            SelectionRejectionReason::RecoveryIncomplete => "recovery-incomplete",
            SelectionRejectionReason::RecoveryMismatch => "recovery-mismatch",
            SelectionRejectionReason::Unqualified => "unqualified",
            SelectionRejectionReason::MissingBandSpecial => "missing-band-special",
            SelectionRejectionReason::ExpertSpecialPresent => "expert-special-present",
            SelectionRejectionReason::ChainMissing => "chain-missing",
            SelectionRejectionReason::ChainMismatch => "chain-mismatch",
            SelectionRejectionReason::WitnessMissing => "witness-missing",
            SelectionRejectionReason::WitnessReplayFailed => "witness-replay-failed",
            SelectionRejectionReason::Duplicate => "duplicate",
            SelectionRejectionReason::AdaptationFailed => "adaptation-failed",
        }
    }
}

impl fmt::Display for SelectionRejectionReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Explicit single-board/candidate rejection with a stable reason and detail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionRejection {
    pub reason: SelectionRejectionReason,
    pub detail: String,
}

impl SelectionRejection {
    fn new(reason: SelectionRejectionReason, detail: impl Into<String>) -> SelectionRejection {
        SelectionRejection {
            reason,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for SelectionRejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.reason, self.detail)
    }
}

impl std::error::Error for SelectionRejection {}

/// Which criterion or criteria qualified an accepted board.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct QualificationCriteria {
    /// Standard criterion (a): at least two distinct winning strategies within
    /// the playable budget `B`.
    pub multiple_strategies: bool,
    /// Proven one-energy recovery example within `B`.
    pub proven_recovery: bool,
    /// Strict profile required a proven recovery example.
    pub strict_recovery: bool,
    /// Tight/exact profile (spare 0, `B == M`) accepted on complete proof.
    pub tight_exact: bool,
}

impl QualificationCriteria {
    /// Stable labels for every criterion that qualified the board.
    pub fn labels(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.multiple_strategies {
            out.push("multiple-strategies");
        }
        if self.proven_recovery {
            out.push("proven-recovery");
        }
        if self.strict_recovery {
            out.push("strict-recovery");
        }
        if self.tight_exact {
            out.push("tight-exact");
        }
        out
    }
}

/// Proven minimum-energy proof evidence from the independent solve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofEvidence {
    pub limit: usize,
    pub states: usize,
    pub expansions: usize,
    pub reinsertions: usize,
    pub bound_checks: usize,
    pub bound_pruned: usize,
    pub minimum_route: String,
    pub planned_route_verified: bool,
}

/// One replay-verified witness route.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WitnessRoute {
    pub route: String,
    pub spend: u16,
    pub optimal: bool,
    pub paid_cuts: u32,
}

/// Strategy counting status and witnesses against the final budget `B`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyEvidence {
    pub budget: u16,
    pub minimum: MinimumStatus,
    pub status: StrategyStatus,
    pub counts_incomplete: bool,
    pub counts_saturated: bool,
    pub within_budget_plans: u32,
    pub optimal_plans: u32,
    pub winning_openings: u32,
    pub optimal_openings: u32,
    pub states: usize,
    pub routes_saved: usize,
    pub primary: WitnessRoute,
    pub alternatives: Vec<WitnessRoute>,
}

impl StrategyEvidence {
    /// Primary plus up to three alternatives.
    pub fn routes(&self) -> Vec<&WitnessRoute> {
        let mut out = Vec::with_capacity(1 + self.alternatives.len());
        out.push(&self.primary);
        out.extend(self.alternatives.iter());
        out
    }
}

/// One replay-verified proven recovery witness.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryWitness {
    pub decision: usize,
    pub prefix_route: String,
    pub prefix_spend: u16,
    pub deviation_cost: u16,
    pub continuation_cost: u16,
    pub total_spend: u16,
    pub route: String,
}

impl RecoveryWitness {
    fn from_example(example: &RecoveryExample) -> RecoveryWitness {
        RecoveryWitness {
            decision: example.decision,
            prefix_route: example.prefix_route.clone(),
            prefix_spend: example.prefix_spend,
            deviation_cost: example.deviation_cost,
            continuation_cost: example.continuation_cost,
            total_spend: example.total_spend,
            route: example.route.clone(),
        }
    }
}

/// Bounded recovery analysis status, coverage and proven examples.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryEvidence {
    pub budget: u16,
    pub minimum: Option<u16>,
    pub status: RecoveryStatus,
    pub complete: bool,
    pub decisions_checked: usize,
    pub choices_checked: usize,
    pub recovery_count: usize,
    pub unproven_choices: usize,
    pub capped_suffixes: usize,
    pub suffix_cache_hits: usize,
    pub suffix_cache_misses: usize,
    pub examples: Vec<RecoveryWitness>,
}

/// Opening-diversity metrics from the canonical strategy analysis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpeningMetrics {
    pub winning_openings: u32,
    pub optimal_openings: u32,
}

/// Explicit status of the optional bounded difficulty analysis pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnalysisStatus {
    Complete,
    Limit { limit: usize },
    Incomplete,
    NotRun,
}

impl AnalysisStatus {
    pub fn label(self) -> &'static str {
        match self {
            AnalysisStatus::Complete => "complete",
            AnalysisStatus::Limit { .. } => "limit",
            AnalysisStatus::Incomplete => "incomplete",
            AnalysisStatus::NotRun => "not-run",
        }
    }
}

/// Bounded difficulty analysis evidence. Analysis is supplementary and never
/// substitutes for the mandatory minimum/strategy/recovery/chain proofs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DifficultyAnalysisEvidence {
    pub status: AnalysisStatus,
    pub limit: usize,
    pub root: &'static str,
    pub min_cuts: Option<u32>,
    pub max_cuts: Option<u32>,
    pub critical_min: Option<u32>,
    pub longest_forced_run: Option<u32>,
    pub canonical_paid_cuts: Option<u32>,
    pub canonical_critical_choices: Option<u32>,
    pub analysis_pairs: usize,
    pub incomplete_passes: Vec<ProofPass>,
}

/// Difficulty metrics recorded for each accepted board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DifficultyMetrics {
    pub minimum: u16,
    pub budget: u16,
    pub spare: u32,
    pub mode: SelectionMode,
    pub optimal_plans: u32,
    pub within_budget_plans: u32,
    pub winning_openings: u32,
    pub optimal_openings: u32,
    pub counts_saturated: bool,
    pub primary_paid_cuts: u32,
    pub route_paid_cuts_min: u32,
    pub route_paid_cuts_max: u32,
    pub strategy_band: Option<StrategyBand>,
    pub analysis: DifficultyAnalysisEvidence,
}

/// Verified meaningful new-gem interaction metrics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewGemEvidence {
    pub featured: Gem,
    pub featured_tile: Tile,
    pub trigger: Gem,
    pub trigger_tile: Tile,
    pub cost_saved: Option<u16>,
    pub route_step: usize,
    pub linked_cost: u16,
    pub linked_hits: u32,
    pub direct_cost: u16,
    pub direct_hits: u32,
    pub cascade_depth: u32,
    pub chain: ChainEvidence,
}

/// Deterministic board augmentation applied by the selection recipe adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecipeAdaptation {
    pub kind: &'static str,
    pub cell: u16,
    pub row: u16,
    pub col: u16,
    pub from_tile: Tile,
    pub to_tile: Tile,
    pub base_minimum: u16,
    pub base_planned_spend: u16,
}

/// Complete structured evidence for one accepted late-game board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QualifiedBoard {
    pub level: u32,
    pub band: CampaignBand,
    pub difficulty: &'static str,
    pub mode: SelectionMode,
    pub spare: u32,
    pub width: u16,
    pub height: u16,
    pub rows: Vec<String>,
    pub gems_used: GemSet,
    pub minimum: u16,
    pub budget: u16,
    pub proof: ProofEvidence,
    pub strategy: StrategyEvidence,
    pub recovery: RecoveryEvidence,
    pub criteria: QualificationCriteria,
    pub new_gem: Option<NewGemEvidence>,
    pub opening_metrics: OpeningMetrics,
    pub difficulty_metrics: DifficultyMetrics,
    pub canonical_key: Vec<u8>,
    pub digest: u64,
    pub seed: Option<u32>,
    pub attempt: Option<u32>,
    pub recipe_version: u32,
    pub adaptation: Option<RecipeAdaptation>,
    pub candidate: Option<CampaignCandidate>,
}

impl QualifiedBoard {
    pub fn rows_text(&self) -> String {
        self.rows.join("\n")
    }

    pub fn board(&self) -> Result<Board, BoardError> {
        Board::parse(&self.rows_text())
    }
}

/// One attempt record retained by slot/campaign selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LateAttemptRecord {
    pub attempt: u32,
    pub accepted: bool,
    pub construction_reason: Option<ConstructionReason>,
    pub selection_reason: Option<SelectionRejectionReason>,
    pub detail: Option<String>,
}

/// Accepted single-slot selection with full rejection accounting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LateSelectionResult {
    pub policy: CampaignPolicy,
    pub spec: CampaignSpec,
    pub seed: u32,
    pub attempt_count: usize,
    pub attempts_used: usize,
    pub accepted: QualifiedBoard,
    pub construction_rejections: BTreeMap<ConstructionReason, usize>,
    pub selection_rejections: BTreeMap<SelectionRejectionReason, usize>,
    pub attempts: Vec<LateAttemptRecord>,
}

impl LateSelectionResult {
    pub fn construction_rejection_count(&self, reason: ConstructionReason) -> usize {
        self.construction_rejections
            .get(&reason)
            .copied()
            .unwrap_or(0)
    }

    pub fn selection_rejection_count(&self, reason: SelectionRejectionReason) -> usize {
        self.selection_rejections.get(&reason).copied().unwrap_or(0)
    }
}

/// Explicit late-game selection failure. Exhaustion always reports every
/// construction and selection rejection reason; no unqualified candidate is
/// ever returned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LateSelectionError {
    InvalidSpec {
        slot_index: Option<usize>,
        error: CampaignError,
    },
    Exhausted {
        slot_index: Option<usize>,
        policy: CampaignPolicy,
        spec: CampaignSpec,
        seed: u32,
        attempts: usize,
        construction_rejections: BTreeMap<ConstructionReason, usize>,
        selection_rejections: BTreeMap<SelectionRejectionReason, usize>,
        attempts_evaluated: Vec<LateAttemptRecord>,
    },
}

impl fmt::Display for LateSelectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LateSelectionError::InvalidSpec { slot_index, error } => write!(
                f,
                "invalid late selection spec (slot {}): {error}",
                slot_label(*slot_index)
            ),
            LateSelectionError::Exhausted {
                slot_index,
                policy,
                seed,
                attempts,
                construction_rejections,
                selection_rejections,
                ..
            } => {
                write!(
                    f,
                    "late selection exhausted after {attempts} attempts for level {} (slot {}) seed {seed}:",
                    policy.level,
                    slot_label(*slot_index)
                )?;
                write!(f, " construction=[")?;
                for (reason, count) in construction_rejections {
                    write!(f, "{}={},", reason.as_str(), count)?;
                }
                write!(f, "] selection=[")?;
                for (reason, count) in selection_rejections {
                    write!(f, "{}={},", reason.label(), count)?;
                }
                write!(f, "]")
            }
        }
    }
}

impl std::error::Error for LateSelectionError {}

fn slot_label(slot_index: Option<usize>) -> String {
    match slot_index {
        Some(index) => format!("#{index}"),
        None => "standalone".to_string(),
    }
}

// ---------------------------------------------------------------------------
// Validation helpers.
// ---------------------------------------------------------------------------

fn reject(reason: SelectionRejectionReason, detail: impl Into<String>) -> SelectionRejection {
    SelectionRejection::new(reason, detail)
}

fn validate_policy(policy: &CampaignPolicy) -> Result<(), SelectionRejection> {
    if policy.level > 254 {
        return Err(reject(
            SelectionRejectionReason::InvalidPolicy,
            format!("level {} exceeds maximum", policy.level),
        ));
    }
    if policy.band == CampaignBand::Frozen {
        return Err(reject(
            SelectionRejectionReason::UnsupportedBand,
            format!("level {} is the frozen legacy campaign", policy.level),
        ));
    }
    match policy.mode {
        SelectionMode::Tight => {
            if policy.spare != 0 || !policy.band.allows_tight() {
                return Err(reject(
                    SelectionRejectionReason::InvalidPolicy,
                    format!(
                        "tight mode requires spare 0 where allowed (spare {})",
                        policy.spare
                    ),
                ));
            }
        }
        SelectionMode::Standard | SelectionMode::Strict => {
            if policy.spare == 0 || !policy.band.allows_spare(policy.spare) {
                return Err(reject(
                    SelectionRejectionReason::InvalidPolicy,
                    format!(
                        "mode {} requires allowed spare >= 1 (spare {})",
                        policy.mode, policy.spare
                    ),
                ));
            }
        }
    }
    let expected_band = CampaignBand::of_level(policy.level).map_err(|err| {
        reject(
            SelectionRejectionReason::InvalidPolicy,
            format!("invalid level: {err}"),
        )
    })?;
    if expected_band != policy.band {
        return Err(reject(
            SelectionRejectionReason::InvalidPolicy,
            format!(
                "band {:?} does not match level {}",
                policy.band, policy.level
            ),
        ));
    }
    Ok(())
}

fn board_gems(board: &Board) -> GemSet {
    let mut gems = GemSet::empty();
    for tile in &board.tiles {
        if tile.is_crystal() {
            if let Some(gem) = Gem::from_symbol(tile.symbol()) {
                gems.insert(gem);
            }
        }
    }
    gems
}

fn board_has_special(board: &Board) -> bool {
    board
        .tiles
        .iter()
        .any(|tile| matches!(tile, Tile::Topaz | Tile::Quartz | Tile::Aquamarine))
}

fn validate_board_policy(
    board: &Board,
    policy: &CampaignPolicy,
) -> Result<GemSet, SelectionRejection> {
    validate_policy(policy)?;
    if board.width != policy.width as u16 || board.height != policy.height as u16 {
        return Err(reject(
            SelectionRejectionReason::BoardPolicyMismatch,
            format!(
                "board {}x{} does not match policy {}x{}",
                board.width, board.height, policy.width, policy.height
            ),
        ));
    }
    if board.width > policy.band.max_width() as u16
        || board.height > policy.band.max_height() as u16
    {
        return Err(reject(
            SelectionRejectionReason::BoardPolicyMismatch,
            "board exceeds band dimensions",
        ));
    }
    if policy.band == CampaignBand::Expert && board_has_special(board) {
        return Err(reject(
            SelectionRejectionReason::ExpertSpecialPresent,
            "Expert boards must not contain special gems",
        ));
    }
    let gems = board_gems(board);
    for gem in gems.iter() {
        if !policy.requested_gems.contains(gem) {
            return Err(reject(
                SelectionRejectionReason::BoardPolicyMismatch,
                format!("gem '{}' is not in the requested gem subset", gem.symbol()),
            ));
        }
    }
    Ok(gems)
}

// ---------------------------------------------------------------------------
// Shared chain verification / derivation.
// ---------------------------------------------------------------------------

fn special_tile(tile: Tile) -> bool {
    matches!(tile, Tile::Topaz | Tile::Quartz | Tile::Aquamarine)
}

fn gem_of_tile(tile: Tile) -> Option<Gem> {
    if tile.is_crystal() {
        Gem::from_symbol(tile.symbol())
    } else {
        None
    }
}

fn band_special_ok(band: CampaignBand, featured: Tile) -> bool {
    match band {
        CampaignBand::SuperExpertTopaz => featured == Tile::Topaz,
        CampaignBand::SuperExpertRoseQuartz => featured == Tile::Quartz,
        CampaignBand::SuperExpertAquamarine => featured == Tile::Aquamarine,
        CampaignBand::Master => special_tile(featured),
        CampaignBand::Expert | CampaignBand::Frozen => false,
    }
}

fn band_special_present(board: &Board, band: CampaignBand) -> Result<(), SelectionRejection> {
    let required = match band {
        CampaignBand::SuperExpertTopaz => Some(Tile::Topaz),
        CampaignBand::SuperExpertRoseQuartz => Some(Tile::Quartz),
        CampaignBand::SuperExpertAquamarine => Some(Tile::Aquamarine),
        CampaignBand::Master => None,
        CampaignBand::Expert | CampaignBand::Frozen => None,
    };
    match required {
        Some(tile) => {
            if !board.tiles.contains(&tile) {
                return Err(reject(
                    SelectionRejectionReason::MissingBandSpecial,
                    format!("band requires special '{}'", tile.symbol()),
                ));
            }
        }
        None => {
            if band == CampaignBand::Master && !board_has_special(board) {
                return Err(reject(
                    SelectionRejectionReason::MissingBandSpecial,
                    "Master board requires at least one special gem",
                ));
            }
        }
    }
    Ok(())
}

fn verify_chain_evidence(
    board: &Board,
    route: &str,
    evidence: &ChainEvidence,
    band: CampaignBand,
) -> Result<NewGemEvidence, SelectionRejection> {
    let chain_err = |detail: &str| reject(SelectionRejectionReason::ChainMismatch, detail);
    if !special_tile(evidence.featured_tile) {
        return Err(chain_err("featured tile must be a special gem"));
    }
    if !evidence.trigger_tile.is_crystal() {
        return Err(chain_err("trigger tile must be a crystal"));
    }
    if evidence.trigger_tile == evidence.featured_tile {
        return Err(chain_err("chain must be cross-type"));
    }
    if evidence.trigger_cell == evidence.featured_cell {
        return Err(chain_err("trigger and featured cells must differ"));
    }
    if board.tile(evidence.trigger_cell) != Some(evidence.trigger_tile) {
        return Err(chain_err("trigger cell tile mismatch"));
    }
    if board.tile(evidence.featured_cell) != Some(evidence.featured_tile) {
        return Err(chain_err("featured cell tile mismatch"));
    }
    if !band_special_ok(band, evidence.featured_tile) {
        return Err(reject(
            SelectionRejectionReason::MissingBandSpecial,
            format!(
                "band special mismatch for featured '{}'",
                evidence.featured_tile.symbol()
            ),
        ));
    }
    let replay = replay_route(board, u16::MAX, route, true).map_err(|_| {
        reject(
            SelectionRejectionReason::WitnessReplayFailed,
            "planned route replay failed",
        )
    })?;
    if !replay.won {
        return Err(reject(
            SelectionRejectionReason::WitnessReplayFailed,
            "planned route must win",
        ));
    }
    let step = replay
        .trace
        .iter()
        .find(|step| step.step == evidence.route_step)
        .ok_or_else(|| chain_err("chain route step out of range"))?;
    if step.action != TraceAction::Cut
        || step.to != evidence.trigger_cell
        || !step.cleared_new.get(evidence.featured_cell)
    {
        return Err(chain_err(
            "route step does not match trigger/featured cells",
        ));
    }
    if evidence.route_step >= route.len() {
        return Err(chain_err("chain route step beyond route"));
    }
    let prefix = &route[..evidence.route_step];
    let pre = replay_route(board, u16::MAX, prefix, false)
        .map_err(|_| chain_err("chain prefix replay failed"))?;
    let pre_state = pre.state;
    let linked = preview_strike(board, &pre_state, evidence.trigger_dir)
        .map_err(|_| chain_err("linked preview failed"))?;
    if linked.origin != evidence.trigger_cell
        || !linked.affected.get(evidence.featured_cell)
        || linked.cascade_depth == 0
        || linked.cost != evidence.linked_cost
        || linked.hit_count != evidence.linked_hits
        || linked.cascade_depth != evidence.cascade_depth
        || linked.cost != step.cost
        || linked.affected != step.cleared_new
    {
        return Err(chain_err("linked preview evidence inconsistent"));
    }
    let direct_state = State {
        pos: evidence.direct_from,
        ..pre_state
    };
    let direct = preview_strike(board, &direct_state, evidence.direct_dir)
        .map_err(|_| chain_err("direct preview failed"))?;
    if direct.origin != evidence.featured_cell
        || direct.cost != evidence.featured_tile.cost().unwrap_or(0)
        || direct.cost != evidence.direct_cost
        || direct.hit_count != evidence.direct_hits
    {
        return Err(chain_err("direct preview evidence inconsistent"));
    }
    let cost_saved = if linked.cost < direct.cost {
        Some(direct.cost - linked.cost)
    } else {
        None
    };
    if cost_saved != evidence.cost_saved {
        return Err(chain_err("cost_saved evidence inconsistent"));
    }
    let trigger =
        gem_of_tile(evidence.trigger_tile).ok_or_else(|| chain_err("trigger gem missing"))?;
    let featured =
        gem_of_tile(evidence.featured_tile).ok_or_else(|| chain_err("featured gem missing"))?;
    Ok(NewGemEvidence {
        featured,
        featured_tile: evidence.featured_tile,
        trigger,
        trigger_tile: evidence.trigger_tile,
        cost_saved,
        route_step: evidence.route_step,
        linked_cost: evidence.linked_cost,
        linked_hits: evidence.linked_hits,
        direct_cost: evidence.direct_cost,
        direct_hits: evidence.direct_hits,
        cascade_depth: evidence.cascade_depth,
        chain: *evidence,
    })
}

/// Derive verified chain evidence from a winning route on a board. Used for
/// standalone boards (and to rebuild evidence for augmented candidates).
fn derive_chain_evidence(
    board: &Board,
    route: &str,
    band: CampaignBand,
) -> Result<(ChainEvidence, NewGemEvidence), SelectionRejection> {
    band_special_present(board, band)?;
    let replay = replay_route(board, u16::MAX, route, true).map_err(|_| {
        reject(
            SelectionRejectionReason::WitnessReplayFailed,
            "witness route replay failed",
        )
    })?;
    if !replay.won {
        return Err(reject(
            SelectionRejectionReason::WitnessReplayFailed,
            "witness route must win",
        ));
    }
    for step in &replay.trace {
        if step.action != TraceAction::Cut || step.cascade_depth == 0 {
            continue;
        }
        let Some(trigger_tile) = board.tile(step.to) else {
            continue;
        };
        if !trigger_tile.is_crystal() {
            continue;
        }
        for featured_cell in step.cleared_new.bits() {
            if featured_cell == step.to {
                continue;
            }
            let Some(featured_tile) = board.tile(featured_cell) else {
                continue;
            };
            if !special_tile(featured_tile) || featured_tile == trigger_tile {
                continue;
            }
            if !band_special_ok(band, featured_tile) {
                continue;
            }
            let Some(trigger_dir) = Dir::from_route_char(step.letter) else {
                continue;
            };
            let prefix = &route[..step.step];
            let pre = replay_route(board, u16::MAX, prefix, false).map_err(|_| {
                reject(
                    SelectionRejectionReason::ChainMismatch,
                    "chain prefix replay failed",
                )
            })?;
            let pre_state = pre.state;
            let linked = preview_strike(board, &pre_state, trigger_dir).map_err(|_| {
                reject(
                    SelectionRejectionReason::ChainMismatch,
                    "linked preview failed",
                )
            })?;
            if linked.origin != step.to
                || !linked.affected.get(featured_cell)
                || linked.affected != step.cleared_new
                || linked.cost != step.cost
                || linked.cascade_depth != step.cascade_depth
            {
                continue;
            }
            // A direct preview needs only a legal firing cell adjacent to the
            // featured cell; the campaign chain evidence also uses its path
            // predecessor firing cell, which may still be closed before the
            // corridor gap is opened. Choose the deterministic first adjacent
            // firing cell in row-major/Dir order.
            let mut direct_choice = None;
            for firing in 0..board.tiles.len() as u16 {
                if firing == featured_cell {
                    continue;
                }
                let state = State {
                    pos: firing,
                    cleared: pre_state.cleared,
                    energy: u16::MAX,
                };
                for dir in Dir::ALL {
                    if board.neighbors(firing, dir) != Some(featured_cell) {
                        continue;
                    }
                    let Ok(preview) = preview_strike(board, &state, dir) else {
                        continue;
                    };
                    if preview.origin == featured_cell
                        && preview.cost == featured_tile.cost().unwrap_or(0)
                    {
                        direct_choice = Some((firing, dir, preview));
                        break;
                    }
                }
                if direct_choice.is_some() {
                    break;
                }
            }
            let Some((direct_from, direct_dir, direct)) = direct_choice else {
                continue;
            };
            let cost_saved = if linked.cost < direct.cost {
                Some(direct.cost - linked.cost)
            } else {
                None
            };
            let evidence = ChainEvidence {
                route_step: step.step,
                trigger_cell: step.to,
                trigger_tile,
                trigger_dir,
                featured_cell,
                featured_tile,
                direct_from,
                direct_dir,
                linked_cost: linked.cost,
                linked_hits: linked.hit_count,
                direct_cost: direct.cost,
                direct_hits: direct.hit_count,
                cost_saved,
                cascade_depth: linked.cascade_depth,
            };
            let verified = verify_chain_evidence(board, route, &evidence, band)?;
            return Ok((evidence, verified));
        }
    }
    Err(reject(
        SelectionRejectionReason::ChainMissing,
        "no verified cross-type special-gem chain along the witness route",
    ))
}

// ---------------------------------------------------------------------------
// Qualification core.
// ---------------------------------------------------------------------------

enum ChainInput<'a> {
    Candidate {
        route: &'a str,
        evidence: Option<&'a ChainEvidence>,
    },
}

struct CandidateContext<'a> {
    candidate: &'a CampaignCandidate,
    chain: ChainInput<'a>,
}

struct CoreQualification {
    minimum: u16,
    budget: u16,
    proof: ProofEvidence,
    gems: GemSet,
    strategy: StrategyEvidence,
    recovery: RecoveryEvidence,
    criteria: QualificationCriteria,
    new_gem: Option<NewGemEvidence>,
    opening_metrics: OpeningMetrics,
    difficulty_metrics: DifficultyMetrics,
}

fn replay_witness(
    board: &Board,
    budget: u16,
    minimum: u16,
    route: &str,
    spend: u16,
    optimal: bool,
) -> Result<WitnessRoute, SelectionRejection> {
    let replay = replay_route(board, budget, route, true).map_err(|err| {
        reject(
            SelectionRejectionReason::WitnessReplayFailed,
            format!("witness replay failed: {err}"),
        )
    })?;
    if !replay.won {
        return Err(reject(
            SelectionRejectionReason::WitnessReplayFailed,
            "witness route did not win",
        ));
    }
    if replay.spent != spend {
        return Err(reject(
            SelectionRejectionReason::WitnessReplayFailed,
            format!(
                "witness spend {} mismatches reported spend {spend}",
                replay.spent
            ),
        ));
    }
    if spend > budget {
        return Err(reject(
            SelectionRejectionReason::WitnessReplayFailed,
            format!("witness spend {spend} exceeds budget {budget}"),
        ));
    }
    if spend < minimum {
        return Err(reject(
            SelectionRejectionReason::ProofMismatch,
            format!("witness spend {spend} is below proven minimum {minimum}"),
        ));
    }
    if optimal && spend != minimum {
        return Err(reject(
            SelectionRejectionReason::ProofMismatch,
            format!("optimal witness spend {spend} mismatches minimum {minimum}"),
        ));
    }
    Ok(WitnessRoute {
        route: route.to_string(),
        spend,
        optimal,
        paid_cuts: replay.paid_cuts,
    })
}

fn strategy_band_for(paid_cuts: u32) -> Option<StrategyBand> {
    for band in [
        StrategyBand::Master,
        StrategyBand::SuperExpert,
        StrategyBand::Expert,
        StrategyBand::Medium,
        StrategyBand::Beginner,
    ] {
        if band.allows_paid_cuts(paid_cuts) {
            return Some(band);
        }
    }
    None
}

fn bounded_difficulty_analysis(
    board: &Board,
    budget: u16,
    proof: &SolveResult,
    options: &LateSelectionOptions,
) -> DifficultyAnalysisEvidence {
    if !options.include_difficulty_analysis {
        return DifficultyAnalysisEvidence {
            status: AnalysisStatus::NotRun,
            limit: options.analysis_limit,
            root: "not-run",
            min_cuts: None,
            max_cuts: None,
            critical_min: None,
            longest_forced_run: None,
            canonical_paid_cuts: None,
            canonical_critical_choices: None,
            analysis_pairs: 0,
            incomplete_passes: Vec::new(),
        };
    }
    let analysis_options = AnalysisOptions {
        optimal_limit: options.proof_limit,
        analysis_limit: options.analysis_limit,
        disabled_limit: options.disabled_limit,
        backtracking_limit: None,
    };
    let analysis =
        analyze_board_with_known_optimal(board, budget, None, &analysis_options, proof.clone());
    let root = match analysis.root_status {
        RootStatus::Win(_) => "win",
        RootStatus::Lose => "lose",
        RootStatus::Unknown => "unknown",
    };
    let analysis_incomplete = analysis.incomplete_passes.contains(&ProofPass::Analysis)
        || matches!(analysis.root_status, RootStatus::Unknown);
    let status = if analysis_incomplete {
        if analysis.analysis_pairs >= options.analysis_limit {
            AnalysisStatus::Limit {
                limit: options.analysis_limit,
            }
        } else {
            AnalysisStatus::Incomplete
        }
    } else {
        AnalysisStatus::Complete
    };
    let metrics = analysis.metrics;
    DifficultyAnalysisEvidence {
        status,
        limit: options.analysis_limit,
        root,
        min_cuts: metrics.map(|m| m.min_cuts),
        max_cuts: metrics.map(|m| m.max_cuts),
        critical_min: metrics.map(|m| m.critical_min),
        longest_forced_run: metrics.map(|m| m.longest_forced_run),
        canonical_paid_cuts: analysis.canonical.map(|c| c.paid_cuts),
        canonical_critical_choices: analysis.canonical.map(|c| c.critical_choices),
        analysis_pairs: analysis.analysis_pairs,
        incomplete_passes: analysis.incomplete_passes,
    }
}

fn qualify_core(
    board: &Board,
    policy: &CampaignPolicy,
    options: &LateSelectionOptions,
    candidate: Option<&CandidateContext<'_>>,
) -> Result<CoreQualification, SelectionRejection> {
    let gems = validate_board_policy(board, policy)?;

    // 1. Independently prove M before setting B.
    let solve = solve_board_with_limit(board, options.proof_limit);
    let (minimum, solve_route, solve_insertions, solve_expansions) = match &solve.status {
        SolveStatus::Solved { min_energy, route } => (
            *min_energy,
            route.clone(),
            solve.insertions,
            solve.expansions,
        ),
        SolveStatus::Impossible => {
            return Err(reject(
                SelectionRejectionReason::ProofImpossible,
                "independent minimum proof found no winning route",
            ))
        }
        SolveStatus::Limit { limit } => {
            return Err(reject(
                SelectionRejectionReason::ProofLimit,
                format!(
                    "independent minimum proof hit state limit {limit} (insertions {})",
                    solve.insertions
                ),
            ))
        }
    };
    if minimum > MAX_ENERGY {
        return Err(reject(
            SelectionRejectionReason::BudgetOverflow,
            format!("minimum {minimum} exceeds {MAX_ENERGY}"),
        ));
    }
    let replay_solve = replay_route(board, minimum, &solve_route, false).map_err(|err| {
        reject(
            SelectionRejectionReason::ProofMismatch,
            format!("solver route replay failed: {err}"),
        )
    })?;
    if !replay_solve.won || replay_solve.spent != minimum {
        return Err(reject(
            SelectionRejectionReason::ProofMismatch,
            "solver route did not replay to its proven minimum",
        ));
    }

    // 2. Compute B = M + spare and check it fits the shared energy limit.
    let budget = policy
        .budget_for_minimum(minimum as u32)
        .map_err(|err: PolicyError| {
            reject(
                SelectionRejectionReason::BudgetOverflow,
                format!("budget overflow: {err}"),
            )
        })?;
    if budget == 0 || budget > MAX_ENERGY {
        return Err(reject(
            SelectionRejectionReason::BudgetOverflow,
            format!("budget {budget} outside 1..={MAX_ENERGY}"),
        ));
    }
    if !matches!(policy.band, CampaignBand::Expert | CampaignBand::Frozen) {
        band_special_present(board, policy.band)?;
    }

    // Candidate metadata staleness/mismatch rejection.
    let mut planned_route_verified = false;
    if let Some(context) = candidate {
        let cand = context.candidate;
        if cand.level != policy.level
            || cand.band != policy.band
            || cand.difficulty != policy.band.difficulty_name()
            || cand.mode != policy.mode
            || cand.spare != policy.spare
            || cand.width != board.width
            || cand.height != board.height
            || cand.rows != board.rows()
            || cand.gems_used != gems
        {
            return Err(reject(
                SelectionRejectionReason::CandidateMismatch,
                "candidate metadata does not match board or policy",
            ));
        }
        if cand.proof_status != CampaignProofStatus::ProvenMinimum {
            return Err(reject(
                SelectionRejectionReason::CandidateProofStatus,
                format!("candidate proof status is {}", cand.proof_status.as_str()),
            ));
        }
        if cand.proof_state_cap == 0 || cand.proof_states > cand.proof_state_cap {
            return Err(reject(
                SelectionRejectionReason::CandidateProofStatus,
                "candidate proof states exceed recorded cap",
            ));
        }
        if cand.minimum != minimum {
            return Err(reject(
                SelectionRejectionReason::ProofMismatch,
                format!(
                    "candidate minimum {} is stale; independent proof is {minimum}",
                    cand.minimum
                ),
            ));
        }
        if cand.budget != budget {
            return Err(reject(
                SelectionRejectionReason::BudgetMismatch,
                format!(
                    "candidate budget {} mismatches policy budget {budget}",
                    cand.budget
                ),
            ));
        }
        if cand.planned_spend != minimum {
            return Err(reject(
                SelectionRejectionReason::ProofMismatch,
                format!(
                    "candidate planned spend {} is not the proven minimum {minimum}",
                    cand.planned_spend
                ),
            ));
        }
        let replay = replay_route(board, budget, &cand.planned_route, true).map_err(|err| {
            reject(
                SelectionRejectionReason::WitnessReplayFailed,
                format!("candidate planned route failed: {err}"),
            )
        })?;
        if !replay.won || replay.spent != cand.planned_spend {
            return Err(reject(
                SelectionRejectionReason::WitnessReplayFailed,
                "candidate planned route did not win at reported spend",
            ));
        }
        planned_route_verified = true;
    }

    // 3. Strategy analysis against the final budget B with an explicit cap.
    let strategy = analyze_strategies(board, budget, options.strategy_limit).map_err(|err| {
        reject(
            SelectionRejectionReason::StrategyIncomplete,
            format!("strategy analysis failed: {err}"),
        )
    })?;
    if strategy.budget != budget {
        return Err(reject(
            SelectionRejectionReason::ProofMismatch,
            "strategy analysis budget mismatch",
        ));
    }
    match strategy.minimum {
        MinimumStatus::Proven(strategy_min) => {
            if strategy_min != minimum {
                return Err(reject(
                    SelectionRejectionReason::ProofMismatch,
                    format!(
                        "strategy minimum {strategy_min} mismatches independent proof {minimum}"
                    ),
                ));
            }
        }
        MinimumStatus::Impossible => {
            return Err(reject(
                SelectionRejectionReason::ProofImpossible,
                "strategy analysis reports impossible",
            ))
        }
        MinimumStatus::Unknown { limit } => {
            return Err(reject(
                SelectionRejectionReason::StrategyLimit,
                format!("strategy minimum proof hit limit {limit}"),
            ))
        }
    }
    if matches!(strategy.status, StrategyStatus::Limit { .. }) || strategy.counts_incomplete {
        let (rim, detail) = match strategy.status {
            StrategyStatus::Limit { limit } => (
                SelectionRejectionReason::StrategyLimit,
                format!(
                    "strategy analysis hit state limit {limit} (states {})",
                    strategy.states
                ),
            ),
            StrategyStatus::Complete => (
                SelectionRejectionReason::StrategyIncomplete,
                "strategy counts incomplete".to_string(),
            ),
        };
        return Err(reject(rim, detail));
    }

    // 4. Recovery analysis against B with an explicit state cap.
    let recovery_report =
        analyze_recoveries(board, budget, options.recovery_limit).map_err(|err| {
            reject(
                SelectionRejectionReason::RecoveryIncomplete,
                format!("recovery analysis failed: {err}"),
            )
        })?;
    if !recovery_report.is_complete() {
        return Err(reject(
            SelectionRejectionReason::RecoveryLimit,
            format!(
                "recovery analysis incomplete: {:?} (unproven choices {})",
                recovery_report.status, recovery_report.unproven_choices
            ),
        ));
    }
    if recovery_report.minimum != Some(minimum) {
        return Err(reject(
            SelectionRejectionReason::RecoveryMismatch,
            format!(
                "recovery minimum {:?} mismatches independent proof {minimum}",
                recovery_report.minimum
            ),
        ));
    }
    for example in &recovery_report.recoveries {
        if example.total_spend != minimum + 1 || example.total_spend > budget {
            return Err(reject(
                SelectionRejectionReason::RecoveryMismatch,
                format!(
                    "recovery example spend {} inconsistent with M={minimum} B={budget}",
                    example.total_spend
                ),
            ));
        }
        let replay = replay_route(board, budget, &example.route, true).map_err(|err| {
            reject(
                SelectionRejectionReason::WitnessReplayFailed,
                format!("recovery route replay failed: {err}"),
            )
        })?;
        if !replay.won || replay.spent != example.total_spend {
            return Err(reject(
                SelectionRejectionReason::WitnessReplayFailed,
                "recovery route did not replay to reported spend",
            ));
        }
        if example.route.is_empty() {
            return Err(reject(
                SelectionRejectionReason::WitnessReplayFailed,
                "recovery route must not be empty",
            ));
        }
    }

    // 5. Mode-specific qualification criteria.
    let multiple_strategies = strategy.within_budget_plans >= 2;
    let proven_recovery = recovery_report.recovery_count() >= 1;
    let criteria = match policy.mode {
        SelectionMode::Standard => {
            if !multiple_strategies && !proven_recovery {
                return Err(reject(
                    SelectionRejectionReason::Unqualified,
                    format!(
                        "standard board needs two strategies or a recovery at B={budget} \
                         (within_budget={} optimal={} recoveries={})",
                        strategy.within_budget_plans,
                        strategy.optimal_plans,
                        recovery_report.recovery_count()
                    ),
                ));
            }
            QualificationCriteria {
                multiple_strategies,
                proven_recovery,
                strict_recovery: false,
                tight_exact: false,
            }
        }
        SelectionMode::Strict => {
            if !proven_recovery {
                return Err(reject(
                    SelectionRejectionReason::Unqualified,
                    format!(
                        "strict board requires a proven recovery at B={budget} (recoveries={})",
                        recovery_report.recovery_count()
                    ),
                ));
            }
            QualificationCriteria {
                multiple_strategies,
                proven_recovery: true,
                strict_recovery: true,
                tight_exact: false,
            }
        }
        SelectionMode::Tight => {
            if budget != minimum {
                return Err(reject(
                    SelectionRejectionReason::BudgetMismatch,
                    format!("tight board requires B == M (M={minimum} B={budget})"),
                ));
            }
            if strategy.optimal_plans < 1 {
                return Err(reject(
                    SelectionRejectionReason::Unqualified,
                    format!(
                        "tight board requires an optimal plan at B=M={minimum} (optimal={})",
                        strategy.optimal_plans
                    ),
                ));
            }
            QualificationCriteria {
                multiple_strategies,
                proven_recovery,
                strict_recovery: false,
                tight_exact: true,
            }
        }
    };

    // 6. Replay-verify every emitted witness (primary + up to 3 alternatives).
    let mut routes = Vec::with_capacity(strategy.routes.len());
    for route in &strategy.routes {
        routes.push(replay_witness(
            board,
            budget,
            minimum,
            &route.route,
            route.spend,
            route.optimal,
        )?);
    }
    if routes.is_empty() {
        return Err(reject(
            SelectionRejectionReason::WitnessMissing,
            "strategy analysis produced no primary witness",
        ));
    }
    if criteria.multiple_strategies && routes.len() < 2 {
        return Err(reject(
            SelectionRejectionReason::WitnessMissing,
            "multiple qualifying strategies but fewer than two witness routes saved",
        ));
    }
    if strategy.optimal_plans < 1 {
        return Err(reject(
            SelectionRejectionReason::ProofMismatch,
            "complete strategy analysis reported no optimal plan",
        ));
    }
    let primary = routes.remove(0);
    let primary_paid_cuts = primary.paid_cuts;
    if !primary.optimal || primary.spend != minimum {
        return Err(reject(
            SelectionRejectionReason::ProofMismatch,
            "primary witness is not a proven-minimum route",
        ));
    }
    let alternatives = routes;
    let strategy_evidence = StrategyEvidence {
        budget,
        minimum: strategy.minimum,
        status: strategy.status,
        counts_incomplete: strategy.counts_incomplete,
        counts_saturated: strategy.counts_saturated,
        within_budget_plans: strategy.within_budget_plans,
        optimal_plans: strategy.optimal_plans,
        winning_openings: strategy.winning_openings,
        optimal_openings: strategy.optimal_openings,
        states: strategy.states,
        routes_saved: strategy.routes_saved,
        primary,
        alternatives,
    };

    // 7. New-gem / chain evidence.
    let new_gem = match policy.band {
        CampaignBand::Expert => {
            if board_has_special(board) {
                return Err(reject(
                    SelectionRejectionReason::ExpertSpecialPresent,
                    "Expert boards must not contain special gems",
                ));
            }
            if let Some(context) = candidate {
                if let ChainInput::Candidate {
                    evidence: Some(_), ..
                } = context.chain
                {
                    return Err(reject(
                        SelectionRejectionReason::CandidateMismatch,
                        "Expert candidate must not carry chain evidence",
                    ));
                }
            }
            None
        }
        CampaignBand::Frozen => {
            return Err(reject(
                SelectionRejectionReason::UnsupportedBand,
                "frozen legacy campaign band is not selectable",
            ))
        }
        _ => {
            band_special_present(board, policy.band)?;
            match candidate.map(|context| &context.chain) {
                Some(ChainInput::Candidate { route, evidence }) => {
                    let evidence = evidence.ok_or_else(|| {
                        reject(
                            SelectionRejectionReason::ChainMissing,
                            "late-band candidate is missing chain evidence",
                        )
                    })?;
                    let verified = verify_chain_evidence(board, route, evidence, policy.band)?;
                    if !gems.contains(verified.featured) {
                        return Err(reject(
                            SelectionRejectionReason::MissingBandSpecial,
                            "featured special is not in gems_used",
                        ));
                    }
                    Some(verified)
                }
                _ => {
                    let (_, verified) = derive_chain_evidence(
                        board,
                        &strategy_evidence.primary.route,
                        policy.band,
                    )?;
                    if !gems.contains(verified.featured) {
                        return Err(reject(
                            SelectionRejectionReason::MissingBandSpecial,
                            "featured special is not in gems_used",
                        ));
                    }
                    Some(verified)
                }
            }
        }
    };

    let recovery_evidence = RecoveryEvidence {
        budget,
        minimum: recovery_report.minimum,
        status: recovery_report.status,
        complete: recovery_report.is_complete(),
        decisions_checked: recovery_report.decisions_checked,
        choices_checked: recovery_report.choices_checked,
        recovery_count: recovery_report.recovery_count(),
        unproven_choices: recovery_report.unproven_choices,
        capped_suffixes: recovery_report.capped_suffixes,
        suffix_cache_hits: recovery_report.suffix_cache_hits,
        suffix_cache_misses: recovery_report.suffix_cache_misses,
        examples: recovery_report
            .recoveries
            .iter()
            .map(RecoveryWitness::from_example)
            .collect(),
    };

    let mut cuts_min = primary_paid_cuts;
    let mut cuts_max = primary_paid_cuts;
    for alternative in &strategy_evidence.alternatives {
        cuts_min = cuts_min.min(alternative.paid_cuts);
        cuts_max = cuts_max.max(alternative.paid_cuts);
    }
    let analysis = bounded_difficulty_analysis(board, budget, &solve, options);
    let opening_metrics = OpeningMetrics {
        winning_openings: strategy_evidence.winning_openings,
        optimal_openings: strategy_evidence.optimal_openings,
    };
    let difficulty_metrics = DifficultyMetrics {
        minimum,
        budget,
        spare: policy.spare,
        mode: policy.mode,
        optimal_plans: strategy_evidence.optimal_plans,
        within_budget_plans: strategy_evidence.within_budget_plans,
        winning_openings: strategy_evidence.winning_openings,
        optimal_openings: strategy_evidence.optimal_openings,
        counts_saturated: strategy_evidence.counts_saturated,
        primary_paid_cuts,
        route_paid_cuts_min: cuts_min,
        route_paid_cuts_max: cuts_max,
        strategy_band: strategy_band_for(primary_paid_cuts),
        analysis,
    };
    let proof = ProofEvidence {
        limit: options.proof_limit,
        states: solve_insertions,
        expansions: solve_expansions,
        reinsertions: solve.reinsertions,
        bound_checks: solve.bound_checks,
        bound_pruned: solve.bound_pruned,
        minimum_route: solve_route,
        planned_route_verified,
    };

    Ok(CoreQualification {
        minimum,
        budget,
        proof,
        gems,
        strategy: strategy_evidence,
        recovery: recovery_evidence,
        criteria,
        new_gem,
        opening_metrics,
        difficulty_metrics,
    })
}

fn finalize_qualified(
    board: &Board,
    policy: &CampaignPolicy,
    core: CoreQualification,
    seed: Option<u32>,
    attempt: Option<u32>,
    adaptation: Option<RecipeAdaptation>,
    candidate: Option<CampaignCandidate>,
) -> QualifiedBoard {
    let rows = board.rows();
    let canonical_key = canonical_board_key(board);
    let digest = fnv1a64(&canonical_key);
    QualifiedBoard {
        level: policy.level,
        band: policy.band,
        difficulty: policy.band.difficulty_name(),
        mode: policy.mode,
        spare: policy.spare,
        width: board.width,
        height: board.height,
        rows,
        gems_used: core.gems,
        minimum: core.minimum,
        budget: core.budget,
        proof: core.proof,
        strategy: core.strategy,
        recovery: core.recovery,
        criteria: core.criteria,
        new_gem: core.new_gem,
        opening_metrics: core.opening_metrics,
        difficulty_metrics: core.difficulty_metrics,
        canonical_key,
        digest,
        seed,
        attempt,
        recipe_version: LATE_SELECTION_RECIPE_VERSION,
        adaptation,
        candidate,
    }
}

/// Qualify a standalone board under a resolved campaign policy.
///
/// The board is never mutated. Minimum energy is proved independently, the
/// playable budget is computed with the policy helper, strategy and recovery
/// analyses run against that budget, all witness routes replay, and late-band
/// new-gem interaction is derived from and verified on the primary route.
pub fn qualify_board(
    board: &Board,
    policy: &CampaignPolicy,
    options: &LateSelectionOptions,
) -> Result<QualifiedBoard, SelectionRejection> {
    let core = qualify_core(board, policy, options, None)?;
    Ok(finalize_qualified(
        board, policy, core, None, None, None, None,
    ))
}

/// Qualify a campaign candidate. In addition to board qualification this
/// rejects stale/mismatched candidate proofs, metadata or budget and verifies
/// the candidate's planned route and certified chain evidence.
pub fn qualify_candidate(
    candidate: &CampaignCandidate,
    policy: &CampaignPolicy,
    options: &LateSelectionOptions,
) -> Result<QualifiedBoard, SelectionRejection> {
    qualify_candidate_inner(candidate, policy, options, None)
}

fn qualify_candidate_inner(
    candidate: &CampaignCandidate,
    policy: &CampaignPolicy,
    options: &LateSelectionOptions,
    adaptation: Option<RecipeAdaptation>,
) -> Result<QualifiedBoard, SelectionRejection> {
    let board = Board::parse(&candidate.rows_text()).map_err(|err| {
        reject(
            SelectionRejectionReason::InvalidBoard,
            format!("candidate board failed to parse: {err}"),
        )
    })?;
    let chain = ChainInput::Candidate {
        route: &candidate.planned_route,
        evidence: candidate.chain_evidence.as_ref(),
    };
    let context = CandidateContext { candidate, chain };
    let core = qualify_core(&board, policy, options, Some(&context))?;
    Ok(finalize_qualified(
        &board,
        policy,
        core,
        Some(candidate.seed),
        Some(candidate.attempt),
        adaptation,
        Some(candidate.clone()),
    ))
}

// ---------------------------------------------------------------------------
// Deterministic recipe adaptation for raw linear campaign candidates.
// ---------------------------------------------------------------------------

fn path_mask(board: &Board, route: &str) -> Result<Vec<bool>, SelectionRejection> {
    let replay = replay_route(board, u16::MAX, route, true).map_err(|err| {
        reject(
            SelectionRejectionReason::WitnessReplayFailed,
            format!("planned route replay failed: {err}"),
        )
    })?;
    if !replay.won {
        return Err(reject(
            SelectionRejectionReason::WitnessReplayFailed,
            "planned route must win",
        ));
    }
    let mut is_path = vec![false; board.tiles.len()];
    is_path[board.start as usize] = true;
    for step in &replay.trace {
        if (step.to as usize) < is_path.len() {
            is_path[step.to as usize] = true;
        }
    }
    Ok(is_path)
}

fn path_neighbor_count(board: &Board, cell: u16, is_path: &[bool]) -> u32 {
    let mut count = 0;
    for dir in Dir::ALL {
        if let Some(neighbor) = board.neighbors(cell, dir) {
            if is_path[neighbor as usize] {
                count += 1;
            }
        }
    }
    count
}

fn adjacent_to_start(board: &Board, cell: u16) -> bool {
    Dir::ALL
        .into_iter()
        .any(|dir| board.neighbors(cell, dir) == Some(board.start))
}

fn adaptation_cells(board: &Board, planned_route: &str) -> Result<Vec<u16>, SelectionRejection> {
    let is_path = path_mask(board, planned_route)?;
    let mut cells: Vec<(u8, u8, u16)> = Vec::new();
    for (index, tile) in board.tiles.iter().enumerate() {
        if *tile != Tile::Bedrock && *tile != Tile::Tunnel {
            continue;
        }
        let cell = index as u16;
        if is_path[index] {
            continue;
        }
        let neighbors = path_neighbor_count(board, cell, &is_path);
        if neighbors == 0 {
            continue;
        }
        let class = if neighbors == 1 { 0u8 } else { 1u8 };
        let start_class = if adjacent_to_start(board, cell) {
            0u8
        } else {
            1u8
        };
        cells.push((class, start_class, cell));
    }
    cells.sort_unstable();
    Ok(cells.into_iter().map(|(_, _, cell)| cell).collect())
}

fn adapt_candidate(
    candidate: &CampaignCandidate,
    policy: &CampaignPolicy,
    options: &LateSelectionOptions,
) -> Result<QualifiedBoard, SelectionRejection> {
    if policy.mode == SelectionMode::Tight || policy.spare == 0 {
        return Err(reject(
            SelectionRejectionReason::AdaptationFailed,
            "tight/exact boards are not augmented",
        ));
    }
    let base_board = Board::parse(&candidate.rows_text()).map_err(|err| {
        reject(
            SelectionRejectionReason::InvalidBoard,
            format!("candidate board failed to parse: {err}"),
        )
    })?;
    let cells = adaptation_cells(&base_board, &candidate.planned_route)?;
    if cells.is_empty() {
        return Err(reject(
            SelectionRejectionReason::AdaptationFailed,
            "no dead-end cell adjacent to the planned corridor",
        ));
    }
    let mut last_error: Option<SelectionRejection> = None;
    let trials = options.max_adaptation_trials.min(cells.len());
    for &cell in cells.iter().take(trials) {
        let from_tile = base_board.tiles[cell as usize];
        let mut tiles = base_board.tiles.clone();
        tiles[cell as usize] = Tile::Dirt;
        let rows: Vec<String> = (0..base_board.height as usize)
            .map(|row| {
                (0..base_board.width as usize)
                    .map(|col| tiles[row * base_board.width as usize + col].symbol())
                    .collect::<String>()
            })
            .collect();
        let board = match Board::parse(&rows.join("\n")) {
            Ok(board) => board,
            Err(_) => continue,
        };
        let replay = match replay_route(&board, u16::MAX, &candidate.planned_route, true) {
            Ok(replay) if replay.won && replay.spent == candidate.minimum => replay,
            _ => continue,
        };
        let _ = replay;
        let solve = solve_board_with_limit(&board, options.proof_limit);
        let (min_new, solve_insertions, solve_expansions) = match &solve.status {
            SolveStatus::Solved { min_energy, route } => {
                if *min_energy != candidate.minimum {
                    continue;
                }
                let checked = replay_route(&board, *min_energy, route, false);
                if !matches!(&checked, Ok(done) if done.won && done.spent == *min_energy) {
                    continue;
                }
                (*min_energy, solve.insertions, solve.expansions)
            }
            SolveStatus::Impossible => continue,
            SolveStatus::Limit { limit } => {
                return Err(reject(
                    SelectionRejectionReason::ProofLimit,
                    format!("augmented candidate proof hit state limit {limit}"),
                ))
            }
        };
        let budget = match policy.budget_for_minimum(min_new as u32) {
            Ok(budget) if budget > 0 && budget <= MAX_ENERGY => budget,
            Ok(budget) => {
                return Err(reject(
                    SelectionRejectionReason::BudgetOverflow,
                    format!("augmented budget {budget} outside 1..={MAX_ENERGY}"),
                ))
            }
            Err(err) => {
                return Err(reject(
                    SelectionRejectionReason::BudgetOverflow,
                    format!("augmented budget overflow: {err}"),
                ))
            }
        };
        let mut fresh = candidate.clone();
        fresh.rows = rows;
        fresh.width = board.width;
        fresh.height = board.height;
        fresh.minimum = min_new;
        fresh.budget = budget;
        fresh.proof_status = CampaignProofStatus::ProvenMinimum;
        fresh.proof_state_cap = options.proof_limit;
        fresh.proof_states = solve_insertions;
        fresh.proof_expansions = solve_expansions;
        fresh.proof_insertions = solve_insertions;
        fresh.chain_evidence = None;
        if policy.band != CampaignBand::Expert {
            match derive_chain_evidence(&board, &fresh.planned_route, policy.band) {
                Ok((evidence, _)) => {
                    fresh.chain_evidence = Some(evidence);
                }
                Err(err) => {
                    last_error = Some(err);
                    continue;
                }
            }
        }
        let adaptation = RecipeAdaptation {
            kind: "dead-end-dirt",
            cell,
            row: cell / board.width,
            col: cell % board.width,
            from_tile,
            to_tile: Tile::Dirt,
            base_minimum: candidate.minimum,
            base_planned_spend: candidate.planned_spend,
        };
        match qualify_candidate_inner(&fresh, policy, options, Some(adaptation)) {
            Ok(qualified) => return Ok(qualified),
            Err(err) => {
                last_error = Some(err);
            }
        }
    }
    Err(last_error.unwrap_or_else(|| {
        reject(
            SelectionRejectionReason::AdaptationFailed,
            "no deterministic augmentation qualified",
        )
    }))
}

// ---------------------------------------------------------------------------
// Deterministic slot / campaign selection.
// ---------------------------------------------------------------------------

fn increment_construction(
    counts: &mut BTreeMap<ConstructionReason, usize>,
    reason: ConstructionReason,
) {
    let entry = counts.entry(reason).or_insert(0);
    *entry = entry.saturating_add(1);
}

fn increment_selection(
    counts: &mut BTreeMap<SelectionRejectionReason, usize>,
    reason: SelectionRejectionReason,
) {
    let entry = counts.entry(reason).or_insert(0);
    *entry = entry.saturating_add(1);
}

fn select_from_attempts(
    slot_index: Option<usize>,
    spec: &CampaignSpec,
    policy: &CampaignPolicy,
    seed: u32,
    attempt_count: usize,
    outcomes: &[CampaignAttemptOutcome],
    options: &LateSelectionOptions,
    seen: &mut HashSet<Vec<u8>>,
) -> Result<LateSelectionResult, LateSelectionError> {
    let mut construction_rejections: BTreeMap<ConstructionReason, usize> = BTreeMap::new();
    let mut selection_rejections: BTreeMap<SelectionRejectionReason, usize> = BTreeMap::new();
    let mut records = Vec::new();
    let mut attempts_used = 0usize;

    for outcome in outcomes {
        attempts_used += 1;
        let attempt = outcome.attempt;
        match &outcome.outcome {
            Err(failure) => {
                increment_construction(&mut construction_rejections, failure.reason);
                records.push(LateAttemptRecord {
                    attempt,
                    accepted: false,
                    construction_reason: Some(failure.reason),
                    selection_reason: None,
                    detail: None,
                });
                continue;
            }
            Ok(candidate) => {
                let board = match candidate.board() {
                    Ok(board) => board,
                    Err(_) => {
                        increment_selection(
                            &mut selection_rejections,
                            SelectionRejectionReason::InvalidBoard,
                        );
                        records.push(LateAttemptRecord {
                            attempt,
                            accepted: false,
                            construction_reason: None,
                            selection_reason: Some(SelectionRejectionReason::InvalidBoard),
                            detail: Some("candidate board failed to parse".to_string()),
                        });
                        continue;
                    }
                };
                let raw_key = canonical_board_key(&board);
                if seen.contains(&raw_key) {
                    increment_selection(
                        &mut selection_rejections,
                        SelectionRejectionReason::Duplicate,
                    );
                    records.push(LateAttemptRecord {
                        attempt,
                        accepted: false,
                        construction_reason: None,
                        selection_reason: Some(SelectionRejectionReason::Duplicate),
                        detail: Some("duplicate canonical layout".to_string()),
                    });
                    continue;
                }
                let qualified = match qualify_candidate(candidate, policy, options) {
                    Ok(qualified) => qualified,
                    Err(raw_err) => {
                        let can_adapt = options.allow_recipe_adaptation
                            && policy.mode != SelectionMode::Tight
                            && raw_err.reason == SelectionRejectionReason::Unqualified;
                        if can_adapt {
                            match adapt_candidate(candidate, policy, options) {
                                Ok(adapted) => adapted,
                                Err(adapt_err) => {
                                    increment_selection(
                                        &mut selection_rejections,
                                        adapt_err.reason,
                                    );
                                    records.push(LateAttemptRecord {
                                        attempt,
                                        accepted: false,
                                        construction_reason: None,
                                        selection_reason: Some(adapt_err.reason),
                                        detail: Some(adapt_err.detail),
                                    });
                                    continue;
                                }
                            }
                        } else {
                            increment_selection(&mut selection_rejections, raw_err.reason);
                            records.push(LateAttemptRecord {
                                attempt,
                                accepted: false,
                                construction_reason: None,
                                selection_reason: Some(raw_err.reason),
                                detail: Some(raw_err.detail),
                            });
                            continue;
                        }
                    }
                };
                if seen.contains(&qualified.canonical_key) {
                    increment_selection(
                        &mut selection_rejections,
                        SelectionRejectionReason::Duplicate,
                    );
                    records.push(LateAttemptRecord {
                        attempt,
                        accepted: false,
                        construction_reason: None,
                        selection_reason: Some(SelectionRejectionReason::Duplicate),
                        detail: Some("duplicate canonical emitted layout".to_string()),
                    });
                    continue;
                }
                seen.insert(qualified.canonical_key.clone());
                records.push(LateAttemptRecord {
                    attempt,
                    accepted: true,
                    construction_reason: None,
                    selection_reason: None,
                    detail: None,
                });
                return Ok(LateSelectionResult {
                    policy: policy.clone(),
                    spec: spec.clone(),
                    seed,
                    attempt_count,
                    attempts_used,
                    accepted: qualified,
                    construction_rejections,
                    selection_rejections,
                    attempts: records,
                });
            }
        }
    }

    Err(LateSelectionError::Exhausted {
        slot_index,
        policy: policy.clone(),
        spec: spec.clone(),
        seed,
        attempts: attempt_count,
        construction_rejections,
        selection_rejections,
        attempts_evaluated: records,
    })
}

fn generate_and_select(
    slot_index: Option<usize>,
    spec: &CampaignSpec,
    seed: u32,
    attempts: usize,
    workers: usize,
    options: &LateSelectionOptions,
    seen: &mut HashSet<Vec<u8>>,
) -> Result<LateSelectionResult, LateSelectionError> {
    let report = generate_attempts(spec, seed, attempts, workers)
        .map_err(|error| LateSelectionError::InvalidSpec { slot_index, error })?;
    select_from_attempts(
        slot_index,
        spec,
        &report.policy,
        seed,
        attempts,
        &report.attempts,
        options,
        seen,
    )
}

/// Select one late-game slot using deterministic campaign generation and the
/// full qualification pipeline. The accepted board is returned only after all
/// proofs and witness replays succeed; exhaustion returns explicit per-reason
/// counts and never an unqualified fallback.
pub fn select_late_campaign(
    spec: &CampaignSpec,
    seed: u32,
    attempts: usize,
    workers: usize,
    options: &LateSelectionOptions,
) -> Result<LateSelectionResult, LateSelectionError> {
    let mut seen = HashSet::new();
    generate_and_select(None, spec, seed, attempts, workers, options, &mut seen)
}

/// Select several late-game slots in stable order with a shared duplicate set
/// of accepted canonical emitted layouts. Shapes are validated before any
/// generation. The first exhausted slot returns its full rejection counts.
pub fn select_late_campaign_slots(
    specs: &[CampaignSpec],
    seed: u32,
    attempts: usize,
    workers: usize,
    options: &LateSelectionOptions,
) -> Result<Vec<LateSelectionResult>, LateSelectionError> {
    for (index, spec) in specs.iter().enumerate() {
        crate::campaign::validate_campaign_spec(spec).map_err(|error| {
            LateSelectionError::InvalidSpec {
                slot_index: Some(index),
                error,
            }
        })?;
    }
    let mut seen = HashSet::new();
    let mut results = Vec::with_capacity(specs.len());
    for (index, spec) in specs.iter().enumerate() {
        results.push(generate_and_select(
            Some(index),
            spec,
            seed,
            attempts,
            workers,
            options,
            &mut seen,
        )?);
    }
    Ok(results)
}

/// Select one late-game slot from an explicit ordered attempt list. Useful for
/// deterministic replay, duplicate testing and offline manifests; worker
/// selection is not involved because outcomes are already ordered.
pub fn select_late_attempts(
    slot_index: Option<usize>,
    spec: &CampaignSpec,
    seed: u32,
    outcomes: &[CampaignAttemptOutcome],
    options: &LateSelectionOptions,
) -> Result<LateSelectionResult, LateSelectionError> {
    let policy = crate::campaign::validate_campaign_spec(spec)
        .map_err(|error| LateSelectionError::InvalidSpec { slot_index, error })?;
    let mut seen = HashSet::new();
    select_from_attempts(
        slot_index,
        spec,
        &policy,
        seed,
        outcomes.len(),
        outcomes,
        options,
        &mut seen,
    )
}

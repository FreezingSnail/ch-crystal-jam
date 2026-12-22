//! Coreward deterministic puzzle tools: rules, fixtures and CLI.

pub mod analysis;
pub mod bonus;
pub mod campaign;
pub mod campaign_select;
pub mod chambers;
pub mod codec;
pub mod expert;
pub mod fixture;
pub mod generator;
pub mod late_pack;
pub mod pack;
pub mod policy;
pub mod rules;
pub mod search;
pub mod selection;

pub use analysis::{
    analyze_board, analyze_board_with_known_optimal, analyze_budget, prove_required_backtracking,
    AnalysisOptions, BacktrackProof, BranchSummary, CanonicalCounts, ChildStatus,
    DifficultyAnalysis, EffectReport, EffectStatus, NodeMetrics, PlanningMetrics, ProofPass,
    ReplayDiagnostics, RootStatus, TrapWitness, VisibleExample, Witness, DEFAULT_ANALYSIS_LIMIT,
    DEFAULT_DISABLED_LIMIT, DEFAULT_OPTIMAL_LIMIT,
};
pub use bonus::{
    evaluate_board as evaluate_bonus_board, evaluate_rows as evaluate_bonus_rows, generate_attempt,
    generate_bonus, AttemptOutcome, BonusCandidate, BonusCounters, BonusError, BonusOptions,
    BonusReport, CandidateAnalysis, Proof, ProofStatus, Provenance, BONUS_RECIPE,
    BONUS_RECIPE_VERSION, DEFAULT_BONUS_ATTEMPTS,
};
pub use campaign::{
    campaign_attempt_seed, generate_attempt as generate_campaign_attempt, generate_attempts,
    validate_campaign_spec, CampaignAttemptOutcome, CampaignCandidate, CampaignError,
    CampaignProofStatus, CampaignReport, CampaignSpec, ChainEvidence, ConstructionFailure,
    ConstructionReason, CAMPAIGN_RECIPE, CAMPAIGN_RECIPE_VERSION, CAMPAIGN_SEARCH_CAP,
    MAX_CAMPAIGN_WORKERS,
};
pub use campaign_select::{
    qualify_board as qualify_late_board, qualify_candidate as qualify_late_candidate,
    select_late_attempts, select_late_campaign, select_late_campaign_slots, AnalysisStatus,
    DifficultyAnalysisEvidence, DifficultyMetrics, LateAttemptRecord, LateSelectionError,
    LateSelectionOptions, LateSelectionResult, NewGemEvidence, OpeningMetrics, ProofEvidence,
    QualificationCriteria, QualifiedBoard, RecipeAdaptation, RecoveryEvidence, RecoveryWitness,
    SelectionRejection, SelectionRejectionReason, StrategyEvidence, WitnessRoute,
    DEFAULT_LATE_ANALYSIS_LIMIT, DEFAULT_LATE_DISABLED_LIMIT, DEFAULT_LATE_PROOF_LIMIT,
    DEFAULT_LATE_RECOVERY_LIMIT, DEFAULT_LATE_STRATEGY_LIMIT, DEFAULT_MAX_ADAPTATION_TRIALS,
    LATE_SELECTION_RECIPE, LATE_SELECTION_RECIPE_VERSION,
};
pub use codec::{
    decode_extended_pack, decode_extended_record, decode_pack, decode_record, emit_cpp_array,
    encode_extended_pack, encode_extended_record, encode_pack, encode_record, extended_record_len,
    record_len, CodecError, LevelRecord, EXTENDED_PACK_VERSION, PACK_VERSION,
};
pub use fixture::{parse_fixture, Fixture, FixtureError, FIXTURE_COUNT};
pub use generator::{
    generate_candidate, mix_seed, validate_generator_options, BedrockOptions, GenerationError,
    GeneratorOptions, Region, RockWeights, Xorshift32, MIX_SEED_ATTEMPT, MIX_SEED_FINISH,
    MIX_SEED_INIT, MIX_SEED_REGION, MIX_SEED_SLOT, MIX_SEED_VERSION, RECIPE_VERSION, RULES_VERSION,
    ZERO_REPLACEMENT,
};
pub use late_pack::{
    build_artifacts as build_late_artifacts, generate_to_dir as generate_late_to_dir,
    publish_artifacts as publish_late_artifacts, read_artifacts as read_late_artifacts,
    verify_artifacts as verify_late_artifacts, verify_dir as verify_late_dir, LateArtifacts,
    LateProfile, Recipe as LateRecipe, VerifiedLate, LATE_HEADER_ARRAY_NAME, LATE_HEADER_FILE,
    LATE_MANIFEST_FILE, LATE_MANIFEST_VERSION, LATE_MAX_ATTEMPTS, LATE_MAX_CAP, LATE_MAX_WORKERS,
    LATE_PACK_FILE, LATE_REVIEW_FILE, LATE_REVIEW_FORMAT, LATE_REVIEW_VERSION, LATE_SOLUTIONS_FILE,
    LATE_SOLUTIONS_FORMAT, LATE_SOLUTIONS_VERSION,
};
pub use pack::{
    build_review_pack, fnv1a64, generate_to_dir, verify_pack_dir, verify_review_pack,
    write_review_pack, PackConfig, PackError, ReviewPack, VerifiedReview, HEADER_ARRAY_NAME,
    HEADER_FILE, MANIFEST_FILE, MANIFEST_VERSION, PACK_FILE, REVIEW_SLOT_COUNT,
};
pub use policy::{
    allowed_gems_for_level, budget_for_minimum, evaluate_policy, max_dimensions_for_level,
    spare_range_for_level, validate_level, CampaignBand, CampaignPolicy, Gem, GemSet, PolicyError,
    PolicyField, PolicyInput, SelectionMode, StrategyBand, MAX_CAMPAIGN_CELLS, MAX_CAMPAIGN_HEIGHT,
    MAX_CAMPAIGN_LEVEL, MAX_CAMPAIGN_WIDTH, MAX_POLICY_NUMBER,
};
pub use rules::{
    apply_strike, apply_strike_with_disabled, preview_strike, preview_strike_with_disabled,
    replay_route, validate_energy, walk_step, Board, BoardError, Dir, Mask, Preview, Replay,
    RulesError, State, StrikeOutcome, Tile, TraceAction, TraceStep, MASK_WORDS, MAX_CELLS,
    MAX_ENERGY, MAX_HEIGHT, MAX_WIDTH,
};
pub use search::{
    analyze_plans, enumerate_cuts, enumerate_cuts_with_disabled, find_free_path,
    optimistic_reachable_mask, reachable_mask, remaining_energy_lower_bound, replay_incumbent,
    solve_board, solve_board_with_disabled_effect, solve_board_with_disabled_effect_and_incumbent,
    solve_board_with_incumbent, solve_board_with_limit, state_rep, CutEnumerator, CutOption,
    LowerBound, PlanProof, SolveResult, SolveStatus, DEFAULT_PREVIEW_CACHE_CAPACITY,
    DEFAULT_SEARCH_LIMIT, SOLVER_VERSION,
};
pub use selection::{
    campaign_slots, canonical_board_key, select_campaign, select_slot, Profile, RejectionCounts,
    RejectionReason, SelectionError, SelectionOptions, SlotResult, SlotSpec,
};
mod connection;
pub mod scaling;

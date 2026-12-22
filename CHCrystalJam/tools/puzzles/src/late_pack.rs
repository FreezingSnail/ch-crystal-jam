//! Versioned opt-in late-game campaign publication and independent verification.
//!
//! The late path is deliberately separate from the frozen legacy review pack
//! (`pack.rs`, manifest v1) and the chamber pack (`scaling.rs`, manifest v2).
//! It publishes an extended codec v2 binary plus a versioned manifest,
//! offline solutions JSON and data-only host review JSON. Publication happens
//! only after full in-memory verification and uses a staging directory plus an
//! atomic rename into a fresh output directory.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use crate::analysis::recovery::{analyze_recoveries, RecoveryStatus};
use crate::campaign::{validate_campaign_spec, CampaignSpec};
use crate::campaign_select::{
    select_late_campaign_slots, AnalysisStatus, LateSelectionOptions, LateSelectionResult,
    QualifiedBoard, DEFAULT_LATE_ANALYSIS_LIMIT, DEFAULT_LATE_DISABLED_LIMIT,
    DEFAULT_LATE_PROOF_LIMIT, DEFAULT_LATE_RECOVERY_LIMIT, DEFAULT_LATE_STRATEGY_LIMIT,
    LATE_SELECTION_RECIPE, LATE_SELECTION_RECIPE_VERSION,
};
use crate::codec::{
    decode_extended_pack, emit_cpp_array, encode_extended_pack, LevelRecord, EXTENDED_PACK_VERSION,
};
use crate::generator::RULES_VERSION;
use crate::pack::fnv1a64;
use crate::policy::{
    max_dimensions_for_level, CampaignPolicy, Gem, GemSet, PolicyInput, SelectionMode,
};
use crate::rules::{replay_route, Board, Tile};
use crate::search::{
    analyze_strategies, solve_board_with_limit, MinimumStatus, SolveStatus, StrategyStatus,
    SOLVER_VERSION,
};
use crate::selection::canonical_board_key;

pub const LATE_PACK_FILE: &str = "late_pack.bin";
pub const LATE_HEADER_FILE: &str = "late_pack.h";
pub const LATE_MANIFEST_FILE: &str = "late_manifest.txt";
pub const LATE_SOLUTIONS_FILE: &str = "late_solutions.json";
pub const LATE_REVIEW_FILE: &str = "late_review.json";
pub const LATE_HEADER_ARRAY_NAME: &str = "kCorewardLatePuzzlesPack";
pub const LATE_MANIFEST_VERSION: u32 = 3;
pub const LATE_SOLUTIONS_FORMAT: &str = "coreward-late-solutions";
pub const LATE_SOLUTIONS_VERSION: u32 = 1;
pub const LATE_REVIEW_FORMAT: &str = "coreward-late-candidates";
pub const LATE_REVIEW_VERSION: u32 = 1;
pub const LATE_DEFAULT_ATTEMPTS: u32 = 8;
pub const LATE_MAX_ATTEMPTS: u32 = 1024;
pub const LATE_MAX_CAP: usize = 10_000_000;
pub const LATE_MAX_WORKERS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LateProfile {
    Standard,
    Strict,
    Tight,
}

impl LateProfile {
    pub fn name(self) -> &'static str {
        match self {
            LateProfile::Standard => "standard",
            LateProfile::Strict => "strict",
            LateProfile::Tight => "tight",
        }
    }

    fn parse(value: &str) -> Result<LateProfile, String> {
        match value.to_ascii_lowercase().as_str() {
            "standard" => Ok(LateProfile::Standard),
            "strict" => Ok(LateProfile::Strict),
            "tight" => Ok(LateProfile::Tight),
            _ => Err(format!("invalid --profile {value:?}")),
        }
    }

    pub fn mode(self) -> SelectionMode {
        match self {
            LateProfile::Standard => SelectionMode::Standard,
            LateProfile::Strict => SelectionMode::Strict,
            LateProfile::Tight => SelectionMode::Tight,
        }
    }

    pub fn spare(self) -> u32 {
        match self {
            LateProfile::Standard | LateProfile::Strict => 1,
            LateProfile::Tight => 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub level: Option<u32>,
    pub start_level: Option<u32>,
    pub count: u32,
    pub seed: u32,
    pub size: Option<(u32, u32)>,
    pub profile: LateProfile,
    pub gems: Option<Vec<char>>,
    pub attempts: u32,
    pub proof_cap: usize,
    pub strategy_cap: usize,
    pub recovery_cap: usize,
    pub analysis_cap: usize,
    pub disabled_cap: usize,
    pub workers: usize,
}

impl Recipe {
    pub fn default_recipe(level: u32, seed: u32) -> Recipe {
        Recipe {
            level: Some(level),
            start_level: None,
            count: 1,
            seed,
            size: None,
            profile: LateProfile::Standard,
            gems: None,
            attempts: LATE_DEFAULT_ATTEMPTS,
            proof_cap: DEFAULT_LATE_PROOF_LIMIT,
            strategy_cap: DEFAULT_LATE_STRATEGY_LIMIT,
            recovery_cap: DEFAULT_LATE_RECOVERY_LIMIT,
            analysis_cap: DEFAULT_LATE_ANALYSIS_LIMIT,
            disabled_cap: DEFAULT_LATE_DISABLED_LIMIT,
            workers: 1,
        }
    }

    /// Parse command-style arguments (without `--out`). `--workers` and
    /// `--out` are excluded from the canonical recipe identity.
    pub fn parse(args: &[&str]) -> Result<Recipe, String> {
        let mut level: Option<u32> = None;
        let mut start_level: Option<u32> = None;
        let mut count: Option<u32> = None;
        let mut count_seen = false;
        let mut seed: Option<u32> = None;
        let mut size: Option<(u32, u32)> = None;
        let mut size_seen = false;
        let mut width: Option<u32> = None;
        let mut height: Option<u32> = None;
        let mut profile: Option<LateProfile> = None;
        let mut gems: Option<Option<Vec<char>>> = None;
        let mut attempts: Option<u32> = None;
        let mut proof_cap: Option<usize> = None;
        let mut strategy_cap: Option<usize> = None;
        let mut recovery_cap: Option<usize> = None;
        let mut analysis_cap: Option<usize> = None;
        let mut disabled_cap: Option<usize> = None;
        let mut workers: Option<usize> = None;
        let mut seen = HashSet::new();

        for pair in args.chunks(2) {
            let &[key, value] = pair else {
                return Err("missing option value".into());
            };
            if !seen.insert(key) {
                return Err(format!("duplicate {key}"));
            }
            let invalid = || format!("invalid {key} {value}");
            macro_rules! number {
                ($ty:ty) => {
                    value.parse::<$ty>().map_err(|_| invalid())?
                };
            }
            let set = |slot: &mut Option<u32>| {
                if slot.is_some() {
                    return Err(format!("duplicate {key}"));
                }
                *slot = Some(number!(u32));
                Ok(())
            };
            match key {
                "--level" => {
                    if level.is_some() {
                        return Err("duplicate --level".into());
                    }
                    let parsed = number!(u32);
                    level = Some(parsed);
                }
                "--start-level" => set(&mut start_level)?,
                "--count" => {
                    if count_seen {
                        return Err("duplicate --count".into());
                    }
                    count_seen = true;
                    count = Some(number!(u32));
                }
                "--seed" => set(&mut seed)?,
                "--size" => {
                    if size_seen {
                        return Err("duplicate --size".into());
                    }
                    size_seen = true;
                    if value.eq_ignore_ascii_case("auto") {
                        size = None;
                    } else {
                        let Some((w, h)) = value.split_once(['x', 'X']) else {
                            return Err(format!("invalid --size {value:?}; expected WxH"));
                        };
                        let w = w.parse::<u32>().map_err(|_| invalid())?;
                        let h = h.parse::<u32>().map_err(|_| invalid())?;
                        size = Some((w, h));
                    }
                }
                "--width" => set(&mut width)?,
                "--height" => set(&mut height)?,
                "--profile" => profile = Some(LateProfile::parse(value)?),
                "--gems" => {
                    if gems.is_some() {
                        return Err("duplicate --gems".into());
                    }
                    gems = Some(parse_gems(value)?);
                }
                "--attempts" => set(&mut attempts)?,
                "--proof-cap" => proof_cap = Some(number!(usize)),
                "--strategy-cap" => strategy_cap = Some(number!(usize)),
                "--recovery-cap" => recovery_cap = Some(number!(usize)),
                "--analysis-cap" => analysis_cap = Some(number!(usize)),
                "--disabled-cap" => disabled_cap = Some(number!(usize)),
                "--workers" => {
                    if workers.is_some() {
                        return Err("duplicate --workers".into());
                    }
                    workers = Some(number!(usize));
                }
                "--out" => return Err("--out is handled by the late command".into()),
                _ => return Err(format!("unknown late option {key}")),
            }
        }

        if width.is_some() && height.is_none() {
            return Err("--width requires --height".into());
        }
        if height.is_some() && width.is_none() {
            return Err("--height requires --width".into());
        }
        if let (Some(w), Some(h)) = (width, height) {
            match size {
                Some((sw, sh)) if (sw, sh) != (w, h) => {
                    return Err(format!(
                        "--size {sw}x{sh} conflicts with --width {w} --height {h}"
                    ))
                }
                None if size_seen => {
                    return Err("--size auto conflicts with --width/--height".into())
                }
                _ => size = Some((w, h)),
            }
        }
        if level.is_some() && start_level.is_some() {
            return Err("--level and --start-level are mutually exclusive".into());
        }
        if level.is_none() && start_level.is_none() {
            return Err("late requires --level N or --start-level N".into());
        }

        let count = count.unwrap_or(1);
        let recipe = Recipe {
            level,
            start_level,
            count,
            seed: seed.ok_or("late requires --seed N")?,
            size,
            profile: profile.unwrap_or(LateProfile::Standard),
            gems: gems.unwrap_or(None),
            attempts: attempts.unwrap_or(LATE_DEFAULT_ATTEMPTS),
            proof_cap: proof_cap.unwrap_or(DEFAULT_LATE_PROOF_LIMIT),
            strategy_cap: strategy_cap.unwrap_or(DEFAULT_LATE_STRATEGY_LIMIT),
            recovery_cap: recovery_cap.unwrap_or(DEFAULT_LATE_RECOVERY_LIMIT),
            analysis_cap: analysis_cap.unwrap_or(DEFAULT_LATE_ANALYSIS_LIMIT),
            disabled_cap: disabled_cap.unwrap_or(DEFAULT_LATE_DISABLED_LIMIT),
            workers: workers.unwrap_or(1),
        };
        recipe.validate()?;
        Ok(recipe)
    }

    pub fn levels(&self) -> Result<Vec<u32>, String> {
        if let Some(level) = self.level {
            if self.count != 1 {
                return Err("--count must be 1 with --level; use --start-level for ranges".into());
            }
            Self::validate_level_range(level, 1)?;
            return Ok(vec![level]);
        }
        let start = self
            .start_level
            .ok_or("late requires --level N or --start-level N")?;
        if self.count == 0 {
            return Err("--count must be positive".into());
        }
        Self::validate_level_range(start, self.count)?;
        Ok((0..self.count)
            .map(|offset| start + offset)
            .collect::<Vec<_>>())
    }

    fn validate_level_range(start: u32, count: u32) -> Result<(), String> {
        if count == 0 {
            return Err("--count must be positive".into());
        }
        if start == 0 {
            return Err("level must be at least 1".into());
        }
        if start < 43 {
            return Err(format!(
                "level {start} belongs to the frozen legacy campaign; use 43 or later"
            ));
        }
        if start > 254 {
            return Err(format!("level {start} exceeds maximum 254"));
        }
        let end = (start as u64) + (count as u64) - 1;
        if end > 254 {
            return Err(format!(
                "level range {start}.. exceeds maximum campaign level 254"
            ));
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        self.levels()?;
        if !(1..=LATE_MAX_ATTEMPTS).contains(&self.attempts) {
            return Err(format!(
                "--attempts must be 1..={LATE_MAX_ATTEMPTS}, got {}",
                self.attempts
            ));
        }
        for (name, cap) in [
            ("--proof-cap", self.proof_cap),
            ("--strategy-cap", self.strategy_cap),
            ("--recovery-cap", self.recovery_cap),
            ("--analysis-cap", self.analysis_cap),
            ("--disabled-cap", self.disabled_cap),
        ] {
            if cap == 0 || cap > LATE_MAX_CAP {
                return Err(format!("{name} must be 1..={LATE_MAX_CAP}, got {cap}"));
            }
        }
        if !(1..=LATE_MAX_WORKERS).contains(&self.workers) {
            return Err(format!(
                "--workers must be 1..={LATE_MAX_WORKERS}, got {}",
                self.workers
            ));
        }
        self.resolve_specs()?;
        Ok(())
    }

    /// Resolve and validate one campaign spec and policy per level. Every
    /// explicit size must fit every band in the range; profile spare/mode and
    /// gem subsets are validated through policy before any generation.
    pub fn resolve_specs(&self) -> Result<(Vec<CampaignSpec>, Vec<CampaignPolicy>), String> {
        let levels = self.levels()?;
        let mut specs = Vec::with_capacity(levels.len());
        let mut policies = Vec::with_capacity(levels.len());
        for level in levels {
            let (width, height) = match self.size {
                Some((w, h)) => (w, h),
                None => max_dimensions_for_level(level).map_err(|err| err.to_string())?,
            };
            let mut input = PolicyInput::new(
                level,
                width,
                height,
                self.profile.spare(),
                self.profile.mode(),
            );
            if let Some(gems) = &self.gems {
                input = input.with_gems(gems);
            }
            let mut spec = CampaignSpec::from_policy_input(input).with_search_cap(self.proof_cap);
            if let Some(gems) = &self.gems {
                spec = spec.with_gems(gems);
            }
            let validated = validate_campaign_spec(&spec).map_err(|err| err.to_string())?;
            specs.push(spec);
            policies.push(validated);
        }
        Ok((specs, policies))
    }

    pub fn options(&self) -> LateSelectionOptions {
        LateSelectionOptions {
            proof_limit: self.proof_cap,
            strategy_limit: self.strategy_cap,
            recovery_limit: self.recovery_cap,
            analysis_limit: self.analysis_cap,
            disabled_limit: self.disabled_cap,
            ..LateSelectionOptions::default()
        }
    }

    pub fn gems_string(&self) -> String {
        match &self.gems {
            None => "default".to_string(),
            Some(gems) => gems.iter().collect(),
        }
    }

    pub fn size_string(&self) -> String {
        match self.size {
            None => "auto".to_string(),
            Some((w, h)) => format!("{w}x{h}"),
        }
    }

    /// Canonical, workers-free recipe identity stored in the manifest. It is
    /// parseable by [`Recipe::parse`] and rebuilds the same recipe.
    pub fn canonical_inputs(&self) -> String {
        let mut out = if let Some(level) = self.level {
            format!("--level {level}")
        } else {
            format!(
                "--start-level {} --count {}",
                self.start_level.unwrap_or(0),
                self.count
            )
        };
        write!(
            out,
            " --seed {} --size {} --profile {} --gems {} --attempts {} --proof-cap {} --strategy-cap {} --recovery-cap {} --analysis-cap {} --disabled-cap {}",
            self.seed,
            self.size_string(),
            self.profile.name(),
            self.gems_string(),
            self.attempts,
            self.proof_cap,
            self.strategy_cap,
            self.recovery_cap,
            self.analysis_cap,
            self.disabled_cap
        )
        .unwrap();
        out
    }

    pub fn from_canonical_inputs(text: &str) -> Result<Recipe, String> {
        let args: Vec<&str> = text.split_whitespace().collect();
        let recipe = Recipe::parse(&args)?;
        if recipe.canonical_inputs() != text {
            return Err("canonical inputs are not in canonical form".into());
        }
        Ok(recipe)
    }
}

fn parse_gems(value: &str) -> Result<Option<Vec<char>>, String> {
    if value.eq_ignore_ascii_case("default") {
        return Ok(None);
    }
    if value.is_empty() {
        return Err("--gems subset must not be empty".into());
    }
    let mut seen = HashSet::new();
    for ch in value.chars() {
        if Gem::from_symbol(ch).is_none() {
            return Err(format!("invalid gem symbol '{ch}' in --gems"));
        }
        if !seen.insert(ch) {
            return Err(format!("duplicate gem symbol '{ch}' in --gems"));
        }
    }
    let canonical: Vec<char> = Gem::ALL
        .iter()
        .filter(|gem| seen.contains(&gem.symbol()))
        .map(|gem| gem.symbol())
        .collect();
    Ok(Some(canonical))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LateArtifacts {
    pub binary: Vec<u8>,
    pub header: String,
    pub manifest: String,
    pub solutions: String,
    pub review: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedLate {
    pub slot_count: usize,
    pub pack_size: usize,
    pub pack_fnv1a64: u64,
}

/// Generate, select and render deterministic artifacts in memory (not yet
/// verified). Callers that publish must run [`verify_artifacts`] first.
pub fn build_artifacts(recipe: &Recipe, workers: usize) -> Result<LateArtifacts, String> {
    recipe.validate()?;
    if !(1..=LATE_MAX_WORKERS).contains(&workers) {
        return Err(format!(
            "--workers must be 1..={LATE_MAX_WORKERS}, got {workers}"
        ));
    }
    let (specs, _policies) = recipe.resolve_specs()?;
    let options = recipe.options();
    let results = select_late_campaign_slots(
        &specs,
        recipe.seed,
        recipe.attempts as usize,
        workers,
        &options,
    )
    .map_err(|err| err.to_string())?;
    let mut records = Vec::with_capacity(results.len());
    for result in &results {
        let board = result.accepted.board().map_err(|err| err.to_string())?;
        records.push(
            LevelRecord::from_board_extended(&board, result.accepted.budget)
                .map_err(|err| err.to_string())?,
        );
    }
    let binary = encode_extended_pack(&records).map_err(|err| err.to_string())?;
    let header = emit_cpp_array(LATE_HEADER_ARRAY_NAME, &binary);
    let manifest = render_manifest(recipe, &results, &binary);
    let solutions = render_solutions(recipe, &results);
    let review = render_review(recipe, &results);
    Ok(LateArtifacts {
        binary,
        header,
        manifest,
        solutions,
        review,
    })
}

// ---------------------------------------------------------------------------
// Manifest rendering.
// ---------------------------------------------------------------------------

fn opt_string<T: ToString>(value: Option<T>) -> String {
    match value {
        Some(value) => value.to_string(),
        None => "none".to_string(),
    }
}

fn strategy_status_string(status: StrategyStatus) -> String {
    match status {
        StrategyStatus::Complete => "complete".to_string(),
        StrategyStatus::Limit { limit } => format!("limit:{limit}"),
    }
}

fn minimum_status_string(status: MinimumStatus) -> String {
    match status {
        MinimumStatus::Proven(m) => format!("proven:{m}"),
        MinimumStatus::Impossible => "impossible".to_string(),
        MinimumStatus::Unknown { limit } => format!("unknown:{limit}"),
    }
}

fn recovery_status_string(status: RecoveryStatus) -> String {
    match status {
        RecoveryStatus::Complete => "complete".to_string(),
        RecoveryStatus::Partial { limit } => format!("partial:{limit}"),
    }
}

fn analysis_status_string(status: AnalysisStatus) -> &'static str {
    status.label()
}

fn proof_pass_list(passes: &[crate::analysis::ProofPass]) -> String {
    passes
        .iter()
        .map(|pass| match pass {
            crate::analysis::ProofPass::Optimal => "optimal",
            crate::analysis::ProofPass::Analysis => "analysis",
            crate::analysis::ProofPass::Disabled => "disabled",
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn hex_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

fn gems_string(gems: GemSet) -> String {
    gems.symbols().into_iter().collect()
}

fn render_manifest(recipe: &Recipe, results: &[LateSelectionResult], binary: &[u8]) -> String {
    let mut out = String::new();
    macro_rules! line {
        ($($arg:tt)*) => {
            writeln!(out, $($arg)*).unwrap()
        };
    }
    line!("manifest_version={LATE_MANIFEST_VERSION}");
    line!("recipe={LATE_SELECTION_RECIPE}");
    line!("recipe_version={LATE_SELECTION_RECIPE_VERSION}");
    line!("rules_version={RULES_VERSION}");
    line!("solver_version={SOLVER_VERSION}");
    line!("pack_version={EXTENDED_PACK_VERSION}");
    line!("canonical_inputs={}", recipe.canonical_inputs());
    line!("slot_count={}", results.len());
    line!("pack_size={}", binary.len());
    line!("pack_fnv1a64={:016x}", fnv1a64(binary));
    line!("header_array={LATE_HEADER_ARRAY_NAME}");
    line!("bin_file={LATE_PACK_FILE}");
    line!("header_file={LATE_HEADER_FILE}");
    line!("manifest_file={LATE_MANIFEST_FILE}");
    line!("solutions_file={LATE_SOLUTIONS_FILE}");
    line!("review_file={LATE_REVIEW_FILE}");
    for (slot, result) in results.iter().enumerate() {
        let q = &result.accepted;
        line!("slot={slot}");
        line!("level={}", q.level);
        line!("difficulty={}", q.difficulty);
        line!("band={:?}", q.band);
        line!("width={}", q.width);
        line!("height={}", q.height);
        line!("minimum={}", q.minimum);
        line!("budget={}", q.budget);
        line!("spare={}", q.spare);
        line!("mode={}", q.mode.name());
        line!("profile={}", recipe.profile.name());
        line!("gems={}", gems_string(q.gems_used));
        line!("digest={:016x}", q.digest);
        line!("canonical_key={}", hex_bytes(&q.canonical_key));
        for (row, text) in q.rows.iter().enumerate() {
            line!("row_{row}={text}");
        }
        line!("primary_route={}", q.strategy.primary.route);
        line!("primary_spend={}", q.strategy.primary.spend);
        line!("primary_optimal={}", q.strategy.primary.optimal);
        line!("primary_paid_cuts={}", q.strategy.primary.paid_cuts);
        line!("alternative_count={}", q.strategy.alternatives.len());
        for (index, alt) in q.strategy.alternatives.iter().enumerate() {
            line!("alternative_route_{index}={}", alt.route);
            line!("alternative_spend_{index}={}", alt.spend);
            line!("alternative_optimal_{index}={}", alt.optimal);
            line!("alternative_paid_cuts_{index}={}", alt.paid_cuts);
        }
        line!("opening_winning={}", q.opening_metrics.winning_openings);
        line!("opening_optimal={}", q.opening_metrics.optimal_openings);
        line!(
            "strategy_minimum={}",
            minimum_status_string(q.strategy.minimum)
        );
        line!(
            "strategy_status={}",
            strategy_status_string(q.strategy.status)
        );
        line!(
            "strategy_within_budget_plans={}",
            q.strategy.within_budget_plans
        );
        line!("strategy_optimal_plans={}", q.strategy.optimal_plans);
        line!("strategy_winning_openings={}", q.strategy.winning_openings);
        line!("strategy_optimal_openings={}", q.strategy.optimal_openings);
        line!("strategy_states={}", q.strategy.states);
        line!("strategy_routes_saved={}", q.strategy.routes_saved);
        line!(
            "strategy_counts_incomplete={}",
            q.strategy.counts_incomplete
        );
        line!("strategy_counts_saturated={}", q.strategy.counts_saturated);
        line!("recovery_budget={}", q.recovery.budget);
        line!("recovery_minimum={}", opt_string(q.recovery.minimum));
        line!(
            "recovery_status={}",
            recovery_status_string(q.recovery.status)
        );
        line!("recovery_complete={}", q.recovery.complete);
        line!(
            "recovery_decisions_checked={}",
            q.recovery.decisions_checked
        );
        line!("recovery_choices_checked={}", q.recovery.choices_checked);
        line!("recovery_count={}", q.recovery.recovery_count);
        line!("recovery_unproven_choices={}", q.recovery.unproven_choices);
        line!("recovery_capped_suffixes={}", q.recovery.capped_suffixes);
        line!(
            "recovery_suffix_cache_hits={}",
            q.recovery.suffix_cache_hits
        );
        line!(
            "recovery_suffix_cache_misses={}",
            q.recovery.suffix_cache_misses
        );
        line!("recovery_examples_count={}", q.recovery.examples.len());
        for (index, example) in q.recovery.examples.iter().enumerate() {
            line!("recovery_route_{index}={}", example.route);
            line!("recovery_total_spend_{index}={}", example.total_spend);
            line!("recovery_decision_{index}={}", example.decision);
            line!("recovery_prefix_route_{index}={}", example.prefix_route);
            line!("recovery_prefix_spend_{index}={}", example.prefix_spend);
            line!("recovery_deviation_cost_{index}={}", example.deviation_cost);
            line!(
                "recovery_continuation_cost_{index}={}",
                example.continuation_cost
            );
        }
        line!(
            "criteria_multiple_strategies={}",
            q.criteria.multiple_strategies
        );
        line!("criteria_proven_recovery={}", q.criteria.proven_recovery);
        line!("criteria_strict_recovery={}", q.criteria.strict_recovery);
        line!("criteria_tight_exact={}", q.criteria.tight_exact);
        line!("criteria={}", q.criteria.labels().join(","));
        match &q.new_gem {
            Some(evidence) => {
                line!("chain_present=true");
                line!("chain_featured={}", evidence.featured.symbol());
                line!("chain_featured_tile={}", evidence.featured_tile.symbol());
                line!("chain_trigger={}", evidence.trigger.symbol());
                line!("chain_trigger_tile={}", evidence.trigger_tile.symbol());
                line!("chain_cost_saved={}", opt_string(evidence.cost_saved));
                line!("chain_route_step={}", evidence.route_step);
                line!("chain_linked_cost={}", evidence.linked_cost);
                line!("chain_linked_hits={}", evidence.linked_hits);
                line!("chain_direct_cost={}", evidence.direct_cost);
                line!("chain_direct_hits={}", evidence.direct_hits);
                line!("chain_cascade_depth={}", evidence.cascade_depth);
                line!("chain_trigger_cell={}", evidence.chain.trigger_cell);
                line!(
                    "chain_trigger_dir={}",
                    evidence.chain.trigger_dir.route_char()
                );
                line!("chain_featured_cell={}", evidence.chain.featured_cell);
                line!("chain_direct_from={}", evidence.chain.direct_from);
                line!(
                    "chain_direct_dir={}",
                    evidence.chain.direct_dir.route_char()
                );
            }
            None => {
                line!("chain_present=false");
            }
        }
        let metrics = &q.difficulty_metrics;
        line!("metric_primary_paid_cuts={}", metrics.primary_paid_cuts);
        line!("metric_route_paid_cuts_min={}", metrics.route_paid_cuts_min);
        line!("metric_route_paid_cuts_max={}", metrics.route_paid_cuts_max);
        line!(
            "metric_strategy_band={}",
            metrics
                .strategy_band
                .map(|band| band.name())
                .unwrap_or("none")
        );
        line!("metric_counts_saturated={}", metrics.counts_saturated);
        let analysis = &metrics.analysis;
        line!(
            "analysis_status={}",
            analysis_status_string(analysis.status)
        );
        line!("analysis_limit={}", analysis.limit);
        line!("analysis_root={}", analysis.root);
        line!("analysis_min_cuts={}", opt_string(analysis.min_cuts));
        line!("analysis_max_cuts={}", opt_string(analysis.max_cuts));
        line!(
            "analysis_critical_min={}",
            opt_string(analysis.critical_min)
        );
        line!(
            "analysis_longest_forced_run={}",
            opt_string(analysis.longest_forced_run)
        );
        line!(
            "analysis_canonical_paid_cuts={}",
            opt_string(analysis.canonical_paid_cuts)
        );
        line!(
            "analysis_canonical_critical_choices={}",
            opt_string(analysis.canonical_critical_choices)
        );
        line!("analysis_pairs={}", analysis.analysis_pairs);
        line!(
            "analysis_incomplete_passes={}",
            proof_pass_list(&analysis.incomplete_passes)
        );
        line!("proof_limit={}", q.proof.limit);
        line!("proof_states={}", q.proof.states);
        line!("proof_expansions={}", q.proof.expansions);
        line!("proof_reinsertions={}", q.proof.reinsertions);
        line!("proof_bound_checks={}", q.proof.bound_checks);
        line!("proof_bound_pruned={}", q.proof.bound_pruned);
        line!("proof_minimum_route={}", q.proof.minimum_route);
        line!(
            "proof_planned_route_verified={}",
            q.proof.planned_route_verified
        );
        line!("work_proof_cap={}", recipe.proof_cap);
        line!("work_strategy_cap={}", recipe.strategy_cap);
        line!("work_recovery_cap={}", recipe.recovery_cap);
        line!("work_analysis_cap={}", recipe.analysis_cap);
        line!("work_disabled_cap={}", recipe.disabled_cap);
        line!("seed={}", result.seed);
        line!("attempt_count={}", result.attempt_count);
        line!("attempts_used={}", result.attempts_used);
        line!("accepted_attempt={}", opt_string(q.attempt));
        let total_rejections: usize = result.construction_rejections.values().sum::<usize>()
            + result.selection_rejections.values().sum::<usize>();
        line!("rejections_total={total_rejections}");
        for (reason, count) in &result.construction_rejections {
            line!("construction_rejection_{}={count}", reason.as_str());
        }
        for (reason, count) in &result.selection_rejections {
            line!("selection_rejection_{}={count}", reason.label());
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Deterministic JSON sidecars.
// ---------------------------------------------------------------------------

fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                write!(out, "\\u{:04x}", c as u32).unwrap();
            }
            c => out.push(c),
        }
    }
    out
}

fn jstr(text: &str) -> String {
    format!("\"{}\"", json_escape(text))
}

fn entry_id(q: &QualifiedBoard) -> String {
    format!("late-{}-{:016x}", q.level, q.digest)
}

fn sorted_result_indices(results: &[LateSelectionResult]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..results.len()).collect();
    order.sort_by_key(|&index| {
        let q = &results[index].accepted;
        (q.level, q.digest, index)
    });
    order
}

fn render_solutions(recipe: &Recipe, results: &[LateSelectionResult]) -> String {
    let mut out = String::new();
    writeln!(out, "{{").unwrap();
    writeln!(out, "  \"format\": {},", jstr(LATE_SOLUTIONS_FORMAT)).unwrap();
    writeln!(out, "  \"version\": {},", LATE_SOLUTIONS_VERSION).unwrap();
    writeln!(out, "  \"recipe\": {},", jstr(LATE_SELECTION_RECIPE)).unwrap();
    writeln!(
        out,
        "  \"recipe_version\": {},",
        LATE_SELECTION_RECIPE_VERSION
    )
    .unwrap();
    writeln!(out, "  \"rules_version\": {},", RULES_VERSION).unwrap();
    writeln!(out, "  \"solver_version\": {},", SOLVER_VERSION).unwrap();
    writeln!(out, "  \"pack_version\": {},", EXTENDED_PACK_VERSION).unwrap();
    writeln!(out, "  \"slots\": [").unwrap();
    let order = sorted_result_indices(results);
    for (position, &slot) in order.iter().enumerate() {
        let result = &results[slot];
        let q = &result.accepted;
        let comma = if position + 1 < order.len() { "," } else { "" };
        writeln!(out, "    {{").unwrap();
        writeln!(out, "      \"slot\": {},", slot).unwrap();
        writeln!(out, "      \"id\": {},", jstr(&entry_id(q))).unwrap();
        writeln!(out, "      \"campaign_level\": {},", q.level).unwrap();
        writeln!(
            out,
            "      \"board_digest\": {},",
            jstr(&format!("{:016x}", q.digest))
        )
        .unwrap();
        writeln!(
            out,
            "      \"canonical_key\": {},",
            jstr(&hex_bytes(&q.canonical_key))
        )
        .unwrap();
        writeln!(out, "      \"width\": {},", q.width).unwrap();
        writeln!(out, "      \"height\": {},", q.height).unwrap();
        writeln!(out, "      \"budget\": {},", q.budget).unwrap();
        writeln!(out, "      \"minimum\": {},", q.minimum).unwrap();
        writeln!(out, "      \"spare\": {},", q.spare).unwrap();
        writeln!(out, "      \"mode\": {},", jstr(q.mode.name())).unwrap();
        writeln!(out, "      \"profile\": {},", jstr(recipe.profile.name())).unwrap();
        writeln!(out, "      \"status\": \"qualified\",").unwrap();
        writeln!(out, "      \"primary\": {{").unwrap();
        writeln!(out, "        \"slot\": {},", slot).unwrap();
        writeln!(
            out,
            "        \"route\": {},",
            jstr(&q.strategy.primary.route)
        )
        .unwrap();
        writeln!(out, "        \"spend\": {},", q.strategy.primary.spend).unwrap();
        writeln!(out, "        \"optimal\": {},", q.strategy.primary.optimal).unwrap();
        writeln!(
            out,
            "        \"paid_cuts\": {}",
            q.strategy.primary.paid_cuts
        )
        .unwrap();
        writeln!(out, "      }},").unwrap();
        writeln!(out, "      \"alternatives\": [").unwrap();
        for (i, alt) in q.strategy.alternatives.iter().enumerate() {
            let alt_comma = if i + 1 < q.strategy.alternatives.len() {
                ","
            } else {
                ""
            };
            writeln!(
                out,
                "        {{\"route\": {}, \"spend\": {}, \"optimal\": {}, \"paid_cuts\": {}}}{alt_comma}",
                jstr(&alt.route),
                alt.spend,
                alt.optimal,
                alt.paid_cuts
            )
            .unwrap();
        }
        writeln!(out, "      ],").unwrap();
        writeln!(
            out,
            "      \"openings\": {{\"winning_openings\": {}, \"optimal_openings\": {}}},",
            q.opening_metrics.winning_openings, q.opening_metrics.optimal_openings
        )
        .unwrap();
        writeln!(out, "      \"strategy\": {{").unwrap();
        writeln!(out, "        \"budget\": {},", q.strategy.budget).unwrap();
        writeln!(
            out,
            "        \"minimum\": {},",
            jstr(&minimum_status_string(q.strategy.minimum))
        )
        .unwrap();
        writeln!(
            out,
            "        \"status\": {},",
            jstr(&strategy_status_string(q.strategy.status))
        )
        .unwrap();
        writeln!(
            out,
            "        \"counts_incomplete\": {},",
            q.strategy.counts_incomplete
        )
        .unwrap();
        writeln!(
            out,
            "        \"counts_saturated\": {},",
            q.strategy.counts_saturated
        )
        .unwrap();
        writeln!(
            out,
            "        \"within_budget_plans\": {},",
            q.strategy.within_budget_plans
        )
        .unwrap();
        writeln!(
            out,
            "        \"optimal_plans\": {},",
            q.strategy.optimal_plans
        )
        .unwrap();
        writeln!(
            out,
            "        \"winning_openings\": {},",
            q.strategy.winning_openings
        )
        .unwrap();
        writeln!(
            out,
            "        \"optimal_openings\": {},",
            q.strategy.optimal_openings
        )
        .unwrap();
        writeln!(out, "        \"states\": {},", q.strategy.states).unwrap();
        writeln!(out, "        \"routes_saved\": {}", q.strategy.routes_saved).unwrap();
        writeln!(out, "      }},").unwrap();
        writeln!(out, "      \"recovery\": {{").unwrap();
        writeln!(out, "        \"budget\": {},", q.recovery.budget).unwrap();
        writeln!(
            out,
            "        \"minimum\": {},",
            match q.recovery.minimum {
                Some(minimum) => minimum.to_string(),
                None => "null".to_string(),
            }
        )
        .unwrap();
        writeln!(
            out,
            "        \"status\": {},",
            jstr(&recovery_status_string(q.recovery.status))
        )
        .unwrap();
        writeln!(out, "        \"complete\": {},", q.recovery.complete).unwrap();
        writeln!(
            out,
            "        \"decisions_checked\": {},",
            q.recovery.decisions_checked
        )
        .unwrap();
        writeln!(
            out,
            "        \"choices_checked\": {},",
            q.recovery.choices_checked
        )
        .unwrap();
        writeln!(
            out,
            "        \"recovery_count\": {},",
            q.recovery.recovery_count
        )
        .unwrap();
        writeln!(
            out,
            "        \"unproven_choices\": {},",
            q.recovery.unproven_choices
        )
        .unwrap();
        writeln!(
            out,
            "        \"capped_suffixes\": {},",
            q.recovery.capped_suffixes
        )
        .unwrap();
        writeln!(
            out,
            "        \"suffix_cache_hits\": {},",
            q.recovery.suffix_cache_hits
        )
        .unwrap();
        writeln!(
            out,
            "        \"suffix_cache_misses\": {},",
            q.recovery.suffix_cache_misses
        )
        .unwrap();
        writeln!(out, "        \"examples\": [").unwrap();
        for (i, example) in q.recovery.examples.iter().enumerate() {
            let ex_comma = if i + 1 < q.recovery.examples.len() {
                ","
            } else {
                ""
            };
            writeln!(out, "          {{").unwrap();
            writeln!(out, "            \"decision\": {},", example.decision).unwrap();
            writeln!(
                out,
                "            \"prefix_route\": {},",
                jstr(&example.prefix_route)
            )
            .unwrap();
            writeln!(
                out,
                "            \"prefix_spend\": {},",
                example.prefix_spend
            )
            .unwrap();
            writeln!(
                out,
                "            \"deviation_cost\": {},",
                example.deviation_cost
            )
            .unwrap();
            writeln!(
                out,
                "            \"continuation_cost\": {},",
                example.continuation_cost
            )
            .unwrap();
            writeln!(out, "            \"total_spend\": {},", example.total_spend).unwrap();
            writeln!(out, "            \"route\": {}", jstr(&example.route)).unwrap();
            writeln!(out, "          }}{ex_comma}").unwrap();
        }
        writeln!(out, "        ]").unwrap();
        writeln!(out, "      }},").unwrap();
        writeln!(
            out,
            "      \"criteria\": [{}],",
            q.criteria
                .labels()
                .iter()
                .map(|label| jstr(label))
                .collect::<Vec<_>>()
                .join(", ")
        )
        .unwrap();
        writeln!(out, "      \"limits\": {{").unwrap();
        writeln!(out, "        \"proof_cap\": {},", recipe.proof_cap).unwrap();
        writeln!(out, "        \"strategy_cap\": {},", recipe.strategy_cap).unwrap();
        writeln!(out, "        \"recovery_cap\": {},", recipe.recovery_cap).unwrap();
        writeln!(out, "        \"analysis_cap\": {},", recipe.analysis_cap).unwrap();
        writeln!(out, "        \"disabled_cap\": {}", recipe.disabled_cap).unwrap();
        writeln!(out, "      }},").unwrap();
        writeln!(out, "      \"work\": {{").unwrap();
        writeln!(out, "        \"proof_limit\": {},", q.proof.limit).unwrap();
        writeln!(out, "        \"proof_states\": {},", q.proof.states).unwrap();
        writeln!(out, "        \"proof_expansions\": {},", q.proof.expansions).unwrap();
        writeln!(
            out,
            "        \"proof_reinsertions\": {},",
            q.proof.reinsertions
        )
        .unwrap();
        writeln!(
            out,
            "        \"proof_bound_checks\": {},",
            q.proof.bound_checks
        )
        .unwrap();
        writeln!(
            out,
            "        \"proof_bound_pruned\": {},",
            q.proof.bound_pruned
        )
        .unwrap();
        writeln!(
            out,
            "        \"analysis_pairs\": {}",
            q.difficulty_metrics.analysis.analysis_pairs
        )
        .unwrap();
        writeln!(out, "      }},").unwrap();
        writeln!(out, "      \"provenance\": {{").unwrap();
        writeln!(out, "        \"seed\": {},", result.seed).unwrap();
        writeln!(out, "        \"attempt\": {},", opt_string(q.attempt)).unwrap();
        writeln!(out, "        \"attempt_count\": {},", result.attempt_count).unwrap();
        writeln!(out, "        \"attempts_used\": {}", result.attempts_used).unwrap();
        writeln!(out, "      }}").unwrap();
        writeln!(out, "    }}{comma}").unwrap();
    }
    writeln!(out, "  ]").unwrap();
    writeln!(out, "}}").unwrap();
    out
}

fn render_review(recipe: &Recipe, results: &[LateSelectionResult]) -> String {
    let mut out = String::new();
    writeln!(out, "{{").unwrap();
    writeln!(out, "  \"format\": {},", jstr(LATE_REVIEW_FORMAT)).unwrap();
    writeln!(out, "  \"version\": {},", LATE_REVIEW_VERSION).unwrap();
    writeln!(out, "  \"candidates\": [").unwrap();
    let order = sorted_result_indices(results);
    for (position, &slot) in order.iter().enumerate() {
        let q = &results[slot].accepted;
        let comma = if position + 1 < order.len() { "," } else { "" };
        writeln!(out, "    {{").unwrap();
        writeln!(out, "      \"id\": {},", jstr(&entry_id(q))).unwrap();
        writeln!(
            out,
            "      \"name\": {},",
            jstr(&format!("Late {} {}", q.difficulty, q.level))
        )
        .unwrap();
        writeln!(out, "      \"campaign_level\": {},", q.level).unwrap();
        writeln!(out, "      \"rows\": [").unwrap();
        for (i, row) in q.rows.iter().enumerate() {
            let row_comma = if i + 1 < q.rows.len() { "," } else { "" };
            writeln!(out, "        {}{row_comma}", jstr(row)).unwrap();
        }
        writeln!(out, "      ],").unwrap();
        writeln!(out, "      \"limit\": {},", q.budget).unwrap();
        writeln!(out, "      \"conductive\": true,").unwrap();
        writeln!(out, "      \"rules_version\": {},", RULES_VERSION).unwrap();
        writeln!(
            out,
            "      \"recipe_version\": {},",
            LATE_SELECTION_RECIPE_VERSION
        )
        .unwrap();
        writeln!(out, "      \"solver_version\": {},", SOLVER_VERSION).unwrap();
        writeln!(out, "      \"provenance\": {{").unwrap();
        writeln!(
            out,
            "        \"generator\": {},",
            jstr(LATE_SELECTION_RECIPE)
        )
        .unwrap();
        writeln!(
            out,
            "        \"recipe_version\": {},",
            LATE_SELECTION_RECIPE_VERSION
        )
        .unwrap();
        writeln!(out, "        \"solver_version\": {},", SOLVER_VERSION).unwrap();
        writeln!(out, "        \"rules_version\": {},", RULES_VERSION).unwrap();
        writeln!(out, "        \"width\": {},", q.width).unwrap();
        writeln!(out, "        \"height\": {},", q.height).unwrap();
        writeln!(out, "        \"budget\": {},", q.budget).unwrap();
        writeln!(out, "        \"level\": {},", q.level).unwrap();
        writeln!(
            out,
            "        \"digest\": {}",
            jstr(&format!("{:016x}", q.digest))
        )
        .unwrap();
        writeln!(out, "      }},").unwrap();
        writeln!(out, "      \"analysis\": {{").unwrap();
        writeln!(out, "        \"minimum\": {},", q.minimum).unwrap();
        writeln!(
            out,
            "        \"primary_spend\": {},",
            q.strategy.primary.spend
        )
        .unwrap();
        writeln!(out, "        \"proof_limit\": {},", q.proof.limit).unwrap();
        writeln!(out, "        \"proof_states\": {},", q.proof.states).unwrap();
        writeln!(out, "        \"proof_expansions\": {},", q.proof.expansions).unwrap();
        writeln!(
            out,
            "        \"proof_reinsertions\": {},",
            q.proof.reinsertions
        )
        .unwrap();
        writeln!(
            out,
            "        \"proof_bound_checks\": {},",
            q.proof.bound_checks
        )
        .unwrap();
        writeln!(
            out,
            "        \"proof_bound_pruned\": {},",
            q.proof.bound_pruned
        )
        .unwrap();
        writeln!(
            out,
            "        \"strategy_status\": {},",
            jstr(&strategy_status_string(q.strategy.status))
        )
        .unwrap();
        writeln!(
            out,
            "        \"recovery_status\": {},",
            jstr(&recovery_status_string(q.recovery.status))
        )
        .unwrap();
        writeln!(
            out,
            "        \"within_budget_plans\": {},",
            q.strategy.within_budget_plans
        )
        .unwrap();
        writeln!(
            out,
            "        \"optimal_plans\": {},",
            q.strategy.optimal_plans
        )
        .unwrap();
        writeln!(
            out,
            "        \"winning_openings\": {},",
            q.strategy.winning_openings
        )
        .unwrap();
        writeln!(
            out,
            "        \"optimal_openings\": {}",
            q.strategy.optimal_openings
        )
        .unwrap();
        writeln!(out, "      }},").unwrap();
        writeln!(out, "      \"primary\": {{").unwrap();
        writeln!(out, "        \"slot\": {},", slot).unwrap();
        writeln!(
            out,
            "        \"route\": {},",
            jstr(&q.strategy.primary.route)
        )
        .unwrap();
        writeln!(out, "        \"spend\": {},", q.strategy.primary.spend).unwrap();
        writeln!(out, "        \"optimal\": {},", q.strategy.primary.optimal).unwrap();
        writeln!(
            out,
            "        \"paid_cuts\": {}",
            q.strategy.primary.paid_cuts
        )
        .unwrap();
        writeln!(out, "      }},").unwrap();
        writeln!(out, "      \"alternatives\": [").unwrap();
        for (i, alt) in q.strategy.alternatives.iter().enumerate() {
            let alt_comma = if i + 1 < q.strategy.alternatives.len() {
                ","
            } else {
                ""
            };
            writeln!(
                out,
                "        {{\"route\": {}, \"spend\": {}, \"optimal\": {}, \"paid_cuts\": {}}}{alt_comma}",
                jstr(&alt.route),
                alt.spend,
                alt.optimal,
                alt.paid_cuts
            )
            .unwrap();
        }
        writeln!(out, "      ],").unwrap();
        writeln!(out, "      \"recovery\": [").unwrap();
        for (i, example) in q.recovery.examples.iter().enumerate() {
            let ex_comma = if i + 1 < q.recovery.examples.len() {
                ","
            } else {
                ""
            };
            writeln!(
                out,
                "        {{\"decision\": {}, \"total_spend\": {}, \"route\": {}}}{ex_comma}",
                example.decision,
                example.total_spend,
                jstr(&example.route)
            )
            .unwrap();
        }
        writeln!(out, "      ],").unwrap();
        writeln!(
            out,
            "      \"openings\": {{\"winning_openings\": {}, \"optimal_openings\": {}}},",
            q.opening_metrics.winning_openings, q.opening_metrics.optimal_openings
        )
        .unwrap();
        writeln!(out, "      \"strategy\": {{").unwrap();
        writeln!(
            out,
            "        \"status\": {},",
            jstr(&strategy_status_string(q.strategy.status))
        )
        .unwrap();
        writeln!(
            out,
            "        \"counts_incomplete\": {},",
            q.strategy.counts_incomplete
        )
        .unwrap();
        writeln!(
            out,
            "        \"counts_saturated\": {},",
            q.strategy.counts_saturated
        )
        .unwrap();
        writeln!(
            out,
            "        \"within_budget_plans\": {},",
            q.strategy.within_budget_plans
        )
        .unwrap();
        writeln!(
            out,
            "        \"optimal_plans\": {},",
            q.strategy.optimal_plans
        )
        .unwrap();
        writeln!(
            out,
            "        \"winning_openings\": {},",
            q.strategy.winning_openings
        )
        .unwrap();
        writeln!(
            out,
            "        \"optimal_openings\": {},",
            q.strategy.optimal_openings
        )
        .unwrap();
        writeln!(out, "        \"states\": {},", q.strategy.states).unwrap();
        writeln!(out, "        \"routes_saved\": {}", q.strategy.routes_saved).unwrap();
        writeln!(out, "      }},").unwrap();
        writeln!(out, "      \"status\": \"qualified\",").unwrap();
        writeln!(out, "      \"limits\": {{").unwrap();
        writeln!(out, "        \"proof_cap\": {},", recipe.proof_cap).unwrap();
        writeln!(out, "        \"strategy_cap\": {},", recipe.strategy_cap).unwrap();
        writeln!(out, "        \"recovery_cap\": {},", recipe.recovery_cap).unwrap();
        writeln!(out, "        \"analysis_cap\": {},", recipe.analysis_cap).unwrap();
        writeln!(out, "        \"disabled_cap\": {}", recipe.disabled_cap).unwrap();
        writeln!(out, "      }},").unwrap();
        writeln!(out, "      \"chain\": {{").unwrap();
        match &q.new_gem {
            Some(evidence) => {
                writeln!(out, "        \"present\": true,").unwrap();
                writeln!(
                    out,
                    "        \"featured\": {},",
                    jstr(&evidence.featured.symbol().to_string())
                )
                .unwrap();
                writeln!(
                    out,
                    "        \"featured_tile\": {},",
                    jstr(&evidence.featured_tile.symbol().to_string())
                )
                .unwrap();
                writeln!(
                    out,
                    "        \"trigger\": {},",
                    jstr(&evidence.trigger.symbol().to_string())
                )
                .unwrap();
                writeln!(
                    out,
                    "        \"trigger_tile\": {},",
                    jstr(&evidence.trigger_tile.symbol().to_string())
                )
                .unwrap();
                writeln!(
                    out,
                    "        \"cost_saved\": {},",
                    match evidence.cost_saved {
                        Some(value) => value.to_string(),
                        None => "null".to_string(),
                    }
                )
                .unwrap();
                writeln!(out, "        \"route_step\": {},", evidence.route_step).unwrap();
                writeln!(out, "        \"linked_cost\": {},", evidence.linked_cost).unwrap();
                writeln!(out, "        \"linked_hits\": {},", evidence.linked_hits).unwrap();
                writeln!(out, "        \"direct_cost\": {},", evidence.direct_cost).unwrap();
                writeln!(out, "        \"direct_hits\": {},", evidence.direct_hits).unwrap();
                writeln!(out, "        \"cascade_depth\": {}", evidence.cascade_depth).unwrap();
            }
            None => {
                writeln!(out, "        \"present\": false").unwrap();
            }
        }
        writeln!(out, "      }},").unwrap();
        writeln!(
            out,
            "      \"criteria\": [{}],",
            q.criteria
                .labels()
                .iter()
                .map(|label| jstr(label))
                .collect::<Vec<_>>()
                .join(", ")
        )
        .unwrap();
        writeln!(
            out,
            "      \"digest\": {},",
            jstr(&format!("{:016x}", q.digest))
        )
        .unwrap();
        writeln!(
            out,
            "      \"canonical_key\": {}",
            jstr(&hex_bytes(&q.canonical_key))
        )
        .unwrap();
        writeln!(out, "    }}{comma}").unwrap();
    }
    writeln!(out, "  ]").unwrap();
    writeln!(out, "}}").unwrap();
    out
}

// ---------------------------------------------------------------------------
// Verification.
// ---------------------------------------------------------------------------

struct ParsedManifest {
    header: BTreeMap<String, String>,
    slots: Vec<BTreeMap<String, String>>,
}

fn parse_manifest(text: &str) -> Result<ParsedManifest, String> {
    let Some(body) = text.strip_suffix('\n') else {
        return Err("manifest missing trailing newline".into());
    };
    let mut header = BTreeMap::new();
    let mut slots: Vec<BTreeMap<String, String>> = Vec::new();
    for (number, line) in body.split('\n').enumerate() {
        if line.is_empty() {
            return Err(format!("manifest has empty line at {}", number + 1));
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("malformed manifest line {}: {line:?}", number + 1));
        };
        if key.is_empty() {
            return Err(format!("empty manifest key at line {}", number + 1));
        }
        if key == "slot" {
            let index = value
                .parse::<usize>()
                .map_err(|_| format!("invalid slot index {value:?}"))?;
            if index != slots.len() {
                return Err(format!(
                    "slot order mismatch: expected slot {} found {index}",
                    slots.len()
                ));
            }
            slots.push(BTreeMap::new());
            continue;
        }
        let target = match slots.last_mut() {
            Some(slot) => slot,
            None => &mut header,
        };
        if target.insert(key.to_string(), value.to_string()).is_some() {
            return Err(format!("duplicate manifest key {key}"));
        }
    }
    Ok(ParsedManifest { header, slots })
}

fn hget<'a>(map: &'a BTreeMap<String, String>, key: &str) -> Result<&'a str, String> {
    map.get(key)
        .map(|value| value.as_str())
        .ok_or_else(|| format!("manifest missing key {key}"))
}

fn hparse_u32(map: &BTreeMap<String, String>, key: &str) -> Result<u32, String> {
    hget(map, key)?
        .parse::<u32>()
        .map_err(|_| format!("invalid manifest {key} value {:?}", hget(map, key)))
}

fn hparse_u16(map: &BTreeMap<String, String>, key: &str) -> Result<u16, String> {
    hget(map, key)?
        .parse::<u16>()
        .map_err(|_| format!("invalid manifest {key} value {:?}", hget(map, key)))
}

fn hparse_usize(map: &BTreeMap<String, String>, key: &str) -> Result<usize, String> {
    hget(map, key)?
        .parse::<usize>()
        .map_err(|_| format!("invalid manifest {key} value {:?}", hget(map, key)))
}

fn hparse_bool(map: &BTreeMap<String, String>, key: &str) -> Result<bool, String> {
    match hget(map, key)? {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(format!("invalid manifest {key} boolean {other:?}")),
    }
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

fn check_board_policy(board: &Board, policy: &CampaignPolicy) -> Result<(), String> {
    let gems = board_gems(board);
    if !gems.is_subset_of(policy.requested_gems) {
        return Err("board contains a gem outside the requested subset".into());
    }
    let special_present = board
        .tiles
        .iter()
        .any(|tile| matches!(tile, Tile::Topaz | Tile::Quartz | Tile::Aquamarine));
    match policy.band {
        crate::policy::CampaignBand::Expert => {
            if special_present {
                return Err("Expert board contains a special gem".into());
            }
        }
        crate::policy::CampaignBand::SuperExpertTopaz => {
            if !board.tiles.contains(&Tile::Topaz) {
                return Err("Topaz band board is missing Topaz".into());
            }
        }
        crate::policy::CampaignBand::SuperExpertRoseQuartz => {
            if !board.tiles.contains(&Tile::Quartz) {
                return Err("Rose Quartz band board is missing Quartz".into());
            }
        }
        crate::policy::CampaignBand::SuperExpertAquamarine => {
            if !board.tiles.contains(&Tile::Aquamarine) {
                return Err("Aquamarine band board is missing Aquamarine".into());
            }
        }
        crate::policy::CampaignBand::Master => {
            if !special_present {
                return Err("Master board is missing a special gem".into());
            }
        }
        crate::policy::CampaignBand::Frozen => {
            return Err("frozen level in late pack".into());
        }
    }
    Ok(())
}

fn parse_route(value: &str) -> Result<String, String> {
    if value.is_empty() {
        return Err("empty route".into());
    }
    if !value.chars().all(|ch| matches!(ch, 'U' | 'R' | 'D' | 'L')) {
        return Err(format!("invalid UDLR route {value:?}"));
    }
    Ok(value.to_string())
}

fn replay_checked(
    board: &Board,
    budget: u16,
    route: &str,
    spend: u16,
    label: &str,
) -> Result<u32, String> {
    let replay = replay_route(board, budget, route, true)
        .map_err(|err| format!("{label} route replay failed: {err}"))?;
    if !replay.won {
        return Err(format!("{label} route did not win"));
    }
    if replay.spent != spend {
        return Err(format!(
            "{label} route spent {} but reported {spend}",
            replay.spent
        ));
    }
    if replay.spent > budget {
        return Err(format!("{label} route exceeds budget {budget}"));
    }
    Ok(replay.paid_cuts)
}

/// Independently verify all late artifacts: decode extended v2 binary, check
/// header/hash/count/versions/IDs/digests/levels, re-prove M and recompute the
/// budget/policy, re-run strategy and recovery analyses with the recorded
/// limits, replay every route, rebuild the deterministic selection with
/// workers=1 and compare all five artifacts byte-for-byte.
pub fn verify_artifacts(artifacts: &LateArtifacts) -> Result<VerifiedLate, String> {
    let parsed = parse_manifest(&artifacts.manifest)?;
    let header = &parsed.header;
    if hparse_u32(header, "manifest_version")? != LATE_MANIFEST_VERSION {
        return Err(format!(
            "manifest_version {} is not {LATE_MANIFEST_VERSION}",
            hget(header, "manifest_version")?
        ));
    }
    if hget(header, "recipe")? != LATE_SELECTION_RECIPE {
        return Err("manifest recipe mismatch".into());
    }
    if hparse_u32(header, "recipe_version")? != LATE_SELECTION_RECIPE_VERSION {
        return Err("manifest recipe_version mismatch".into());
    }
    if hparse_u32(header, "rules_version")? != RULES_VERSION {
        return Err("manifest rules_version mismatch".into());
    }
    if hparse_u32(header, "solver_version")? != SOLVER_VERSION {
        return Err("manifest solver_version mismatch".into());
    }
    if hparse_u32(header, "pack_version")? != EXTENDED_PACK_VERSION as u32 {
        return Err("manifest pack_version mismatch (expected extended v2)".into());
    }
    if hget(header, "header_array")? != LATE_HEADER_ARRAY_NAME {
        return Err("manifest header_array mismatch".into());
    }
    if hget(header, "bin_file")? != LATE_PACK_FILE
        || hget(header, "header_file")? != LATE_HEADER_FILE
        || hget(header, "manifest_file")? != LATE_MANIFEST_FILE
        || hget(header, "solutions_file")? != LATE_SOLUTIONS_FILE
        || hget(header, "review_file")? != LATE_REVIEW_FILE
    {
        return Err("manifest file name mismatch".into());
    }
    let canonical_inputs = hget(header, "canonical_inputs")?;
    let recipe = Recipe::from_canonical_inputs(canonical_inputs)?;
    let (specs, policies) = recipe.resolve_specs()?;
    let slot_count = hparse_usize(header, "slot_count")?;
    if slot_count != specs.len() {
        return Err(format!(
            "manifest slot_count {slot_count} does not match recipe count {}",
            specs.len()
        ));
    }
    if parsed.slots.len() != slot_count {
        return Err(format!(
            "manifest has {} slot blocks, expected {slot_count}",
            parsed.slots.len()
        ));
    }
    if hparse_usize(header, "pack_size")? != artifacts.binary.len() {
        return Err(format!(
            "pack_size {} does not match binary length {}",
            hget(header, "pack_size")?,
            artifacts.binary.len()
        ));
    }
    let actual_hash = fnv1a64(&artifacts.binary);
    let expected_hash = hget(header, "pack_fnv1a64")?;
    if expected_hash != format!("{actual_hash:016x}") {
        return Err(format!(
            "pack_fnv1a64 {expected_hash} does not match computed {actual_hash:016x}"
        ));
    }
    let expected_header = emit_cpp_array(LATE_HEADER_ARRAY_NAME, &artifacts.binary);
    if artifacts.header != expected_header {
        return Err("header does not match emitted C++ array for binary".into());
    }
    let records = decode_extended_pack(&artifacts.binary, slot_count)
        .map_err(|err| format!("failed to decode extended pack: {err}"))?;
    if records.len() != slot_count {
        return Err(format!(
            "decoded {} records, expected {slot_count}",
            records.len()
        ));
    }
    for (slot, (block, record)) in parsed.slots.iter().zip(records.iter()).enumerate() {
        let expected_level = policies[slot].level;
        if hparse_u32(block, "level")? != expected_level {
            return Err(format!(
                "slot {slot} level {} does not match recipe level {expected_level}",
                hget(block, "level")?
            ));
        }
        let policy = &policies[slot];
        let board = record
            .to_board_extended()
            .map_err(|err| format!("slot {slot} decoded board invalid: {err}"))?;
        if board.width as u32 != policy.width || board.height as u32 != policy.height {
            return Err(format!(
                "slot {slot} decoded dimensions do not match policy"
            ));
        }
        if hparse_u32(block, "width")? != board.width as u32
            || hparse_u32(block, "height")? != board.height as u32
        {
            return Err(format!(
                "slot {slot} manifest dimensions do not match board"
            ));
        }
        if hparse_u16(block, "budget")? != record.budget {
            return Err(format!("slot {slot} manifest budget does not match record"));
        }
        if hget(block, "mode")? != policy.mode.name()
            || hparse_u32(block, "spare")? != policy.spare
            || hget(block, "profile")? != recipe.profile.name()
            || hget(block, "difficulty")? != policy.difficulty_name()
        {
            return Err(format!(
                "slot {slot} manifest profile/policy fields mismatch"
            ));
        }
        let board_rows = board.rows();
        if board_rows.len() != board.height as usize {
            return Err(format!("slot {slot} board rows mismatch"));
        }
        for (row, text) in board_rows.iter().enumerate() {
            let key = format!("row_{row}");
            if hget(block, &key)? != text {
                return Err(format!("slot {slot} row {row} mismatch"));
            }
        }
        let gems = board_gems(&board);
        if hget(block, "gems")? != gems_string(gems) {
            return Err(format!("slot {slot} gems mismatch"));
        }
        check_board_policy(&board, policy).map_err(|err| format!("slot {slot}: {err}"))?;
        let canonical_key = canonical_board_key(&board);
        let digest = fnv1a64(&canonical_key);
        if hget(block, "canonical_key")? != hex_bytes(&canonical_key)
            || hget(block, "digest")? != format!("{digest:016x}")
        {
            return Err(format!("slot {slot} board identity/digest mismatch"));
        }
        let solve = solve_board_with_limit(&board, recipe.proof_cap);
        let (minimum, solver_route) = match &solve.status {
            SolveStatus::Solved { min_energy, route } => (*min_energy, route.clone()),
            SolveStatus::Impossible => {
                return Err(format!("slot {slot} decoded board is impossible"))
            }
            SolveStatus::Limit { limit } => {
                return Err(format!("slot {slot} decoded board proof hit limit {limit}"))
            }
        };
        let solver_replay = replay_route(&board, minimum, &solver_route, false)
            .map_err(|err| format!("slot {slot} solver route failed: {err}"))?;
        if !solver_replay.won || solver_replay.spent != minimum {
            return Err(format!("slot {slot} solver route did not replay to M"));
        }
        if hparse_u16(block, "minimum")? != minimum {
            return Err(format!("slot {slot} minimum mismatch"));
        }
        let expected_budget = policy
            .budget_for_minimum(minimum as u32)
            .map_err(|err| format!("slot {slot} budget overflow: {err}"))?;
        if record.budget != expected_budget || hparse_u16(block, "budget")? != expected_budget {
            return Err(format!(
                "slot {slot} budget mismatch: policy {expected_budget}"
            ));
        }
        let budget = expected_budget;
        let primary_route = parse_route(hget(block, "primary_route")?)?;
        let primary_spend = hparse_u16(block, "primary_spend")?;
        if primary_spend != minimum || !hparse_bool(block, "primary_optimal")? {
            return Err(format!("slot {slot} primary witness is not optimal"));
        }
        let primary_cuts = replay_checked(&board, budget, &primary_route, primary_spend, "primary")
            .map_err(|err| format!("slot {slot} {err}"))?;
        if hparse_u32(block, "primary_paid_cuts")? != primary_cuts {
            return Err(format!("slot {slot} primary paid_cuts mismatch"));
        }
        let alternative_count = hparse_usize(block, "alternative_count")?;
        if alternative_count > 3 {
            return Err(format!(
                "slot {slot} has {alternative_count} alternatives (max 3)"
            ));
        }
        for index in 0..alternative_count {
            let route = parse_route(hget(block, &format!("alternative_route_{index}"))?)?;
            let spend = hparse_u16(block, &format!("alternative_spend_{index}"))?;
            let cuts = replay_checked(&board, budget, &route, spend, "alternative")
                .map_err(|err| format!("slot {slot} {err}"))?;
            if hparse_u32(block, &format!("alternative_paid_cuts_{index}"))? != cuts {
                return Err(format!(
                    "slot {slot} alternative {index} paid_cuts mismatch"
                ));
            }
            let optimal = hparse_bool(block, &format!("alternative_optimal_{index}"))?;
            if optimal != (spend == minimum) {
                return Err(format!(
                    "slot {slot} alternative {index} optimal flag mismatch"
                ));
            }
        }
        let example_count = hparse_usize(block, "recovery_examples_count")?;
        for index in 0..example_count {
            let route = parse_route(hget(block, &format!("recovery_route_{index}"))?)?;
            let spend = hparse_u16(block, &format!("recovery_total_spend_{index}"))?;
            replay_checked(&board, budget, &route, spend, "recovery")
                .map_err(|err| format!("slot {slot} {err}"))?;
            if spend > budget {
                return Err(format!("slot {slot} recovery spend exceeds budget"));
            }
        }
        // Independently re-run strategy analysis with the recorded limit.
        let strategy = analyze_strategies(&board, budget, recipe.strategy_cap)
            .map_err(|err| format!("slot {slot} strategy analysis failed: {err}"))?;
        if hget(block, "strategy_status")? != strategy_status_string(strategy.status)
            || hget(block, "strategy_minimum")? != minimum_status_string(strategy.minimum)
            || hparse_u32(block, "strategy_within_budget_plans")? != strategy.within_budget_plans
            || hparse_u32(block, "strategy_optimal_plans")? != strategy.optimal_plans
            || hparse_u32(block, "strategy_winning_openings")? != strategy.winning_openings
            || hparse_u32(block, "strategy_optimal_openings")? != strategy.optimal_openings
            || hparse_usize(block, "strategy_states")? != strategy.states
            || hparse_usize(block, "strategy_routes_saved")? != strategy.routes_saved
            || hparse_bool(block, "strategy_counts_incomplete")? != strategy.counts_incomplete
            || hparse_bool(block, "strategy_counts_saturated")? != strategy.counts_saturated
        {
            return Err(format!("slot {slot} strategy evidence mismatch"));
        }
        if strategy.routes.len() != 1 + alternative_count {
            return Err(format!("slot {slot} strategy witness count mismatch"));
        }
        if strategy.routes[0].route != primary_route || strategy.routes[0].spend != primary_spend {
            return Err(format!("slot {slot} strategy primary witness mismatch"));
        }
        for (index, route) in strategy.routes.iter().skip(1).enumerate() {
            if route.route != hget(block, &format!("alternative_route_{index}"))?
                || route.spend != hparse_u16(block, &format!("alternative_spend_{index}"))?
            {
                return Err(format!("slot {slot} strategy alternative {index} mismatch"));
            }
        }
        // Independently re-run bounded recovery analysis with recorded limit.
        let recovery = analyze_recoveries(&board, budget, recipe.recovery_cap)
            .map_err(|err| format!("slot {slot} recovery analysis failed: {err}"))?;
        if hget(block, "recovery_status")? != recovery_status_string(recovery.status)
            || hparse_bool(block, "recovery_complete")? != recovery.is_complete()
            || hparse_usize(block, "recovery_decisions_checked")? != recovery.decisions_checked
            || hparse_usize(block, "recovery_choices_checked")? != recovery.choices_checked
            || hparse_usize(block, "recovery_count")? != recovery.recovery_count()
            || hparse_usize(block, "recovery_unproven_choices")? != recovery.unproven_choices
            || hparse_usize(block, "recovery_capped_suffixes")? != recovery.capped_suffixes
            || hparse_usize(block, "recovery_suffix_cache_hits")? != recovery.suffix_cache_hits
            || hparse_usize(block, "recovery_suffix_cache_misses")? != recovery.suffix_cache_misses
            || recovery.minimum != Some(minimum)
            || recovery.recoveries.len() != example_count
        {
            return Err(format!("slot {slot} recovery evidence mismatch"));
        }
        for (index, example) in recovery.recoveries.iter().enumerate() {
            if example.route != hget(block, &format!("recovery_route_{index}"))?
                || example.total_spend
                    != hparse_u16(block, &format!("recovery_total_spend_{index}"))?
            {
                return Err(format!("slot {slot} recovery example {index} mismatch"));
            }
        }
        let _ = &specs;
    }
    // Rebuild deterministically from the canonical inputs with workers=1.
    let rebuilt = build_artifacts(&recipe, 1)?;
    if rebuilt.binary != artifacts.binary {
        return Err("rebuilt binary differs from published binary".into());
    }
    if rebuilt.header != artifacts.header {
        return Err("rebuilt header differs from published header".into());
    }
    if rebuilt.manifest != artifacts.manifest {
        return Err("manifest does not match canonical rebuilt manifest".into());
    }
    if rebuilt.solutions != artifacts.solutions {
        return Err("solutions JSON does not match canonical rebuilt solutions".into());
    }
    if rebuilt.review != artifacts.review {
        return Err("review JSON does not match canonical rebuilt review".into());
    }
    Ok(VerifiedLate {
        slot_count,
        pack_size: artifacts.binary.len(),
        pack_fnv1a64: actual_hash,
    })
}

// ---------------------------------------------------------------------------
// Filesystem read/publish.
// ---------------------------------------------------------------------------

pub fn read_artifacts(dir: &Path) -> Result<LateArtifacts, String> {
    let read_bytes = |name: &str| {
        fs::read(dir.join(name)).map_err(|err| format!("failed to read {name}: {err}"))
    };
    let read_text = |name: &str| {
        fs::read_to_string(dir.join(name)).map_err(|err| format!("failed to read {name}: {err}"))
    };
    Ok(LateArtifacts {
        binary: read_bytes(LATE_PACK_FILE)?,
        header: read_text(LATE_HEADER_FILE)?,
        manifest: read_text(LATE_MANIFEST_FILE)?,
        solutions: read_text(LATE_SOLUTIONS_FILE)?,
        review: read_text(LATE_REVIEW_FILE)?,
    })
}

pub fn verify_dir(dir: &Path) -> Result<VerifiedLate, String> {
    let artifacts = read_artifacts(dir)?;
    verify_artifacts(&artifacts)
}

/// Verify artifacts in memory, then write them into a fresh directory via
/// staging plus an atomic rename. An existing destination is an error and is
/// left untouched; verification failure writes nothing.
pub fn publish_artifacts(artifacts: &LateArtifacts, dir: &Path) -> Result<(), String> {
    if dir.exists() {
        return Err(format!(
            "output directory {:?} already exists; refusing to overwrite",
            dir
        ));
    }
    verify_artifacts(artifacts)?;
    let parent = dir
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)
        .map_err(|err| format!("failed to create parent directory: {err}"))?;
    let mut staging = None;
    for attempt in 0..1000u32 {
        let candidate = parent.join(format!(".coreward-late-{}-{attempt}", std::process::id()));
        if !candidate.exists() {
            fs::create_dir(&candidate)
                .map_err(|err| format!("failed to create staging directory: {err}"))?;
            staging = Some(candidate);
            break;
        }
    }
    let staging = staging.ok_or("failed to allocate staging directory")?;
    let result = (|| -> Result<(), String> {
        fs::write(staging.join(LATE_PACK_FILE), &artifacts.binary)
            .map_err(|err| format!("failed to write {LATE_PACK_FILE}: {err}"))?;
        fs::write(staging.join(LATE_HEADER_FILE), &artifacts.header)
            .map_err(|err| format!("failed to write {LATE_HEADER_FILE}: {err}"))?;
        fs::write(staging.join(LATE_MANIFEST_FILE), &artifacts.manifest)
            .map_err(|err| format!("failed to write {LATE_MANIFEST_FILE}: {err}"))?;
        fs::write(staging.join(LATE_SOLUTIONS_FILE), &artifacts.solutions)
            .map_err(|err| format!("failed to write {LATE_SOLUTIONS_FILE}: {err}"))?;
        fs::write(staging.join(LATE_REVIEW_FILE), &artifacts.review)
            .map_err(|err| format!("failed to write {LATE_REVIEW_FILE}: {err}"))?;
        if dir.exists() {
            return Err(format!(
                "output directory {:?} appeared during publication",
                dir
            ));
        }
        fs::rename(&staging, dir)
            .map_err(|err| format!("failed to publish output directory: {err}"))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

/// Build, fully verify in memory, then publish into a fresh output directory.
pub fn generate_to_dir(recipe: &Recipe, out_dir: &Path) -> Result<LateArtifacts, String> {
    if out_dir.exists() {
        return Err(format!(
            "output directory {:?} already exists; refusing to overwrite",
            out_dir
        ));
    }
    let artifacts = build_artifacts(recipe, recipe.workers)?;
    publish_artifacts(&artifacts, out_dir)?;
    Ok(artifacts)
}

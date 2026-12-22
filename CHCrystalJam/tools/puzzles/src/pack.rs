//! Review pack generation and independent verification.
//!
//! A review pack is four artifacts in one output directory:
//! - `puzzles.bin`: pack v1 (`encode_pack`) of the nine selected boards;
//! - `puzzles.h`: `emit_cpp_array(HEADER_ARRAY_NAME, binary)`;
//! - `solutions.json`: verified routes by slot for offline use;
//! - `manifest.txt`: a deterministic, strictly ordered `key=value` manifest
//!   containing inputs, thresholds, rows, routes, proof results, metrics and
//!   rejection counts.
//!
//! Selection is never trusted at publication time. Before any file is written
//! the in-memory artifacts are decoded, re-solved, re-scored and replayed by
//! [`verify_review_pack`], which also rebuilds the canonical manifest and
//! compares it byte for byte.

use std::collections::HashSet;
use std::fmt;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use crate::analysis::{
    analyze_board_with_known_optimal, AnalysisOptions, CanonicalCounts, EffectStatus, NodeMetrics,
    ProofPass, RootStatus, VisibleExample, Witness, DEFAULT_ANALYSIS_LIMIT, DEFAULT_DISABLED_LIMIT,
    DEFAULT_OPTIMAL_LIMIT,
};
use crate::codec::{
    decode_pack, emit_cpp_array, encode_pack, CodecError, LevelRecord, PACK_VERSION,
};
use crate::generator::{
    BedrockOptions, GeneratorOptions, RockWeights, RECIPE_VERSION, RULES_VERSION,
};
use crate::rules::{replay_route, Dir, Tile};
use crate::search::{solve_board_with_limit, SolveStatus};
use crate::selection::{
    campaign_slots, canonical_board_key, select_campaign, RejectionCounts, RejectionReason,
    SelectionError, SelectionOptions, SlotResult, SlotSpec,
};

/// Packed level records file name.
pub const PACK_FILE: &str = "puzzles.bin";
/// C++ header file name containing the exact pack bytes.
pub const HEADER_FILE: &str = "puzzles.h";
/// Deterministic review manifest file name.
pub const MANIFEST_FILE: &str = "manifest.txt";
/// Standalone routes for future browser use.
pub const SOLUTIONS_FILE: &str = "solutions.json";
/// C++ constant array name emitted in [`HEADER_FILE`].
pub const HEADER_ARRAY_NAME: &str = "kCorewardPuzzlesPack";
/// Version of the review manifest grammar.
pub const MANIFEST_VERSION: u32 = 1;
/// Number of boards in the review pack.
pub const REVIEW_SLOT_COUNT: usize = 9;

/// FNV-1a 64-bit hash of arbitrary bytes.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &byte in bytes {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3u64);
    }
    hash
}

/// Error from building, writing or verifying a review pack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PackError {
    Selection(SelectionError),
    Codec(CodecError),
    InvalidConfig(String),
    Manifest(String),
    Verify(String),
    Io(String),
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PackError::Selection(err) => write!(f, "selection failed: {err}"),
            PackError::Codec(err) => write!(f, "codec failed: {err}"),
            PackError::InvalidConfig(message) => write!(f, "invalid pack config: {message}"),
            PackError::Manifest(message) => write!(f, "invalid manifest: {message}"),
            PackError::Verify(message) => write!(f, "verification failed: {message}"),
            PackError::Io(message) => write!(f, "io error: {message}"),
        }
    }
}

impl std::error::Error for PackError {}

impl From<SelectionError> for PackError {
    fn from(err: SelectionError) -> PackError {
        PackError::Selection(err)
    }
}

impl From<CodecError> for PackError {
    fn from(err: CodecError) -> PackError {
        PackError::Codec(err)
    }
}

/// Resolved inputs for a campaign review pack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackConfig {
    pub seed: u32,
    pub slots: Vec<SlotSpec>,
    pub selection: SelectionOptions,
}

impl PackConfig {
    /// The nine-slot seed 2026 campaign with default selection options.
    pub fn campaign(seed: u32) -> PackConfig {
        PackConfig {
            seed,
            slots: campaign_slots(),
            selection: SelectionOptions::default(),
        }
    }

    /// Select, build, verify and return the review pack in memory.
    pub fn build(&self) -> Result<ReviewPack, PackError> {
        build_review_pack(self.seed, &self.slots, &self.selection)
    }
}

/// Verified in-memory review pack artifacts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewPack {
    pub seed: u32,
    pub slots: Vec<SlotResult>,
    pub selection: SelectionOptions,
    pub binary: Vec<u8>,
    pub header: String,
    pub manifest: String,
    pub pack_fnv1a64: u64,
}

impl ReviewPack {
    /// Selected per-slot results in campaign order.
    pub fn results(&self) -> &[SlotResult] {
        &self.slots
    }
}

/// Result of independent verification of an on-disk or in-memory pack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedReview {
    pub seed: u32,
    pub selection: SelectionOptions,
    pub slot_count: usize,
    pub pack_size: usize,
    pub pack_fnv1a64: u64,
    pub records: Vec<LevelRecord>,
    /// Canonical manifest rebuilt from verified decoded/recomputed data; equal
    /// byte-for-byte to the accepted input manifest.
    pub canonical_manifest: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OptimalProof {
    Solved,
    Impossible,
    Limit,
}

impl OptimalProof {
    fn label(self) -> &'static str {
        match self {
            OptimalProof::Solved => "solved",
            OptimalProof::Impossible => "impossible",
            OptimalProof::Limit => "limit",
        }
    }

    fn parse(value: &str) -> Result<OptimalProof, PackError> {
        match value {
            "solved" => Ok(OptimalProof::Solved),
            "impossible" => Ok(OptimalProof::Impossible),
            "limit" => Ok(OptimalProof::Limit),
            other => Err(PackError::Manifest(format!(
                "invalid optimal proof status {other:?}"
            ))),
        }
    }

    fn from_status(status: &SolveStatus) -> OptimalProof {
        match status {
            SolveStatus::Solved { .. } => OptimalProof::Solved,
            SolveStatus::Impossible => OptimalProof::Impossible,
            SolveStatus::Limit { .. } => OptimalProof::Limit,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AnalysisProof {
    Win,
    Lose,
    Unknown,
}

impl AnalysisProof {
    fn label(self) -> &'static str {
        match self {
            AnalysisProof::Win => "win",
            AnalysisProof::Lose => "lose",
            AnalysisProof::Unknown => "unknown",
        }
    }

    fn parse(value: &str) -> Result<AnalysisProof, PackError> {
        match value {
            "win" => Ok(AnalysisProof::Win),
            "lose" => Ok(AnalysisProof::Lose),
            "unknown" => Ok(AnalysisProof::Unknown),
            other => Err(PackError::Manifest(format!(
                "invalid analysis proof status {other:?}"
            ))),
        }
    }

    fn from_status(status: &RootStatus) -> AnalysisProof {
        match status {
            RootStatus::Win(_) => AnalysisProof::Win,
            RootStatus::Lose => AnalysisProof::Lose,
            RootStatus::Unknown => AnalysisProof::Unknown,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DisabledProof {
    NotRequested,
    Optional,
    Required,
    Inconclusive,
}

impl DisabledProof {
    fn label(self) -> &'static str {
        match self {
            DisabledProof::NotRequested => "not_requested",
            DisabledProof::Optional => "optional",
            DisabledProof::Required => "required",
            DisabledProof::Inconclusive => "inconclusive",
        }
    }

    fn parse(value: &str) -> Result<DisabledProof, PackError> {
        match value {
            "not_requested" => Ok(DisabledProof::NotRequested),
            "optional" => Ok(DisabledProof::Optional),
            "required" => Ok(DisabledProof::Required),
            "inconclusive" => Ok(DisabledProof::Inconclusive),
            other => Err(PackError::Manifest(format!(
                "invalid disabled proof status {other:?}"
            ))),
        }
    }

    fn from_effect_status(status: &EffectStatus) -> DisabledProof {
        match status {
            EffectStatus::NotRequested => DisabledProof::NotRequested,
            EffectStatus::Optional { .. } => DisabledProof::Optional,
            EffectStatus::Required => DisabledProof::Required,
            EffectStatus::Inconclusive { .. } => DisabledProof::Inconclusive,
        }
    }
}

fn proof_pass_label(pass: ProofPass) -> &'static str {
    match pass {
        ProofPass::Optimal => "optimal",
        ProofPass::Analysis => "analysis",
        ProofPass::Disabled => "disabled",
    }
}

fn proof_pass_index(pass: ProofPass) -> usize {
    match pass {
        ProofPass::Optimal => 0,
        ProofPass::Analysis => 1,
        ProofPass::Disabled => 2,
    }
}

fn parse_proof_pass(value: &str) -> Result<ProofPass, PackError> {
    match value {
        "optimal" => Ok(ProofPass::Optimal),
        "analysis" => Ok(ProofPass::Analysis),
        "disabled" => Ok(ProofPass::Disabled),
        other => Err(PackError::Manifest(format!(
            "invalid incomplete proof pass {other:?}"
        ))),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ManifestHeader {
    manifest_version: u32,
    rules_version: u32,
    recipe_version: u32,
    pack_version: u32,
    seed: u32,
    slot_count: usize,
    max_attempts: u32,
    optimal_limit: usize,
    analysis_limit: usize,
    disabled_limit: usize,
    array_name: String,
    bin_file: String,
    header_file: String,
    manifest_file: String,
    pack_size: usize,
    pack_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ManifestEffect {
    featured: Option<Tile>,
    visible: bool,
    example: Option<VisibleExample>,
    status: EffectStatus,
    disabled_min_energy: Option<u16>,
    disabled_limit: Option<usize>,
    optional: bool,
    inconclusive: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ManifestSlot {
    slot_index: usize,
    region_id: u8,
    region_name: String,
    profile: String,
    slot_id: u32,
    attempt: u32,
    width: u16,
    height: u16,
    generator: GeneratorOptions,
    spare_energy: u16,
    min_paid_cuts: u32,
    max_paid_cuts: u32,
    min_critical_choices: u32,
    max_consecutive_forced: Option<u32>,
    effect_required: bool,
    rows: Vec<String>,
    canonical_route: String,
    witness: Option<Witness>,
    minimum_energy: u16,
    budget: u16,
    metrics: NodeMetrics,
    canonical: CanonicalCounts,
    effect: ManifestEffect,
    proof_optimal: OptimalProof,
    proof_optimal_incomplete: bool,
    proof_analysis: AnalysisProof,
    proof_analysis_incomplete: bool,
    proof_disabled: DisabledProof,
    proof_disabled_incomplete: bool,
    incomplete_passes: Vec<ProofPass>,
    rejections_total: u32,
    rejections: RejectionCounts,
}

fn effect_example_string(example: &Option<VisibleExample>) -> String {
    match example {
        Some(example) => format!(
            "{}:{}:{}:{}",
            example.step,
            example.origin,
            example.dir.route_char(),
            example.cleared_count
        ),
        None => "none".to_string(),
    }
}

fn parse_effect_example(value: &str) -> Result<Option<VisibleExample>, PackError> {
    if value == "none" {
        return Ok(None);
    }
    let parts: Vec<&str> = value.split(':').collect();
    if parts.len() != 4 {
        return Err(PackError::Manifest(format!(
            "malformed effect example {value:?}"
        )));
    }
    let step = parse_usize(parts[0], "effect_example step")?;
    let origin = parse_u16(parts[1], "effect_example origin")?;
    let dir_char = parts[2];
    if dir_char.chars().count() != 1 {
        return Err(PackError::Manifest(format!(
            "malformed effect example direction {dir_char:?}"
        )));
    }
    let dir = Dir::from_route_char(dir_char.chars().next().unwrap()).ok_or_else(|| {
        PackError::Manifest(format!("invalid effect example direction {dir_char:?}"))
    })?;
    let cleared_count = parse_u32(parts[3], "effect_example cleared_count")?;
    Ok(Some(VisibleExample {
        step,
        origin,
        dir,
        cleared_count,
    }))
}

fn effect_status_string(status: &EffectStatus) -> String {
    match status {
        EffectStatus::NotRequested => "not_requested".to_string(),
        EffectStatus::Optional { min_energy } => format!("optional:{min_energy}"),
        EffectStatus::Required => "required".to_string(),
        EffectStatus::Inconclusive { limit } => format!("inconclusive:{limit}"),
    }
}

fn parse_effect_status(value: &str) -> Result<EffectStatus, PackError> {
    match value {
        "not_requested" => Ok(EffectStatus::NotRequested),
        "required" => Ok(EffectStatus::Required),
        _ => {
            let Some((tag, rest)) = value.split_once(':') else {
                return Err(PackError::Manifest(format!(
                    "invalid effect status {value:?}"
                )));
            };
            match tag {
                "optional" => Ok(EffectStatus::Optional {
                    min_energy: parse_u16(rest, "effect optional minimum")?,
                }),
                "inconclusive" => Ok(EffectStatus::Inconclusive {
                    limit: parse_usize(rest, "effect inconclusive limit")?,
                }),
                _ => Err(PackError::Manifest(format!(
                    "invalid effect status {value:?}"
                ))),
            }
        }
    }
}

fn format_incomplete_passes(passes: &[ProofPass]) -> String {
    if passes.is_empty() {
        "none".to_string()
    } else {
        passes
            .iter()
            .map(|pass| proof_pass_label(*pass))
            .collect::<Vec<_>>()
            .join(",")
    }
}

fn parse_incomplete_passes(value: &str) -> Result<Vec<ProofPass>, PackError> {
    if value == "none" {
        return Ok(Vec::new());
    }
    let mut passes = Vec::new();
    let mut previous: Option<usize> = None;
    for token in value.split(',') {
        let pass = parse_proof_pass(token)?;
        let index = proof_pass_index(pass);
        if let Some(previous) = previous {
            if index <= previous {
                return Err(PackError::Manifest(format!(
                    "incomplete passes are duplicated or out of order in {value:?}"
                )));
            }
        }
        previous = Some(index);
        passes.push(pass);
    }
    Ok(passes)
}

fn format_manifest(header: &ManifestHeader, slots: &[ManifestSlot]) -> String {
    let mut out = String::new();
    macro_rules! line {
        ($($arg:tt)*) => {
            writeln!(out, $($arg)*).expect("write manifest line");
        };
    }
    line!("manifest_version={}", header.manifest_version);
    line!("rules_version={}", header.rules_version);
    line!("recipe_version={}", header.recipe_version);
    line!("pack_version={}", header.pack_version);
    line!("seed={}", header.seed);
    line!("slot_count={}", header.slot_count);
    line!("max_attempts={}", header.max_attempts);
    line!("optimal_limit={}", header.optimal_limit);
    line!("analysis_limit={}", header.analysis_limit);
    line!("disabled_limit={}", header.disabled_limit);
    line!("array_name={}", header.array_name);
    line!("bin_file={}", header.bin_file);
    line!("header_file={}", header.header_file);
    line!("manifest_file={}", header.manifest_file);
    line!("pack_size={}", header.pack_size);
    line!("pack_fnv1a64={:016x}", header.pack_fnv1a64);
    for slot in slots {
        line!("slot_index={}", slot.slot_index);
        line!("region_id={}", slot.region_id);
        line!("region_name={}", slot.region_name);
        line!("profile={}", slot.profile);
        line!("slot_id={}", slot.slot_id);
        line!("attempt={}", slot.attempt);
        line!("width={}", slot.width);
        line!("height={}", slot.height);
        line!("rock_dirt={}", slot.generator.rock_weights.dirt);
        line!("rock_stone={}", slot.generator.rock_weights.stone);
        line!("rock_basalt={}", slot.generator.rock_weights.basalt);
        line!("formation_spacing={}", slot.generator.formation_spacing);
        line!("formation_count={}", slot.generator.formation_count);
        line!("formation_size={}", slot.generator.formation_size);
        line!("bedrock_blocks={}", slot.generator.bedrock.blocks);
        line!("spare_energy={}", slot.spare_energy);
        line!("min_paid_cuts={}", slot.min_paid_cuts);
        line!("max_paid_cuts={}", slot.max_paid_cuts);
        line!("min_critical_choices={}", slot.min_critical_choices);
        line!(
            "max_consecutive_forced={}",
            slot.max_consecutive_forced
                .map_or_else(|| "none".to_string(), |value| value.to_string())
        );
        line!("effect_required={}", slot.effect_required);
        line!("rows={}", slot.rows.len());
        for row in &slot.rows {
            line!("row={row}");
        }
        line!("canonical_route={}", slot.canonical_route);
        match &slot.witness {
            Some(witness) => {
                line!("witness_route={}", witness.route);
                line!("witness_critical_choices={}", witness.critical_choices);
                line!("witness_paid_cuts={}", witness.paid_cuts);
                line!("witness_remaining_energy={}", witness.remaining_energy);
            }
            None => {
                line!("witness_route=none");
                line!("witness_critical_choices=none");
                line!("witness_paid_cuts=none");
                line!("witness_remaining_energy=none");
            }
        }
        line!("minimum_energy={}", slot.minimum_energy);
        line!("budget={}", slot.budget);
        line!("metrics_min_cuts={}", slot.metrics.min_cuts);
        line!("metrics_max_cuts={}", slot.metrics.max_cuts);
        line!("metrics_critical_min={}", slot.metrics.critical_min);
        line!(
            "metrics_longest_forced_prefix={}",
            slot.metrics.longest_forced_prefix
        );
        line!(
            "metrics_longest_forced_run={}",
            slot.metrics.longest_forced_run
        );
        line!("metrics_viable_outcomes={}", slot.metrics.viable_outcomes);
        line!("metrics_total_outcomes={}", slot.metrics.total_outcomes);
        line!("metrics_equivalent_cuts={}", slot.metrics.equivalent_cuts);
        line!("metrics_local_critical={}", slot.metrics.local_critical);
        line!("metrics_local_forced={}", slot.metrics.local_forced);
        line!(
            "canonical_critical_choices={}",
            slot.canonical.critical_choices
        );
        line!("canonical_forced_cuts={}", slot.canonical.forced_cuts);
        line!("canonical_paid_cuts={}", slot.canonical.paid_cuts);
        line!(
            "canonical_flexible_choices={}",
            slot.canonical.flexible_choices
        );
        line!(
            "effect_featured={}",
            slot.effect
                .featured
                .map_or_else(|| "none".to_string(), |tile| tile.symbol().to_string())
        );
        line!("effect_visible={}", slot.effect.visible);
        line!(
            "effect_example={}",
            effect_example_string(&slot.effect.example)
        );
        line!(
            "effect_status={}",
            effect_status_string(&slot.effect.status)
        );
        line!(
            "effect_disabled_min_energy={}",
            slot.effect
                .disabled_min_energy
                .map_or_else(|| "none".to_string(), |value| value.to_string())
        );
        line!(
            "effect_disabled_limit={}",
            slot.effect
                .disabled_limit
                .map_or_else(|| "none".to_string(), |value| value.to_string())
        );
        line!("effect_optional={}", slot.effect.optional);
        line!("effect_inconclusive={}", slot.effect.inconclusive);
        line!("proof_optimal_status={}", slot.proof_optimal.label());
        line!("proof_optimal_incomplete={}", slot.proof_optimal_incomplete);
        line!("proof_analysis_status={}", slot.proof_analysis.label());
        line!(
            "proof_analysis_incomplete={}",
            slot.proof_analysis_incomplete
        );
        line!("proof_disabled_status={}", slot.proof_disabled.label());
        line!(
            "proof_disabled_incomplete={}",
            slot.proof_disabled_incomplete
        );
        line!(
            "incomplete_passes={}",
            format_incomplete_passes(&slot.incomplete_passes)
        );
        line!("rejections_total={}", slot.rejections_total);
        for (reason, count) in slot.rejections.iter() {
            line!("rejection_{}={}", reason.label(), count);
        }
    }
    out
}

struct LineReader<'a> {
    lines: Vec<&'a str>,
    index: usize,
}

impl<'a> LineReader<'a> {
    fn new(text: &'a str) -> Result<LineReader<'a>, PackError> {
        let body = text
            .strip_suffix('\n')
            .ok_or_else(|| PackError::Manifest("manifest must end with a newline".to_string()))?;
        if body.is_empty() {
            return Err(PackError::Manifest("manifest is empty".to_string()));
        }
        Ok(LineReader {
            lines: body.split('\n').collect(),
            index: 0,
        })
    }

    fn next(&mut self, expected_key: &str) -> Result<&'a str, PackError> {
        let Some(line) = self.lines.get(self.index) else {
            return Err(PackError::Manifest(format!(
                "manifest truncated: missing key {expected_key}"
            )));
        };
        self.index += 1;
        let Some((key, value)) = line.split_once('=') else {
            return Err(PackError::Manifest(format!(
                "malformed manifest line {line:?}: expected key=value"
            )));
        };
        if key != expected_key {
            return Err(PackError::Manifest(format!(
                "manifest key mismatch: expected {expected_key}, found {key}"
            )));
        }
        Ok(value)
    }

    fn finish(&self) -> Result<(), PackError> {
        if self.index != self.lines.len() {
            return Err(PackError::Manifest(format!(
                "manifest has {} unexpected trailing line(s)",
                self.lines.len() - self.index
            )));
        }
        Ok(())
    }
}

fn parse_digits<'a>(value: &'a str, what: &str) -> Result<&'a str, PackError> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(PackError::Manifest(format!(
            "invalid {what} value {value:?}"
        )));
    }
    Ok(value)
}

fn parse_u16(value: &str, what: &str) -> Result<u16, PackError> {
    parse_digits(value, what)?
        .parse::<u16>()
        .map_err(|_| PackError::Manifest(format!("invalid {what} value {value:?}")))
}

fn parse_u32(value: &str, what: &str) -> Result<u32, PackError> {
    parse_digits(value, what)?
        .parse::<u32>()
        .map_err(|_| PackError::Manifest(format!("invalid {what} value {value:?}")))
}

fn parse_usize(value: &str, what: &str) -> Result<usize, PackError> {
    parse_digits(value, what)?
        .parse::<usize>()
        .map_err(|_| PackError::Manifest(format!("invalid {what} value {value:?}")))
}

fn parse_u8(value: &str, what: &str) -> Result<u8, PackError> {
    parse_digits(value, what)?
        .parse::<u8>()
        .map_err(|_| PackError::Manifest(format!("invalid {what} value {value:?}")))
}

fn parse_bool(value: &str, what: &str) -> Result<bool, PackError> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(PackError::Manifest(format!(
            "invalid {what} boolean {other:?}"
        ))),
    }
}

fn parse_optional_u32(value: &str, what: &str) -> Result<Option<u32>, PackError> {
    if value == "none" {
        Ok(None)
    } else {
        Ok(Some(parse_u32(value, what)?))
    }
}

fn parse_optional_u16(value: &str, what: &str) -> Result<Option<u16>, PackError> {
    if value == "none" {
        Ok(None)
    } else {
        Ok(Some(parse_u16(value, what)?))
    }
}

fn parse_optional_usize(value: &str, what: &str) -> Result<Option<usize>, PackError> {
    if value == "none" {
        Ok(None)
    } else {
        Ok(Some(parse_usize(value, what)?))
    }
}

fn parse_hash(value: &str) -> Result<u64, PackError> {
    if value.len() != 16 || !value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(PackError::Manifest(format!(
            "invalid pack_fnv1a64 value {value:?}"
        )));
    }
    u64::from_str_radix(value, 16)
        .map_err(|_| PackError::Manifest(format!("invalid pack_fnv1a64 value {value:?}")))
}

fn parse_route(value: &str, what: &str, allow_none: bool) -> Result<Option<String>, PackError> {
    if allow_none && value == "none" {
        return Ok(None);
    }
    if value.is_empty() || !value.chars().all(|ch| Dir::from_route_char(ch).is_some()) {
        return Err(PackError::Manifest(format!(
            "invalid {what} route {value:?}"
        )));
    }
    Ok(Some(value.to_string()))
}

fn parse_manifest_slot(reader: &mut LineReader<'_>) -> Result<ManifestSlot, PackError> {
    let slot_index = parse_usize(reader.next("slot_index")?, "slot_index")?;
    let region_id = parse_u8(reader.next("region_id")?, "region_id")?;
    let region_name = reader.next("region_name")?.to_string();
    let profile = reader.next("profile")?.to_string();
    let slot_id = parse_u32(reader.next("slot_id")?, "slot_id")?;
    let attempt = parse_u32(reader.next("attempt")?, "attempt")?;
    let width = parse_u16(reader.next("width")?, "width")?;
    let height = parse_u16(reader.next("height")?, "height")?;
    let rock_dirt = parse_u32(reader.next("rock_dirt")?, "rock_dirt")?;
    let rock_stone = parse_u32(reader.next("rock_stone")?, "rock_stone")?;
    let rock_basalt = parse_u32(reader.next("rock_basalt")?, "rock_basalt")?;
    let formation_spacing = parse_u8(reader.next("formation_spacing")?, "formation_spacing")?;
    let formation_count = parse_u8(reader.next("formation_count")?, "formation_count")?;
    let formation_size = parse_u8(reader.next("formation_size")?, "formation_size")?;
    let bedrock_blocks = parse_u8(reader.next("bedrock_blocks")?, "bedrock_blocks")?;
    let spare_energy = parse_u16(reader.next("spare_energy")?, "spare_energy")?;
    let min_paid_cuts = parse_u32(reader.next("min_paid_cuts")?, "min_paid_cuts")?;
    let max_paid_cuts = parse_u32(reader.next("max_paid_cuts")?, "max_paid_cuts")?;
    let min_critical_choices =
        parse_u32(reader.next("min_critical_choices")?, "min_critical_choices")?;
    let max_consecutive_forced = parse_optional_u32(
        reader.next("max_consecutive_forced")?,
        "max_consecutive_forced",
    )?;
    let effect_required = parse_bool(reader.next("effect_required")?, "effect_required")?;
    let rows_count = parse_usize(reader.next("rows")?, "rows")?;
    if rows_count != height as usize {
        return Err(PackError::Manifest(format!(
            "slot {slot_index} rows count {rows_count} does not match height {height}"
        )));
    }
    let mut rows = Vec::with_capacity(rows_count);
    for row_index in 0..rows_count {
        let row = reader.next("row")?;
        if row.chars().count() != width as usize {
            return Err(PackError::Manifest(format!(
                "slot {slot_index} row {row_index} length {} does not match width {width}",
                row.chars().count()
            )));
        }
        if let Some(bad) = row.chars().find(|ch| Tile::from_symbol(*ch).is_none()) {
            return Err(PackError::Manifest(format!(
                "slot {slot_index} row {row_index} has invalid symbol {bad:?}"
            )));
        }
        rows.push(row.to_string());
    }
    let canonical_route = parse_route(reader.next("canonical_route")?, "canonical", false)?
        .expect("canonical route is required");
    let witness_route = parse_route(reader.next("witness_route")?, "witness", true)?;
    let witness_critical_raw = reader.next("witness_critical_choices")?;
    let witness_paid_raw = reader.next("witness_paid_cuts")?;
    let witness_remaining_raw = reader.next("witness_remaining_energy")?;
    let witness = match witness_route {
        Some(route) => Some(Witness {
            route,
            critical_choices: parse_u32(witness_critical_raw, "witness_critical_choices")?,
            paid_cuts: parse_u32(witness_paid_raw, "witness_paid_cuts")?,
            remaining_energy: parse_u16(witness_remaining_raw, "witness_remaining_energy")?,
        }),
        None => {
            if witness_critical_raw != "none"
                || witness_paid_raw != "none"
                || witness_remaining_raw != "none"
            {
                return Err(PackError::Manifest(
                    "witness_route=none requires none witness fields".to_string(),
                ));
            }
            None
        }
    };
    let minimum_energy = parse_u16(reader.next("minimum_energy")?, "minimum_energy")?;
    let budget = parse_u16(reader.next("budget")?, "budget")?;
    let metrics = NodeMetrics {
        min_cuts: parse_u32(reader.next("metrics_min_cuts")?, "metrics_min_cuts")?,
        max_cuts: parse_u32(reader.next("metrics_max_cuts")?, "metrics_max_cuts")?,
        critical_min: parse_u32(reader.next("metrics_critical_min")?, "metrics_critical_min")?,
        longest_forced_prefix: parse_u32(
            reader.next("metrics_longest_forced_prefix")?,
            "metrics_longest_forced_prefix",
        )?,
        longest_forced_run: parse_u32(
            reader.next("metrics_longest_forced_run")?,
            "metrics_longest_forced_run",
        )?,
        viable_outcomes: parse_u32(
            reader.next("metrics_viable_outcomes")?,
            "metrics_viable_outcomes",
        )?,
        total_outcomes: parse_u32(
            reader.next("metrics_total_outcomes")?,
            "metrics_total_outcomes",
        )?,
        equivalent_cuts: parse_u32(
            reader.next("metrics_equivalent_cuts")?,
            "metrics_equivalent_cuts",
        )?,
        local_critical: parse_bool(
            reader.next("metrics_local_critical")?,
            "metrics_local_critical",
        )?,
        local_forced: parse_bool(reader.next("metrics_local_forced")?, "metrics_local_forced")?,
    };
    let canonical = CanonicalCounts {
        critical_choices: parse_u32(
            reader.next("canonical_critical_choices")?,
            "canonical_critical_choices",
        )?,
        forced_cuts: parse_u32(
            reader.next("canonical_forced_cuts")?,
            "canonical_forced_cuts",
        )?,
        paid_cuts: parse_u32(reader.next("canonical_paid_cuts")?, "canonical_paid_cuts")?,
        flexible_choices: parse_u32(
            reader.next("canonical_flexible_choices")?,
            "canonical_flexible_choices",
        )?,
    };
    let featured_raw = reader.next("effect_featured")?;
    let featured = if featured_raw == "none" {
        None
    } else if featured_raw.chars().count() == 1 {
        let symbol = featured_raw.chars().next().unwrap();
        Some(Tile::from_symbol(symbol).ok_or_else(|| {
            PackError::Manifest(format!("invalid effect_featured symbol {featured_raw:?}"))
        })?)
    } else {
        return Err(PackError::Manifest(format!(
            "invalid effect_featured value {featured_raw:?}"
        )));
    };
    let effect_visible = parse_bool(reader.next("effect_visible")?, "effect_visible")?;
    let effect_example = parse_effect_example(reader.next("effect_example")?)?;
    let effect_status = parse_effect_status(reader.next("effect_status")?)?;
    let effect_disabled_min_energy = parse_optional_u16(
        reader.next("effect_disabled_min_energy")?,
        "effect_disabled_min_energy",
    )?;
    let effect_disabled_limit = parse_optional_usize(
        reader.next("effect_disabled_limit")?,
        "effect_disabled_limit",
    )?;
    let effect_optional = parse_bool(reader.next("effect_optional")?, "effect_optional")?;
    let effect_inconclusive =
        parse_bool(reader.next("effect_inconclusive")?, "effect_inconclusive")?;
    let proof_optimal = OptimalProof::parse(reader.next("proof_optimal_status")?)?;
    let proof_optimal_incomplete = parse_bool(
        reader.next("proof_optimal_incomplete")?,
        "proof_optimal_incomplete",
    )?;
    let proof_analysis = AnalysisProof::parse(reader.next("proof_analysis_status")?)?;
    let proof_analysis_incomplete = parse_bool(
        reader.next("proof_analysis_incomplete")?,
        "proof_analysis_incomplete",
    )?;
    let proof_disabled = DisabledProof::parse(reader.next("proof_disabled_status")?)?;
    let proof_disabled_incomplete = parse_bool(
        reader.next("proof_disabled_incomplete")?,
        "proof_disabled_incomplete",
    )?;
    let incomplete_passes = parse_incomplete_passes(reader.next("incomplete_passes")?)?;
    let rejections_total = parse_u32(reader.next("rejections_total")?, "rejections_total")?;
    let mut counts = [0u32; RejectionReason::COUNT];
    for (index, reason) in RejectionReason::ALL.iter().enumerate() {
        let key = format!("rejection_{}", reason.label());
        counts[index] = parse_u32(reader.next(&key)?, &key)?;
    }
    let rejections = RejectionCounts::from_counts(counts);

    Ok(ManifestSlot {
        slot_index,
        region_id,
        region_name,
        profile,
        slot_id,
        attempt,
        width,
        height,
        generator: GeneratorOptions {
            width: width as u8,
            height: height as u8,
            rock_weights: RockWeights {
                dirt: rock_dirt,
                stone: rock_stone,
                basalt: rock_basalt,
            },
            formation_spacing,
            formation_count,
            formation_size,
            bedrock: BedrockOptions {
                blocks: bedrock_blocks,
            },
        },
        spare_energy,
        min_paid_cuts,
        max_paid_cuts,
        min_critical_choices,
        max_consecutive_forced,
        effect_required,
        rows,
        canonical_route,
        witness,
        minimum_energy,
        budget,
        metrics,
        canonical,
        effect: ManifestEffect {
            featured,
            visible: effect_visible,
            example: effect_example,
            status: effect_status,
            disabled_min_energy: effect_disabled_min_energy,
            disabled_limit: effect_disabled_limit,
            optional: effect_optional,
            inconclusive: effect_inconclusive,
        },
        proof_optimal,
        proof_optimal_incomplete,
        proof_analysis,
        proof_analysis_incomplete,
        proof_disabled,
        proof_disabled_incomplete,
        incomplete_passes,
        rejections_total,
        rejections,
    })
}

fn parse_manifest(text: &str) -> Result<(ManifestHeader, Vec<ManifestSlot>), PackError> {
    let mut reader = LineReader::new(text)?;
    let manifest_version = parse_u32(reader.next("manifest_version")?, "manifest_version")?;
    let rules_version = parse_u32(reader.next("rules_version")?, "rules_version")?;
    let recipe_version = parse_u32(reader.next("recipe_version")?, "recipe_version")?;
    let pack_version = parse_u32(reader.next("pack_version")?, "pack_version")?;
    let seed = parse_u32(reader.next("seed")?, "seed")?;
    let slot_count = parse_usize(reader.next("slot_count")?, "slot_count")?;
    let max_attempts = parse_u32(reader.next("max_attempts")?, "max_attempts")?;
    let optimal_limit = parse_usize(reader.next("optimal_limit")?, "optimal_limit")?;
    let analysis_limit = parse_usize(reader.next("analysis_limit")?, "analysis_limit")?;
    let disabled_limit = parse_usize(reader.next("disabled_limit")?, "disabled_limit")?;
    let array_name = reader.next("array_name")?.to_string();
    let bin_file = reader.next("bin_file")?.to_string();
    let header_file = reader.next("header_file")?.to_string();
    let manifest_file = reader.next("manifest_file")?.to_string();
    let pack_size = parse_usize(reader.next("pack_size")?, "pack_size")?;
    let pack_fnv1a64 = parse_hash(reader.next("pack_fnv1a64")?)?;
    let header = ManifestHeader {
        manifest_version,
        rules_version,
        recipe_version,
        pack_version,
        seed,
        slot_count,
        max_attempts,
        optimal_limit,
        analysis_limit,
        disabled_limit,
        array_name,
        bin_file,
        header_file,
        manifest_file,
        pack_size,
        pack_fnv1a64,
    };
    if slot_count != REVIEW_SLOT_COUNT {
        return Err(PackError::Manifest(format!(
            "slot_count {slot_count} does not equal {REVIEW_SLOT_COUNT}"
        )));
    }
    let mut slots = Vec::with_capacity(slot_count);
    for _ in 0..slot_count {
        slots.push(parse_manifest_slot(&mut reader)?);
    }
    reader.finish()?;
    Ok((header, slots))
}

fn manifest_slot_from_result(
    slot_index: usize,
    result: &SlotResult,
) -> Result<ManifestSlot, PackError> {
    let canonical = result.canonical.ok_or_else(|| {
        PackError::Verify(format!(
            "selected slot {slot_index} has no canonical counts"
        ))
    })?;
    let canonical_route = result.canonical_route.clone().ok_or_else(|| {
        PackError::Verify(format!("selected slot {slot_index} has no canonical route"))
    })?;
    let analysis = &result.analysis;
    let incomplete_analysis = analysis.incomplete_passes.contains(&ProofPass::Analysis);
    let incomplete_disabled = analysis.incomplete_passes.contains(&ProofPass::Disabled);
    let effect = &result.effect;
    Ok(ManifestSlot {
        slot_index,
        region_id: result.spec.region.id(),
        region_name: result.spec.region.name().to_string(),
        profile: result.spec.profile.name().to_string(),
        slot_id: result.spec.slot,
        attempt: result.attempt,
        width: result.spec.generator.width as u16,
        height: result.spec.generator.height as u16,
        generator: result.spec.generator,
        spare_energy: result.spec.spare_energy,
        min_paid_cuts: result.spec.min_paid_cuts,
        max_paid_cuts: result.spec.max_paid_cuts,
        min_critical_choices: result.spec.min_critical_choices,
        max_consecutive_forced: result.spec.max_consecutive_forced,
        effect_required: result.spec.effect_required,
        rows: result.rows.clone(),
        canonical_route,
        witness: result.witness.clone(),
        minimum_energy: result.minimum_energy,
        budget: result.budget,
        metrics: result.metrics,
        canonical,
        effect: ManifestEffect {
            featured: effect.featured,
            visible: effect.visible,
            example: effect.visible_example,
            status: effect.status,
            disabled_min_energy: effect.disabled_min_energy,
            disabled_limit: effect.disabled_limit,
            optional: result.effect_optional,
            inconclusive: result.effect_inconclusive,
        },
        proof_optimal: OptimalProof::from_status(&analysis.optimal_status),
        proof_optimal_incomplete: analysis.optimal_incomplete,
        proof_analysis: AnalysisProof::from_status(&analysis.root_status),
        proof_analysis_incomplete: incomplete_analysis,
        proof_disabled: DisabledProof::from_effect_status(&effect.status),
        proof_disabled_incomplete: incomplete_disabled,
        incomplete_passes: analysis.incomplete_passes.clone(),
        rejections_total: result.rejections.total(),
        rejections: result.rejections,
    })
}

fn header_from_selection(
    seed: u32,
    selection: &SelectionOptions,
    pack_size: usize,
    pack_fnv1a64: u64,
) -> ManifestHeader {
    ManifestHeader {
        manifest_version: MANIFEST_VERSION,
        rules_version: RULES_VERSION,
        recipe_version: RECIPE_VERSION,
        pack_version: PACK_VERSION as u32,
        seed,
        slot_count: REVIEW_SLOT_COUNT,
        max_attempts: selection.max_attempts,
        optimal_limit: selection.optimal_limit,
        analysis_limit: selection.analysis_limit,
        disabled_limit: selection.disabled_limit,
        array_name: HEADER_ARRAY_NAME.to_string(),
        bin_file: PACK_FILE.to_string(),
        header_file: HEADER_FILE.to_string(),
        manifest_file: MANIFEST_FILE.to_string(),
        pack_size,
        pack_fnv1a64,
    }
}

/// Select the campaign, encode all nine records, emit the header, build the
/// canonical manifest, and verify everything in memory before returning.
pub fn build_review_pack(
    seed: u32,
    slots: &[SlotSpec],
    selection: &SelectionOptions,
) -> Result<ReviewPack, PackError> {
    if slots.len() != REVIEW_SLOT_COUNT {
        return Err(PackError::InvalidConfig(format!(
            "review pack requires {REVIEW_SLOT_COUNT} slots, found {}",
            slots.len()
        )));
    }
    let results = select_campaign(seed, slots, selection)?;
    let mut records = Vec::with_capacity(results.len());
    for result in &results {
        records.push(LevelRecord::from_board(&result.board, result.budget)?);
    }
    let binary = encode_pack(&records)?;
    let header = emit_cpp_array(HEADER_ARRAY_NAME, &binary);
    let pack_fnv1a64 = fnv1a64(&binary);
    let manifest_header = header_from_selection(seed, selection, binary.len(), pack_fnv1a64);
    let mut manifest_slots = Vec::with_capacity(results.len());
    for (index, result) in results.iter().enumerate() {
        manifest_slots.push(manifest_slot_from_result(index, result)?);
    }
    let manifest = format_manifest(&manifest_header, &manifest_slots);
    verify_review_pack(&manifest, &binary, &header)?;
    Ok(ReviewPack {
        seed,
        slots: results,
        selection: *selection,
        binary,
        header,
        manifest,
        pack_fnv1a64,
    })
}

// Both verified manifest formats store one UDLR route per slot in pack order.
// Exclude alternate witnesses and keep the binary and C++ header unchanged.
pub(crate) fn solutions_json(manifest: &str) -> String {
    let rows = manifest
        .lines()
        .filter_map(|line| {
            line.strip_prefix("canonical_route=")
                .or_else(|| line.strip_prefix("route="))
        })
        .enumerate()
        .map(|(slot, route)| format!(r#"  {{"slot":{slot},"route":"{route}"}}"#))
        .collect::<Vec<_>>();
    format!("[\n{}\n]\n", rows.join(",\n"))
}

// Older packs predate the separate solution file.
pub(crate) fn check_solutions(dir: &Path, manifest: &str) -> Result<(), String> {
    match fs::read_to_string(dir.join(SOLUTIONS_FILE)) {
        Ok(text) if text == solutions_json(manifest) => Ok(()),
        Ok(_) => Err(format!("{SOLUTIONS_FILE} differs from manifest routes")),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("failed to read {SOLUTIONS_FILE}: {err}")),
    }
}

/// Write an already-built and verified review pack to `out_dir`.
pub fn write_review_pack(out_dir: &Path, pack: &ReviewPack) -> Result<(), PackError> {
    fs::create_dir_all(out_dir)
        .map_err(|err| PackError::Io(format!("failed to create output directory: {err}")))?;
    fs::write(out_dir.join(PACK_FILE), &pack.binary)
        .map_err(|err| PackError::Io(format!("failed to write {PACK_FILE}: {err}")))?;
    fs::write(out_dir.join(HEADER_FILE), pack.header.as_bytes())
        .map_err(|err| PackError::Io(format!("failed to write {HEADER_FILE}: {err}")))?;
    fs::write(out_dir.join(MANIFEST_FILE), pack.manifest.as_bytes())
        .map_err(|err| PackError::Io(format!("failed to write {MANIFEST_FILE}: {err}")))?;
    fs::write(out_dir.join(SOLUTIONS_FILE), solutions_json(&pack.manifest))
        .map_err(|err| PackError::Io(format!("failed to write {SOLUTIONS_FILE}: {err}")))?;
    Ok(())
}

/// Build, verify and only then create `out_dir` and write all four files.
/// Failed generation leaves any previously accepted output untouched.
pub fn generate_to_dir(
    seed: u32,
    slots: &[SlotSpec],
    selection: &SelectionOptions,
    out_dir: &Path,
) -> Result<ReviewPack, PackError> {
    let pack = build_review_pack(seed, slots, selection)?;
    write_review_pack(out_dir, &pack)?;
    Ok(pack)
}

fn verify_fail(message: impl Into<String>) -> PackError {
    PackError::Verify(message.into())
}

/// Independently verify manifest, binary and header artifacts.
pub fn verify_review_pack(
    manifest: &str,
    binary: &[u8],
    header: &str,
) -> Result<VerifiedReview, PackError> {
    let (parsed_header, parsed_slots) = parse_manifest(manifest)?;
    if parsed_header.manifest_version != MANIFEST_VERSION {
        return Err(verify_fail(format!(
            "manifest_version {} is not {MANIFEST_VERSION}",
            parsed_header.manifest_version
        )));
    }
    if parsed_header.rules_version != RULES_VERSION {
        return Err(verify_fail(format!(
            "rules_version {} is not {RULES_VERSION}",
            parsed_header.rules_version
        )));
    }
    if parsed_header.recipe_version != RECIPE_VERSION {
        return Err(verify_fail(format!(
            "recipe_version {} is not {RECIPE_VERSION}",
            parsed_header.recipe_version
        )));
    }
    if parsed_header.pack_version != PACK_VERSION as u32 {
        return Err(verify_fail(format!(
            "pack_version {} is not {PACK_VERSION}",
            parsed_header.pack_version
        )));
    }
    if parsed_header.slot_count != REVIEW_SLOT_COUNT {
        return Err(verify_fail(format!(
            "slot_count {} is not {REVIEW_SLOT_COUNT}",
            parsed_header.slot_count
        )));
    }
    if parsed_header.optimal_limit != DEFAULT_OPTIMAL_LIMIT {
        return Err(verify_fail(format!(
            "optimal_limit {} is not default {DEFAULT_OPTIMAL_LIMIT}",
            parsed_header.optimal_limit
        )));
    }
    if parsed_header.analysis_limit != DEFAULT_ANALYSIS_LIMIT {
        return Err(verify_fail(format!(
            "analysis_limit {} is not default {DEFAULT_ANALYSIS_LIMIT}",
            parsed_header.analysis_limit
        )));
    }
    if parsed_header.disabled_limit != DEFAULT_DISABLED_LIMIT {
        return Err(verify_fail(format!(
            "disabled_limit {} is not default {DEFAULT_DISABLED_LIMIT}",
            parsed_header.disabled_limit
        )));
    }
    if parsed_header.max_attempts == 0 {
        return Err(verify_fail("max_attempts must be at least 1"));
    }
    if parsed_header.array_name != HEADER_ARRAY_NAME {
        return Err(verify_fail(format!(
            "array_name {:?} is not {:?}",
            parsed_header.array_name, HEADER_ARRAY_NAME
        )));
    }
    if parsed_header.bin_file != PACK_FILE {
        return Err(verify_fail(format!(
            "bin_file {:?} is not {:?}",
            parsed_header.bin_file, PACK_FILE
        )));
    }
    if parsed_header.header_file != HEADER_FILE {
        return Err(verify_fail(format!(
            "header_file {:?} is not {:?}",
            parsed_header.header_file, HEADER_FILE
        )));
    }
    if parsed_header.manifest_file != MANIFEST_FILE {
        return Err(verify_fail(format!(
            "manifest_file {:?} is not {:?}",
            parsed_header.manifest_file, MANIFEST_FILE
        )));
    }
    if parsed_header.pack_size != binary.len() {
        return Err(verify_fail(format!(
            "pack_size {} does not match binary length {}",
            parsed_header.pack_size,
            binary.len()
        )));
    }
    let actual_hash = fnv1a64(binary);
    if parsed_header.pack_fnv1a64 != actual_hash {
        return Err(verify_fail(format!(
            "pack_fnv1a64 {:016x} does not match computed {actual_hash:016x}",
            parsed_header.pack_fnv1a64
        )));
    }
    let expected_header = emit_cpp_array(HEADER_ARRAY_NAME, binary);
    if header != expected_header {
        return Err(verify_fail(
            "header does not match emitted C++ array for binary",
        ));
    }

    for (index, slot) in parsed_slots.iter().enumerate() {
        if slot.slot_index != index {
            return Err(verify_fail(format!(
                "slot order mismatch: expected slot_index {index}, found {}",
                slot.slot_index
            )));
        }
        if slot.attempt >= parsed_header.max_attempts {
            return Err(verify_fail(format!(
                "slot {index} attempt {} is not below max_attempts {}",
                slot.attempt, parsed_header.max_attempts
            )));
        }
        if slot.rejections.total() != slot.rejections_total {
            return Err(verify_fail(format!(
                "slot {index} rejection counts sum to {} but rejections_total is {}",
                slot.rejections.total(),
                slot.rejections_total
            )));
        }
        if slot.rejections_total != slot.attempt {
            return Err(verify_fail(format!(
                "slot {index} rejections_total {} does not equal attempt {}",
                slot.rejections_total, slot.attempt
            )));
        }
    }

    let records = decode_pack(binary, parsed_header.slot_count)?;
    if records.len() != REVIEW_SLOT_COUNT {
        return Err(verify_fail(format!(
            "decoded {} records, expected {REVIEW_SLOT_COUNT}",
            records.len()
        )));
    }
    let campaign = campaign_slots();
    if campaign.len() != REVIEW_SLOT_COUNT {
        return Err(verify_fail("campaign_slots() length changed"));
    }
    let mut boards = Vec::with_capacity(REVIEW_SLOT_COUNT);
    let mut seen_keys: HashSet<Vec<u8>> = HashSet::new();
    for (index, slot) in parsed_slots.iter().enumerate() {
        let spec = &campaign[index];
        if slot.region_id != spec.region.id() {
            return Err(verify_fail(format!(
                "slot {index} region_id {} is not {}",
                slot.region_id,
                spec.region.id()
            )));
        }
        if slot.region_name != spec.region.name() {
            return Err(verify_fail(format!(
                "slot {index} region_name {:?} is not {:?}",
                slot.region_name,
                spec.region.name()
            )));
        }
        if slot.profile != spec.profile.name() {
            return Err(verify_fail(format!(
                "slot {index} profile {:?} is not {:?}",
                slot.profile,
                spec.profile.name()
            )));
        }
        if slot.slot_id != spec.slot {
            return Err(verify_fail(format!(
                "slot {index} slot_id {} is not {}",
                slot.slot_id, spec.slot
            )));
        }
        if slot.generator != spec.generator {
            return Err(verify_fail(format!(
                "slot {index} generator options differ from campaign slot"
            )));
        }
        if slot.width != spec.generator.width as u16 || slot.height != spec.generator.height as u16
        {
            return Err(verify_fail(format!(
                "slot {index} field size {}x{} differs from campaign slot {}x{}",
                slot.width, slot.height, spec.generator.width, spec.generator.height
            )));
        }
        if slot.spare_energy != spec.spare_energy
            || slot.min_paid_cuts != spec.min_paid_cuts
            || slot.max_paid_cuts != spec.max_paid_cuts
            || slot.min_critical_choices != spec.min_critical_choices
            || slot.max_consecutive_forced != spec.max_consecutive_forced
            || slot.effect_required != spec.effect_required
        {
            return Err(verify_fail(format!(
                "slot {index} thresholds differ from campaign slot"
            )));
        }
        let record = &records[index];
        let board = record.to_board()?;
        if record.width as u16 != slot.width || record.height as u16 != slot.height {
            return Err(verify_fail(format!(
                "slot {index} decoded dimensions {}x{} differ from manifest {}x{}",
                record.width, record.height, slot.width, slot.height
            )));
        }
        if record.budget != slot.budget {
            return Err(verify_fail(format!(
                "slot {index} decoded budget {} differs from manifest {}",
                record.budget, slot.budget
            )));
        }
        let board_rows = board.rows();
        if board_rows != slot.rows {
            return Err(verify_fail(format!(
                "slot {index} decoded rows differ from manifest rows"
            )));
        }
        let key = canonical_board_key(&board);
        if !seen_keys.insert(key) {
            return Err(verify_fail(format!(
                "slot {index} duplicates an earlier canonical board"
            )));
        }
        boards.push(board);
    }

    let selection = SelectionOptions {
        optimal_limit: parsed_header.optimal_limit,
        analysis_limit: parsed_header.analysis_limit,
        disabled_limit: parsed_header.disabled_limit,
        max_attempts: parsed_header.max_attempts,
    };
    let analysis_options = AnalysisOptions {
        optimal_limit: selection.optimal_limit,
        analysis_limit: selection.analysis_limit,
        disabled_limit: selection.disabled_limit,
        backtracking_limit: None,
    };
    let mut rebuilt_slots = Vec::with_capacity(REVIEW_SLOT_COUNT);
    for (index, slot) in parsed_slots.iter().enumerate() {
        let spec = &campaign[index];
        let board = &boards[index];
        let record = &records[index];

        let optimal = solve_board_with_limit(board, selection.optimal_limit);
        let (min_energy, found_route) = match &optimal.status {
            SolveStatus::Solved { min_energy, route } => (*min_energy, route.clone()),
            SolveStatus::Impossible => {
                return Err(verify_fail(format!(
                    "slot {index} decoded board is impossible"
                )))
            }
            SolveStatus::Limit { limit } => {
                return Err(verify_fail(format!(
                    "slot {index} optimal re-solve hit limit {limit}"
                )))
            }
        };
        if min_energy != slot.minimum_energy {
            return Err(verify_fail(format!(
                "slot {index} minimum_energy {} differs from re-solved {min_energy}",
                slot.minimum_energy
            )));
        }
        if found_route != slot.canonical_route {
            return Err(verify_fail(format!(
                "slot {index} canonical_route {:?} differs from re-solved {:?}",
                slot.canonical_route, found_route
            )));
        }
        let expected_budget_wide = min_energy as u32 + spec.spare_energy as u32;
        if !(1..=crate::rules::MAX_ENERGY as u32).contains(&expected_budget_wide) {
            return Err(verify_fail(format!(
                "slot {index} budget {expected_budget_wide} is outside 1..={}",
                crate::rules::MAX_ENERGY
            )));
        }
        let expected_budget = expected_budget_wide as u16;
        if record.budget != expected_budget || slot.budget != expected_budget {
            return Err(verify_fail(format!(
                "slot {index} budget {} is not minimum {min_energy} + spare {}",
                slot.budget, spec.spare_energy
            )));
        }
        let canonical_replay = replay_route(board, slot.budget, &slot.canonical_route, false)
            .map_err(|err| {
                verify_fail(format!("slot {index} canonical route replay failed: {err}"))
            })?;
        if !canonical_replay.won {
            return Err(verify_fail(format!(
                "slot {index} canonical route did not win"
            )));
        }
        if canonical_replay.spent != min_energy {
            return Err(verify_fail(format!(
                "slot {index} canonical route spent {} but minimum is {min_energy}",
                canonical_replay.spent
            )));
        }
        if canonical_replay.state.energy != slot.budget - min_energy {
            return Err(verify_fail(format!(
                "slot {index} canonical route remaining energy {} is not {}",
                canonical_replay.state.energy,
                slot.budget - min_energy
            )));
        }
        if canonical_replay.state.pos != board.exit
            || canonical_replay.state.remaining_crystals(board) != 0
        {
            return Err(verify_fail(format!(
                "slot {index} canonical replay did not finish at exit with zero crystals"
            )));
        }

        let analysis = analyze_board_with_known_optimal(
            board,
            slot.budget,
            Some(spec.region.featured_tile()),
            &analysis_options,
            optimal,
        );
        if analysis.optimal_incomplete
            || analysis.incomplete_passes.contains(&ProofPass::Optimal)
            || matches!(analysis.optimal_status, SolveStatus::Limit { .. })
            || matches!(analysis.optimal_status, SolveStatus::Impossible)
        {
            return Err(verify_fail(format!(
                "slot {index} optimal proof is incomplete or invalid"
            )));
        }
        if analysis.incomplete_passes.contains(&ProofPass::Analysis) {
            return Err(verify_fail(format!(
                "slot {index} analysis proof is incomplete"
            )));
        }
        let metrics = match &analysis.root_status {
            RootStatus::Win(metrics) => *metrics,
            RootStatus::Lose => {
                return Err(verify_fail(format!("slot {index} analysis root is lose")))
            }
            RootStatus::Unknown => {
                return Err(verify_fail(format!(
                    "slot {index} analysis root is unknown"
                )))
            }
        };
        if metrics != slot.metrics {
            return Err(verify_fail(format!(
                "slot {index} metrics differ from recomputed analysis"
            )));
        }
        let canonical = analysis
            .canonical
            .ok_or_else(|| verify_fail(format!("slot {index} analysis has no canonical counts")))?;
        if canonical != slot.canonical {
            return Err(verify_fail(format!(
                "slot {index} canonical counts differ from recomputed analysis"
            )));
        }
        if analysis.canonical_route.as_deref() != Some(slot.canonical_route.as_str()) {
            return Err(verify_fail(format!(
                "slot {index} analysis canonical route differs from manifest"
            )));
        }
        if metrics.min_cuts < spec.min_paid_cuts {
            return Err(verify_fail(format!(
                "slot {index} min_cuts {} violates min_paid_cuts {}",
                metrics.min_cuts, spec.min_paid_cuts
            )));
        }
        if metrics.max_cuts > spec.max_paid_cuts {
            return Err(verify_fail(format!(
                "slot {index} max_cuts {} violates max_paid_cuts {}",
                metrics.max_cuts, spec.max_paid_cuts
            )));
        }
        if metrics.critical_min < spec.min_critical_choices {
            return Err(verify_fail(format!(
                "slot {index} critical_min {} violates min_critical_choices {}",
                metrics.critical_min, spec.min_critical_choices
            )));
        }
        if let Some(cap) = spec.max_consecutive_forced {
            if metrics.longest_forced_run > cap {
                return Err(verify_fail(format!(
                    "slot {index} longest_forced_run {} violates cap {}",
                    metrics.longest_forced_run, cap
                )));
            }
        }

        let effect = &analysis.effect;
        let expected_featured = Some(spec.region.featured_tile());
        if effect.featured != expected_featured || slot.effect.featured != expected_featured {
            return Err(verify_fail(format!(
                "slot {index} effect featured tile mismatch"
            )));
        }
        if !effect.visible || !slot.effect.visible {
            return Err(verify_fail(format!(
                "slot {index} regional effect is not visible"
            )));
        }
        if effect.visible_example != slot.effect.example {
            return Err(verify_fail(format!(
                "slot {index} effect example differs from recomputed analysis"
            )));
        }
        if effect.status != slot.effect.status {
            return Err(verify_fail(format!(
                "slot {index} effect status differs from recomputed analysis"
            )));
        }
        if effect.disabled_min_energy != slot.effect.disabled_min_energy
            || effect.disabled_limit != slot.effect.disabled_limit
        {
            return Err(verify_fail(format!(
                "slot {index} effect disabled proof details differ from recomputed analysis"
            )));
        }
        let expected_optional = !spec.effect_required
            && !analysis.incomplete_passes.contains(&ProofPass::Analysis)
            && matches!(effect.status, EffectStatus::Optional { .. });
        let expected_inconclusive = !spec.effect_required
            && !analysis.incomplete_passes.contains(&ProofPass::Analysis)
            && matches!(effect.status, EffectStatus::Inconclusive { .. });
        if slot.effect.optional != expected_optional
            || slot.effect.inconclusive != expected_inconclusive
        {
            return Err(verify_fail(format!(
                "slot {index} effect optional/inconclusive flags do not match analysis"
            )));
        }
        if spec.effect_required {
            if !matches!(effect.status, EffectStatus::Required) {
                return Err(verify_fail(format!(
                    "slot {index} required effect resolved to {:?}",
                    effect.status
                )));
            }
            if slot.effect.optional || slot.effect.inconclusive {
                return Err(verify_fail(format!(
                    "slot {index} required effect must not be flagged optional/inconclusive"
                )));
            }
        }

        let recomputed_optimal = OptimalProof::from_status(&analysis.optimal_status);
        let recomputed_analysis = AnalysisProof::from_status(&analysis.root_status);
        let recomputed_disabled = DisabledProof::from_effect_status(&effect.status);
        let analysis_incomplete = analysis.incomplete_passes.contains(&ProofPass::Analysis);
        let disabled_incomplete = analysis.incomplete_passes.contains(&ProofPass::Disabled);
        if slot.proof_optimal != recomputed_optimal
            || slot.proof_optimal_incomplete != analysis.optimal_incomplete
            || slot.proof_analysis != recomputed_analysis
            || slot.proof_analysis_incomplete != analysis_incomplete
            || slot.proof_disabled != recomputed_disabled
            || slot.proof_disabled_incomplete != disabled_incomplete
            || slot.incomplete_passes != analysis.incomplete_passes
        {
            return Err(verify_fail(format!(
                "slot {index} proof results differ from recomputed analysis"
            )));
        }

        match (&slot.witness, &analysis.witness) {
            (Some(parsed_witness), Some(actual_witness)) => {
                if parsed_witness != actual_witness {
                    return Err(verify_fail(format!(
                        "slot {index} witness differs from recomputed analysis"
                    )));
                }
                let witness_replay = replay_route(board, slot.budget, &parsed_witness.route, false)
                    .map_err(|err| {
                        verify_fail(format!("slot {index} witness route replay failed: {err}"))
                    })?;
                if !witness_replay.won {
                    return Err(verify_fail(format!(
                        "slot {index} witness route did not win at budget"
                    )));
                }
                if witness_replay.state.energy != parsed_witness.remaining_energy {
                    return Err(verify_fail(format!(
                        "slot {index} witness remaining energy mismatch"
                    )));
                }
                if witness_replay.paid_cuts != parsed_witness.paid_cuts {
                    return Err(verify_fail(format!(
                        "slot {index} witness paid cuts mismatch"
                    )));
                }
            }
            (None, None) => {}
            _ => {
                return Err(verify_fail(format!(
                    "slot {index} witness presence differs from recomputed analysis"
                )))
            }
        }

        rebuilt_slots.push(ManifestSlot {
            slot_index: index,
            region_id: spec.region.id(),
            region_name: spec.region.name().to_string(),
            profile: spec.profile.name().to_string(),
            slot_id: spec.slot,
            attempt: slot.attempt,
            width: spec.generator.width as u16,
            height: spec.generator.height as u16,
            generator: spec.generator,
            spare_energy: spec.spare_energy,
            min_paid_cuts: spec.min_paid_cuts,
            max_paid_cuts: spec.max_paid_cuts,
            min_critical_choices: spec.min_critical_choices,
            max_consecutive_forced: spec.max_consecutive_forced,
            effect_required: spec.effect_required,
            rows: board.rows(),
            canonical_route: found_route,
            witness: analysis.witness.clone(),
            minimum_energy: min_energy,
            budget: record.budget,
            metrics,
            canonical,
            effect: ManifestEffect {
                featured: effect.featured,
                visible: effect.visible,
                example: effect.visible_example,
                status: effect.status,
                disabled_min_energy: effect.disabled_min_energy,
                disabled_limit: effect.disabled_limit,
                optional: expected_optional,
                inconclusive: expected_inconclusive,
            },
            proof_optimal: recomputed_optimal,
            proof_optimal_incomplete: analysis.optimal_incomplete,
            proof_analysis: recomputed_analysis,
            proof_analysis_incomplete: analysis_incomplete,
            proof_disabled: recomputed_disabled,
            proof_disabled_incomplete: disabled_incomplete,
            incomplete_passes: analysis.incomplete_passes.clone(),
            rejections_total: slot.rejections.total(),
            rejections: slot.rejections,
        });
    }

    let rebuilt_header = ManifestHeader {
        manifest_version: MANIFEST_VERSION,
        rules_version: RULES_VERSION,
        recipe_version: RECIPE_VERSION,
        pack_version: PACK_VERSION as u32,
        seed: parsed_header.seed,
        slot_count: REVIEW_SLOT_COUNT,
        max_attempts: parsed_header.max_attempts,
        optimal_limit: parsed_header.optimal_limit,
        analysis_limit: parsed_header.analysis_limit,
        disabled_limit: parsed_header.disabled_limit,
        array_name: HEADER_ARRAY_NAME.to_string(),
        bin_file: PACK_FILE.to_string(),
        header_file: HEADER_FILE.to_string(),
        manifest_file: MANIFEST_FILE.to_string(),
        pack_size: binary.len(),
        pack_fnv1a64: actual_hash,
    };
    let canonical_manifest = format_manifest(&rebuilt_header, &rebuilt_slots);
    if canonical_manifest != manifest {
        return Err(verify_fail(
            "manifest does not match canonical rebuilt manifest",
        ));
    }

    Ok(VerifiedReview {
        seed: parsed_header.seed,
        selection,
        slot_count: parsed_header.slot_count,
        pack_size: binary.len(),
        pack_fnv1a64: actual_hash,
        records,
        canonical_manifest,
    })
}

/// Read a review pack directory with the fixed file names and verify it.
pub fn verify_pack_dir(dir: &Path) -> Result<VerifiedReview, PackError> {
    let manifest = fs::read_to_string(dir.join(MANIFEST_FILE))
        .map_err(|err| PackError::Io(format!("failed to read {MANIFEST_FILE}: {err}")))?;
    let binary = fs::read(dir.join(PACK_FILE))
        .map_err(|err| PackError::Io(format!("failed to read {PACK_FILE}: {err}")))?;
    let header = fs::read_to_string(dir.join(HEADER_FILE))
        .map_err(|err| PackError::Io(format!("failed to read {HEADER_FILE}: {err}")))?;
    let verified = verify_review_pack(&manifest, &binary, &header)?;
    check_solutions(dir, &manifest).map_err(verify_fail)?;
    Ok(verified)
}

//! Reproducible, non-gating host diagnostics for late-game selection.
//!
//! Runs a fixed seed matrix over every campaign band ceiling plus smaller
//! layouts, prints deterministic attempt/proof/strategy/recovery evidence and
//! host timing. Timings never enter artifacts; the CLI `late` path is the
//! authoritative publisher. Peak RSS is measured externally with
//! `/usr/bin/time -l` (see tools/puzzles/README.md).

use std::time::Instant;

use coreward_puzzles::analysis::recovery::analyze_recoveries;
use coreward_puzzles::campaign::{generate_attempts, CampaignReport, CampaignSpec};
use coreward_puzzles::campaign_select::{
    select_late_attempts, LateSelectionError, LateSelectionOptions, LateSelectionResult,
};
use coreward_puzzles::policy::{Gem, PolicyInput, SelectionMode};
use coreward_puzzles::search::{analyze_strategies, solve_board_with_limit, SolveStatus};
use coreward_puzzles::{replay_route, Board};

const SEEDS: [u32; 3] = [2026, 2027, 2028];
const ATTEMPTS: usize = 4;

#[derive(Clone, Copy)]
struct Config {
    label: &'static str,
    level: u32,
    width: u32,
    height: u32,
}

const CEILINGS: [Config; 8] = [
    Config {
        label: "49-18x16",
        level: 49,
        width: 18,
        height: 16,
    },
    Config {
        label: "50-24x20",
        level: 50,
        width: 24,
        height: 20,
    },
    Config {
        label: "59-24x20",
        level: 59,
        width: 24,
        height: 20,
    },
    Config {
        label: "60-26x22",
        level: 60,
        width: 26,
        height: 22,
    },
    Config {
        label: "69-26x22",
        level: 69,
        width: 26,
        height: 22,
    },
    Config {
        label: "70-28x24",
        level: 70,
        width: 28,
        height: 24,
    },
    Config {
        label: "79-28x24",
        level: 79,
        width: 28,
        height: 24,
    },
    Config {
        label: "80-30x30",
        level: 80,
        width: 30,
        height: 30,
    },
];

const SMALLER: [Config; 5] = [
    Config {
        label: "49-12x10",
        level: 49,
        width: 12,
        height: 10,
    },
    Config {
        label: "50-12x10",
        level: 50,
        width: 12,
        height: 10,
    },
    Config {
        label: "60-12x10",
        level: 60,
        width: 12,
        height: 10,
    },
    Config {
        label: "70-12x10",
        level: 70,
        width: 12,
        height: 10,
    },
    Config {
        label: "80-12x10",
        level: 80,
        width: 12,
        height: 10,
    },
];

#[derive(Default)]
struct Totals {
    cases: usize,
    accepted: usize,
    attempts_used: usize,
    proof_states: usize,
    proof_expansions: usize,
    strategy_states: usize,
    optimal_plans: u64,
    within_budget_plans: u64,
    recoveries: usize,
    construction_rejections: usize,
    selection_rejections: usize,
    construction_ms: f64,
    selection_ms: f64,
    proof_ms: f64,
    strategy_ms: f64,
    recovery_ms: f64,
    capped: usize,
}

impl Totals {
    fn add(&mut self, case: &CaseOutcome) {
        self.cases += 1;
        self.accepted += usize::from(case.accepted);
        self.attempts_used += case.attempts_used;
        self.proof_states += case.proof_states;
        self.proof_expansions += case.proof_expansions;
        self.strategy_states += case.strategy_states;
        self.optimal_plans += case.optimal_plans as u64;
        self.within_budget_plans += case.within_budget_plans as u64;
        self.recoveries += case.recoveries;
        self.construction_rejections += case.construction_rejections;
        self.selection_rejections += case.selection_rejections;
        self.construction_ms += case.construction_ms;
        self.selection_ms += case.selection_ms;
        self.proof_ms += case.proof_ms;
        self.strategy_ms += case.strategy_ms;
        self.recovery_ms += case.recovery_ms;
        self.capped += usize::from(case.capped);
    }

    fn print(&self, label: &str) {
        println!(
            "summary label={label} cases={} accepted={} failed={} capped={} attempts_used_sum={} \
construction_rejections_sum={} selection_rejections_sum={} proof_states_sum={} proof_expansions_sum={} \
strategy_states_sum={} optimal_plans_sum={} within_budget_plans_sum={} recoveries_sum={} \
t_construction_ms_sum={:.3} t_selection_ms_sum={:.3} t_total_ms_sum={:.3} \
t_phase_proof_ms_sum={:.3} t_phase_strategy_ms_sum={:.3} t_phase_recovery_ms_sum={:.3}",
            self.cases,
            self.accepted,
            self.cases - self.accepted,
            self.capped,
            self.attempts_used,
            self.construction_rejections,
            self.selection_rejections,
            self.proof_states,
            self.proof_expansions,
            self.strategy_states,
            self.optimal_plans,
            self.within_budget_plans,
            self.recoveries,
            self.construction_ms,
            self.selection_ms,
            self.construction_ms + self.selection_ms,
            self.proof_ms,
            self.strategy_ms,
            self.recovery_ms,
        );
    }
}

struct CaseOutcome {
    accepted: bool,
    capped: bool,
    attempts_used: usize,
    proof_states: usize,
    proof_expansions: usize,
    strategy_states: usize,
    optimal_plans: u32,
    within_budget_plans: u32,
    recoveries: usize,
    construction_rejections: usize,
    selection_rejections: usize,
    construction_ms: f64,
    selection_ms: f64,
    proof_ms: f64,
    strategy_ms: f64,
    recovery_ms: f64,
}

fn spec_for(config: Config) -> CampaignSpec {
    CampaignSpec::from_policy_input(PolicyInput::new(
        config.level,
        config.width,
        config.height,
        1,
        SelectionMode::Standard,
    ))
}

fn map_counts<T: Copy + std::fmt::Display>(pairs: impl IntoIterator<Item = (T, usize)>) -> String {
    pairs
        .into_iter()
        .map(|(reason, count)| format!("{reason}={count}"))
        .collect::<Vec<_>>()
        .join(";")
}

fn error_counts(error: &LateSelectionError) -> (String, String, usize, usize, usize) {
    match error {
        LateSelectionError::Exhausted {
            construction_rejections,
            selection_rejections,
            attempts_evaluated,
            ..
        } => (
            map_counts(
                construction_rejections
                    .iter()
                    .map(|(r, c)| (r.as_str(), *c)),
            ),
            map_counts(selection_rejections.iter().map(|(r, c)| (r.label(), *c))),
            construction_rejections.values().sum(),
            selection_rejections.values().sum(),
            attempts_evaluated.len(),
        ),
        LateSelectionError::InvalidSpec { .. } => ("invalid_spec".into(), String::new(), 0, 0, 0),
    }
}

struct PhaseOutcome {
    status: String,
    proof_ms: f64,
    strategy_ms: f64,
    recovery_ms: f64,
    capped: bool,
}

fn measure_phases(board: &Board, budget: u16, options: &LateSelectionOptions) -> PhaseOutcome {
    let start = Instant::now();
    let proof = solve_board_with_limit(board, options.proof_limit);
    let proof_ms = start.elapsed().as_secs_f64() * 1000.0;
    let (proof_status, proof_capped) = match &proof.status {
        SolveStatus::Solved { min_energy, .. } => (format!("solved:{min_energy}"), false),
        SolveStatus::Impossible => ("impossible".into(), false),
        SolveStatus::Limit { limit } => (format!("limit:{limit}"), true),
    };

    let start = Instant::now();
    let strategy = analyze_strategies(board, budget, options.strategy_limit);
    let strategy_ms = start.elapsed().as_secs_f64() * 1000.0;
    let (strategy_status, strategy_states, strategy_capped) = match &strategy {
        Ok(analysis) => {
            let capped = matches!(
                analysis.status,
                coreward_puzzles::search::StrategyStatus::Limit { .. }
            );
            (
                format!("{:?}", analysis.status).to_lowercase(),
                analysis.states,
                capped,
            )
        }
        Err(err) => (format!("error:{err}"), 0, true),
    };

    let start = Instant::now();
    let recovery = analyze_recoveries(board, budget, options.recovery_limit);
    let recovery_ms = start.elapsed().as_secs_f64() * 1000.0;
    let (recovery_status, recovery_capped) = match &recovery {
        Ok(report) => {
            let capped = !report.is_complete();
            (format!("{:?}", report.status).to_lowercase(), capped)
        }
        Err(err) => (format!("error:{err}"), true),
    };
    let capped = proof_capped || strategy_capped || recovery_capped;
    let status = format!(
        "phase_proof_status={proof_status} phase_proof_states={} phase_proof_expansions={} t_phase_proof_ms={proof_ms:.3} \
phase_strategy_status={strategy_status} phase_strategy_states={strategy_states} t_phase_strategy_ms={strategy_ms:.3} \
phase_recovery_status={recovery_status} t_phase_recovery_ms={recovery_ms:.3} phase_capped={capped}",
        proof.insertions, proof.expansions
    );
    PhaseOutcome {
        status,
        proof_ms,
        strategy_ms,
        recovery_ms,
        capped,
    }
}

fn replay_and_band_checks(
    board: &Board,
    config: Config,
    result: &LateSelectionResult,
) -> (bool, bool, String) {
    let q = &result.accepted;
    let mut replay_ok = true;
    let mut routes: Vec<(&str, u16, bool)> = vec![(
        q.strategy.primary.route.as_str(),
        q.strategy.primary.spend,
        true,
    )];
    for alt in &q.strategy.alternatives {
        routes.push((alt.route.as_str(), alt.spend, alt.optimal));
    }
    for rec in &q.recovery.examples {
        routes.push((rec.route.as_str(), rec.total_spend, false));
    }
    for (route, spend, optimal) in routes {
        let ok = replay_route(board, q.budget, route, true)
            .map(|done| done.won && done.spent == spend && (!optimal || spend == q.minimum))
            .unwrap_or(false);
        replay_ok &= ok;
    }
    let band_ok = match config.level {
        43..=49 => q
            .gems_used
            .symbols()
            .iter()
            .all(|g| !matches!(g, 't' | 'q' | 'w')),
        50..=59 => {
            q.gems_used.contains(Gem::Topaz)
                && !q.gems_used.contains(Gem::RoseQuartz)
                && !q.gems_used.contains(Gem::Aquamarine)
        }
        60..=69 => q.gems_used.contains(Gem::RoseQuartz) && !q.gems_used.contains(Gem::Aquamarine),
        70..=79 => q.gems_used.contains(Gem::Aquamarine),
        _ => [Gem::Topaz, Gem::RoseQuartz, Gem::Aquamarine]
            .iter()
            .any(|gem| q.gems_used.contains(*gem)),
    };
    let gems: String = q.gems_used.symbols().into_iter().collect();
    (replay_ok, band_ok, gems)
}

#[allow(clippy::too_many_arguments)]
fn print_accepted(
    config: Config,
    kind: &str,
    seed: u32,
    report: &CampaignReport,
    result: &LateSelectionResult,
    construction_ms: f64,
    selection_ms: f64,
    construction_rejections: &str,
    construction_rejection_total: usize,
) -> CaseOutcome {
    let q = &result.accepted;
    let board = q.board().expect("accepted board parses");
    let selection_rejections = map_counts(
        result
            .selection_rejections
            .iter()
            .map(|(reason, count)| (reason.label(), *count)),
    );
    let selection_rejection_total: usize = result.selection_rejections.values().sum();
    let options = LateSelectionOptions::default();
    let phases = measure_phases(&board, q.budget, &options);
    let (replay_ok, band_ok, gems) = replay_and_band_checks(&board, config, result);
    println!(
        "case kind={kind} label={} level={} size={}x{} cells={} seed={seed} status=accepted \
accepted=true attempt={} attempts_used={} \
construction_candidates={} proof_states_constructed={} proof_expansions_constructed={} \
construction_rejections_total={construction_rejection_total} construction_rejections={construction_rejections} \
selection_rejections_total={selection_rejection_total} selection_rejections={selection_rejections} \
minimum={} budget={} spare={} gems={gems} band_ok={band_ok} adaptation={} \
proof_states={} proof_expansions={} proof_reinsertions={} proof_bound_checks={} proof_bound_pruned={} \
strategy_status={:?} strategy_states={} optimal_plans={} within_budget_plans={} winning_openings={} optimal_openings={} \
alternative_count={} routes_saved={} \
recovery_status={:?} recovery_complete={} recovery_decisions={} recovery_choices={} recovery_count={} \
recovery_examples={} recovery_unproven={} recovery_capped_suffixes={} recovery_cache_hits={} recovery_cache_misses={} \
criteria={} analysis_status={} analysis_pairs={} analysis_incomplete={} replay_ok={replay_ok} \
t_construction_ms={construction_ms:.3} t_selection_ms={selection_ms:.3} \
t_total_ms={:.3} proof_limit={} strategy_limit={} recovery_limit={} \
analysis_limit={} disabled_limit={} {}",
        config.label,
        config.level,
        config.width,
        config.height,
        config.width * config.height,
        q.attempt.unwrap_or(0),
        result.attempts_used,
        report.candidates.len(),
        report.proof_states_total,
        report.proof_expansions_total,
        q.minimum,
        q.budget,
        q.spare,
        q.adaptation.is_some(),
        q.proof.states,
        q.proof.expansions,
        q.proof.reinsertions,
        q.proof.bound_checks,
        q.proof.bound_pruned,
        q.strategy.status,
        q.strategy.states,
        q.strategy.optimal_plans,
        q.strategy.within_budget_plans,
        q.strategy.winning_openings,
        q.strategy.optimal_openings,
        q.strategy.alternatives.len(),
        q.strategy.routes_saved,
        q.recovery.status,
        q.recovery.complete,
        q.recovery.decisions_checked,
        q.recovery.choices_checked,
        q.recovery.recovery_count,
        q.recovery.examples.len(),
        q.recovery.unproven_choices,
        q.recovery.capped_suffixes,
        q.recovery.suffix_cache_hits,
        q.recovery.suffix_cache_misses,
        q.criteria.labels().join(","),
        q.difficulty_metrics.analysis.status.label(),
        q.difficulty_metrics.analysis.analysis_pairs,
        q.difficulty_metrics.analysis.incomplete_passes.len(),
        construction_ms + selection_ms,
        q.proof.limit,
        options.strategy_limit,
        options.recovery_limit,
        options.analysis_limit,
        options.disabled_limit,
        phases.status,
    );
    CaseOutcome {
        accepted: true,
        capped: phases.capped,
        attempts_used: result.attempts_used,
        proof_states: q.proof.states,
        proof_expansions: q.proof.expansions,
        strategy_states: q.strategy.states,
        optimal_plans: q.strategy.optimal_plans,
        within_budget_plans: q.strategy.within_budget_plans,
        recoveries: q.recovery.recovery_count,
        construction_rejections: construction_rejection_total,
        selection_rejections: selection_rejection_total,
        construction_ms,
        selection_ms,
        proof_ms: phases.proof_ms,
        strategy_ms: phases.strategy_ms,
        recovery_ms: phases.recovery_ms,
    }
}

fn process_case(config: Config, kind: &str, seed: u32) -> CaseOutcome {
    let spec = spec_for(config);
    let options = LateSelectionOptions::default();
    let start = Instant::now();
    let report = match generate_attempts(&spec, seed, ATTEMPTS, 1) {
        Ok(report) => report,
        Err(err) => {
            println!(
                "case kind={kind} label={} level={} size={}x{} seed={seed} status=invalid_spec error={err}",
                config.label, config.level, config.width, config.height
            );
            return CaseOutcome {
                accepted: false,
                capped: false,
                attempts_used: 0,
                proof_states: 0,
                proof_expansions: 0,
                strategy_states: 0,
                optimal_plans: 0,
                within_budget_plans: 0,
                recoveries: 0,
                construction_rejections: 0,
                selection_rejections: 0,
                construction_ms: 0.0,
                selection_ms: 0.0,
                proof_ms: 0.0,
                strategy_ms: 0.0,
                recovery_ms: 0.0,
            };
        }
    };
    let construction_ms = start.elapsed().as_secs_f64() * 1000.0;
    let construction_rejections = map_counts(
        report
            .rejection_counts
            .iter()
            .map(|(reason, count)| (reason.as_str(), *count)),
    );
    let construction_rejection_total: usize = report.rejection_counts.values().sum();
    let start = Instant::now();
    let selection = select_late_attempts(None, &spec, seed, &report.attempts, &options);
    let selection_ms = start.elapsed().as_secs_f64() * 1000.0;
    match selection {
        Ok(result) => print_accepted(
            config,
            kind,
            seed,
            &report,
            &result,
            construction_ms,
            selection_ms,
            &construction_rejections,
            construction_rejection_total,
        ),
        Err(error) => {
            let (construction_err, selection_err, ct, st, used) = error_counts(&error);
            let construction_text = if construction_err.is_empty() {
                construction_rejections.clone()
            } else {
                construction_err
            };
            let capped = construction_text.contains("proof_search_limit")
                || selection_err.contains("proof-limit")
                || selection_err.contains("strategy-limit")
                || selection_err.contains("recovery-limit");
            println!(
                "case kind={kind} label={} level={} size={}x{} seed={seed} status=failed \
accepted=false attempts_used={used} \
construction_candidates={} proof_states_constructed={} proof_expansions_constructed={} \
construction_rejections_total={} construction_rejections={} \
selection_rejections_total={st} selection_rejections={} \
t_construction_ms={construction_ms:.3} t_selection_ms={selection_ms:.3} \
t_total_ms={:.3} proof_limit={} strategy_limit={} recovery_limit={} \
analysis_limit={} disabled_limit={} capped={capped} error={error}",
                config.label,
                config.level,
                config.width,
                config.height,
                report.candidates.len(),
                report.proof_states_total,
                report.proof_expansions_total,
                ct,
                construction_text,
                selection_err,
                construction_ms + selection_ms,
                options.proof_limit,
                options.strategy_limit,
                options.recovery_limit,
                options.analysis_limit,
                options.disabled_limit,
            );
            CaseOutcome {
                accepted: false,
                capped,
                attempts_used: used,
                proof_states: 0,
                proof_expansions: 0,
                strategy_states: 0,
                optimal_plans: 0,
                within_budget_plans: 0,
                recoveries: 0,
                construction_rejections: ct,
                selection_rejections: st,
                construction_ms,
                selection_ms,
                proof_ms: 0.0,
                strategy_ms: 0.0,
                recovery_ms: 0.0,
            }
        }
    }
}

fn run_group(title: &str, configs: &[Config]) -> Totals {
    let mut totals = Totals::default();
    for config in configs {
        let mut group = Totals::default();
        for seed in SEEDS {
            let case = process_case(*config, title, seed);
            group.add(&case);
            totals.add(&case);
        }
        group.print(&format!("{title}-{}", config.label));
    }
    totals
}

fn main() {
    let options = LateSelectionOptions::default();
    let ceilings = run_group("ceiling", &CEILINGS);
    let smaller = run_group("smaller", &SMALLER);
    let mut all = Totals::default();
    all.cases = ceilings.cases + smaller.cases;
    all.accepted = ceilings.accepted + smaller.accepted;
    all.capped = ceilings.capped + smaller.capped;
    all.attempts_used = ceilings.attempts_used + smaller.attempts_used;
    all.proof_states = ceilings.proof_states + smaller.proof_states;
    all.proof_expansions = ceilings.proof_expansions + smaller.proof_expansions;
    all.strategy_states = ceilings.strategy_states + smaller.strategy_states;
    all.optimal_plans = ceilings.optimal_plans + smaller.optimal_plans;
    all.within_budget_plans = ceilings.within_budget_plans + smaller.within_budget_plans;
    all.recoveries = ceilings.recoveries + smaller.recoveries;
    all.construction_rejections =
        ceilings.construction_rejections + smaller.construction_rejections;
    all.selection_rejections = ceilings.selection_rejections + smaller.selection_rejections;
    all.construction_ms = ceilings.construction_ms + smaller.construction_ms;
    all.selection_ms = ceilings.selection_ms + smaller.selection_ms;
    all.proof_ms = ceilings.proof_ms + smaller.proof_ms;
    all.strategy_ms = ceilings.strategy_ms + smaller.strategy_ms;
    all.recovery_ms = ceilings.recovery_ms + smaller.recovery_ms;
    println!(
        "matrix mode=initial seed_set=2026,2027,2028 attempts={ATTEMPTS} profile=standard \
proof_limit={} strategy_limit={} recovery_limit={} analysis_limit={} disabled_limit={} \
cases={} accepted={} failed={} capped={}",
        options.proof_limit,
        options.strategy_limit,
        options.recovery_limit,
        options.analysis_limit,
        options.disabled_limit,
        all.cases,
        all.accepted,
        all.cases - all.accepted,
        all.capped,
    );
    all.print("all");
}

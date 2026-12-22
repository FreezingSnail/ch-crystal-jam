//! Reproducible, non-gating host diagnostics for the bonus chamber recipe.
//! Candidate JSON never contains timings; this diagnostic prints per-seed
//! acceptance, attempt proof statuses, solver states/expansions and elapsed
//! wall time to stdout only.
use coreward_puzzles::{generate_bonus, BonusOptions, DEFAULT_SEARCH_LIMIT};
use std::time::Instant;

fn main() {
    let configs = [
        ("30x30", 30u16, 30u16, 12u16, 4usize),
        ("90x10", 90u16, 10u16, 12u16, 4usize),
    ];
    let seeds = [42u32, 43, 44, 45, 46];
    for (label, width, height, budget, attempts) in configs {
        let mut accepted = 0usize;
        let mut total_seeds = 0usize;
        let mut total_states = 0usize;
        let mut total_expansions = 0usize;
        let mut capped = 0usize;
        for seed in seeds {
            total_seeds += 1;
            let options = BonusOptions {
                width,
                height,
                budget,
                seed,
                attempts,
                search_cap: DEFAULT_SEARCH_LIMIT,
            };
            let start = Instant::now();
            let report = generate_bonus(&options).expect("valid measure options");
            let elapsed = start.elapsed();
            let statuses = report
                .attempts
                .iter()
                .map(|outcome| outcome.proof.status.as_str())
                .collect::<Vec<_>>()
                .join(",");
            let states = report
                .attempts
                .iter()
                .map(|outcome| outcome.proof.states.to_string())
                .collect::<Vec<_>>()
                .join(",");
            let expansions = report
                .attempts
                .iter()
                .map(|outcome| outcome.proof.expansions.to_string())
                .collect::<Vec<_>>()
                .join(",");
            let ok = report.candidate.is_some();
            if ok {
                accepted += 1;
            }
            total_states = total_states.saturating_add(report.counters.total_states);
            total_expansions = total_expansions.saturating_add(report.counters.total_expansions);
            capped = capped.saturating_add(report.counters.capped_searches);
            println!(
                "config={label} seed={seed} budget={budget} accepted={} attempts_used={} proof_statuses={} states={} expansions={} rejected_no_win={} rejected_resource_exhausted={} rejected_malformed={} capped_searches={} states_saturated={} elapsed_ms={:.3}",
                ok,
                report.counters.attempts_used,
                statuses,
                states,
                expansions,
                report.counters.rejected_no_win,
                report.counters.rejected_resource_exhausted,
                report.counters.rejected_malformed,
                report.counters.capped_searches,
                report.counters.states_saturated,
                elapsed.as_secs_f64() * 1000.0
            );
        }
        println!(
            "summary config={label} budget={budget} attempts_per_seed={attempts} accepted={accepted}/{total_seeds} search_cap={DEFAULT_SEARCH_LIMIT} total_states={total_states} total_expansions={total_expansions} capped_searches={capped}"
        );
    }
}

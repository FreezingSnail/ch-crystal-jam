//! Expert/progression recipe adapter over the single conductive search engine.
//!
//! Parsing, reactions and plan counting live in [`crate::rules`] and
//! [`crate::search`]; this module only keeps the recipe-facing `Proof` shape
//! and its energy-budget validation.

use crate::rules::{validate_energy, Board, MAX_ENERGY};
use crate::search::{analyze_plans, analyze_strategies as search_analyze_strategies};
pub use crate::search::{
    MinimumStatus, StrategyAnalysis, StrategyOutcome, StrategyRoute, StrategyStatus,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Proof {
    pub plans: u32,
    pub openings: usize,
    pub min_energy: u8,
    pub min_cuts: u8,
    pub route: String,
    pub miss: String,
    pub states: usize,
}

/// Count distinct winning cut outcomes under the nine-energy expert recipe.
pub fn analyze(rows: &[String], state_limit: usize) -> Result<Proof, String> {
    analyze_budget(rows, 9, state_limit)
}

/// Count distinct winning cut outcomes under an explicit recipe budget.
pub fn analyze_budget(rows: &[String], budget: u8, state_limit: usize) -> Result<Proof, String> {
    if validate_energy(budget as u16).is_err() {
        return Err(format!("budget must be between 1 and {MAX_ENERGY}"));
    }
    if rows.is_empty() {
        return Err("empty board".into());
    }
    let board = Board::parse(&rows.join("\n")).map_err(|err| err.to_string())?;
    let proof = analyze_plans(&board, budget as u16, state_limit)?;
    Ok(Proof {
        plans: proof.plans,
        openings: proof.openings,
        min_energy: proof.min_energy as u8,
        min_cuts: proof.min_cuts as u8,
        route: proof.route,
        miss: proof.miss,
        states: proof.states,
    })
}

/// Strategy-level proof for generated expert/progression boards. Legacy
/// [`Proof`] fields and behavior remain unchanged; this additive shape reports
/// canonical strategy counts and reconstructed winner alternatives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrategyProof {
    pub minimum: MinimumStatus,
    pub budget: u8,
    pub status: StrategyStatus,
    pub counts_incomplete: bool,
    pub counts_saturated: bool,
    pub optimal_plans: u32,
    pub within_budget_plans: u32,
    pub winning_openings: u32,
    pub optimal_openings: u32,
    pub states: usize,
    pub routes_saved: usize,
    pub routes: Vec<StrategyRoute>,
}

/// Count distinct canonical winning strategies for recipe rows under `budget`
/// and reconstruct a minimum route plus up to three alternatives. A state-limit
/// interruption is reported in the returned status, never as a complete proof.
pub fn analyze_strategies(
    rows: &[String],
    budget: u8,
    state_limit: usize,
) -> Result<StrategyProof, String> {
    if validate_energy(budget as u16).is_err() {
        return Err(format!("budget must be between 1 and {MAX_ENERGY}"));
    }
    if rows.is_empty() {
        return Err("empty board".into());
    }
    let board = Board::parse(&rows.join("\n")).map_err(|err| err.to_string())?;
    let analysis = search_analyze_strategies(&board, budget as u16, state_limit)?;
    Ok(StrategyProof {
        minimum: analysis.minimum,
        budget,
        status: analysis.status,
        counts_incomplete: analysis.counts_incomplete,
        counts_saturated: analysis.counts_saturated,
        optimal_plans: analysis.optimal_plans,
        within_budget_plans: analysis.within_budget_plans,
        winning_openings: analysis.winning_openings,
        optimal_openings: analysis.optimal_openings,
        states: analysis.states,
        routes_saved: analysis.routes_saved,
        routes: analysis.routes,
    })
}

pub mod generate;
pub mod super_expert;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_inputs_and_incomplete_proofs_are_errors() {
        for rows in [
            vec![],
            vec!["@s"],
            vec!["@s>", "o"],
            vec!["s@>@"],
            vec!["@s>>"],
            vec!["@?>"],
            vec!["s>"],
        ] {
            assert!(analyze(&rows.into_iter().map(String::from).collect::<Vec<_>>(), 100).is_err());
        }
        assert!(analyze(&["@s>".into()], 0).is_err());
        assert!(analyze_budget(&["@s>".into()], 0, 100).is_err());
        assert!(analyze_budget(&["@s>".into()], 255, 100).is_err());
        assert!(analyze_budget(&["@s>".into()], 10, 100).is_ok());
    }

    #[test]
    fn win_requires_free_access_to_the_exit() {
        let proof = analyze(&["@s.o>".into()], 100).unwrap();
        assert_eq!(
            (proof.min_energy, proof.min_cuts, proof.route.as_str()),
            (3, 2, "RRRR")
        );
        assert_eq!(analyze(&["@s+++>".into()], 100).unwrap().plans, 0);
    }

    #[test]
    fn configurable_budget_limits_search() {
        let rows = vec!["@s.o>".to_owned()];
        assert_eq!(analyze_budget(&rows, 2, 100).unwrap().plans, 0);
        assert!(analyze_budget(&rows, 3, 100).unwrap().plans > 0);
    }
}

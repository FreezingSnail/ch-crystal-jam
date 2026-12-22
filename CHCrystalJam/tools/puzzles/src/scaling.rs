//! Opt-in chamber campaigns using the single conductive search engine.
use crate::*;
use std::{
    collections::{BTreeMap, HashSet},
    fmt::Write,
    fs,
    path::Path,
};

#[derive(Clone, Debug)]
pub struct Recipe {
    pub seed: u32,
    pub region: Region,
    pub profile: Profile,
    pub width: u8,
    pub height: u8,
    pub chambers: u8,
    pub count: u8,
    pub attempts: u32,
    pub min_depth: u32,
    pub min_false: u32,
    pub min_cascade: u32,
    pub min_revisits: u32,
}
impl Default for Recipe {
    fn default() -> Self {
        Self {
            seed: 2026,
            region: Region::Sapphire,
            profile: Profile::Practice,
            width: 18,
            height: 16,
            chambers: 2,
            count: 1,
            attempts: 64,
            min_depth: 0,
            min_false: 0,
            min_cascade: 0,
            min_revisits: 0,
        }
    }
}

impl Recipe {
    // The same vocabulary is used in the CLI and in the manifest input line.
    pub fn parse(args: &[&str]) -> Result<Self, String> {
        let mut r = Self::default();
        let mut seen = HashSet::new();
        for pair in args.chunks(2) {
            let &[key, v] = pair else {
                return Err("missing option value".into());
            };
            if !seen.insert(key) {
                return Err(format!("duplicate {key}"));
            }
            let invalid = || format!("invalid {key} {v}");
            macro_rules! number {
                () => {
                    v.parse().map_err(|_| invalid())?
                };
            }
            match key {
                "--region" => {
                    r.region = Region::ALL
                        .into_iter()
                        .find(|x| {
                            x.name()
                                .split_whitespace()
                                .next()
                                .unwrap()
                                .eq_ignore_ascii_case(v)
                        })
                        .ok_or_else(invalid)?
                }
                "--profile" => {
                    r.profile = Profile::ALL
                        .into_iter()
                        .find(|x| x.name().eq_ignore_ascii_case(v))
                        .ok_or_else(invalid)?
                }
                "--seed" => r.seed = number!(),
                "--width" => r.width = number!(),
                "--height" => r.height = number!(),
                "--chambers" => r.chambers = number!(),
                "--count" => r.count = number!(),
                "--attempts" => r.attempts = number!(),
                "--min-depth" => r.min_depth = number!(),
                "--min-false" => r.min_false = number!(),
                "--min-cascade" => r.min_cascade = number!(),
                "--min-revisits" => r.min_revisits = number!(),
                _ => return Err(format!("unknown setting {key}")),
            }
        }
        r.validate()?;
        Ok(r)
    }
    fn validate(&self) -> Result<(), String> {
        if !(1..=64).contains(&self.attempts)
            || !(1..=64).contains(&self.count)
            || self.width < 6
            || self.height < 5
            || !(1..=self.width / 3).contains(&self.chambers)
            || self.min_depth > 255
            || self.min_cascade > MAX_CELLS as u32
            || self.min_false > MAX_CELLS as u32 * 4 * 255
            || self.min_revisits > MAX_CELLS as u32 * 255
        {
            return Err("invalid chamber recipe range".into());
        }
        self.spec(0).validate().map_err(|e| e.to_string())
    }
    fn spec(&self, slot: u32) -> SlotSpec {
        SlotSpec::from_profile(self.region, self.profile, slot).with_size(self.width, self.height)
    }
    fn inputs(&self) -> String {
        format!("--seed {} --region {} --profile {} --width {} --height {} --chambers {} --count {} --attempts {} --min-depth {} --min-false {} --min-cascade {} --min-revisits {}",
         self.seed,self.region.name().split_whitespace().next().unwrap(),self.profile.name(),self.width,self.height,self.chambers,self.count,self.attempts,self.min_depth,self.min_false,self.min_cascade,self.min_revisits)
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Artifacts {
    pub binary: Vec<u8>,
    pub header: String,
    pub manifest: String,
}

struct Candidate {
    board: Board,
    budget: u16,
    evidence: String,
}
fn candidate(r: &Recipe, spec: &SlotSpec, attempt: u32) -> Result<Candidate, &'static str> {
    let plan = chambers::generate(spec, r.seed, attempt, r.chambers).map_err(|_| "placement")?;
    let b = plan.board;
    let hint = replay_route(&b, u16::MAX, &plan.route, false).map_err(|_| "illegal-plan")?;
    if !hint.won {
        return Err("incomplete-plan");
    }
    let solve = solve_board_with_incumbent(&b, DEFAULT_SEARCH_LIMIT, Some(&plan.route));
    let (minimum, route) = match &solve.status {
        SolveStatus::Solved { min_energy, route } => (*min_energy, route.clone()),
        SolveStatus::Limit { .. } => return Err("optimal-limit"),
        SolveStatus::Impossible => return Err("impossible"),
    };
    let budget = minimum + spec.spare_energy;
    if budget > MAX_ENERGY || budget == 0 {
        return Err("budget");
    }
    let insertions = solve.insertions;
    let opts = AnalysisOptions {
        backtracking_limit: (r.min_revisits > 0).then_some(DEFAULT_SEARCH_LIMIT),
        ..Default::default()
    };
    let a = analysis::analyze_board_with_known_optimal(
        &b,
        budget,
        Some(spec.region.featured_tile()),
        &opts,
        solve,
    );
    let m = a.metrics.ok_or("analysis-incomplete")?;
    if m.min_cuts < spec.min_paid_cuts || m.max_cuts > spec.max_paid_cuts {
        return Err("cut-range");
    }
    if m.critical_min < spec.min_critical_choices {
        return Err("critical-min");
    }
    if !a.effect.visible {
        return Err("effect-hidden");
    }
    if matches!(a.effect.status, EffectStatus::Inconclusive { .. }) {
        return Err("effect-limit");
    }
    if spec.effect_required && a.effect.status != EffectStatus::Required {
        return Err("effect-optional");
    }
    let p = &a.planning;
    if p.decision_depth_min < r.min_depth {
        return Err("depth");
    }
    if p.false_routes_min < r.min_false {
        return Err("false-routes");
    }
    if p.cascade_depth_min < r.min_cascade {
        return Err("cascade");
    }
    if r.min_revisits > 0 {
        match a.required_backtracking {
            BacktrackProof::ProvenMin(n) if n >= r.min_revisits => {}
            BacktrackProof::Unknown { .. } => return Err("revisit-limit"),
            _ => return Err("revisits"),
        }
    }
    let replay = replay_route(&b, budget, &route, false).map_err(|_| "replay")?;
    if !replay.won || replay.spent != minimum {
        return Err("replay");
    }
    let witness = a.witness.ok_or("missing-witness")?;
    if !replay_route(&b, budget, &witness.route, false).is_ok_and(|x| x.won) {
        return Err("witness");
    }
    let mut evidence = String::new();
    macro_rules! field {
        ($key:literal,$value:expr) => {
            writeln!(evidence, concat!($key, "={}"), $value).unwrap()
        };
    }
    field!("rows", b.rows().join("/"));
    field!("plan", plan.route);
    field!("connectors", format_args!("{:?}", plan.connectors));
    field!("minimum", minimum);
    field!("budget", budget);
    field!("route", route);
    field!("witness", witness.route);
    field!("insertions", insertions);
    field!("analysis_pairs", a.analysis_pairs);
    field!(
        "disabled_insertions",
        a.effect
            .disabled_result
            .as_ref()
            .ok_or("missing-effect")?
            .insertions
    );
    field!("effect", format_args!("{:?}", a.effect.status));
    field!("cuts", format_args!("{}..{}", m.min_cuts, m.max_cuts));
    field!("critical_min", m.critical_min);
    field!("forced_run", m.longest_forced_run);
    field!("false_routes_min", p.false_routes_min);
    field!("false_routes_max", p.false_routes_max);
    field!("decision_depth_min", p.decision_depth_min);
    field!("decision_depth_max", p.decision_depth_max);
    field!("cascade_min", p.cascade_depth_min);
    field!("cascade_max", p.cascade_depth_max);
    field!(
        "required_revisits",
        format_args!("{:?}", a.required_backtracking)
    );
    field!("replay_revisits", replay.revisit_steps);
    field!("replay_cascade", replay.max_cascade_depth);
    for trap in &p.root_false_route_witnesses {
        if !replay_route(&b, budget, &trap.route, false)
            .is_ok_and(|x| !x.won && x.state.energy == trap.remaining_energy)
        {
            return Err("trap-replay");
        }
        writeln!(
            evidence,
            "trap={} {} {}",
            trap.origin, trap.extra_cuts, trap.route
        )
        .unwrap();
    }
    Ok(Candidate {
        board: b,
        budget,
        evidence,
    })
}

// Each worker owns its search queues and caches. Slots remain independent
// until the ordered consumer checks for collisions with preceding slots.
type Selection = (Candidate, u32, BTreeMap<&'static str, u32>);

fn select(
    attempts: u32,
    seen: &HashSet<Vec<u8>>,
    evaluate: impl Fn(u32) -> Result<Candidate, &'static str>,
) -> Result<Selection, String> {
    let mut rejects = BTreeMap::new();
    for attempt in 0..attempts {
        let reason = match evaluate(attempt) {
            Ok(c) if !seen.contains(&canonical_board_key(&c.board)) => {
                return Ok((c, attempt, rejects))
            }
            Ok(_) => "duplicate",
            Err(reason) => reason,
        };
        *rejects.entry(reason).or_default() += 1;
    }
    Err(format!("exhausted {attempts} attempts {rejects:?}"))
}

fn select_slots(
    count: u32,
    attempts: u32,
    workers: usize,
    evaluate: impl Fn(u32, u32) -> Result<Candidate, &'static str> + Sync,
) -> Result<Vec<Selection>, String> {
    let mut seen = HashSet::new();
    let mut selected = Vec::new();
    for first in (0..count).step_by(workers) {
        let run = |slot| select(attempts, &seen, |i| evaluate(slot, i));
        let batch = if workers == 1 {
            vec![run(first)]
        } else {
            std::thread::scope(|scope| {
                let handles: Vec<_> = (first..count.min(first + workers as u32))
                    .map(|slot| {
                        let run = &run;
                        scope.spawn(move || run(slot))
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|h| h.join().expect("candidate thread panicked"))
                    .collect()
            })
        };
        for result in batch {
            let slot = selected.len() as u32;
            let explain = |e| format!("slot {slot} {e}");
            let mut result = result.map_err(explain)?;
            if !seen.insert(canonical_board_key(&result.0.board)) {
                // A prior winner in this batch invalidated this speculation.
                // Replay just the conflicting slot to preserve rejection counts.
                result = select(attempts, &seen, |i| evaluate(slot, i)).map_err(explain)?;
                seen.insert(canonical_board_key(&result.0.board));
            }
            selected.push(result);
        }
    }
    Ok(selected)
}

pub fn build(r: &Recipe, workers: usize) -> Result<Artifacts, String> {
    r.validate()?;
    if !(1..=16).contains(&workers) {
        return Err("workers must be 1..16".into());
    }
    let mut manifest=format!("manifest_version=2\ninputs={}\nrecipe_version=2\nsolver_version={SOLVER_VERSION}\nrules_version={RULES_VERSION}\npack_version={PACK_VERSION}\n",r.inputs());
    let mut records = Vec::new();
    let slots = select_slots(u32::from(r.count), r.attempts, workers, |slot, i| {
        candidate(r, &r.spec(slot), i)
    })?;
    for (slot, (c, attempt, rejections)) in slots.into_iter().enumerate() {
        writeln!(
            manifest,
            "slot={slot}\nattempt={attempt}\nrejections={rejections:?}"
        )
        .unwrap();
        manifest.push_str(&c.evidence);
        records.push(LevelRecord::from_board(&c.board, c.budget).map_err(|e| e.to_string())?);
    }
    let binary = encode_pack(&records).map_err(|e| e.to_string())?;
    let header = emit_cpp_array(HEADER_ARRAY_NAME, &binary);
    Ok(Artifacts {
        binary,
        header,
        manifest,
    })
}

pub fn verify(pack: &Artifacts) -> Result<(), String> {
    let inputs = pack
        .manifest
        .lines()
        .nth(1)
        .and_then(|l| l.strip_prefix("inputs="))
        .ok_or("missing inputs")?;
    let r = Recipe::parse(&inputs.split_whitespace().collect::<Vec<_>>())?;
    let records = decode_pack(&pack.binary, r.count as usize).map_err(|e| e.to_string())?;
    // Repeat without generator hints, then reproduce every selection and metric.
    for record in records {
        let b = record.to_board().map_err(|e| e.to_string())?;
        let SolveStatus::Solved { min_energy, route } = solve_board(&b).status else {
            return Err("unproved decoded board".into());
        };
        if min_energy + r.profile.default_spare_energy() != record.budget
            || !replay_route(&b, min_energy, &route, false).is_ok_and(|x| x.won)
        {
            return Err("decoded board budget or route mismatch".into());
        }
    }
    if build(&r, 1)? != *pack {
        return Err("recipe, evidence or packed data mismatch".into());
    }
    Ok(())
}

impl Artifacts {
    pub fn read(dir: &Path) -> Result<Self, String> {
        let read = |name: &str| fs::read(dir.join(name)).map_err(|e| e.to_string());
        let text = |name| String::from_utf8(read(name)?).map_err(|e| e.to_string());
        let manifest = text(MANIFEST_FILE)?;
        pack::check_solutions(dir, &manifest)?;
        Ok(Self {
            binary: read(PACK_FILE)?,
            header: text(HEADER_FILE)?,
            manifest,
        })
    }
    pub fn publish(&self, dir: &Path) -> Result<(), String> {
        verify(self)?;
        // Require a new output directory so a failed write cannot destroy a reviewed pack.
        let parent = dir
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let staging = parent.join(format!(".coreward-{}", std::process::id()));
        fs::create_dir(&staging).map_err(|e| e.to_string())?;
        let result = (|| -> std::io::Result<()> {
            fs::write(staging.join(PACK_FILE), &self.binary)?;
            fs::write(staging.join(HEADER_FILE), &self.header)?;
            fs::write(staging.join(MANIFEST_FILE), &self.manifest)?;
            fs::write(
                staging.join(pack::SOLUTIONS_FILE),
                pack::solutions_json(&self.manifest),
            )?;
            fs::rename(&staging, dir)
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(&staging);
        }
        result.map_err(|e| format!("publish to a fresh output directory: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delayed_duplicate_precedes_faster_winner() {
        use std::sync::{Condvar, Mutex};
        let gate = (Mutex::new(false), Condvar::new());
        let selections = select_slots(2, 2, 2, |slot, attempt| {
            let rows = match (slot, attempt) {
                (0, 0) => {
                    let ready = gate.0.lock().unwrap();
                    drop(gate.1.wait_while(ready, |ready| !*ready).unwrap());
                    "@sd>"
                }
                (1, 0) => {
                    *gate.0.lock().unwrap() = true;
                    gate.1.notify_one();
                    ">ds@"
                }
                _ => "@so>",
            };
            Ok(Candidate {
                board: Board::parse(rows).unwrap(),
                budget: 3,
                evidence: slot.to_string(),
            })
        })
        .unwrap();
        assert_eq!(selections[0].1, 0);
        assert_eq!(selections[1].1, 1);
        assert_eq!(selections[1].2["duplicate"], 1);
    }
}

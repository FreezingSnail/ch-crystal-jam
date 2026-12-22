use std::env;
use std::fs;
use std::io::{self, Read};
use std::process::ExitCode;

use coreward_puzzles::{
    analyze_board, campaign_slots, generate_bonus, generate_to_dir, parse_fixture,
    solve_board_with_limit, validate_energy, verify_pack_dir, AnalysisOptions, Board,
    BonusCounters, BonusOptions, EffectStatus, ProofPass, RootStatus, SelectionOptions,
    SolveStatus, Tile, TraceAction, DEFAULT_BONUS_ATTEMPTS, DEFAULT_SEARCH_LIMIT, HEADER_FILE,
    MANIFEST_FILE, MAX_ENERGY, PACK_FILE,
};

fn format_bits(bits: &[u16]) -> String {
    bits.iter()
        .map(|index| index.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn read_input(path: &str) -> Result<String, String> {
    if path == "-" {
        let mut text = String::new();
        io::stdin()
            .read_to_string(&mut text)
            .map_err(|err| format!("failed to read stdin: {err}"))?;
        Ok(text)
    } else {
        fs::read_to_string(path).map_err(|err| format!("failed to read {path}: {err}"))
    }
}

fn command_parse() -> Result<(), String> {
    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .map_err(|err| format!("failed to read stdin: {err}"))?;
    let board = Board::parse(&text).map_err(|err| err.to_string())?;
    println!("width={}", board.width);
    println!("height={}", board.height);
    println!("start={}", board.start);
    println!("exit={}", board.exit);
    println!("crystals={}", board.crystal_count());
    for row in board.rows() {
        println!("row={row}");
    }
    Ok(())
}

fn command_replay(args: &[String]) -> Result<(), String> {
    let mut trace = false;
    let mut path: Option<&str> = None;
    for arg in args {
        if arg == "--trace" {
            trace = true;
        } else if arg.starts_with("--") {
            return Err(format!("unknown replay option {arg}"));
        } else if path.is_some() {
            return Err("replay accepts exactly one fixture path".to_string());
        } else {
            path = Some(arg.as_str());
        }
    }
    let path = path.ok_or_else(|| "replay requires a fixture path".to_string())?;
    let text = read_input(path)?;
    let fixture = parse_fixture(&text).map_err(|err| format!("{path}: {err}"))?;
    let replay = fixture
        .replay(trace)
        .map_err(|err| format!("{path}: replay failed: {err}"))?;

    let initial_crystals = fixture.board.crystal_count();
    if initial_crystals != fixture.crystal_count {
        return Err(format!(
            "{path}: crystal_count={} but board has {initial_crystals}",
            fixture.crystal_count
        ));
    }
    if replay.spent != fixture.spent {
        return Err(format!(
            "{path}: spent={} but replay paid {}",
            fixture.spent, replay.spent
        ));
    }
    let mut expected_changed = fixture.changed.clone();
    expected_changed.sort_unstable();
    let actual_changed = replay.changed.bits();
    if actual_changed != expected_changed {
        return Err(format!(
            "{path}: changed=[{}] but replay changed [{}]",
            format_bits(&expected_changed),
            format_bits(&actual_changed)
        ));
    }
    if !replay.won {
        return Err(format!(
            "{path}: route did not win (pos={}, remaining_crystals={})",
            replay.state.pos,
            replay.state.remaining_crystals(&fixture.board)
        ));
    }

    println!("name={}", fixture.name);
    println!("region={}", fixture.region);
    println!("level={}", fixture.level);
    println!("won={}", replay.won);
    println!("budget={}", fixture.budget);
    println!("spent={}", replay.spent);
    println!("paid_cuts={}", replay.paid_cuts);
    println!("free_steps={}", replay.free_steps);
    println!("energy_remaining={}", replay.state.energy);
    println!("pos={}", replay.state.pos);
    println!("changed={}", format_bits(&actual_changed));
    if trace {
        for step in &replay.trace {
            let action = match step.action {
                TraceAction::Walk => "walk",
                TraceAction::Cut => "cut",
            };
            println!(
                "trace {} {} {} from={} to={} cost={} energy={}->{} cleared={}",
                step.step + 1,
                step.letter,
                action,
                step.from,
                step.to,
                step.cost,
                step.energy_before,
                step.energy_after,
                format_bits(&step.cleared_new.bits())
            );
        }
    }
    Ok(())
}

fn command_solve(args: &[String]) -> Result<(), String> {
    let mut limit = DEFAULT_SEARCH_LIMIT;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--limit" => {
                let Some(value) = args.get(index + 1) else {
                    return Err("--limit requires a value".to_string());
                };
                limit = value
                    .parse::<usize>()
                    .map_err(|_| format!("invalid --limit value {value:?}"))?;
                index += 2;
            }
            other => return Err(format!("unknown solve option {other:?}")),
        }
    }

    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .map_err(|err| format!("failed to read stdin: {err}"))?;
    let board = match Board::parse(&text) {
        Ok(board) => board,
        Err(err) => {
            println!("result=invalid");
            return Err(format!("invalid board: {err}"));
        }
    };

    let result = solve_board_with_limit(&board, limit);
    match &result.status {
        SolveStatus::Solved { min_energy, route } => {
            println!("result=solved");
            println!("minimum_energy={min_energy}");
            println!("route={route}");
        }
        SolveStatus::Impossible => {
            println!("result=impossible");
        }
        SolveStatus::Limit { limit: cap } => {
            println!("result=limit");
            println!("limit={cap}");
        }
    }
    println!("insertions={}", result.insertions);
    println!("expansions={}", result.expansions);
    println!("reinsertions={}", result.reinsertions);
    Ok(())
}

fn command_analyze(args: &[String]) -> Result<(), String> {
    let mut budget: Option<u16> = None;
    let mut featured: Option<Tile> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--budget" => {
                let Some(value) = args.get(index + 1) else {
                    return Err("--budget requires a value".to_string());
                };
                let parsed = value
                    .parse::<u16>()
                    .map_err(|_| format!("invalid --budget value {value:?}"))?;
                if let Err(err) = validate_energy(parsed) {
                    println!("result=invalid");
                    return Err(err.to_string());
                }
                budget = Some(parsed);
                index += 2;
            }
            "--feature" => {
                let Some(value) = args.get(index + 1) else {
                    return Err("--feature requires a value (s, r, g or a)".to_string());
                };
                featured = match value.as_str() {
                    "s" => Some(Tile::Sapphire),
                    "r" => Some(Tile::Ruby),
                    "g" => Some(Tile::Emerald),
                    "a" => Some(Tile::Amethyst),
                    other => {
                        return Err(format!(
                            "invalid --feature value {other:?}; expected s, r, g or a"
                        ))
                    }
                };
                index += 2;
            }
            other => return Err(format!("unknown analyze option {other:?}")),
        }
    }

    let mut text = String::new();
    io::stdin()
        .read_to_string(&mut text)
        .map_err(|err| format!("failed to read stdin: {err}"))?;
    let board = match Board::parse(&text) {
        Ok(board) => board,
        Err(err) => {
            println!("result=invalid");
            return Err(format!("invalid board: {err}"));
        }
    };
    let budget = match budget {
        Some(value) => value,
        None => match solve_board_with_limit(&board, DEFAULT_SEARCH_LIMIT).status {
            SolveStatus::Solved { min_energy, .. } if validate_energy(min_energy).is_ok() => {
                min_energy
            }
            SolveStatus::Solved { min_energy, .. } => {
                println!("result=invalid");
                return Err(format!(
                    "minimum energy {min_energy} is outside 1..={MAX_ENERGY}; pass an explicit --budget"
                ));
            }
            SolveStatus::Impossible => {
                println!("result=invalid");
                return Err(format!(
                    "board has no winning route; pass an explicit --budget in 1..={MAX_ENERGY}"
                ));
            }
            SolveStatus::Limit { limit } => {
                println!("result=invalid");
                return Err(format!(
                    "optimal proof hit limit {limit}; pass an explicit --budget in 1..={MAX_ENERGY}"
                ));
            }
        },
    };

    let analysis = analyze_board(&board, budget, featured, &AnalysisOptions::default());
    println!("result=analyzed");
    println!(
        "minimum={}",
        analysis
            .minimum
            .map_or_else(|| "none".to_string(), |value| value.to_string())
    );
    println!("budget={}", analysis.budget);
    println!("shortfall={}", analysis.shortfall);
    match &analysis.optimal_status {
        SolveStatus::Solved { min_energy, .. } => {
            println!("optimal_status=solved");
            println!("optimal_min_energy={min_energy}");
        }
        SolveStatus::Impossible => println!("optimal_status=impossible"),
        SolveStatus::Limit { limit } => {
            println!("optimal_status=limit");
            println!("optimal_limit={limit}");
        }
    }
    println!("optimal_incomplete={}", analysis.optimal_incomplete);
    match &analysis.root_status {
        RootStatus::Win(metrics) => {
            println!("root_status=win");
            let p = &analysis.planning;
            println!("false_routes_min={}\nfalse_routes_max={}\ndecision_depth_min={}\ndecision_depth_max={}\ncascade_min={}\ncascade_max={}",p.false_routes_min,p.false_routes_max,p.decision_depth_min,p.decision_depth_max,p.cascade_depth_min,p.cascade_depth_max);
            for trap in &p.root_false_route_witnesses {
                println!(
                    "trap origin={} route={} depth={}",
                    trap.origin, trap.route, trap.extra_cuts
                );
            }
            if let Some(d) = &analysis.replay_diagnostics {
                println!(
                    "replay_revisits={}\nreplay_cascade={}",
                    d.revisit_steps, d.max_cascade_depth
                );
            }
            println!("min_cuts={}", metrics.min_cuts);
            println!("max_cuts={}", metrics.max_cuts);
            println!("critical_min={}", metrics.critical_min);
            println!("longest_forced_prefix={}", metrics.longest_forced_prefix);
            println!("longest_forced_run={}", metrics.longest_forced_run);
            println!("viable_outcomes={}", metrics.viable_outcomes);
            println!("total_outcomes={}", metrics.total_outcomes);
            println!("equivalent_cuts={}", metrics.equivalent_cuts);
            println!("local_critical={}", metrics.local_critical);
            println!("local_forced={}", metrics.local_forced);
        }
        RootStatus::Lose => println!("root_status=lose"),
        RootStatus::Unknown => println!("root_status=unknown"),
    }
    for branch in &analysis.root_branches {
        println!(
            "branch origin={} dir={} firing={} cost={} equivalents={} viable={} child_status={} child_min_cuts={} child_critical_min={}",
            branch.origin,
            branch.dir.route_char(),
            branch.firing_cell,
            branch.cost,
            branch.equivalent_count,
            branch.viable,
            match branch.child_status {
                coreward_puzzles::ChildStatus::Win => "win",
                coreward_puzzles::ChildStatus::Lose => "lose",
                coreward_puzzles::ChildStatus::Unknown => "unknown",
            },
            branch
                .child_min_cuts
                .map_or_else(|| "none".to_string(), |value| value.to_string()),
            branch
                .child_critical_min
                .map_or_else(|| "none".to_string(), |value| value.to_string()),
        );
    }
    match &analysis.canonical {
        Some(counts) => {
            println!("canonical=present");
            println!("canonical_critical_choices={}", counts.critical_choices);
            println!("canonical_forced_cuts={}", counts.forced_cuts);
            println!("canonical_paid_cuts={}", counts.paid_cuts);
            println!("canonical_flexible_choices={}", counts.flexible_choices);
        }
        None => println!("canonical=none"),
    }
    println!(
        "canonical_route={}",
        analysis.canonical_route.as_deref().unwrap_or("none")
    );
    match &analysis.witness {
        Some(witness) => {
            println!("witness=present");
            println!("witness_route={}", witness.route);
            println!("witness_critical_choices={}", witness.critical_choices);
            println!("witness_paid_cuts={}", witness.paid_cuts);
            println!("witness_remaining_energy={}", witness.remaining_energy);
        }
        None => println!("witness=none"),
    }
    println!(
        "effect_featured={}",
        analysis
            .effect
            .featured
            .map_or_else(|| "none".to_string(), |tile| tile.symbol().to_string())
    );
    println!("effect_visible={}", analysis.effect.visible);
    match &analysis.effect.visible_example {
        Some(example) => {
            println!(
                "effect_example step={} origin={} dir={} cleared_count={}",
                example.step,
                example.origin,
                example.dir.route_char(),
                example.cleared_count
            );
        }
        None => println!("effect_example=none"),
    }
    match analysis.effect.status {
        EffectStatus::NotRequested => println!("effect_status=not_requested"),
        EffectStatus::Optional { min_energy } => {
            println!("effect_status=optional");
            println!("effect_optional_min_energy={min_energy}");
        }
        EffectStatus::Required => println!("effect_status=required"),
        EffectStatus::Inconclusive { limit } => {
            println!("effect_status=inconclusive");
            println!("effect_inconclusive_limit={limit}");
        }
    }
    println!(
        "effect_disabled_min_energy={}",
        analysis
            .effect
            .disabled_min_energy
            .map_or_else(|| "none".to_string(), |value| value.to_string())
    );
    println!(
        "effect_disabled_limit={}",
        analysis
            .effect
            .disabled_limit
            .map_or_else(|| "none".to_string(), |value| value.to_string())
    );
    if analysis.incomplete_passes.is_empty() {
        println!("incomplete_passes=none");
    } else {
        let names: Vec<&str> = analysis
            .incomplete_passes
            .iter()
            .map(|pass| match pass {
                ProofPass::Optimal => "optimal",
                ProofPass::Analysis => "analysis",
                ProofPass::Disabled => "disabled",
            })
            .collect();
        println!("incomplete_passes={}", names.join(","));
    }
    println!("analysis_pairs={}", analysis.analysis_pairs);
    Ok(())
}

fn parse_value<'a>(
    args: &'a [String],
    index: usize,
    option: &str,
) -> Result<(&'a str, usize), String> {
    let Some(value) = args.get(index + 1) else {
        return Err(format!("{option} requires a value"));
    };
    Ok((value.as_str(), index + 2))
}

fn command_chambers(args: &[String]) -> Result<(), String> {
    use coreward_puzzles::scaling::{build, Recipe};
    let mut workers = None;
    let mut dir = None;
    let mut settings = Vec::new();
    for pair in args.chunks(2) {
        let [key, v] = pair else {
            return Err("missing option value".into());
        };
        match key.as_str() {
            "--workers" if workers.is_none() => {
                workers = Some(v.parse::<usize>().map_err(|_| "invalid workers")?)
            }
            "--out" if dir.is_none() => dir = Some(std::path::Path::new(v)),
            _ => settings.extend([key.as_str(), v.as_str()]),
        }
    }
    let config = Recipe::parse(&settings)?;
    let output = dir.ok_or("chambers requires --out DIR")?;
    let pack = build(&config, workers.unwrap_or(1))?;
    pack.publish(output)?;
    println!(
        "result=verified\npack_size={}\n{}",
        pack.binary.len(),
        pack.manifest
    );
    Ok(())
}

fn command_generate(args: &[String]) -> Result<(), String> {
    let mut seed: Option<u32> = None;
    let mut out: Option<String> = None;
    let mut max_attempts: u32 = SelectionOptions::default().max_attempts;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--seed" => {
                let (value, next) = parse_value(args, index, "--seed")?;
                if seed.is_some() {
                    return Err("duplicate --seed option".to_string());
                }
                seed = Some(
                    value
                        .parse::<u32>()
                        .map_err(|_| format!("invalid --seed value {value:?}"))?,
                );
                index = next;
            }
            "--out" => {
                let (value, next) = parse_value(args, index, "--out")?;
                if out.is_some() {
                    return Err("duplicate --out option".to_string());
                }
                out = Some(value.to_string());
                index = next;
            }
            "--max-attempts" => {
                let (value, next) = parse_value(args, index, "--max-attempts")?;
                max_attempts = value
                    .parse::<u32>()
                    .map_err(|_| format!("invalid --max-attempts value {value:?}"))?;
                index = next;
            }
            other => return Err(format!("unknown generate option {other:?}")),
        }
    }
    let seed = seed.ok_or_else(|| "generate requires --seed N".to_string())?;
    let out = out.ok_or_else(|| "generate requires --out DIR".to_string())?;
    let slots = campaign_slots();
    let selection = SelectionOptions {
        max_attempts,
        ..SelectionOptions::default()
    };
    let out_dir = std::path::PathBuf::from(out);
    match generate_to_dir(seed, &slots, &selection, &out_dir) {
        Ok(pack) => {
            println!("result=generated");
            println!("seed={}", pack.seed);
            println!("slots={}", pack.slots.len());
            println!("pack_size={}", pack.binary.len());
            println!("pack_fnv1a64={:016x}", pack.pack_fnv1a64);
            println!("bin={PACK_FILE}");
            println!("header={HEADER_FILE}");
            println!("manifest={MANIFEST_FILE}");
            Ok(())
        }
        Err(err) => {
            println!("result=failed");
            println!("error={err}");
            Err(err.to_string())
        }
    }
}

fn command_verify(args: &[String]) -> Result<(), String> {
    if args.len() != 1 {
        println!("result=invalid");
        let message = "verify requires exactly one directory argument".to_string();
        println!("error={message}");
        return Err(message);
    }
    if args[0].starts_with("--") {
        println!("result=invalid");
        let message = format!("unknown verify option {:?}", args[0]);
        println!("error={message}");
        return Err(message);
    }
    let dir = std::path::PathBuf::from(&args[0]);
    if dir.join(coreward_puzzles::LATE_MANIFEST_FILE).exists()
        || fs::read_to_string(dir.join(coreward_puzzles::LATE_MANIFEST_FILE))
            .is_ok_and(|s| s.starts_with("manifest_version=3\n"))
    {
        return match coreward_puzzles::verify_late_dir(&dir) {
            Ok(verified) => {
                println!("result=verified");
                println!("slot_count={}", verified.slot_count);
                println!("pack_size={}", verified.pack_size);
                println!("pack_fnv1a64={:016x}", verified.pack_fnv1a64);
                Ok(())
            }
            Err(err) => {
                println!("result=invalid");
                println!("error={err}");
                Err(err)
            }
        };
    }
    if fs::read_to_string(dir.join(MANIFEST_FILE))
        .is_ok_and(|s| s.starts_with("manifest_version=2\n"))
    {
        use coreward_puzzles::scaling::{verify, Artifacts};
        return match Artifacts::read(&dir).and_then(|p| {
            verify(&p)?;
            Ok(p)
        }) {
            Ok(p) => {
                println!(
                    "result=verified\npack_size={}\npack_fnv1a64={:016x}",
                    p.binary.len(),
                    coreward_puzzles::fnv1a64(&p.binary)
                );
                Ok(())
            }
            Err(e) => {
                println!("result=invalid\nerror={e}");
                Err(e)
            }
        };
    }
    match verify_pack_dir(&dir) {
        Ok(verified) => {
            println!("result=verified");
            println!("slot_count={}", verified.slot_count);
            println!("pack_size={}", verified.pack_size);
            println!("pack_fnv1a64={:016x}", verified.pack_fnv1a64);
            Ok(())
        }
        Err(err) => {
            println!("result=invalid");
            println!("error={err}");
            Err(err.to_string())
        }
    }
}

fn command_late(args: &[String]) -> Result<(), String> {
    let mut out: Option<String> = None;
    let mut settings: Vec<&str> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let key = args[index].as_str();
        let Some(value) = args.get(index + 1) else {
            return Err(format!("{key} requires a value"));
        };
        if key == "--out" {
            if out.is_some() {
                return Err("duplicate --out option".to_string());
            }
            out = Some(value.clone());
        } else {
            settings.push(key);
            settings.push(value.as_str());
        }
        index += 2;
    }
    let out = out.ok_or_else(|| "late requires --out DIR".to_string())?;
    let recipe = coreward_puzzles::LateRecipe::parse(&settings)?;
    let out_dir = std::path::PathBuf::from(out);
    match coreward_puzzles::generate_late_to_dir(&recipe, &out_dir) {
        Ok(artifacts) => {
            println!("result=generated");
            println!(
                "recipe={}",
                coreward_puzzles::campaign_select::LATE_SELECTION_RECIPE
            );
            println!(
                "recipe_version={}",
                coreward_puzzles::campaign_select::LATE_SELECTION_RECIPE_VERSION
            );
            println!("slots={}", recipe.levels()?.len());
            println!("pack_size={}", artifacts.binary.len());
            println!(
                "pack_fnv1a64={:016x}",
                coreward_puzzles::fnv1a64(&artifacts.binary)
            );
            println!("bin={}", coreward_puzzles::LATE_PACK_FILE);
            println!("header={}", coreward_puzzles::LATE_HEADER_FILE);
            println!("manifest={}", coreward_puzzles::LATE_MANIFEST_FILE);
            println!("solutions={}", coreward_puzzles::LATE_SOLUTIONS_FILE);
            println!("review={}", coreward_puzzles::LATE_REVIEW_FILE);
            Ok(())
        }
        Err(err) => {
            println!("result=failed");
            println!("error={err}");
            Err(err)
        }
    }
}

fn command_expert(command: &str, args: &[String]) -> Result<(), String> {
    let (mut seed, mut count, mut attempts, mut gems) = (None, None, None, None);
    let mut i = 0;
    while i < args.len() {
        if command == "expert" && args[i] == "--gems" {
            if gems.is_some() {
                return Err("duplicate expert option --gems".into());
            }
            let value = args.get(i + 1).ok_or("--gems requires a value")?;
            gems = Some(value.clone());
            i += 2;
            continue;
        }
        let (slot, name) = match args[i].as_str() {
            "--seed" => (&mut seed, "--seed"),
            "--count" => (&mut count, "--count"),
            "--max-attempts" => (&mut attempts, "--max-attempts"),
            other => return Err(format!("unknown {command} option {other:?}")),
        };
        let value = args
            .get(i + 1)
            .ok_or_else(|| format!("{name} requires a value"))?;
        if slot.is_some() {
            return Err(format!("duplicate {command} option {name}"));
        }
        *slot = Some(
            value
                .parse::<u32>()
                .map_err(|_| format!("invalid {name} value {value:?}"))?,
        );
        i += 2;
    }
    let seed = seed.ok_or_else(|| format!("{command} requires --seed N"))?;
    let count = count.ok_or_else(|| format!("{command} requires --count N"))? as usize;
    let attempts = attempts.ok_or_else(|| format!("{command} requires --max-attempts N"))? as usize;
    if command == "super-expert" {
        let artifact = coreward_puzzles::expert::super_expert::generate(seed, count, attempts)?;
        print!("{artifact}");
        return Ok(());
    }
    if let Some(ref set) = gems {
        let mut seen = std::collections::HashSet::new();
        if set != "mixed"
            && (set.is_empty() || set.chars().any(|c| !"srga".contains(c) || !seen.insert(c)))
        {
            return Err(
                "--gems must be mixed or a nonempty subset of srga without duplicates".into(),
            );
        }
    }
    let gem_filter = gems.as_deref().filter(|set| *set != "mixed");
    let artifact =
        coreward_puzzles::expert::generate::generate_with_gems(seed, count, attempts, gem_filter)?;
    print!("{artifact}");
    Ok(())
}

fn command_progression(args: &[String]) -> Result<(), String> {
    let (mut seed, mut attempts) = (None, None);
    let mut i = 0;
    while i < args.len() {
        let slot = match args[i].as_str() {
            "--seed" => &mut seed,
            "--max-attempts" => &mut attempts,
            other => return Err(format!("unknown progression option {other:?}")),
        };
        let value = args
            .get(i + 1)
            .ok_or_else(|| format!("{} requires a value", args[i]))?;
        if slot.is_some() {
            return Err(format!("duplicate option {}", args[i]));
        }
        *slot = Some(
            value
                .parse::<u32>()
                .map_err(|_| format!("invalid value for {}", args[i]))?,
        );
        i += 2;
    }
    let seed = seed.ok_or("progression requires --seed N")?;
    let attempts = attempts.ok_or("progression requires --max-attempts N")? as usize;
    let artifact = coreward_puzzles::expert::generate::progression(seed, attempts)?;
    print!("{artifact}");
    Ok(())
}

fn print_bonus_counters(counters: &BonusCounters) {
    println!("attempts_used={}", counters.attempts_used);
    println!("rejected_no_win={}", counters.rejected_no_win);
    println!(
        "rejected_resource_exhausted={}",
        counters.rejected_resource_exhausted
    );
    println!("rejected_malformed={}", counters.rejected_malformed);
    println!("capped_searches={}", counters.capped_searches);
    println!("total_states={}", counters.total_states);
    println!("total_expansions={}", counters.total_expansions);
    println!("attempts_saturated={}", counters.attempts_saturated);
    println!("rejections_saturated={}", counters.rejections_saturated);
    println!("states_saturated={}", counters.states_saturated);
    println!("expansions_saturated={}", counters.expansions_saturated);
    println!("capped_saturated={}", counters.capped_saturated);
}

fn fail_bonus(message: &str, counters: &BonusCounters) -> Result<(), String> {
    println!("result=failed");
    println!("error={message}");
    print_bonus_counters(counters);
    Err(message.to_string())
}

fn command_bonus(args: &[String]) -> Result<(), String> {
    let empty = BonusCounters::default();
    let mut seed: Option<u32> = None;
    let mut width: Option<u16> = None;
    let mut height: Option<u16> = None;
    let mut budget: Option<u16> = None;
    let mut out: Option<String> = None;
    let mut attempts: Option<usize> = None;
    let mut search_cap: Option<usize> = None;
    let mut index = 0;
    while index < args.len() {
        let option = args[index].as_str();
        let Some(value) = args.get(index + 1) else {
            return fail_bonus(&format!("{option} requires a value"), &empty);
        };
        let duplicate = || format!("duplicate bonus option {option}");
        match option {
            "--seed" => {
                if seed.is_some() {
                    return fail_bonus(&duplicate(), &empty);
                }
                match value.parse::<u32>() {
                    Ok(parsed) => seed = Some(parsed),
                    Err(_) => {
                        return fail_bonus(&format!("invalid --seed value {value:?}"), &empty)
                    }
                }
            }
            "--width" => {
                if width.is_some() {
                    return fail_bonus(&duplicate(), &empty);
                }
                match value.parse::<u16>() {
                    Ok(parsed) => width = Some(parsed),
                    Err(_) => {
                        return fail_bonus(&format!("invalid --width value {value:?}"), &empty)
                    }
                }
            }
            "--height" => {
                if height.is_some() {
                    return fail_bonus(&duplicate(), &empty);
                }
                match value.parse::<u16>() {
                    Ok(parsed) => height = Some(parsed),
                    Err(_) => {
                        return fail_bonus(&format!("invalid --height value {value:?}"), &empty)
                    }
                }
            }
            "--budget" => {
                if budget.is_some() {
                    return fail_bonus(&duplicate(), &empty);
                }
                match value.parse::<u16>() {
                    Ok(parsed) => budget = Some(parsed),
                    Err(_) => {
                        return fail_bonus(&format!("invalid --budget value {value:?}"), &empty)
                    }
                }
            }
            "--out" => {
                if out.is_some() {
                    return fail_bonus(&duplicate(), &empty);
                }
                out = Some(value.clone());
            }
            "--attempts" => {
                if attempts.is_some() {
                    return fail_bonus(&duplicate(), &empty);
                }
                match value.parse::<usize>() {
                    Ok(parsed) => attempts = Some(parsed),
                    Err(_) => {
                        return fail_bonus(&format!("invalid --attempts value {value:?}"), &empty)
                    }
                }
            }
            "--search-cap" => {
                if search_cap.is_some() {
                    return fail_bonus(&duplicate(), &empty);
                }
                match value.parse::<usize>() {
                    Ok(parsed) => search_cap = Some(parsed),
                    Err(_) => {
                        return fail_bonus(&format!("invalid --search-cap value {value:?}"), &empty)
                    }
                }
            }
            other => {
                return fail_bonus(&format!("unknown bonus option {other:?}"), &empty);
            }
        }
        index += 2;
    }
    let Some(seed) = seed else {
        return fail_bonus("bonus requires --seed N", &empty);
    };
    let Some(width) = width else {
        return fail_bonus("bonus requires --width W", &empty);
    };
    let Some(height) = height else {
        return fail_bonus("bonus requires --height H", &empty);
    };
    let Some(budget) = budget else {
        return fail_bonus("bonus requires --budget B", &empty);
    };
    let Some(out) = out else {
        return fail_bonus("bonus requires --out DIR", &empty);
    };
    let options = BonusOptions {
        width,
        height,
        budget,
        seed,
        attempts: attempts.unwrap_or(DEFAULT_BONUS_ATTEMPTS),
        search_cap: search_cap.unwrap_or(DEFAULT_SEARCH_LIMIT),
    };
    if let Err(err) = options.validate() {
        return fail_bonus(&err.to_string(), &empty);
    }
    let report = match generate_bonus(&options) {
        Ok(report) => report,
        Err(err) => return fail_bonus(&err.to_string(), &empty),
    };
    let Some(candidate) = report.candidate.as_ref() else {
        return fail_bonus(
            "no proven candidate within the attempt limit",
            &report.counters,
        );
    };
    if candidate.proof.status.as_str() != "proven_win" {
        return fail_bonus(
            "refusing to publish a non-proven candidate",
            &report.counters,
        );
    }
    let file_name = format!("bonus-{}-{}.json", options.seed, candidate.attempt);
    let out_dir = std::path::PathBuf::from(&out);
    let target = out_dir.join(&file_name);
    if target.exists() {
        return fail_bonus(
            &format!("refusing to overwrite existing file {file_name}"),
            &report.counters,
        );
    }
    if let Err(err) = fs::create_dir_all(&out_dir) {
        return fail_bonus(
            &format!("failed to create output directory: {err}"),
            &report.counters,
        );
    }
    let json = candidate.to_json();
    use std::io::Write as _;
    let mut file = match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
    {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
            return fail_bonus(
                &format!("refusing to overwrite existing file {file_name}"),
                &report.counters,
            );
        }
        Err(err) => {
            return fail_bonus(
                &format!("failed to create {file_name}: {err}"),
                &report.counters,
            );
        }
    };
    if let Err(err) = file.write_all(json.as_bytes()) {
        drop(file);
        let _ = fs::remove_file(&target);
        return fail_bonus(
            &format!("failed to write {file_name}: {err}"),
            &report.counters,
        );
    }
    drop(file);

    let proof = &candidate.proof;
    println!("result=generated");
    println!("seed={}", candidate.seed);
    println!("attempt={}", candidate.attempt);
    println!("proof_status={}", proof.status.as_str());
    println!(
        "minimum_energy={}",
        proof.min.unwrap_or(candidate.analysis.minimum_energy)
    );
    println!(
        "spent={}",
        proof.spent.unwrap_or(candidate.analysis.route_spent)
    );
    println!("budget={}", proof.budget);
    println!("states={}", proof.states);
    println!("expansions={}", proof.expansions);
    println!("search_cap={}", proof.search_cap);
    print_bonus_counters(&report.counters);
    println!("file={file_name}");
    Ok(())
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(command) = args.first() else {
        return Err(
            "usage: puzzles <replay <fixture> [--trace] | parse < board.txt | solve [--limit N] < board.txt | analyze [--budget N] [--feature s|r|g] < board.txt | expert --seed N --count N --max-attempts N [--gems mixed|<subset of srga>] | super-expert --seed N --count N --max-attempts N | progression --seed N --max-attempts N | generate --seed N --out DIR [--max-attempts N] | chambers --out DIR [settings] | late --level N|--start-level N [--count N] --seed N [--size WxH] [--profile standard|strict|tight] [--gems <subset of srgatqw>] [--attempts N] [--proof-cap N] [--strategy-cap N] [--recovery-cap N] [--analysis-cap N] [--disabled-cap N] [--workers N] --out DIR | bonus --seed N --width W --height H --budget B --out DIR [--attempts N] [--search-cap N] | verify DIR>"
                .to_string(),
        );
    };
    match command.as_str() {
        "replay" => command_replay(&args[1..]),
        "parse" => command_parse(),
        "solve" => command_solve(&args[1..]),
        "analyze" => command_analyze(&args[1..]),
        command @ ("expert" | "super-expert") => command_expert(command, &args[1..]),
        "progression" => command_progression(&args[1..]),
        "chambers" => command_chambers(&args[1..]),
        "late" => command_late(&args[1..]),
        "bonus" => command_bonus(&args[1..]),
        "generate" => command_generate(&args[1..]),
        "verify" => command_verify(&args[1..]),
        other => Err(format!(
            "unknown command {other:?}; expected 'replay', 'parse', 'solve', 'analyze', 'expert', 'super-expert', 'progression', 'generate', 'chambers', 'late', 'bonus' or 'verify'"
        )),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

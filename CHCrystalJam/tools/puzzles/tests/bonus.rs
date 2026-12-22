use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use coreward_puzzles::{
    evaluate_bonus_board, evaluate_bonus_rows, generate_bonus, replay_route,
    solve_board_with_limit, Board, BonusCounters, BonusOptions, ProofStatus, SolveStatus,
    BONUS_RECIPE, BONUS_RECIPE_VERSION, DEFAULT_SEARCH_LIMIT,
};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_puzzles")
}

fn artifact_dir(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target/test-artifacts")
        .join(name);
    let _ = fs::remove_dir_all(&path);
    path
}

fn options(seed: u32, width: u16, height: u16, budget: u16) -> BonusOptions {
    BonusOptions {
        width,
        height,
        budget,
        seed,
        attempts: 4,
        search_cap: DEFAULT_SEARCH_LIMIT,
    }
}

fn run_bonus(args: &[&str]) -> Output {
    Command::new(bin())
        .arg("bonus")
        .args(args)
        .output()
        .expect("run puzzles bonus")
}

fn dir_files(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

// Tiny manual JSON parser for the data-only candidate format (no serde).
#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(u64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> &Json {
        let Json::Obj(entries) = self else {
            panic!("expected object while reading {key}");
        };
        entries
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
            .unwrap_or_else(|| panic!("missing JSON key {key}"))
    }

    fn as_str(&self) -> &str {
        match self {
            Json::Str(value) => value,
            other => panic!("expected string, got {other:?}"),
        }
    }

    fn as_u64(&self) -> u64 {
        match self {
            Json::Num(value) => *value,
            other => panic!("expected number, got {other:?}"),
        }
    }

    fn as_bool(&self) -> bool {
        match self {
            Json::Bool(value) => *value,
            other => panic!("expected bool, got {other:?}"),
        }
    }

    fn as_arr(&self) -> &[Json] {
        match self {
            Json::Arr(values) => values,
            other => panic!("expected array, got {other:?}"),
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\n' | b'\r' | b'\t')
        {
            self.pos += 1;
        }
    }

    fn expect(&mut self, byte: u8) {
        assert_eq!(
            self.bytes.get(self.pos).copied(),
            Some(byte),
            "unexpected JSON at byte {}",
            self.pos
        );
        self.pos += 1;
    }

    fn string(&mut self) -> String {
        self.expect(b'"');
        let mut out = String::new();
        loop {
            let byte = *self.bytes.get(self.pos).expect("unterminated JSON string");
            self.pos += 1;
            match byte {
                b'"' => return out,
                b'\\' => {
                    let escape = *self.bytes.get(self.pos).expect("bad escape");
                    self.pos += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                                .expect("utf8");
                            let code = u32::from_str_radix(hex, 16).expect("hex");
                            self.pos += 4;
                            out.push(char::from_u32(code).expect("unicode scalar"));
                        }
                        other => panic!("unknown escape {}", other as char),
                    }
                }
                b if b < 0x20 => panic!("raw control byte in JSON string"),
                b => out.push(b as char),
            }
        }
    }

    fn value(&mut self) -> Json {
        self.ws();
        match self.bytes.get(self.pos).copied() {
            Some(b'"') => Json::Str(self.string()),
            Some(b'{') => {
                self.pos += 1;
                let mut entries = Vec::new();
                self.ws();
                if self.bytes.get(self.pos).copied() == Some(b'}') {
                    self.pos += 1;
                    return Json::Obj(entries);
                }
                loop {
                    self.ws();
                    let key = self.string();
                    self.ws();
                    self.expect(b':');
                    let value = self.value();
                    entries.push((key, value));
                    self.ws();
                    match self.bytes.get(self.pos).copied() {
                        Some(b',') => self.pos += 1,
                        Some(b'}') => {
                            self.pos += 1;
                            return Json::Obj(entries);
                        }
                        other => panic!("unexpected object token {other:?}"),
                    }
                }
            }
            Some(b'[') => {
                self.pos += 1;
                let mut values = Vec::new();
                self.ws();
                if self.bytes.get(self.pos).copied() == Some(b']') {
                    self.pos += 1;
                    return Json::Arr(values);
                }
                loop {
                    values.push(self.value());
                    self.ws();
                    match self.bytes.get(self.pos).copied() {
                        Some(b',') => self.pos += 1,
                        Some(b']') => {
                            self.pos += 1;
                            return Json::Arr(values);
                        }
                        other => panic!("unexpected array token {other:?}"),
                    }
                }
            }
            Some(b't') => {
                assert_eq!(&self.bytes[self.pos..self.pos + 4], b"true");
                self.pos += 4;
                Json::Bool(true)
            }
            Some(b'f') => {
                assert_eq!(&self.bytes[self.pos..self.pos + 5], b"false");
                self.pos += 5;
                Json::Bool(false)
            }
            Some(b'n') => {
                assert_eq!(&self.bytes[self.pos..self.pos + 4], b"null");
                self.pos += 4;
                Json::Null
            }
            Some(b) if b.is_ascii_digit() => {
                let start = self.pos;
                while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                    self.pos += 1;
                }
                let text = std::str::from_utf8(&self.bytes[start..self.pos]).unwrap();
                Json::Num(text.parse().unwrap())
            }
            other => panic!("unexpected JSON token {other:?} at {}", self.pos),
        }
    }
}

fn parse_json(text: &str) -> Json {
    let mut parser = JsonParser {
        bytes: text.as_bytes(),
        pos: 0,
    };
    let value = parser.value();
    parser.ws();
    assert_eq!(parser.pos, parser.bytes.len(), "trailing JSON bytes");
    value
}

fn rows_from_json(json: &Json) -> Vec<String> {
    json.get("rows")
        .as_arr()
        .iter()
        .map(|row| row.as_str().to_string())
        .collect()
}

fn assert_candidate_json(
    json: &Json,
    seed: u32,
    attempt: u32,
    width: u16,
    height: u16,
    budget: u16,
) {
    assert!(!json.get("name").as_str().trim().is_empty());
    let rows = json.get("rows").as_arr();
    assert_eq!(rows.len(), height as usize);
    for row in rows {
        assert_eq!(row.as_str().len(), width as usize);
    }
    let route = json.get("route").as_str();
    assert!(!route.is_empty());
    assert!(route.chars().all(|ch| "UDLR".contains(ch)));
    assert_eq!(json.get("limit").as_u64(), budget as u64);
    assert!(json.get("conductive").as_bool());
    assert_eq!(json.get("seed").as_u64(), seed as u64);
    assert_eq!(json.get("attempt").as_u64(), attempt as u64);

    let provenance = json.get("provenance");
    assert_eq!(provenance.get("generator").as_str(), BONUS_RECIPE);
    assert_eq!(
        provenance.get("recipe_version").as_u64(),
        BONUS_RECIPE_VERSION as u64
    );
    assert_eq!(provenance.get("solver_version").as_u64(), 3);
    assert_eq!(provenance.get("rules_version").as_u64(), 1);
    assert_eq!(provenance.get("width").as_u64(), width as u64);
    assert_eq!(provenance.get("height").as_u64(), height as u64);
    assert_eq!(provenance.get("budget").as_u64(), budget as u64);

    let analysis = json.get("analysis");
    assert_eq!(analysis.get("minimum_energy").as_u64(), budget as u64);
    assert_eq!(analysis.get("route_spent").as_u64(), budget as u64);
    assert!(analysis.get("paid_cuts").as_u64() >= 1);
    assert!(analysis.get("changed_cells").as_u64() >= 1);
    let states = analysis.get("search_states").as_u64();
    let expansions = analysis.get("search_expansions").as_u64();
    assert!(analysis.get("free_steps").as_u64() <= (width as u64 + height as u64) * 2);
    assert!(states >= 1 && expansions >= 1);

    let proof = json.get("proof");
    assert_eq!(proof.get("status").as_str(), "proven_win");
    assert_eq!(proof.get("min").as_u64(), budget as u64);
    assert_eq!(proof.get("spent").as_u64(), budget as u64);
    assert_eq!(proof.get("budget").as_u64(), budget as u64);
    assert_eq!(proof.get("states").as_u64(), states);
    assert_eq!(proof.get("expansions").as_u64(), expansions);
    assert!(proof.get("search_cap").as_u64() >= 1);
    assert!(!proof.get("capped").as_bool());
}

#[test]
fn bonus_determinism_seed_and_attempt_evidence() {
    let options = options(42, 30, 30, 12);
    let first = generate_bonus(&options).unwrap();
    let second = generate_bonus(&options).unwrap();
    let candidate = first.candidate.as_ref().expect("seed 42 proven");
    assert_eq!(first, second);
    assert_eq!(candidate.attempt, 1);
    assert_eq!(first.counters.attempts_used, 1);
    assert_eq!(first.counters.rejected_no_win, 0);
    assert_eq!(first.counters.rejected_resource_exhausted, 0);
    assert_eq!(first.counters.rejected_malformed, 0);
    let json = candidate.to_json();
    assert_eq!(json, candidate.to_json());
    let parsed = parse_json(&json);
    assert_candidate_json(&parsed, 42, 1, 30, 30, 12);

    let other = generate_bonus(&options_with_seed(43)).unwrap();
    let other_candidate = other.candidate.as_ref().expect("seed 43 proven");
    assert_ne!(json, other_candidate.to_json());

    let dir_a = artifact_dir("bonus-cli-determinism-a");
    let dir_b = artifact_dir("bonus-cli-determinism-b");
    let run = |dir: &Path| {
        let output = run_bonus(&[
            "--seed",
            "42",
            "--width",
            "30",
            "--height",
            "30",
            "--budget",
            "12",
            "--attempts",
            "4",
            "--out",
            dir.to_str().unwrap(),
        ]);
        assert!(
            output.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("result=generated"), "{stdout}");
        assert!(stdout.contains("attempt=1"), "{stdout}");
        assert!(stdout.contains("proof_status=proven_win"), "{stdout}");
        fs::read(dir.join("bonus-42-1.json")).unwrap()
    };
    let bytes_a = run(&dir_a);
    let bytes_b = run(&dir_b);
    assert_eq!(bytes_a, bytes_b);
    assert_eq!(bytes_a, json.as_bytes());
    assert_eq!(dir_files(&dir_a), vec!["bonus-42-1.json".to_string()]);
}

fn options_with_seed(seed: u32) -> BonusOptions {
    options(seed, 30, 30, 12)
}

#[test]
fn bonus_large_square_and_elongated_replay_and_cli_solve() {
    for (name, width, height) in [("square", 30u16, 30u16), ("elongated", 90u16, 10u16)] {
        let options = options(42, width, height, 12);
        let report = generate_bonus(&options).unwrap();
        let candidate = report.candidate.as_ref().expect("proven candidate");
        assert_eq!(candidate.proof.status, ProofStatus::ProvenWin, "{name}");
        assert!(!candidate.proof.capped);
        assert_eq!(candidate.proof.min, Some(12));
        assert_eq!(candidate.proof.spent, Some(12));
        assert_eq!(candidate.proof.budget, 12);
        assert_eq!(candidate.rows.len(), height as usize);
        assert!(candidate.rows.iter().all(|row| row.len() == width as usize));
        assert!(usize::from(width) * usize::from(height) <= 900);

        let board = Board::parse(&candidate.rows.join("\n")).unwrap();
        assert_eq!((board.width, board.height), (width, height));
        let replay = replay_route(&board, 12, &candidate.route, false).unwrap();
        assert!(replay.won, "{name} route wins");
        assert_eq!(replay.spent, 12, "{name} route spends budget");
        assert_eq!(candidate.analysis.route_spent, 12);
        assert_eq!(candidate.analysis.minimum_energy, 12);
        assert_eq!(candidate.analysis.paid_cuts, replay.paid_cuts);
        assert_eq!(candidate.analysis.free_steps, replay.free_steps);
        assert_eq!(candidate.analysis.changed_cells, replay.changed.popcount());

        let solve = solve_board_with_limit(&board, DEFAULT_SEARCH_LIMIT);
        match solve.status {
            SolveStatus::Solved { min_energy, route } => {
                assert_eq!(min_energy, 12, "{name} solver minimum matches budget");
                let solved_replay = replay_route(&board, min_energy, &route, false).unwrap();
                assert!(solved_replay.won);
                assert_eq!(solved_replay.spent, min_energy);
            }
            other => panic!("{name} expected solved, got {other:?}"),
        }

        let json_text = candidate.to_json();
        let parsed = parse_json(&json_text);
        assert_candidate_json(&parsed, 42, 1, width, height, 12);
        assert_eq!(rows_from_json(&parsed), candidate.rows);

        let dir = artifact_dir(&format!("bonus-cli-large-{name}"));
        let output = run_bonus(&[
            "--seed",
            "42",
            "--width",
            &width.to_string(),
            "--height",
            &height.to_string(),
            "--budget",
            "12",
            "--attempts",
            "4",
            "--out",
            dir.to_str().unwrap(),
        ]);
        assert!(
            output.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("result=generated"), "{stdout}");
        assert!(stdout.contains("minimum_energy=12"), "{stdout}");
        assert!(stdout.contains("spent=12"), "{stdout}");
        assert!(stdout.contains("budget=12"), "{stdout}");
        assert!(stdout.contains("proof_status=proven_win"), "{stdout}");
        let file = fs::read_to_string(dir.join("bonus-42-1.json")).unwrap();
        assert_eq!(file, json_text);
        let file_json = parse_json(&file);
        let rows = rows_from_json(&file_json);
        let cli_board = Board::parse(&rows.join("\n")).unwrap();

        let mut child = Command::new(bin())
            .args(["solve", "--limit", "60000"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn puzzles solve");
        child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(format!("{}\n", rows.join("\n")).as_bytes())
            .unwrap();
        let solved = child.wait_with_output().unwrap();
        assert!(solved.status.success());
        let solved_stdout = String::from_utf8_lossy(&solved.stdout);
        assert!(solved_stdout.contains("result=solved"), "{solved_stdout}");
        assert!(
            solved_stdout.contains("minimum_energy=12"),
            "{solved_stdout}"
        );
        assert_eq!(cli_board.width, width);
        assert_eq!(cli_board.height, height);
    }
}

#[test]
fn bonus_invalid_options_rejected_cleanly() {
    let base = BonusOptions {
        width: 30,
        height: 30,
        budget: 12,
        seed: 42,
        attempts: 4,
        search_cap: DEFAULT_SEARCH_LIMIT,
    };
    let invalid = [
        BonusOptions {
            width: 0,
            ..base.clone()
        },
        BonusOptions {
            height: 0,
            ..base.clone()
        },
        BonusOptions {
            width: 256,
            ..base.clone()
        },
        BonusOptions {
            height: 256,
            ..base.clone()
        },
        BonusOptions {
            width: 30,
            height: 31,
            ..base.clone()
        },
        BonusOptions {
            budget: 0,
            ..base.clone()
        },
        BonusOptions {
            budget: 255,
            ..base.clone()
        },
        BonusOptions {
            attempts: 0,
            ..base.clone()
        },
        BonusOptions {
            search_cap: 0,
            ..base.clone()
        },
    ];
    for options in &invalid {
        assert!(options.validate().is_err(), "{options:?}");
        assert!(generate_bonus(options).is_err(), "{options:?}");
    }

    let cases: Vec<(&str, Vec<&str>)> = vec![
        ("width-zero", vec!["--width", "0"]),
        ("height-zero", vec!["--height", "0"]),
        ("width-large", vec!["--width", "256"]),
        ("height-large", vec!["--height", "256"]),
        ("area", vec!["--width", "30", "--height", "31"]),
        ("budget-zero", vec!["--budget", "0"]),
        ("budget-255", vec!["--budget", "255"]),
        ("attempts-zero", vec!["--attempts", "0"]),
        ("search-cap-zero", vec!["--search-cap", "0"]),
        ("width-parse", vec!["--width", "abc"]),
    ];
    for (name, overrides) in cases {
        let dir = artifact_dir(&format!("bonus-invalid-{name}"));
        let mut args = vec![
            "--seed", "42", "--width", "30", "--height", "30", "--budget", "12",
        ];
        // Later duplicate options are rejected; build the invalid invocation by
        // replacing matching keys with the override value.
        let mut replaced = Vec::new();
        let mut i = 0;
        while i < overrides.len() {
            let key = overrides[i];
            let value = overrides[i + 1];
            let mut found = false;
            let mut j = 0;
            while j < args.len() {
                if args[j] == key {
                    args[j + 1] = value;
                    found = true;
                }
                j += 2;
            }
            if !found {
                replaced.push(key);
                replaced.push(value);
            }
            i += 2;
        }
        args.extend(replaced);
        args.extend(["--out", dir.to_str().unwrap()]);
        let output = run_bonus(&args);
        assert!(!output.status.success(), "case {name} must fail");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("result=failed"),
            "case {name} stdout: {stdout}"
        );
        assert!(
            dir_files(&dir).is_empty(),
            "case {name} wrote {:?}",
            dir_files(&dir)
        );
    }
}

#[test]
fn bonus_capped_search_and_preservation_failures_write_nothing() {
    let dir = artifact_dir("bonus-cli-search-cap-one");
    let output = run_bonus(&[
        "--seed",
        "42",
        "--width",
        "30",
        "--height",
        "30",
        "--budget",
        "12",
        "--attempts",
        "2",
        "--search-cap",
        "1",
        "--out",
        dir.to_str().unwrap(),
    ]);
    assert!(!output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("result=failed"), "{stdout}");
    assert!(stdout.contains("rejected_resource_exhausted=2"), "{stdout}");
    assert!(stdout.contains("capped_searches=2"), "{stdout}");
    assert!(dir_files(&dir).is_empty());
    assert!(!dir.exists());

    let mut capped_options = options(42, 30, 30, 12);
    capped_options.search_cap = 1;
    capped_options.attempts = 3;
    let report = generate_bonus(&capped_options).unwrap();
    assert!(report.candidate.is_none());
    assert_eq!(report.attempts.len(), 3);
    for attempt in &report.attempts {
        assert_eq!(attempt.proof.status, ProofStatus::ResourceExhausted);
        assert!(attempt.proof.capped);
        assert!(attempt.candidate.is_none());
    }
    assert_eq!(report.counters.attempts_used, 3);
    assert_eq!(report.counters.rejected_resource_exhausted, 3);
    assert_eq!(report.counters.capped_searches, 3);
    assert_eq!(report.counters.rejected_no_win, 0);
    assert_eq!(report.counters.rejected_malformed, 0);

    // A board too small to fit the budget rejects every attempt cleanly.
    let too_small = BonusOptions {
        width: 2,
        height: 2,
        budget: 12,
        seed: 42,
        attempts: 3,
        search_cap: DEFAULT_SEARCH_LIMIT,
    };
    let small_dir = artifact_dir("bonus-cli-too-small");
    let output = run_bonus(&[
        "--seed",
        "42",
        "--width",
        "2",
        "--height",
        "2",
        "--budget",
        "12",
        "--attempts",
        "3",
        "--out",
        small_dir.to_str().unwrap(),
    ]);
    assert!(!output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("result=failed"), "{stdout}");
    assert!(stdout.contains("rejected_no_win=3"), "{stdout}");
    assert!(dir_files(&small_dir).is_empty());
    let report = generate_bonus(&too_small).unwrap();
    assert!(report.candidate.is_none());
    assert_eq!(report.counters.rejected_no_win, 3);

    // Refused overwrite leaves the existing published file byte-identical.
    let pub_dir = artifact_dir("bonus-cli-preserve-overwrite");
    fs::create_dir_all(&pub_dir).unwrap();
    let sentinel_path = pub_dir.join("bonus-42-1.json");
    let sentinel = b"existing published candidate bytes\n";
    fs::write(&sentinel_path, sentinel).unwrap();
    let output = run_bonus(&[
        "--seed",
        "42",
        "--width",
        "30",
        "--height",
        "30",
        "--budget",
        "12",
        "--out",
        pub_dir.to_str().unwrap(),
    ]);
    assert!(!output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("result=failed"), "{stdout}");
    assert!(stdout.contains("refusing to overwrite"), "{stdout}");
    assert_eq!(fs::read(&sentinel_path).unwrap(), sentinel);
    assert_eq!(dir_files(&pub_dir), vec!["bonus-42-1.json".to_string()]);

    // Failed generation also leaves an existing target untouched and adds no files.
    let fail_dir = artifact_dir("bonus-cli-preserve-failed");
    fs::create_dir_all(&fail_dir).unwrap();
    let sentinel_path = fail_dir.join("bonus-42-1.json");
    fs::write(&sentinel_path, sentinel).unwrap();
    let output = run_bonus(&[
        "--seed",
        "42",
        "--width",
        "30",
        "--height",
        "30",
        "--budget",
        "12",
        "--attempts",
        "2",
        "--search-cap",
        "1",
        "--out",
        fail_dir.to_str().unwrap(),
    ]);
    assert!(!output.status.success());
    assert_eq!(fs::read(&sentinel_path).unwrap(), sentinel);
    assert_eq!(dir_files(&fail_dir), vec!["bonus-42-1.json".to_string()]);
}

#[test]
fn bonus_explicit_proof_statuses() {
    assert_eq!(ProofStatus::ProvenWin.as_str(), "proven_win");
    assert_eq!(
        ProofStatus::NoWinWithinBudget.as_str(),
        "no_win_within_budget"
    );
    assert_eq!(
        ProofStatus::ResourceExhausted.as_str(),
        "resource_exhausted"
    );
    assert_eq!(ProofStatus::Malformed.as_str(), "malformed");

    // Malformed rows and malformed options.
    let malformed = evaluate_bonus_rows(&["@ds".to_string()], 4, 100);
    assert_eq!(malformed.status, ProofStatus::Malformed);
    assert!(!malformed.capped);
    let empty = evaluate_bonus_rows(&[], 4, 100);
    assert_eq!(empty.status, ProofStatus::Malformed);
    let valid = Board::parse("@s>").unwrap();
    let bad_budget = evaluate_bonus_board(&valid, 0, 100);
    assert_eq!(bad_budget.status, ProofStatus::Malformed);
    let bad_cap = evaluate_bonus_board(&valid, 1, 0);
    assert_eq!(bad_cap.status, ProofStatus::Malformed);

    // Over-budget board: basalt 3 + sapphire 1 needs 4, budget 2 cannot win.
    let over_budget = evaluate_bonus_rows(&["@+s>".to_string()], 2, 1000);
    assert_eq!(over_budget.status, ProofStatus::NoWinWithinBudget);
    assert_eq!(over_budget.min, Some(4));
    assert!(!over_budget.capped);
    // Unreachable crystal behind bedrock also proves no win within budget.
    let unreachable = evaluate_bonus_rows(&["@#s>".to_string()], 4, 1000);
    assert_eq!(unreachable.status, ProofStatus::NoWinWithinBudget);

    // Any non-trivial board with cap 1 exhausts the bounded search.
    let capped = evaluate_bonus_rows(&["@ds>".to_string()], 3, 1);
    assert_eq!(capped.status, ProofStatus::ResourceExhausted);
    assert!(capped.capped);
    assert_eq!(capped.search_cap, 1);
    assert_eq!(capped.states, 1);

    // Exact tight win proof.
    let proven = evaluate_bonus_rows(&["@s>".to_string()], 1, 100);
    assert_eq!(proven.status, ProofStatus::ProvenWin);
    assert_eq!(proven.min, Some(1));
    assert_eq!(proven.spent, Some(1));
    assert_eq!(proven.budget, 1);
    assert!(!proven.capped);
    assert!(proven.states >= 1);
    assert!(proven.expansions >= 1);
}

#[test]
fn bonus_counters_saturate_instead_of_wrapping() {
    let mut counters = BonusCounters::default();
    counters.add_attempts(2);
    counters.add_states(5);
    counters.add_expansions(7);
    counters.add_rejection(ProofStatus::NoWinWithinBudget);
    assert_eq!(counters.attempts_used, 2);
    assert_eq!(counters.total_states, 5);
    assert_eq!(counters.total_expansions, 7);
    assert_eq!(counters.rejected_no_win, 1);
    assert!(!counters.attempts_saturated);

    counters.attempts_used = usize::MAX;
    counters.add_attempt();
    assert_eq!(counters.attempts_used, usize::MAX);
    assert!(counters.attempts_saturated);

    counters.total_states = usize::MAX;
    counters.add_states(1);
    assert_eq!(counters.total_states, usize::MAX);
    assert!(counters.states_saturated);

    counters.total_expansions = usize::MAX;
    counters.add_expansions(9);
    assert_eq!(counters.total_expansions, usize::MAX);
    assert!(counters.expansions_saturated);

    counters.capped_searches = usize::MAX;
    counters.add_capped_search();
    assert_eq!(counters.capped_searches, usize::MAX);
    assert!(counters.capped_saturated);

    counters.rejected_resource_exhausted = usize::MAX;
    counters.add_rejection(ProofStatus::ResourceExhausted);
    assert_eq!(counters.rejected_resource_exhausted, usize::MAX);
    assert!(counters.rejections_saturated);
    assert_eq!(counters.rejected_no_win, 1);
}

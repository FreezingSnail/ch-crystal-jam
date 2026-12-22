//! Permanent late-game publish/verify CLI tests: deterministic serial and
//! parallel artifacts, independent verification, tamper rejection, staging
//! preservation and backward compatibility with legacy v1/v2 verification.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use coreward_puzzles::scaling::{
    build as build_chambers, Artifacts as ChambersArtifacts, Recipe as ChambersRecipe,
};
use coreward_puzzles::{
    build_late_artifacts, build_review_pack, campaign_slots, decode_extended_pack, emit_cpp_array,
    fnv1a64, publish_late_artifacts, read_late_artifacts, verify_late_artifacts, write_review_pack,
    LateProfile, LateRecipe, SelectionOptions, LATE_HEADER_ARRAY_NAME, LATE_HEADER_FILE,
    LATE_MANIFEST_FILE, LATE_PACK_FILE, LATE_REVIEW_FILE, LATE_SOLUTIONS_FILE,
};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_puzzles")
}

fn fresh_dir(name: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("test-artifacts");
    fs::create_dir_all(&root).expect("create test-artifacts");
    let id = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = root.join(format!("late-cli-{}-{id}-{name}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("clean stale test directory");
    }
    dir
}

fn run(args: &[&str]) -> (bool, String, String) {
    let output = Command::new(bin())
        .args(args)
        .output()
        .expect("run puzzles");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn copy_files(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).unwrap();
    for name in [
        LATE_PACK_FILE,
        LATE_HEADER_FILE,
        LATE_MANIFEST_FILE,
        LATE_SOLUTIONS_FILE,
        LATE_REVIEW_FILE,
    ] {
        fs::copy(src.join(name), dst.join(name)).unwrap();
    }
}

fn replace_once(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "expected substring {from:?}");
    text.replacen(from, to, 1)
}

fn late_args_mixed(out: &str, workers: &str) -> Vec<String> {
    vec![
        "late".into(),
        "--start-level".into(),
        "49".into(),
        "--count".into(),
        "4".into(),
        "--seed".into(),
        "2026".into(),
        "--size".into(),
        "12x10".into(),
        "--profile".into(),
        "standard".into(),
        "--attempts".into(),
        "4".into(),
        "--workers".into(),
        workers.into(),
        "--out".into(),
        out.into(),
    ]
}

#[test]
fn cli_mixed_late_pack_round_trip_and_worker_parity() {
    let w1 = fresh_dir("mixed-w1");
    let w3 = fresh_dir("mixed-w3");
    let repeat = fresh_dir("mixed-repeat");
    for (dir, workers) in [(&w1, "1"), (&w3, "3"), (&repeat, "1")] {
        let args = late_args_mixed(dir.to_str().unwrap(), workers);
        let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let (ok, stdout, stderr) = run(&arg_refs);
        assert!(ok, "late generation failed: {stdout}\n{stderr}");
        assert!(stdout.contains("result=generated"), "{stdout}");
        assert!(stdout.contains("slots=4"), "{stdout}");
        let verify = run(&["verify", dir.to_str().unwrap()]);
        assert!(verify.0, "verify failed: {}\n{}", verify.1, verify.2);
        assert!(verify.1.contains("result=verified"), "{}", verify.1);
        assert!(verify.1.contains("slot_count=4"), "{}", verify.1);
    }

    let files = [
        LATE_PACK_FILE,
        LATE_HEADER_FILE,
        LATE_MANIFEST_FILE,
        LATE_SOLUTIONS_FILE,
        LATE_REVIEW_FILE,
    ];
    for name in files {
        let a = fs::read(w1.join(name)).unwrap();
        let b = fs::read(w3.join(name)).unwrap();
        let c = fs::read(repeat.join(name)).unwrap();
        assert_eq!(a, b, "workers 1 vs 3 differ for {name}");
        assert_eq!(a, c, "repeated serial run differs for {name}");
    }

    let binary = fs::read(w1.join(LATE_PACK_FILE)).unwrap();
    let records = decode_extended_pack(&binary, 4).expect("decode extended v2 pack");
    assert_eq!(records.len(), 4);
    for record in &records {
        assert_eq!((record.width, record.height), (12, 10));
        assert!(record.budget >= 1);
    }
    let manifest = fs::read_to_string(w1.join(LATE_MANIFEST_FILE)).unwrap();
    assert!(manifest.contains("manifest_version=3\n"));
    assert!(manifest.contains("recipe=late-selection\n"));
    assert!(manifest.contains("pack_version=2\n"));
    assert!(manifest.contains("slot_count=4\n"));
    assert!(manifest.contains("--start-level 49 --count 4"));
    assert!(manifest.contains("--size 12x10"));
    assert!(!manifest.contains("--workers"), "workers must be excluded");
    for level in [49, 50, 51, 52] {
        assert!(manifest.contains(&format!("level={level}\n")), "{level}");
    }
    assert!(manifest.contains("chain_present=false\n"), "Expert slot 49");
    assert!(manifest.contains("chain_present=true\n"), "Topaz slots");
    assert!(manifest.contains("primary_route="));
    assert!(manifest.contains("alternative_route_0="));
    assert!(manifest.contains("recovery_examples_count="));

    let header = fs::read_to_string(w1.join(LATE_HEADER_FILE)).unwrap();
    assert_eq!(header, emit_cpp_array(LATE_HEADER_ARRAY_NAME, &binary));
    assert!(!header.contains("route="));
    assert!(!header.contains("RRR"));
    assert!(!header.contains("recovery"));

    let solutions = fs::read_to_string(w1.join(LATE_SOLUTIONS_FILE)).unwrap();
    assert!(solutions.starts_with("{\n  \"format\": \"coreward-late-solutions\","));
    assert!(solutions.ends_with("}\n"));
    let review = fs::read_to_string(w1.join(LATE_REVIEW_FILE)).unwrap();
    assert!(review.starts_with("{\n  \"format\": \"coreward-late-candidates\","));
    assert!(review.contains("\"version\": 1,"));
    assert!(review.ends_with("}\n"));

    // Stable identity: lookup by campaign level + board digest survives order.
    let mut seen_ids = std::collections::HashSet::new();
    for block in manifest.split("slot=").skip(1) {
        let level = block
            .lines()
            .find_map(|line| line.strip_prefix("level="))
            .unwrap();
        let digest = block
            .lines()
            .find_map(|line| line.strip_prefix("digest="))
            .unwrap();
        let id = format!("late-{level}-{digest}");
        assert!(seen_ids.insert(id.clone()), "duplicate id {id}");
        assert!(
            solutions.contains(&format!("\"id\": \"{id}\"")),
            "solutions {id}"
        );
        assert!(review.contains(&format!("\"id\": \"{id}\"")), "review {id}");
        assert!(review.contains(&format!("\"digest\": \"{digest}\"")));
    }
    assert_eq!(seen_ids.len(), 4);
    assert!(solutions.contains("\"campaign_level\": 50,"));
    assert!(review.contains("\"campaign_level\": 50,"));

    // Explicit solutions edits and stale IDs are detected by verify DIR.
    let edit_dir = fresh_dir("mixed-edited-solutions");
    copy_files(&w1, &edit_dir);
    let path = edit_dir.join(LATE_SOLUTIONS_FILE);
    let mut edited = fs::read_to_string(&path).unwrap();
    edited = replace_once(&edited, "\"id\": \"late-49-", "\"id\": \"late-48-");
    fs::write(&path, edited).unwrap();
    let checked = run(&["verify", edit_dir.to_str().unwrap()]);
    assert!(!checked.0, "stale ID must be rejected: {}", checked.1);
    assert!(checked.1.contains("result=invalid"), "{}", checked.1);

    let missing_dir = fresh_dir("mixed-missing-solutions");
    copy_files(&w1, &missing_dir);
    fs::remove_file(missing_dir.join(LATE_SOLUTIONS_FILE)).unwrap();
    let checked = run(&["verify", missing_dir.to_str().unwrap()]);
    assert!(!checked.0, "missing solutions must be rejected");
    assert!(checked.1.contains("result=invalid"), "{}", checked.1);

    for dir in [w1, w3, repeat, edit_dir, missing_dir] {
        let _ = fs::remove_dir_all(dir);
    }
}

#[test]
fn cli_thirty_by_thirty_master_round_trip_and_default_ceiling() {
    let dir = fresh_dir("master-30");
    let (ok, stdout, stderr) = run(&[
        "late",
        "--level",
        "80",
        "--seed",
        "2026",
        "--size",
        "30x30",
        "--profile",
        "standard",
        "--attempts",
        "1",
        "--workers",
        "2",
        "--out",
        dir.to_str().unwrap(),
    ]);
    assert!(ok, "master generation failed: {stdout}\n{stderr}");
    let verified = run(&["verify", dir.to_str().unwrap()]);
    assert!(verified.0, "{}", verified.2);
    let binary = fs::read(dir.join(LATE_PACK_FILE)).unwrap();
    let records = decode_extended_pack(&binary, 1).unwrap();
    assert_eq!((records[0].width, records[0].height), (30, 30));
    let manifest = fs::read_to_string(dir.join(LATE_MANIFEST_FILE)).unwrap();
    assert!(manifest.contains("level=80\n"));
    assert!(manifest.contains("difficulty=Master\n"));
    assert!(manifest.contains("chain_present=true\n"));
    let review = fs::read_to_string(dir.join(LATE_REVIEW_FILE)).unwrap();
    assert!(review.contains("\"id\": \"late-80-"));
    let _ = fs::remove_dir_all(&dir);

    // Omitted --size defaults to each band's ceiling (43-49 18x16, 50+ 24x20).
    let range = fresh_dir("default-ceilings");
    let (ok, stdout, stderr) = run(&[
        "late",
        "--start-level",
        "49",
        "--count",
        "2",
        "--seed",
        "2026",
        "--attempts",
        "2",
        "--out",
        range.to_str().unwrap(),
    ]);
    assert!(ok, "default ceiling range failed: {stdout}\n{stderr}");
    let binary = fs::read(range.join(LATE_PACK_FILE)).unwrap();
    let records = decode_extended_pack(&binary, 2).unwrap();
    assert_eq!((records[0].width, records[0].height), (18, 16));
    assert_eq!((records[1].width, records[1].height), (24, 20));
    let manifest = fs::read_to_string(range.join(LATE_MANIFEST_FILE)).unwrap();
    assert!(manifest.contains("--size auto"));
    assert!(run(&["verify", range.to_str().unwrap()]).0);
    let _ = fs::remove_dir_all(&range);
}

#[test]
fn cli_rejects_invalid_levels_profiles_sizes_and_caps_without_writing() {
    let cases: Vec<Vec<&str>> = vec![
        vec!["--level", "42", "--seed", "1"],
        vec!["--level", "0", "--seed", "1"],
        vec!["--level", "255", "--seed", "1"],
        vec!["--seed", "1"],
        vec!["--level", "43", "--start-level", "43", "--seed", "1"],
        vec!["--start-level", "50", "--count", "0", "--seed", "1"],
        vec!["--start-level", "254", "--count", "2", "--seed", "1"],
        vec!["--level", "50", "--profile", "tight", "--seed", "1"],
        vec![
            "--start-level",
            "49",
            "--count",
            "4",
            "--size",
            "24x20",
            "--seed",
            "1",
        ],
        vec!["--level", "43", "--profile", "bogus", "--seed", "1"],
        vec!["--level", "43", "--gems", "t", "--seed", "1"],
        vec!["--level", "50", "--gems", "srga", "--seed", "1"],
        vec!["--level", "43", "--gems", "ss", "--seed", "1"],
        vec!["--level", "43", "--attempts", "0", "--seed", "1"],
        vec!["--level", "43", "--proof-cap", "0", "--seed", "1"],
        vec!["--level", "43", "--strategy-cap", "0", "--seed", "1"],
        vec!["--level", "43", "--workers", "17", "--seed", "1"],
        vec![
            "--level", "43", "--size", "10x8", "--width", "11", "--height", "8", "--seed", "1",
        ],
    ];
    for (index, case) in cases.iter().enumerate() {
        let dir = fresh_dir(&format!("invalid-{index}"));
        let mut args = vec!["late"];
        args.extend(case.iter().copied());
        let out = dir.to_str().unwrap();
        args.extend(["--out", out]);
        let (ok, stdout, stderr) = run(&args);
        assert!(!ok, "case {case:?} unexpectedly succeeded: {stdout}");
        assert!(!dir.exists(), "case {case:?} wrote output");
        assert!(
            !stderr.is_empty() || stdout.contains("result=failed"),
            "case {case:?} produced no diagnostic"
        );
    }
    // --out itself is required.
    let missing_out = run(&["late", "--level", "43", "--seed", "1"]);
    assert!(!missing_out.0);
    assert!(missing_out.2.contains("--out"));
}

#[test]
fn late_tamper_matrix_rejects_corruption_versions_and_forged_evidence() {
    let args = [
        "--level",
        "43",
        "--seed",
        "2026",
        "--size",
        "10x8",
        "--profile",
        "standard",
        "--attempts",
        "2",
        "--proof-cap",
        "60000",
        "--strategy-cap",
        "200000",
        "--recovery-cap",
        "200000",
        "--analysis-cap",
        "60000",
        "--disabled-cap",
        "60000",
    ];
    let recipe = LateRecipe::parse(&args).expect("recipe");
    assert_eq!(recipe.profile, LateProfile::Standard);
    let original = build_late_artifacts(&recipe, 1).expect("build late artifacts");
    verify_late_artifacts(&original).expect("original verifies");

    let expect_err = |label: &str, artifacts: coreward_puzzles::LateArtifacts| {
        assert!(
            verify_late_artifacts(&artifacts).is_err(),
            "tampered case {label} must be rejected"
        );
    };

    let mut bad = original.clone();
    bad.solutions = replace_once(&bad.solutions, "\"route\": \"", "\"route\": \"U");
    expect_err("edited-solutions-route", bad);

    let mut bad = original.clone();
    bad.solutions = replace_once(&bad.solutions, "\"id\": \"late-43-", "\"id\": \"late-44-");
    expect_err("stale-id", bad);

    let mut bad = original.clone();
    bad.solutions = replace_once(&bad.solutions, "\"version\": 1", "\"version\": 2");
    expect_err("solutions-version-confusion", bad);

    let mut bad = original.clone();
    bad.review = replace_once(&bad.review, "\"version\": 1", "\"version\": 2");
    expect_err("review-version-confusion", bad);

    let mut bad = original.clone();
    bad.manifest = replace_once(&bad.manifest, "primary_spend=", "primary_spend=1");
    expect_err("wrong-primary-spend", bad);

    let mut bad = original.clone();
    let old_spend = original
        .manifest
        .lines()
        .find_map(|line| line.strip_prefix("primary_spend="))
        .unwrap()
        .to_string();
    let wrong = (old_spend.parse::<u16>().unwrap() + 1).to_string();
    bad.manifest = replace_once(
        &bad.manifest,
        &format!("primary_spend={old_spend}"),
        &format!("primary_spend={wrong}"),
    );
    expect_err("incremented-primary-spend", bad);

    let mut bad = original.clone();
    let old_plans = original
        .manifest
        .lines()
        .find_map(|line| line.strip_prefix("strategy_optimal_plans="))
        .unwrap()
        .to_string();
    let forged = (old_plans.parse::<u32>().unwrap() + 1).to_string();
    bad.manifest = replace_once(
        &bad.manifest,
        &format!("strategy_optimal_plans={old_plans}"),
        &format!("strategy_optimal_plans={forged}"),
    );
    expect_err("forged-strategy-count", bad);

    let mut bad = original.clone();
    bad.manifest = replace_once(&bad.manifest, "--level 43", "--level 42");
    expect_err("invalid-level-canonical", bad);

    let mut bad = original.clone();
    bad.manifest = replace_once(&bad.manifest, "\nlevel=43\n", "\nlevel=44\n");
    expect_err("invalid-level-slot", bad);

    let mut bad = original.clone();
    bad.manifest = replace_once(&bad.manifest, "manifest_version=3", "manifest_version=2");
    expect_err("manifest-version-confusion", bad);

    let mut bad = original.clone();
    bad.manifest = replace_once(&bad.manifest, "pack_version=2", "pack_version=1");
    expect_err("pack-version-confusion", bad);

    let mut bad = original.clone();
    bad.manifest = replace_once(&bad.manifest, "recipe_version=1", "recipe_version=2");
    expect_err("recipe-version-confusion", bad);

    let mut bad = original.clone();
    bad.manifest = replace_once(&bad.manifest, "slot_count=1", "slot_count=2");
    expect_err("wrong-record-count", bad);

    let mut bad = original.clone();
    bad.manifest = replace_once(&bad.manifest, "digest=", "digest=0");
    expect_err("stale-digest", bad);

    let mut bad = original.clone();
    bad.binary[0] ^= 1;
    expect_err("corrupted-binary-version", bad);

    let mut bad = original.clone();
    let mid = bad.binary.len() / 2;
    bad.binary[mid] ^= 0x80;
    expect_err("corrupted-binary-payload", bad);

    let mut bad = original.clone();
    bad.binary.push(0);
    expect_err("trailing-binary", bad);

    let mut bad = original.clone();
    bad.binary.pop();
    expect_err("truncated-binary", bad);

    let mut bad = original.clone();
    bad.header.push(' ');
    expect_err("corrupted-header", bad);

    let mut bad = original.clone();
    bad.header = replace_once(&bad.header, "0x02", "0x01");
    expect_err("edited-header-byte", bad);

    let mut bad = original.clone();
    bad.solutions.push('\n');
    expect_err("trailing-solutions", bad);

    let mut bad = original.clone();
    bad.solutions.truncate(bad.solutions.len() - 2);
    expect_err("truncated-solutions", bad);

    let mut bad = original.clone();
    bad.review.push(' ');
    expect_err("trailing-review", bad);

    let mut bad = original.clone();
    bad.review.truncate(bad.review.len() - 2);
    expect_err("truncated-review", bad);

    let mut bad = original.clone();
    bad.manifest.push_str("extra=1\n");
    expect_err("trailing-manifest", bad);

    let mut bad = original.clone();
    bad.manifest.pop();
    expect_err("truncated-manifest", bad);

    // Header never stores answers.
    let manifest = &original.manifest;
    let primary = manifest
        .lines()
        .find_map(|line| line.strip_prefix("primary_route="))
        .unwrap();
    assert!(!original.header.contains(primary));
    assert!(!original.header.contains("route"));
}

#[test]
fn failed_runs_preserve_previous_output_and_exhaustion_writes_nothing() {
    let existing = fresh_dir("sentinel-existing");
    fs::create_dir_all(&existing).unwrap();
    let sentinel_bytes = b"previous reviewed output sentinel\n";
    let sentinel = existing.join("sentinel.txt");
    fs::write(&sentinel, sentinel_bytes).unwrap();
    let old_manifest = existing.join(LATE_MANIFEST_FILE);
    fs::write(&old_manifest, b"manifest_version=3\nold=1\n").unwrap();

    // Existing output conflict on a valid command.
    let (ok, stdout, _) = run(&[
        "late",
        "--level",
        "43",
        "--seed",
        "2026",
        "--size",
        "10x8",
        "--attempts",
        "2",
        "--out",
        existing.to_str().unwrap(),
    ]);
    assert!(!ok, "existing output must fail: {stdout}");
    assert_eq!(fs::read(&sentinel).unwrap(), sentinel_bytes);
    assert_eq!(
        fs::read(&old_manifest).unwrap(),
        b"manifest_version=3\nold=1\n"
    );
    assert!(!existing.join(LATE_PACK_FILE).exists());

    // Invalid arguments against existing output.
    let (ok, _, _) = run(&[
        "late",
        "--level",
        "42",
        "--seed",
        "2026",
        "--out",
        existing.to_str().unwrap(),
    ]);
    assert!(!ok);
    assert_eq!(fs::read(&sentinel).unwrap(), sentinel_bytes);

    // Exhaustion against existing output and against a fresh path.
    let fresh = fresh_dir("exhaust-fresh");
    for dir in [&existing, &fresh] {
        let (ok, stdout, _) = run(&[
            "late",
            "--level",
            "43",
            "--seed",
            "1",
            "--size",
            "10x8",
            "--attempts",
            "1",
            "--proof-cap",
            "1",
            "--out",
            dir.to_str().unwrap(),
        ]);
        assert!(!ok, "proof cap exhaustion must fail: {stdout}");
        assert!(
            stdout.contains("result=failed") || stdout.contains("exhausted"),
            "{stdout}"
        );
    }
    assert!(!fresh.exists(), "exhaustion must not create output");
    assert_eq!(fs::read(&sentinel).unwrap(), sentinel_bytes);
    assert_eq!(
        fs::read(&old_manifest).unwrap(),
        b"manifest_version=3\nold=1\n"
    );

    // Verification failure during publication writes nothing.
    let args = [
        "--level",
        "43",
        "--seed",
        "2026",
        "--size",
        "10x8",
        "--attempts",
        "2",
    ];
    let recipe = LateRecipe::parse(&args).unwrap();
    let mut tampered = build_late_artifacts(&recipe, 1).unwrap();
    tampered.manifest = replace_once(&tampered.manifest, "strategy_states=", "strategy_states=9");
    let verify_fail_fresh = fresh_dir("verify-fail-fresh");
    assert!(publish_late_artifacts(&tampered, &verify_fail_fresh).is_err());
    assert!(
        !verify_fail_fresh.exists(),
        "failed verification must write nothing"
    );
    assert!(publish_late_artifacts(&tampered, &existing).is_err());
    assert_eq!(fs::read(&sentinel).unwrap(), sentinel_bytes);
    assert_eq!(
        fs::read(&old_manifest).unwrap(),
        b"manifest_version=3\nold=1\n"
    );

    let _ = fs::remove_dir_all(&existing);
}

#[test]
fn legacy_review_and_chambers_fixtures_still_verify() {
    // Seed 2026 historical review pack baseline: 443 bytes, hash a9d..., verifies.
    let pack = build_review_pack(2026, &campaign_slots(), &SelectionOptions::default())
        .expect("seed 2026 baseline review pack");
    assert_eq!(pack.binary.len(), 443);
    assert_eq!(pack.pack_fnv1a64, fnv1a64(&pack.binary));

    let review_dir = fresh_dir("legacy-review");
    fs::create_dir_all(&review_dir).unwrap();
    write_review_pack(&review_dir, &pack).unwrap();
    let checked = run(&["verify", review_dir.to_str().unwrap()]);
    assert!(
        checked.0,
        "legacy review verify failed: {}\n{}",
        checked.1, checked.2
    );
    assert!(checked.1.contains("slot_count=9"), "{}", checked.1);
    assert!(checked.1.contains("pack_size=443"), "{}", checked.1);

    // Chambers v2 pack baseline still verifies through the v2 branch.
    let recipe = ChambersRecipe::default();
    let artifacts = build_chambers(&recipe, 2).expect("chambers build");
    let chambers_dir = fresh_dir("legacy-chambers");
    artifacts.publish(&chambers_dir).unwrap();
    assert!(matches!(
        ChambersArtifacts::read(&chambers_dir),
        Ok(ref loaded) if loaded == &artifacts
    ));
    let checked = run(&["verify", chambers_dir.to_str().unwrap()]);
    assert!(
        checked.0,
        "legacy chambers verify failed: {}\n{}",
        checked.1, checked.2
    );
    assert!(checked.1.contains("result=verified"), "{}", checked.1);

    // A late manifest is detected by verify and independently verified.
    let late_dir = fresh_dir("late-detection");
    let late_recipe = LateRecipe::parse(&[
        "--level",
        "43",
        "--seed",
        "2026",
        "--size",
        "10x8",
        "--attempts",
        "2",
    ])
    .unwrap();
    coreward_puzzles::generate_late_to_dir(&late_recipe, &late_dir).unwrap();
    let loaded = read_late_artifacts(&late_dir).unwrap();
    assert_eq!(
        loaded,
        fs::read(&late_dir.join(LATE_PACK_FILE))
            .map(|binary| coreward_puzzles::LateArtifacts {
                binary,
                header: fs::read_to_string(late_dir.join(LATE_HEADER_FILE)).unwrap(),
                manifest: fs::read_to_string(late_dir.join(LATE_MANIFEST_FILE)).unwrap(),
                solutions: fs::read_to_string(late_dir.join(LATE_SOLUTIONS_FILE)).unwrap(),
                review: fs::read_to_string(late_dir.join(LATE_REVIEW_FILE)).unwrap(),
            })
            .unwrap()
    );
    let checked = run(&["verify", late_dir.to_str().unwrap()]);
    assert!(
        checked.0,
        "late verify failed: {}\n{}",
        checked.1, checked.2
    );
    assert!(checked.1.contains("slot_count=1"), "{}", checked.1);

    for dir in [review_dir, chambers_dir, late_dir] {
        let _ = fs::remove_dir_all(dir);
    }
}

// Tiny manual JSON parser for the data-only late review format (no serde).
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

#[test]
fn cli_fixed_thirty_by_thirty_mixed_sample_and_worker_parity() {
    let w1 = fresh_dir("fixed-30-w1");
    let w4 = fresh_dir("fixed-30-w4");
    for (dir, workers) in [(&w1, "1"), (&w4, "4")] {
        let (ok, stdout, stderr) = run(&[
            "late",
            "--level",
            "80",
            "--seed",
            "2026",
            "--size",
            "30x30",
            "--profile",
            "standard",
            "--attempts",
            "1",
            "--workers",
            workers,
            "--out",
            dir.to_str().unwrap(),
        ]);
        assert!(
            ok,
            "workers {workers} generation failed: {stdout}\n{stderr}"
        );
        assert!(stdout.contains("result=generated"), "{stdout}");
        assert!(stdout.contains("slots=1"), "{stdout}");
    }

    let verify = run(&["verify", w1.to_str().unwrap()]);
    assert!(verify.0, "verify failed: {}\n{}", verify.1, verify.2);
    assert!(verify.1.contains("result=verified"), "{}", verify.1);
    assert!(verify.1.contains("slot_count=1"), "{}", verify.1);
    assert!(verify.1.contains("pack_size=461"), "{}", verify.1);
    assert!(
        verify.1.contains("pack_fnv1a64=08d779d8d1bb75dc"),
        "{}",
        verify.1
    );

    for name in [
        LATE_PACK_FILE,
        LATE_HEADER_FILE,
        LATE_MANIFEST_FILE,
        LATE_SOLUTIONS_FILE,
        LATE_REVIEW_FILE,
    ] {
        let a = fs::read(w1.join(name)).unwrap();
        let b = fs::read(w4.join(name)).unwrap();
        assert_eq!(a, b, "workers 1 vs 4 differ for {name}");
    }

    let binary = fs::read(w1.join(LATE_PACK_FILE)).unwrap();
    let records = decode_extended_pack(&binary, 1).expect("decode extended v2 pack");
    assert_eq!(records.len(), 1);
    assert_eq!((records[0].width, records[0].height), (30, 30));

    let manifest = fs::read_to_string(w1.join(LATE_MANIFEST_FILE)).unwrap();
    for expected in [
        "level=80\n",
        "difficulty=Master\n",
        "gems=srgatqw\n",
        "minimum=86\n",
        "budget=87\n",
        "spare=1\n",
        "chain_present=true\n",
        "recovery_count=1\n",
    ] {
        assert!(manifest.contains(expected), "missing {expected:?}");
    }

    let review_text = fs::read_to_string(w1.join(LATE_REVIEW_FILE)).unwrap();
    let review = parse_json(&review_text);
    assert_eq!(review.get("format").as_str(), "coreward-late-candidates");
    assert_eq!(review.get("version").as_u64(), 1);
    let candidates = review.get("candidates").as_arr();
    assert_eq!(candidates.len(), 1);
    let candidate = &candidates[0];
    assert_eq!(candidate.get("campaign_level").as_u64(), 80);
    let rows = candidate.get("rows").as_arr();
    assert_eq!(rows.len(), 30);
    let mut symbols = String::new();
    for row in rows {
        let text = row.as_str();
        assert_eq!(text.chars().count(), 30);
        for ch in text.chars() {
            if "srgatqw".contains(ch) {
                symbols.push(ch);
            }
        }
    }
    for gem in "srgatqw".chars() {
        assert!(symbols.contains(gem), "missing gem {gem}");
    }
    assert_eq!(candidate.get("limit").as_u64(), 87);
    let analysis = candidate.get("analysis");
    assert_eq!(analysis.get("minimum").as_u64(), 86);
    let primary = candidate.get("primary");
    assert_eq!(primary.get("spend").as_u64(), 86);
    assert!(!candidate.get("alternatives").as_arr().is_empty());
    assert_eq!(candidate.get("recovery").as_arr().len(), 1);
    let chain = candidate.get("chain");
    assert!(chain.get("present").as_bool());

    for dir in [w1, w4] {
        let _ = fs::remove_dir_all(dir);
    }
}

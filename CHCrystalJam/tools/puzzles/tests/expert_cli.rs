use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_puzzles"))
        .args(args)
        .output()
        .expect("run puzzles CLI")
}

#[test]
fn deterministic_success_and_exhaustion_are_atomic() {
    let args = [
        "expert",
        "--seed",
        "3697838374",
        "--count",
        "1",
        "--max-attempts",
        "2",
        "--gems",
        "srga",
    ];
    let first = run(&args);
    let second = run(&args);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(
        second.status.success(),
        "{}",
        String::from_utf8_lossy(&second.stderr)
    );
    assert_eq!(first.stdout, second.stdout);
    let text = String::from_utf8(first.stdout).unwrap();
    assert!(text.contains("attempt: 2"), "{text}");
    assert!(text.contains("plans: 1"), "{text}");

    let failed = run(&[
        "expert",
        "--seed",
        "3697838374",
        "--count",
        "2",
        "--max-attempts",
        "2",
        "--gems",
        "srga",
    ]);
    assert!(!failed.status.success());
    assert!(failed.stdout.is_empty());
}

#[test]
fn invalid_expert_arguments_fail() {
    for args in [
        vec![
            "expert",
            "--seed",
            "bad",
            "--count",
            "1",
            "--max-attempts",
            "2",
        ],
        vec![
            "expert",
            "--seed",
            "1",
            "--count",
            "1",
            "--max-attempts",
            "0",
        ],
        vec![
            "expert",
            "--seed",
            "1",
            "--count",
            "0",
            "--max-attempts",
            "2",
        ],
        vec![
            "expert",
            "--seed",
            "1",
            "--count",
            "31",
            "--max-attempts",
            "2",
        ],
        vec!["expert", "--seed", "1", "--max-attempts", "2"],
        vec!["expert", "--count", "1", "--max-attempts", "2"],
        vec!["expert", "--seed", "1", "--count", "1"],
        vec![
            "expert",
            "--seed",
            "1",
            "--count",
            "1",
            "--max-attempts",
            "2",
            "--gems",
            "",
        ],
        vec![
            "expert",
            "--seed",
            "1",
            "--count",
            "1",
            "--max-attempts",
            "2",
            "--gems",
            "ss",
        ],
        vec![
            "expert",
            "--seed",
            "1",
            "--count",
            "1",
            "--max-attempts",
            "2",
            "--gems",
            "x",
        ],
        vec![
            "expert",
            "--seed",
            "1",
            "--count",
            "1",
            "--max-attempts",
            "2",
            "--gems",
            "s",
            "--gems",
            "r",
        ],
    ] {
        let output = run(&args);
        assert!(!output.status.success(), "accepted {:?}", args);
        assert!(output.stdout.is_empty(), "partial output for {:?}", args);
    }
}

#[test]
fn progression_exhaustion_and_invalid_arguments_are_atomic() {
    let failed = run(&["progression", "--seed", "12345", "--max-attempts", "1"]);
    assert!(!failed.status.success());
    assert!(failed.stdout.is_empty());
    for args in [
        vec!["progression", "--seed", "bad", "--max-attempts", "1"],
        vec!["progression", "--seed", "1", "--max-attempts", "0"],
        vec!["progression", "--seed", "1"],
        vec!["progression", "--max-attempts", "1"],
    ] {
        let output = run(&args);
        assert!(!output.status.success(), "accepted {:?}", args);
        assert!(output.stdout.is_empty(), "partial output for {:?}", args);
    }
}

#[test]
fn gem_filters_are_deterministic_and_mixed_is_the_default() {
    let single = run(&[
        "expert",
        "--seed",
        "1252523846",
        "--count",
        "1",
        "--max-attempts",
        "3",
        "--gems",
        "g",
    ]);
    assert!(
        single.status.success(),
        "{}",
        String::from_utf8_lossy(&single.stderr)
    );
    assert!(String::from_utf8_lossy(&single.stdout).contains("gems: \"g\""));

    let default = run(&[
        "expert",
        "--seed",
        "1294592057",
        "--count",
        "1",
        "--max-attempts",
        "2",
    ]);
    let mixed = run(&[
        "expert",
        "--seed",
        "1294592057",
        "--count",
        "1",
        "--max-attempts",
        "2",
        "--gems",
        "mixed",
    ]);
    let reordered = run(&[
        "expert",
        "--seed",
        "1294592057",
        "--count",
        "1",
        "--max-attempts",
        "2",
        "--gems",
        "ag",
    ]);
    for output in [&default, &mixed, &reordered] {
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    assert_eq!(default.stdout, mixed.stdout);
    assert_eq!(default.stdout, reordered.stdout);
    assert!(String::from_utf8_lossy(&default.stdout).contains("gems: \"ga\""));
}

#[test]
fn super_expert_emits_verified_alternatives_or_nothing() {
    let mut args = [
        "super-expert",
        "--seed",
        "144237302",
        "--count",
        "1",
        "--max-attempts",
        "2",
    ];
    let first = run(&args);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(first.stdout, run(&args).stdout);
    let text = String::from_utf8(first.stdout).unwrap();
    assert!(text.starts_with("globalThis.CorewardSuperExpert = ["));
    assert!(text.contains("minimum:9, limit:10"));
    assert!(text.contains("alternate:\"RUUDDLDULLRRDDDDRDRRUU\""));
    assert!(text.contains("choices:5, plans:117"));
    for count in ["0", "2", "31"] {
        args[4] = count;
        let failed = run(&args);
        assert!(!failed.status.success());
        assert!(failed.stdout.is_empty());
    }
}

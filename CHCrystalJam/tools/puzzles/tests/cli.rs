use std::io::Write;
use std::process::{Command, Stdio};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_puzzles")
}

fn fixture(name: &str) -> String {
    format!("{}/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn cli_replay_with_trace_shows_steps_and_wins() {
    let output = Command::new(bin())
        .args(["replay", &fixture("r0_l0_blue_seam.txt"), "--trace"])
        .output()
        .expect("run puzzles replay");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("name=Blue seam"), "{stdout}");
    assert!(stdout.contains("won=true"), "{stdout}");
    assert!(stdout.contains("spent=10"), "{stdout}");
    assert!(stdout.contains("energy_remaining=2"), "{stdout}");
    assert!(
        stdout.lines().any(|line| line.starts_with("trace ")),
        "{stdout}"
    );
    assert!(
        stdout.contains("changed=1,2,11,12,13,14,23,32,33,41,48,49,50,59,68,69,70"),
        "{stdout}"
    );
}

#[test]
fn cli_replay_without_trace_omits_trace_lines() {
    let output = Command::new(bin())
        .args(["replay", &fixture("r2_l2_prism_fault.txt")])
        .output()
        .expect("run puzzles replay");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("name=Prism fault"));
    assert!(stdout.contains("won=true"));
    assert!(!stdout.lines().any(|line| line.starts_with("trace ")));
}

#[test]
fn cli_replay_rejects_mismatched_fixture_or_missing_file() {
    let missing = Command::new(bin())
        .args(["replay", "does-not-exist.txt"])
        .output()
        .expect("run puzzles replay");
    assert!(!missing.status.success());

    // Point at the fixture directory itself; reading it fails cleanly.
    let bad = Command::new(bin())
        .args(["replay", &fixture("")])
        .output()
        .expect("run puzzles replay");
    assert!(!bad.status.success());
}

#[test]
fn cli_parse_reads_board_from_stdin() {
    let mut child = Command::new(bin())
        .args(["parse"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn puzzles parse");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"@ds>\no+pd\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    // 'p' is not a valid symbol; parse must fail with location.
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("line 2") && stderr.contains("col 3"),
        "{stderr}"
    );

    let mut child = Command::new(bin())
        .args(["parse"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn puzzles parse");
    let valid = "dooodd+o>\n@ddooosdo\n";
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(valid.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("width=9"), "{stdout}");
    assert!(stdout.contains("height=2"), "{stdout}");
    assert!(stdout.contains("start=9"), "{stdout}");
    assert!(stdout.contains("exit=8"), "{stdout}");
}

#[test]
fn cli_unknown_command_fails() {
    let output = Command::new(bin())
        .args(["bogus"])
        .output()
        .expect("run puzzles");
    assert!(!output.status.success());
}

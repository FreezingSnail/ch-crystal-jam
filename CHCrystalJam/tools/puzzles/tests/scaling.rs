use coreward_puzzles::scaling::*;
use coreward_puzzles::*;

#[test]
fn canonical_parallel_pack_and_tampering() {
    let config = Recipe {
        count: 4,
        ..Default::default()
    };
    let serial = build(&config, 1).unwrap();
    assert_eq!(serial, build(&config, 3).unwrap());
    verify(&serial).unwrap();
    assert_eq!(decode_pack(&serial.binary, 4).unwrap()[0].width, 18);
    let mut bad = serial.clone();
    bad.manifest = bad
        .manifest
        .replace("decision_depth_min=", "decision_depth_min=9");
    assert!(verify(&bad).is_err());
    let mut bad = serial.clone();
    bad.binary[5] ^= 1;
    assert!(verify(&bad).is_err());
    let mut bad = serial.clone();
    bad.header.push(' ');
    assert!(verify(&bad).is_err());
}

#[test]
fn bounded_exhaustion_and_validation() {
    let mut config = Recipe::default();
    assert!(build(&config, 0).is_err());
    config.chambers = 0;
    assert!(build(&config, 1).is_err());
    config.chambers = 2;
    config.min_depth = 255;
    config.attempts = 3;
    let err = build(&config, 1).unwrap_err();
    assert!(err.contains("exhausted"), "{err}");
    assert_eq!(err, build(&config, 2).unwrap_err());
}

#[test]
fn required_revisits_and_profile_size_independence() {
    let r = Recipe {
        min_revisits: 1,
        ..Default::default()
    };
    let pack = build(&r, 2).unwrap();
    verify(&pack).unwrap();
    assert!(pack.manifest.contains("required_revisits=ProvenMin("));
    for (width, height, profile) in [
        (9, 8, Profile::Practice),
        (18, 16, Profile::Practice),
        (18, 16, Profile::Challenge),
    ] {
        let r = Recipe {
            width,
            height,
            profile,
            ..Default::default()
        };
        let pack = build(&r, 1).unwrap();
        verify(&pack).unwrap();
    }
}

#[test]
fn versioned_controls_and_cli_publication() {
    use std::process::Command;
    let cli = env!("CARGO_BIN_EXE_puzzles");
    let dir = std::path::PathBuf::from("target/test-artifacts")
        .join(format!("chambers-{}", std::process::id()));
    let output = Command::new(cli)
        .args([
            "chambers",
            "--workers",
            "2",
            "--min-false",
            "1",
            "--min-depth",
            "1",
            "--min-cascade",
            "1",
            "--out",
        ])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output);
    let current = Artifacts::read(&dir).unwrap();
    assert!(Command::new(cli)
        .arg("verify")
        .arg(&dir)
        .output()
        .unwrap()
        .status
        .success());
    assert!(!Command::new(cli)
        .args(["chambers", "--attempts", "0", "--out"])
        .arg(&dir)
        .output()
        .unwrap()
        .status
        .success());
    assert_eq!(Artifacts::read(&dir).unwrap(), current);
    let file = dir.join("solutions.json");
    let saved = std::fs::read_to_string(&file).unwrap();
    let routes: Vec<_> = current
        .manifest
        .lines()
        .filter_map(|line| line.strip_prefix("route="))
        .collect();
    assert!(!routes.is_empty());
    for (slot, route) in routes.iter().enumerate() {
        assert!(saved.contains(&format!(r#"{{"slot":{slot},"route":"{route}"}}"#)));
    }
    std::fs::write(&file, "[]").unwrap();
    assert!(Artifacts::read(&dir).is_err());
    std::fs::remove_file(file).unwrap();
    assert_eq!(Artifacts::read(&dir).unwrap(), current);
    std::fs::remove_dir_all(&dir).unwrap();
    for args in [
        ["--width", "19"],
        ["--chambers", "7"],
        ["--min-depth", "-1"],
        ["--attempts", "65"],
        ["--profile", "Unknown"],
    ] {
        assert!(Recipe::parse(&args).is_err());
    }
}

#[test]
fn multi_seed_large_fields_all_regions() {
    for seed in [2026, 2027, 2028] {
        for region in Region::ALL {
            for profile in Profile::ALL {
                let config = Recipe {
                    seed,
                    region,
                    profile,
                    ..Default::default()
                };
                let pack = build(&config, 1).unwrap();
                verify(&pack).unwrap();
                assert_eq!(pack.binary.len(), 151);
            }
        }
    }
}

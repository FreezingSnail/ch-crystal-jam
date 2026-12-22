use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

use coreward_puzzles::{
    build_review_pack, campaign_slots, decode_pack, emit_cpp_array, encode_pack, fnv1a64,
    generate_to_dir, replay_route, verify_review_pack, Dir, PackError, ReviewPack, SelectionError,
    SelectionOptions, SlotResult, HEADER_ARRAY_NAME, HEADER_FILE, MANIFEST_FILE, PACK_FILE,
};

fn pack() -> &'static ReviewPack {
    static PACK: OnceLock<ReviewPack> = OnceLock::new();
    PACK.get_or_init(|| {
        let slots = campaign_slots();
        build_review_pack(2026, &slots, &SelectionOptions::default())
            .expect("seed 2026 review pack must build and verify")
    })
}

fn artifacts_dir(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("test-artifacts");
    fs::create_dir_all(&root).expect("create test-artifacts");
    let dir = root.join(name);
    fs::create_dir_all(&dir).expect("create test-artifacts subdirectory");
    dir
}

fn set_first_line_value(manifest: &str, key: &str, value: &str) -> String {
    let needle = format!("{key}=");
    let start = manifest
        .find(&needle)
        .unwrap_or_else(|| panic!("manifest missing key {key}"));
    let value_start = start + needle.len();
    let value_end = manifest[value_start..]
        .find('\n')
        .map(|offset| value_start + offset)
        .unwrap_or(manifest.len());
    let mut out = String::with_capacity(manifest.len() + value.len());
    out.push_str(&manifest[..value_start]);
    out.push_str(value);
    out.push_str(&manifest[value_end..]);
    out
}

fn resign_binary(binary: &[u8], manifest: &str) -> (String, String) {
    let header = emit_cpp_array(HEADER_ARRAY_NAME, binary);
    let next = set_first_line_value(
        manifest,
        "pack_fnv1a64",
        &format!("{:016x}", fnv1a64(binary)),
    );
    let next = set_first_line_value(&next, "pack_size", &binary.len().to_string());
    (next, header)
}

fn opposite(dir: Dir) -> Dir {
    match dir {
        Dir::U => Dir::D,
        Dir::R => Dir::L,
        Dir::D => Dir::U,
        Dir::L => Dir::R,
    }
}

/// Construct a distinct valid winning route for the slot (loops a free walk at
/// an open neighbour of some prefix state).
fn alternate_winning_route(slot: &SlotResult) -> String {
    let route = slot
        .canonical_route
        .as_deref()
        .expect("selected slot has canonical route");
    let board = &slot.board;
    let budget = slot.budget;
    for split in 0..=route.len() {
        let prefix = &route[..split];
        let Ok(replay) = replay_route(board, budget, prefix, false) else {
            continue;
        };
        for dir in Dir::ALL {
            let Some(neighbor) = board.neighbors(replay.state.pos, dir) else {
                continue;
            };
            if !replay.state.is_open(board, neighbor) {
                continue;
            }
            let loop_route = format!("{}{}", dir.route_char(), opposite(dir).route_char());
            let candidate = format!("{prefix}{loop_route}{}", &route[split..]);
            if candidate == route {
                continue;
            }
            if let Ok(check) = replay_route(board, budget, &candidate, false) {
                if check.won && check.spent == slot.minimum_energy {
                    return candidate;
                }
            }
        }
    }
    panic!(
        "could not construct alternate winning route for slot {}",
        slot.slot_index
    );
}

fn assert_manifest_invalid(label: &str, manifest: &str, binary: &[u8], header: &str) {
    assert!(
        verify_review_pack(manifest, binary, header).is_err(),
        "tampered case {label} must be rejected"
    );
}

#[test]
fn seed_2026_pack_is_nine_boards_with_complete_manifest_and_verifies() {
    let pack = pack();
    assert_eq!(pack.seed, 2026);
    assert_eq!(pack.slots.len(), 9);
    assert_eq!(pack.binary.len(), 443);
    assert_eq!(pack.pack_fnv1a64, fnv1a64(&pack.binary));
    assert_eq!(pack.header, emit_cpp_array(HEADER_ARRAY_NAME, &pack.binary));
    assert!(pack.manifest.contains("manifest_version=1\n"));
    assert!(pack.manifest.contains("rules_version=1\n"));
    assert!(pack.manifest.contains("recipe_version=1\n"));
    assert!(pack.manifest.contains("pack_version=1\n"));
    assert!(pack.manifest.contains("seed=2026\n"));
    assert!(pack.manifest.contains("slot_count=9\n"));
    assert!(pack.manifest.contains("max_attempts=64\n"));
    assert!(pack.manifest.contains("optimal_limit=60000\n"));
    assert!(pack.manifest.contains("analysis_limit=60000\n"));
    assert!(pack.manifest.contains("disabled_limit=60000\n"));
    assert!(pack
        .manifest
        .contains(&format!("array_name={HEADER_ARRAY_NAME}\n")));
    assert!(pack.manifest.contains(&format!("bin_file={PACK_FILE}\n")));
    assert!(pack
        .manifest
        .contains(&format!("header_file={HEADER_FILE}\n")));
    assert!(pack
        .manifest
        .contains(&format!("manifest_file={MANIFEST_FILE}\n")));
    assert!(pack.manifest.contains("pack_size=443\n"));
    assert!(pack
        .manifest
        .contains(&format!("pack_fnv1a64={:016x}\n", pack.pack_fnv1a64)));

    let expected_matrix = [
        ("Sapphire Bay", "Learn"),
        ("Sapphire Bay", "Practice"),
        ("Sapphire Bay", "Challenge"),
        ("Ruby Ridge", "Learn"),
        ("Ruby Ridge", "Practice"),
        ("Ruby Ridge", "Challenge"),
        ("Emerald Vault", "Learn"),
        ("Emerald Vault", "Practice"),
        ("Emerald Vault", "Challenge"),
    ];
    for (index, result) in pack.slots.iter().enumerate() {
        let (region_name, profile_name) = expected_matrix[index];
        assert_eq!(result.slot_index, index);
        assert_eq!(result.spec.region.name(), region_name);
        assert_eq!(result.spec.profile.name(), profile_name);
        assert_eq!(result.spec.slot, index as u32);
        assert!(pack.manifest.contains(&format!("slot_index={index}\n")));
        assert!(pack
            .manifest
            .contains(&format!("region_name={region_name}\n")));
        assert!(pack.manifest.contains(&format!("profile={profile_name}\n")));
        assert!(pack.manifest.contains("spare_energy="));
        assert!(pack.manifest.contains("min_paid_cuts="));
        assert!(pack.manifest.contains("max_paid_cuts="));
        assert!(pack.manifest.contains("min_critical_choices="));
        assert!(pack.manifest.contains("max_consecutive_forced="));
        assert!(pack.manifest.contains("effect_required="));
        assert!(pack
            .manifest
            .contains(&format!("attempt={}\n", result.attempt)));
        assert!(pack
            .manifest
            .contains(&format!("rejections_total={}\n", result.rejections.total())));
        assert!(pack.manifest.contains(&format!("effect_status={}\n", {
            match result.effect.status {
                coreward_puzzles::EffectStatus::NotRequested => "not_requested".to_string(),
                coreward_puzzles::EffectStatus::Optional { min_energy } => {
                    format!("optional:{min_energy}")
                }
                coreward_puzzles::EffectStatus::Required => "required".to_string(),
                coreward_puzzles::EffectStatus::Inconclusive { limit } => {
                    format!("inconclusive:{limit}")
                }
            }
        })));
        for row in &result.rows {
            assert!(pack.manifest.contains(&format!("row={row}\n")));
        }
        let route = result.canonical_route.as_deref().expect("selected route");
        assert!(pack
            .manifest
            .contains(&format!("canonical_route={route}\n")));
        if let Some(witness) = &result.witness {
            assert!(pack
                .manifest
                .contains(&format!("witness_route={}\n", witness.route)));
        }
        assert!(pack.manifest.contains("proof_optimal_status="));
        assert!(pack.manifest.contains("proof_analysis_status="));
        assert!(pack.manifest.contains("proof_disabled_status="));
        assert!(pack.manifest.contains("incomplete_passes="));
        assert!(pack.manifest.contains("rejection_"));
        println!(
            "review slot {index} {region_name} / {profile_name} attempt={} rejections={} M={} B={} cuts={}..{} critical_min={} forced_run={} effect={:?}",
            result.attempt,
            result.rejections.total(),
            result.minimum_energy,
            result.budget,
            result.metrics.min_cuts,
            result.metrics.max_cuts,
            result.metrics.critical_min,
            result.metrics.longest_forced_run,
            result.effect.status,
        );
    }

    let records = decode_pack(&pack.binary, 9).expect("decode pack");
    assert_eq!(records.len(), 9);
    assert_eq!(
        records
            .iter()
            .filter(|record| record.width == 9 && record.height == 8)
            .count(),
        6
    );
    assert_eq!(
        records
            .iter()
            .filter(|record| record.width == 12 && record.height == 10)
            .count(),
        3
    );
    for (index, record) in records.iter().enumerate() {
        assert_eq!(record.budget, pack.slots[index].budget, "slot {index}");
        assert_eq!(
            record.to_board().expect("record board"),
            pack.slots[index].board
        );
    }

    let verified = verify_review_pack(&pack.manifest, &pack.binary, &pack.header)
        .expect("independent verification succeeds");
    assert_eq!(verified.slot_count, 9);
    assert_eq!(verified.pack_size, 443);
    assert_eq!(verified.pack_fnv1a64, pack.pack_fnv1a64);
    assert_eq!(verified.seed, 2026);
    assert_eq!(verified.records, records);
    assert_eq!(verified.canonical_manifest, pack.manifest);
}

#[test]
fn canonical_artifact_generation_is_deterministic() {
    let pack = pack();
    let records = decode_pack(&pack.binary, 9).expect("decode");
    assert_eq!(encode_pack(&records).expect("re-encode"), pack.binary);
    assert_eq!(emit_cpp_array(HEADER_ARRAY_NAME, &pack.binary), pack.header);
    let first = verify_review_pack(&pack.manifest, &pack.binary, &pack.header).expect("verify");
    let second = verify_review_pack(&pack.manifest, &pack.binary, &pack.header).expect("verify 2");
    assert_eq!(first, second);
    assert_eq!(first.canonical_manifest, pack.manifest);
    // No host paths or timings leak into the manifest.
    assert!(!pack.manifest.contains(env!("CARGO_MANIFEST_DIR")));
    assert!(!pack.manifest.contains("elapsed"));
    assert!(!pack.manifest.contains("timestamp"));
}

#[test]
fn verify_rejects_tampered_artifacts_routes_and_manifest_fields() {
    let pack = pack();
    let manifest = pack.manifest.as_str();
    let binary = pack.binary.as_slice();
    let header = pack.header.as_str();
    assert!(verify_review_pack(manifest, binary, header).is_ok());

    // Binary tampering, including re-signed header/hash/size to reach decode.
    let mut bad_binary = binary.to_vec();
    let last = bad_binary.len() - 1;
    bad_binary[last] ^= 0x01;
    assert_manifest_invalid("binary byte", manifest, &bad_binary, header);

    let mut bad_binary = binary.to_vec();
    bad_binary[20 + 3 + 4] ^= 0x01;
    let (re_signed_manifest, re_signed_header) = resign_binary(&bad_binary, manifest);
    assert_manifest_invalid(
        "binary payload re-signed",
        &re_signed_manifest,
        &bad_binary,
        &re_signed_header,
    );

    let mut offset_binary = binary.to_vec();
    offset_binary[2] = 40; // second record offset entry was 39
    let (offset_manifest, offset_header) = resign_binary(&offset_binary, manifest);
    assert_manifest_invalid(
        "offset table",
        &offset_manifest,
        &offset_binary,
        &offset_header,
    );

    let mut budget_binary = binary.to_vec();
    budget_binary[20 + 2] = 7; // first record budget was 6
    let (budget_manifest, budget_header) = resign_binary(&budget_binary, manifest);
    assert_manifest_invalid(
        "budget byte",
        &budget_manifest,
        &budget_binary,
        &budget_header,
    );

    let mut truncated_binary = binary.to_vec();
    truncated_binary.pop();
    let (truncated_manifest, truncated_header) = resign_binary(&truncated_binary, manifest);
    assert_manifest_invalid(
        "truncated binary",
        &truncated_manifest,
        &truncated_binary,
        &truncated_header,
    );

    // Header byte tamper.
    let mut bad_header = package_header_with_flip(pack);
    assert_manifest_invalid("header byte", manifest, binary, &bad_header);
    bad_header.push(' ');
    assert_manifest_invalid("header trailing", manifest, binary, &bad_header);

    // Manifest rows tamper.
    let bad_rows = set_first_line_value(manifest, "row", "ddo+d+ddd");
    assert_manifest_invalid("manifest rows", &bad_rows, binary, header);

    // Canonical route: invalid characters and a valid alternate route.
    let invalid_route = set_first_line_value(manifest, "canonical_route", "UUUX");
    assert_manifest_invalid("canonical route invalid", &invalid_route, binary, header);
    let alternate = alternate_winning_route(&pack.slots[0]);
    assert_ne!(alternate, "UUUL");
    let alternate_route = set_first_line_value(manifest, "canonical_route", &alternate);
    assert_manifest_invalid(
        "canonical route alternate",
        &alternate_route,
        binary,
        header,
    );

    // Witness route tamper (valid alternate winning route, wrong witness).
    let bad_witness = set_first_line_value(manifest, "witness_route", &alternate);
    assert_manifest_invalid("witness route", &bad_witness, binary, header);

    // Proof metrics, critical threshold and proof result tamper.
    let bad_metric = set_first_line_value(manifest, "metrics_min_cuts", "4");
    assert_manifest_invalid("metrics min cuts", &bad_metric, binary, header);
    let bad_critical = set_first_line_value(manifest, "metrics_critical_min", "1");
    assert_manifest_invalid("metrics critical", &bad_critical, binary, header);
    let bad_proof = set_first_line_value(manifest, "proof_analysis_status", "lose");
    assert_manifest_invalid("proof analysis", &bad_proof, binary, header);

    // Pack hash and size tamper.
    let good_hash = format!("{:016x}", pack.pack_fnv1a64);
    let bad_hash_value = if good_hash.starts_with('0') {
        format!("1{}", &good_hash[1..])
    } else {
        format!("0{}", &good_hash[1..])
    };
    let bad_hash = set_first_line_value(manifest, "pack_fnv1a64", &bad_hash_value);
    assert_manifest_invalid("pack hash", &bad_hash, binary, header);
    let bad_size = set_first_line_value(manifest, "pack_size", "442");
    assert_manifest_invalid("pack size", &bad_size, binary, header);

    // Rejection total, attempt and count tamper.
    let bad_total = set_first_line_value(manifest, "rejections_total", "3");
    assert_manifest_invalid("rejection total", &bad_total, binary, header);
    let bad_attempt = set_first_line_value(manifest, "attempt", "3");
    assert_manifest_invalid("rejection attempt", &bad_attempt, binary, header);
    let bad_count = set_first_line_value(manifest, "rejection_analysis-limit", "0");
    assert_manifest_invalid("rejection count", &bad_count, binary, header);

    // Strict manifest parsing: unknown key, malformed line, truncation, order.
    let unknown_key = manifest.replace("manifest_version=1\n", "manifest_version=1\nbogus=1\n");
    assert_manifest_invalid("unknown key", &unknown_key, binary, header);
    let reordered = manifest.replace(
        "manifest_version=1\nrules_version=1\n",
        "rules_version=1\nmanifest_version=1\n",
    );
    assert_manifest_invalid("key order", &reordered, binary, header);
    let truncated_manifest = &manifest[..manifest.len() - 10];
    assert_manifest_invalid("truncated manifest", truncated_manifest, binary, header);
    let missing_newline = &manifest[..manifest.len() - 1];
    assert_manifest_invalid("missing newline", missing_newline, binary, header);
}

fn package_header_with_flip(pack: &ReviewPack) -> String {
    let mut header = pack.header.clone();
    let start = header.find("0x").expect("hex byte in header") + 2;
    let byte = header.as_bytes()[start];
    let replacement = if byte == b'0' { '1' } else { '0' };
    header.replace_range(start..start + 1, &replacement.to_string());
    header
}

#[test]
fn failed_generation_preserves_previous_accepted_output() {
    let dir = artifacts_dir("preserve");
    let sentinels = [
        (PACK_FILE, b"previous-puzzles-bin\x00\x01\x02".as_slice()),
        (HEADER_FILE, b"// previous accepted header\n".as_slice()),
        (MANIFEST_FILE, b"previous=manifest\n".as_slice()),
    ];
    for (name, bytes) in sentinels {
        fs::write(dir.join(name), bytes).expect("write sentinel");
    }

    let slots = campaign_slots();
    let options = SelectionOptions {
        max_attempts: 0,
        ..SelectionOptions::default()
    };
    let err = generate_to_dir(2026, &slots, &options, &dir)
        .expect_err("max_attempts=0 must fail selection");
    assert!(matches!(
        err,
        PackError::Selection(SelectionError::Exhausted { attempts: 0, .. })
    ));
    for (name, bytes) in sentinels {
        assert_eq!(
            fs::read(dir.join(name)).expect("read sentinel"),
            bytes,
            "{name} must remain untouched after in-process failure"
        );
    }
    let mut names: Vec<String> = fs::read_dir(&dir)
        .expect("read preserve dir")
        .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    let mut expected_names = vec![
        HEADER_FILE.to_string(),
        MANIFEST_FILE.to_string(),
        PACK_FILE.to_string(),
    ];
    expected_names.sort();
    assert_eq!(names, expected_names);

    // CLI failure also leaves the previous accepted files byte-for-byte.
    let exe = env!("CARGO_BIN_EXE_puzzles");
    let output = Command::new(exe)
        .args([
            "generate",
            "--seed",
            "2026",
            "--out",
            dir.to_str().expect("utf8 dir"),
            "--max-attempts",
            "0",
        ])
        .output()
        .expect("run puzzles generate with max-attempts 0");
    assert!(!output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("result=failed"), "{stdout}");
    for (name, bytes) in sentinels {
        assert_eq!(
            fs::read(dir.join(name)).expect("read sentinel"),
            bytes,
            "{name} must remain untouched after CLI failure"
        );
    }
}

#[test]
fn cli_generate_verify_roundtrip_and_tamper_rejection() {
    let exe = env!("CARGO_BIN_EXE_puzzles");
    let clean_dir = artifacts_dir("cli-pack");
    if clean_dir.exists() {
        fs::remove_dir_all(&clean_dir).expect("remove old cli-pack");
    }
    let output = Command::new(exe)
        .args([
            "generate",
            "--seed",
            "2026",
            "--out",
            clean_dir.to_str().expect("utf8 dir"),
        ])
        .output()
        .expect("run puzzles generate");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("result=generated"), "{stdout}");
    assert!(stdout.contains("seed=2026"), "{stdout}");
    assert!(stdout.contains("slots=9"), "{stdout}");
    assert!(stdout.contains("pack_size=443"), "{stdout}");
    assert!(stdout.contains(&format!("bin={PACK_FILE}")), "{stdout}");
    assert!(
        stdout.contains(&format!("header={HEADER_FILE}")),
        "{stdout}"
    );
    assert!(
        stdout.contains(&format!("manifest={MANIFEST_FILE}")),
        "{stdout}"
    );

    let pack = pack();
    assert_eq!(
        fs::read(clean_dir.join(PACK_FILE)).expect("read bin"),
        pack.binary
    );
    assert_eq!(
        fs::read_to_string(clean_dir.join(HEADER_FILE)).expect("read header"),
        pack.header
    );
    assert_eq!(
        fs::read_to_string(clean_dir.join(MANIFEST_FILE)).expect("read manifest"),
        pack.manifest
    );

    let solutions = clean_dir.join("solutions.json");
    let saved = fs::read_to_string(&solutions).unwrap();
    for (slot, level) in pack.slots.iter().enumerate() {
        let route = level.canonical_route.as_deref().unwrap();
        assert!(saved.contains(&format!(r#"{{"slot":{slot},"route":"{route}"}}"#)));
    }
    fs::write(&solutions, "[]").unwrap();
    assert!(coreward_puzzles::verify_pack_dir(&clean_dir).is_err());
    fs::write(&solutions, saved).unwrap();

    let verify = Command::new(exe)
        .args(["verify", clean_dir.to_str().expect("utf8 dir")])
        .output()
        .expect("run puzzles verify");
    assert!(
        verify.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&verify.stderr)
    );
    let verify_stdout = String::from_utf8_lossy(&verify.stdout);
    assert!(verify_stdout.contains("result=verified"), "{verify_stdout}");
    assert!(verify_stdout.contains("slot_count=9"), "{verify_stdout}");
    assert!(verify_stdout.contains("pack_size=443"), "{verify_stdout}");
    assert!(
        verify_stdout.contains(&format!("pack_fnv1a64={:016x}", pack.pack_fnv1a64)),
        "{verify_stdout}"
    );

    // Tamper route in a copied directory: CLI verify must fail.
    let tampered_dir = artifacts_dir("cli-tampered");
    if tampered_dir.exists() {
        fs::remove_dir_all(&tampered_dir).expect("remove old cli-tampered");
    }
    fs::create_dir_all(&tampered_dir).expect("create cli-tampered");
    for name in [PACK_FILE, HEADER_FILE, MANIFEST_FILE] {
        fs::copy(clean_dir.join(name), tampered_dir.join(name)).expect("copy clean artifact");
    }
    let bad_manifest = set_first_line_value(&pack.manifest, "canonical_route", "UUUX");
    fs::write(tampered_dir.join(MANIFEST_FILE), bad_manifest.as_bytes())
        .expect("write bad manifest");
    let tampered = Command::new(exe)
        .args(["verify", tampered_dir.to_str().expect("utf8 dir")])
        .output()
        .expect("run puzzles verify on tampered route");
    assert!(!tampered.status.success());
    let tampered_stdout = String::from_utf8_lossy(&tampered.stdout);
    assert!(
        tampered_stdout.contains("result=invalid"),
        "{tampered_stdout}"
    );
    assert!(tampered_stdout.contains("error="), "{tampered_stdout}");

    // Restore manifest, tamper binary byte: CLI verify must fail.
    fs::copy(
        clean_dir.join(MANIFEST_FILE),
        tampered_dir.join(MANIFEST_FILE),
    )
    .expect("restore clean manifest");
    let mut bad_binary = fs::read(clean_dir.join(PACK_FILE)).expect("read clean bin");
    let last = bad_binary.len() - 1;
    bad_binary[last] ^= 0x01;
    fs::write(tampered_dir.join(PACK_FILE), &bad_binary).expect("write bad binary");
    let tampered_bin = Command::new(exe)
        .args(["verify", tampered_dir.to_str().expect("utf8 dir")])
        .output()
        .expect("run puzzles verify on tampered binary");
    assert!(!tampered_bin.status.success());
    let tampered_bin_stdout = String::from_utf8_lossy(&tampered_bin.stdout);
    assert!(
        tampered_bin_stdout.contains("result=invalid"),
        "{tampered_bin_stdout}"
    );
}

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use themis_tir::{canonical_json, parse_json_strict};
use themis_verify::vocab::from_ruleset_absence;
use themis_verify::{compare_bytes, verify_bytes, Cell, Verdict};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../spec/tir/fixtures")
}

fn read_fixture(name: &str) -> Vec<u8> {
    fs::read(fixtures_dir().join(name)).expect("fixture bytes")
}

#[test]
fn positive_fixtures_pass_and_agree() {
    for index in 1..=49 {
        let name = format!("TIR-{:02}.json", index);
        let bytes = read_fixture(&name);
        let report = verify_bytes(&bytes);
        assert!(
            matches!(report.verdict, Verdict::Pass),
            "{} verifier: {:?}",
            name,
            report.verdict
        );
        let record = compare_bytes(&name, &bytes);
        assert_eq!(record.compiler, "pass", "{}", name);
        assert_eq!(record.verifier, "pass", "{}", name);
        assert!(record.agree, "{}", name);
    }
}

#[test]
fn negative_fixtures_reject_with_stable_codes_and_agree() {
    for (name, code) in [
        ("TIR-N01.json", "TIR-21"),
        ("TIR-N02.json", "TIR-18"),
        ("TIR-N03.json", "TIR-20"),
        ("TIR-N04.json", "TIR-21"),
        ("TIR-N05.json", "TIR-21"),
        ("TIR-N06.json", "TIR-22"),
        ("TIR-N07.json", "TIR-21"),
        ("TIR-N08.json", "TIR-21"),
        ("TIR-N09.json", "TIR-21"),
        ("TIR-N10.json", "TIR-22"),
        ("TIR-N11.json", "TIR-18"),
        ("TIR-N12.json", "TIR-22"),
        ("TIR-N13.json", "TIR-22"),
        ("TIR-N14.json", "TIR-22"),
        ("TIR-N15.json", "TIR-22"),
        ("TIR-N16.json", "TIR-21"),
        ("TIR-N17.json", "TIR-21"),
        ("TIR-N18.json", "TIR-22"),
        ("TIR-N19.json", "TIR-22"),
        ("TIR-N20.json", "TIR-22"),
        ("TIR-N21.json", "TIR-21"),
        ("TIR-N22.json", "TIR-21"),
        ("TIR-N23.json", "TIR-21"),
        ("TIR-N24.json", "TIR-21"),
        ("TIR-N25.json", "TIR-21"),
        ("TIR-N26.json", "TIR-21"),
        ("TIR-N27.json", "TIR-21"),
        ("TIR-N28.json", "TIR-21"),
        ("TIR-N29.json", "TIR-22"),
        ("TIR-N30.json", "TIR-22"),
        ("TIR-N31.json", "TIR-22"),
        ("TIR-N32.json", "TIR-20"),
    ] {
        let bytes = read_fixture(name);
        let report = verify_bytes(&bytes);
        assert_eq!(
            report.verdict,
            Verdict::Fail {
                code: code.to_string()
            },
            "{}",
            name
        );
        assert_eq!(
            report.obligation_status("VR-STRUCT"),
            Some(format!("fail({})", code).as_str()),
            "{}",
            name
        );
        for id in [
            "VR-OWN", "VR-LIFE", "VR-RGN", "VR-SCP", "VR-CONC", "VR-EFF", "VR-CAP", "VR-ERR",
            "VR-EXH", "VR-ABI",
        ] {
            assert_eq!(
                report.obligation_status(id),
                Some("unknown"),
                "{} {}",
                name,
                id
            );
        }
        assert_eq!(report.claims.len(), 1, "{}", name);
        assert_eq!(report.evidence.len(), 1, "{}", name);
        let record = compare_bytes(name, &bytes);
        assert_eq!(record.compiler, format!("fail({})", code), "{}", name);
        assert_eq!(record.verifier, format!("fail({})", code), "{}", name);
        assert!(record.agree, "{}", name);
    }
}

#[test]
fn four_cell_vocabulary_semantics() {
    assert_eq!(Cell::Absent.as_str(), "absent");
    assert_eq!(Cell::Partial.as_str(), "partial");
    assert_eq!(Cell::Unsupported.as_str(), "unsupported");
    assert_eq!(Cell::Unknown.as_str(), "unknown");
    assert!(!Cell::Absent.blocks_promotion());
    assert!(Cell::Partial.blocks_promotion());
    assert!(Cell::Unsupported.blocks_promotion());
    assert!(Cell::Unknown.blocks_promotion());
    assert_eq!(Cell::default(), Cell::Unknown);
    assert_eq!(from_ruleset_absence(true), Cell::Absent);
    assert_eq!(from_ruleset_absence(false), Cell::Unknown);
}

#[test]
fn verifier_never_reports_absent_for_out_of_fragment_obligations() {
    for index in 1..=49 {
        let name = format!("TIR-{:02}.json", index);
        let bytes = read_fixture(&name);
        let report = verify_bytes(&bytes);
        assert_eq!(report.obligations.len(), 11, "{}", name);
        for obligation in &report.obligations {
            assert_ne!(obligation.status, "absent", "{} {}", name, obligation.id);
        }
        for id in [
            "VR-STRUCT",
            "VR-OWN",
            "VR-LIFE",
            "VR-RGN",
            "VR-SCP",
            "VR-CONC",
            "VR-EFF",
            "VR-CAP",
            "VR-ERR",
        ] {
            let expected = match (name.as_str(), id) {
                ("TIR-06.json", "VR-EFF") | ("TIR-06.json", "VR-CAP") => "unknown",
                ("TIR-19.json", "VR-EFF") | ("TIR-19.json", "VR-CAP") => "unknown",
                ("TIR-49.json", "VR-EFF")
                | ("TIR-49.json", "VR-CAP")
                | ("TIR-49.json", "VR-RGN")
                | ("TIR-49.json", "VR-ERR") => "unknown",
                ("TIR-23.json", "VR-RGN") | ("TIR-23.json", "VR-ERR") => "unknown",
                ("TIR-24.json", "VR-RGN") | ("TIR-24.json", "VR-ERR") => "unknown",
                _ => "pass",
            };
            assert_eq!(
                report.obligation_status(id),
                Some(expected),
                "{} {}",
                name,
                id
            );
        }
        for id in ["VR-EXH", "VR-ABI"] {
            assert_eq!(
                report.obligation_status(id),
                Some("unsupported"),
                "{} {}",
                name,
                id
            );
        }
        for obligation in &report.obligations {
            assert_ne!(obligation.status, "absent", "{} {}", name, obligation.id);
        }
    }
    let report = verify_bytes(&read_fixture("TIR-06.json"));
    assert_eq!(report.obligation_status("VR-EFF"), Some("unknown"));
    assert_eq!(report.obligation_status("VR-CAP"), Some("unknown"));
    assert_eq!(report.obligation_status("VR-STRUCT"), Some("pass"));
    assert_eq!(report.obligation_status("VR-EXH"), Some("unsupported"));
    assert_eq!(report.obligation_status("VR-ABI"), Some("unsupported"));
}

#[test]
fn differential_record_is_deterministic_and_canonical() {
    let bytes = read_fixture("TIR-01.json");
    let first = compare_bytes("TIR-01.json", &bytes).to_json_line();
    let second = compare_bytes("TIR-01.json", &bytes).to_json_line();
    assert_eq!(first, second);
    let parsed = parse_json_strict(first.as_bytes()).expect("record parses");
    let canonical = canonical_json(&parsed).expect("canonical JSON");
    assert_eq!(String::from_utf8(canonical).unwrap(), first);
    assert!(first.starts_with(
        "{\"agree\":true,\"compiler\":\"pass\",\"diagnostics\":[],\"fixture\":\"TIR-01.json\",\"obligations\":{"
    ));
    assert!(first.contains("\"ruleset\":\"themis-verify.obligations.v1\""));
    assert!(first.contains("\"ruleset_version\":\"0.0.1\""));
    assert!(first.contains("\"schema_version\":\"1.2\""));
    assert!(first.contains("\"tir_schema_version\":\"0.0.8\""));
    assert!(first.contains("\"verifier\":\"pass\"}"));
    assert!(!first.contains('\n'));
    assert!(!first.contains("\"absent\""));
}

#[test]
fn failed_report_carries_a_registered_schema_1_1_diagnostic() {
    for (name, code) in [
        ("TIR-N01.json", "TIR-21"),
        ("TIR-N02.json", "TIR-18"),
        ("TIR-N03.json", "TIR-20"),
        ("TIR-N06.json", "TIR-22"),
    ] {
        let bytes = read_fixture(name);
        let report = verify_bytes(&bytes);
        assert_eq!(report.diagnostics.len(), 1, "{}", name);
        let diagnostic = &report.diagnostics[0];
        assert_eq!(diagnostic.code.as_str(), code, "{}", name);
        assert_eq!(diagnostic.schema_version, "1.2");
        assert_eq!(diagnostic.category, themis_diag::Category::Tir);
        assert_eq!(diagnostic.severity, themis_diag::Severity::Error);
        assert_eq!(diagnostic.span.file, "");
        assert_eq!(diagnostic.span.start_byte, 0);
        assert_eq!(diagnostic.span.end_byte, bytes.len() as u64);
        assert_eq!(diagnostic.span.start_line, 1);
        assert_eq!(diagnostic.span.start_col, 1);
        assert_eq!(
            diagnostic.rendered,
            themis_diag::rendered_text(
                diagnostic.code.as_str(),
                &diagnostic.span,
                &diagnostic.expected,
                &diagnostic.actual
            ),
            "{}",
            name
        );
        let entry = themis_diag::lookup(code).expect("code is in the diagnostics registry");
        assert_eq!(entry.category, themis_diag::Category::Tir);
    }
}

#[test]
fn passing_report_has_no_diagnostics() {
    for index in 1..=49 {
        let name = format!("TIR-{:02}.json", index);
        let report = verify_bytes(&read_fixture(&name));
        assert!(report.diagnostics.is_empty(), "{}", name);
    }
}

#[test]
fn differential_record_fail_json_carries_diagnostics_and_schema_1_1() {
    let bytes = read_fixture("TIR-N01.json");
    let line = compare_bytes("TIR-N01.json", &bytes).to_json_line();
    let parsed = parse_json_strict(line.as_bytes()).expect("record parses");
    let map = parsed.as_object().expect("record object");
    assert_eq!(
        map.get("schema_version").and_then(|v| v.as_str()),
        Some("1.2")
    );
    assert_eq!(
        map.get("tir_schema_version").and_then(|v| v.as_str()),
        Some("0.0.8")
    );
    let diagnostics = map
        .get("diagnostics")
        .and_then(|v| v.as_array())
        .expect("diagnostics array");
    assert_eq!(diagnostics.len(), 1);
    let diagnostic = diagnostics[0].as_object().expect("diagnostic object");
    assert_eq!(
        diagnostic.get("code").and_then(|v| v.as_str()),
        Some("TIR-21")
    );
    assert_eq!(
        diagnostic.get("category").and_then(|v| v.as_str()),
        Some("tir")
    );
    assert_eq!(
        diagnostic.get("severity").and_then(|v| v.as_str()),
        Some("error")
    );
    assert_eq!(
        diagnostic.get("schema_version").and_then(|v| v.as_str()),
        Some("1.2")
    );
    let span = diagnostic
        .get("span")
        .and_then(|v| v.as_object())
        .expect("span object");
    assert_eq!(
        span.get("file").and_then(|v| v.as_str()),
        Some("TIR-N01.json")
    );
    assert_eq!(span.get("start_line").and_then(|v| v.as_i64()), Some(1));
    assert_eq!(span.get("start_col").and_then(|v| v.as_i64()), Some(1));
    assert!(diagnostic
        .get("rendered")
        .and_then(|v| v.as_str())
        .expect("rendered")
        .starts_with("line 1:1: TIR-21: found "));
}

#[test]
fn cli_output_is_deterministic_and_exits_zero() {
    let dir = fixtures_dir().canonicalize().expect("fixtures dir");
    let compiler_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_tir-verify"))
            .current_dir(&compiler_dir)
            .arg(&dir)
            .output()
            .expect("run tir-verify")
    };
    let first = run();
    let second = run();
    assert!(
        first.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(second.status.success());
    assert_eq!(first.stdout, second.stdout);
    let stdout = String::from_utf8(first.stdout).expect("utf8 stdout");
    assert!(stdout.contains("\"VR-OWN\":\"pass\""));
    assert!(stdout.contains("\"VR-EXH\":\"unsupported\""));
    assert!(stdout.contains("\"VR-ABI\":\"unsupported\""));
    assert!(!stdout.contains("\"VR-OWN\":\"unsupported\""));
    assert!(!stdout.contains("\"absent\""));
    assert_eq!(stdout.lines().count(), 81);
}

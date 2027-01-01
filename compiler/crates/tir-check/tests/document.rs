use std::path::PathBuf;
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../spec/tir/fixtures")
        .join(name)
}

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../spec/tir/fixtures")
}

#[test]
fn document_mode_prints_digest_record_for_valid_document() {
    let output = Command::new(env!("CARGO_BIN_EXE_tir-check"))
        .arg("--document")
        .arg(fixture("TIR-33.json"))
        .output()
        .expect("tir-check runs");
    assert!(output.status.success(), "valid document must exit 0");
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    assert!(stdout.contains("\"canonicalization_version\":\"0.0.9\""));
    assert!(stdout.contains(
        "\"digest\":\"5e32b764f4bf389b2d08eb1f1b05a790f18a8265ca359ae19a34e5c5b5573783\""
    ));
    assert!(stdout.contains("\"hash_algorithm\":\"sha-256\""));
}

#[test]
fn document_mode_exits_one_and_prints_diagnostic_for_invalid_document() {
    let output = Command::new(env!("CARGO_BIN_EXE_tir-check"))
        .arg("--document")
        .arg(fixture("TIR-N22.json"))
        .output()
        .expect("tir-check runs");
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    assert!(
        stdout.starts_with("TIR-21 "),
        "expected diagnostic line, got: {}",
        stdout
    );
}

#[test]
fn fixtures_directory_mode_still_verifies_all_fixtures() {
    let output = Command::new(env!("CARGO_BIN_EXE_tir-check"))
        .arg(fixture_dir())
        .output()
        .expect("tir-check runs");
    assert!(output.status.success(), "fixtures directory must verify");
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    assert!(stdout.contains("50 fixtures verified, 46 negative fixtures rejected, 0 failures"));
}

fn run_json(name: &str) -> (i32, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_tir-check"))
        .arg("--document")
        .arg(fixture(name))
        .arg("--json")
        .output()
        .expect("tir-check runs");
    let code = output.status.code().expect("exit code");
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    (code, stdout)
}

#[test]
fn document_json_mode_valid_prints_ok_true_empty_diagnostics_and_digest() {
    let (code, stdout) = run_json("TIR-33.json");
    assert_eq!(code, 0, "valid document must exit 0: {}", stdout);
    let trimmed = stdout.trim_end_matches('\n');
    assert_eq!(trimmed.lines().count(), 1, "one line JSON: {}", stdout);
    assert!(
        trimmed.starts_with("{\"diagnostic_codes\":[],\"diagnostics\":[],\"digest\":{\"canonicalization_version\":\"0.0.9\","),
        "unexpected json: {}",
        trimmed
    );
    assert!(trimmed.contains("\"ok\":true,\"schema_version\":\"1.2\"}"));
    let parsed = themis_tir::parse_json_strict(trimmed.as_bytes()).expect("JSON parses");
    let map = parsed.as_object().expect("object");
    assert_eq!(
        map.get("diagnostic_codes")
            .and_then(|v| v.as_array())
            .map(|a| a.len()),
        Some(0)
    );
    assert_eq!(
        map.get("diagnostics")
            .and_then(|v| v.as_array())
            .map(|a| a.len()),
        Some(0)
    );
    assert_eq!(map.get("ok").and_then(|v| v.as_bool()), Some(true));
    assert_eq!(
        map.get("schema_version").and_then(|v| v.as_str()),
        Some("1.2")
    );
    assert!(map.get("digest").and_then(|v| v.as_object()).is_some());
}

#[test]
fn document_json_mode_negative_prints_schema_1_1_tir_diagnostic() {
    for (name, code) in [
        ("TIR-N01.json", "TIR-21"),
        ("TIR-N02.json", "TIR-18"),
        ("TIR-N03.json", "TIR-20"),
        ("TIR-N06.json", "TIR-22"),
    ] {
        let (exit, stdout) = run_json(name);
        assert_eq!(exit, 1, "{} must exit 1", name);
        let trimmed = stdout.trim_end_matches('\n');
        assert_eq!(trimmed.lines().count(), 1, "one line JSON: {}", stdout);
        assert!(
            trimmed.starts_with(&format!(
                "{{\"diagnostic_codes\":[\"{}\"],\"diagnostics\":[{{\"actual\":",
                code
            )),
            "unexpected json for {}: {}",
            name,
            trimmed
        );
        assert!(trimmed.contains("\"category\":\"tir\",\"code\":\""));
        assert!(trimmed.contains(&format!("\"code\":\"{}\"", code)));
        assert!(trimmed.contains("\"schema_version\":\"1.2\""));
        assert!(trimmed.contains("\"severity\":\"error\""));
        assert!(trimmed.contains("\"rendered\":\"line 1:1: "));
        assert!(trimmed.ends_with("\"ok\":false,\"schema_version\":\"1.2\"}"));
        assert!(!trimmed.contains("\"digest\""));
        let parsed = themis_tir::parse_json_strict(trimmed.as_bytes()).expect("JSON parses");
        let map = parsed.as_object().expect("object");
        assert_eq!(
            map.get("diagnostic_codes")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
                .and_then(|v| v.as_str()),
            Some(code)
        );
        let diagnostics = map
            .get("diagnostics")
            .and_then(|v| v.as_array())
            .expect("diagnostics array");
        assert_eq!(diagnostics.len(), 1, "{}", name);
        let diagnostic = diagnostics[0].as_object().expect("diagnostic object");
        assert_eq!(diagnostic.get("code").and_then(|v| v.as_str()), Some(code));
        assert_eq!(
            diagnostic.get("category").and_then(|v| v.as_str()),
            Some("tir")
        );
        assert_eq!(
            diagnostic.get("schema_version").and_then(|v| v.as_str()),
            Some("1.2")
        );
        assert_eq!(
            diagnostic.get("severity").and_then(|v| v.as_str()),
            Some("error")
        );
        assert_eq!(diagnostic.get("subject"), Some(&themis_tir::Value::Null));
    }
}

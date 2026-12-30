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
        .arg(fixture("TIR-01.json"))
        .output()
        .expect("tir-check runs");
    assert!(output.status.success(), "valid document must exit 0");
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    assert!(stdout.contains("\"canonicalization_version\":\"0.0.2\""));
    assert!(stdout.contains(
        "\"digest\":\"c83e96e253f726638975bee3da7fd72747693ca498a2299716276bde0f1cb2e9\""
    ));
    assert!(stdout.contains("\"hash_algorithm\":\"sha-256\""));
}

#[test]
fn document_mode_exits_one_and_prints_diagnostic_for_invalid_document() {
    let output = Command::new(env!("CARGO_BIN_EXE_tir-check"))
        .arg("--document")
        .arg(fixture("TIR-N03.json"))
        .output()
        .expect("tir-check runs");
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    assert!(
        stdout.starts_with("TIR-20 "),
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
    assert!(stdout.contains("28 fixtures verified, 14 negative fixtures rejected, 0 failures"));
}

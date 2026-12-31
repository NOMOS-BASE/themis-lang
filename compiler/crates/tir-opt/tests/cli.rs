use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../spec/tir/fixtures")
}

fn binary() -> Command {
    Command::new(env!("CARGO_BIN_EXE_tir-opt"))
}

#[test]
fn cli_version() {
    let output = binary().arg("--version").output().unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout), "tir-opt 0.1.0\n");
}

#[test]
fn cli_single_optimize() {
    let tmp = format!("{}/tir-opt-cli-out.json", env!("CARGO_TARGET_TMPDIR"));
    let fixture = fixtures_dir().join("TIR-05.json");
    let output = binary()
        .arg(&fixture)
        .arg("--out")
        .arg(&tmp)
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"pass_id\":\"tir-opt\""));
    assert!(stdout.contains("\"pass_version\":\"0.1.0\""));
    let written = fs::read(&tmp).unwrap();
    assert!(!written.is_empty());
    assert!(written.starts_with(b"{"));
    fs::remove_file(&tmp).unwrap();
}

#[test]
fn cli_diff_corpus() {
    let output = binary()
        .arg("--diff-corpus")
        .arg(fixtures_dir())
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout.lines().next().unwrap();
    assert!(
        line.starts_with("differential: corpus=49 defect_count=0 duration_ms="),
        "line={}",
        line
    );
}

#[test]
fn cli_fuzz_small() {
    let tmp = format!(
        "{}/tir-opt-cli-fuzz-report.json",
        env!("CARGO_TARGET_TMPDIR")
    );
    let output = binary()
        .arg("--fuzz")
        .arg("--cases")
        .arg("20")
        .arg("--seed")
        .arg("2966")
        .arg("--out")
        .arg(&tmp)
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout.lines().next().unwrap();
    assert!(
        line.starts_with("fuzz: cases=20 defect_count=0 duration_ms="),
        "line={}",
        line
    );
    let report = fs::read_to_string(&tmp).unwrap();
    assert!(report.contains("\"record_kind\":\"preservation_run\""));
    assert!(report.contains("\"defect_count\":0"));
    fs::remove_file(&tmp).unwrap();
}

#[test]
fn cli_diff_corpus_inject_exits_nonzero() {
    let output = binary()
        .arg("--diff-corpus")
        .arg(fixtures_dir())
        .arg("--inject-mismatch")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_ne!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout.lines().next().unwrap();
    assert!(
        line.starts_with("differential: corpus=49 defect_count="),
        "line={}",
        line
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("defect "));
}

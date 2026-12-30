// SPDX-License-Identifier: Apache-2.0

use std::env;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const VALID: &str = "module cli id \"themis.test.cli\" generation 1 aliasing tree_borrows do\n  fn add_one (n: Int) -> Int effects none do\n    ret n add 1\n  end\nend\n";

const BAD: &str = "module cli id \"themis.test.cli\" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects none do\n    ret true\n  end\nend\n";

fn temp_path(name: &str) -> PathBuf {
    env::temp_dir().join(format!(
        "themis-typeck-cli-{}-{}.themis",
        std::process::id(),
        name
    ))
}

fn write_temp(name: &str, source: &str) -> PathBuf {
    let path = temp_path(name);
    fs::write(&path, source).expect("write temp source");
    path
}

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_themis-check"))
        .args(args)
        .output()
        .expect("run themis-check")
}

#[test]
fn cli_json_positive_exit_zero() {
    let path = write_temp("positive", VALID);
    let output = run(&["--json", "--check", path.to_str().unwrap()]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let trimmed = stdout.trim_end();
    assert!(output.status.success());
    assert_eq!(stdout.lines().count(), 1);
    assert!(trimmed.starts_with("{\"diagnostic_codes\":[]"));
    assert!(trimmed.contains("\"ok\":true"));
    assert!(trimmed.contains(
        "\"modules\":[{\"generation_id\":\"1\",\"module_id\":\"themis.test.cli\",\"module_name\":\"cli\"}]"
    ));
    assert!(trimmed.ends_with("\"schema_version\":\"1.0\"}"));
    fs::remove_file(path).ok();
}

#[test]
fn cli_check_type_error_exit_one() {
    let path = write_temp("type-error", BAD);
    let output = run(&["--json", "--check", path.to_str().unwrap()]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout.contains("\"ok\":false"));
    assert!(stdout.contains("\"TYP-RETURN-MISMATCH\""));
    assert!(stdout.contains("\"category\":\"type\""));
    fs::remove_file(path).ok();
}

#[test]
fn cli_without_check_exits_zero_on_error() {
    let path = write_temp("no-check", BAD);
    let output = run(&["--json", path.to_str().unwrap()]);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success());
    assert!(stdout.contains("\"ok\":false"));
    fs::remove_file(path).ok();
}

#[test]
fn cli_unknown_option_exit_two() {
    let output = run(&["--bogus"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr.contains("unknown option"));
}

#[test]
fn cli_missing_file_exit_two() {
    let path = temp_path("missing");
    let output = run(&["--check", path.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn cli_stdin_json_positive() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_themis-check"))
        .args(["--json", "--check", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn themis-check");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(VALID.as_bytes())
        .expect("write stdin");
    let output = child.wait_with_output().expect("wait for themis-check");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success());
    assert!(stdout.contains("\"ok\":true"));
    assert!(stdout.contains("\"module_id\":\"themis.test.cli\""));
}

#[test]
fn cli_plain_output_on_error() {
    let path = write_temp("plain-error", BAD);
    let output = run(&[path.to_str().unwrap()]);
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success());
    assert!(combined.contains("line "));
    assert!(combined.contains("TYP-RETURN-MISMATCH"));
    assert!(combined.contains("error"));
    fs::remove_file(path).ok();
}

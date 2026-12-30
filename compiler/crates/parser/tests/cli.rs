// SPDX-License-Identifier: Apache-2.0

//! `themis-parse --canonical` CLI tests: task JSON input, stdin input and the
//! `--json` `canonical` field (single module string and T4 multi-file object).

mod common;

use std::io::Write;
use std::process::{Command, Stdio};

use common::{canonical_c2_modules, tasks_dir};
use themis_parser::json::parse as parse_json;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_themis-parse")
}

#[test]
fn cli_canonical_file_matches_golden() {
    let task = tasks_dir("pilot").join("T1-W1.json");
    let golden = canonical_c2_modules(&task);
    assert_eq!(golden.len(), 1);
    let output = Command::new(bin())
        .arg("--canonical")
        .arg(&task)
        .output()
        .expect("run themis-parse");
    assert!(output.status.success(), "exit status {:?}", output.status);
    assert_eq!(String::from_utf8(output.stdout).unwrap(), golden[0].source);
    assert!(output.stderr.is_empty(), "stderr bytes must be empty");
}

#[test]
fn cli_canonical_stdin_normalizes_source() {
    let source =
        "module M id \"pkg.demo\" generation 2 aliasing tree_borrows do\n  fn sum (a:Int,b:Int)->Int effects none do\n    ret a  add  b\n  end\nend\n";
    let expected = "module M id \"pkg.demo\" generation 2 aliasing tree_borrows do\n  fn sum (a: Int, b: Int) -> Int effects none do\n    ret a add b\n  end\nend\n";
    let mut child = Command::new(bin())
        .arg("--canonical")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn themis-parse");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "exit status {:?}", output.status);
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
    assert!(output.stderr.is_empty());
}

#[test]
fn cli_canonical_json_field_single_module() {
    let task = tasks_dir("pilot").join("T1-W1.json");
    let golden = canonical_c2_modules(&task);
    let output = Command::new(bin())
        .arg("--json")
        .arg("--canonical")
        .arg(&task)
        .output()
        .expect("run themis-parse");
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    let json = parse_json(text.trim()).expect("valid JSON output");
    assert_eq!(json.get("ok").and_then(|value| value.as_bool()), Some(true));
    assert_eq!(
        json.get("schema_version").and_then(|value| value.as_str()),
        Some("1.1")
    );
    assert_eq!(
        json.get("canonical").and_then(|value| value.as_str()),
        Some(golden[0].source.as_str())
    );
    // Without --canonical the field is absent.
    let output = Command::new(bin())
        .arg("--json")
        .arg(&task)
        .output()
        .expect("run themis-parse");
    let text = String::from_utf8(output.stdout).unwrap();
    let json = parse_json(text.trim()).expect("valid JSON output");
    assert_eq!(
        json.get("schema_version").and_then(|value| value.as_str()),
        Some("1.1")
    );
    assert!(json.get("canonical").is_none());
}

#[test]
fn cli_json_invalid_source_reports_schema_version() {
    let mut child = Command::new(bin())
        .arg("--json")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn themis-parse");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"module M do fn ( end\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    let json = parse_json(text.trim()).expect("valid JSON output");
    assert_eq!(
        json.get("ok").and_then(|value| value.as_bool()),
        Some(false)
    );
    assert_eq!(
        json.get("schema_version").and_then(|value| value.as_str()),
        Some("1.1")
    );
}

#[test]
fn cli_canonical_json_field_multi_file() {
    // A full-corpus T4 task: its golden canonical text uses the canonical
    // `a.b` field-access form (the pilot T4 tasks carry a stale golden with
    // `a. b`, tracked in the A3 block report).
    let task = tasks_dir("full").join("T4-D3.json");
    let golden = canonical_c2_modules(&task);
    assert_eq!(golden.len(), 2);
    let output = Command::new(bin())
        .arg("--json")
        .arg("--canonical")
        .arg(&task)
        .output()
        .expect("run themis-parse");
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    let json = parse_json(text.trim()).expect("valid JSON output");
    let files = json
        .get("canonical")
        .and_then(|value| value.get("files"))
        .and_then(|value| value.as_obj())
        .expect("canonical.files object");
    assert_eq!(files.len(), 2);
    for expected in &golden {
        let actual = files
            .iter()
            .find(|(name, _)| name == &expected.name)
            .and_then(|(_, value)| value.as_str())
            .unwrap_or_else(|| panic!("canonical.files has no {}", expected.name));
        assert_eq!(actual, expected.source, "{} canonical", expected.name);
    }
}

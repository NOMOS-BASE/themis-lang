// SPDX-License-Identifier: Apache-2.0

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use themis_tir::{check_bytes, parse_json_strict, Value};

fn temp_file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("themis-lower-tests-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("temp dir");
    dir.join(name)
}

fn source(items: &str) -> String {
    format!(
        "module t id \"themis.test.cli\" generation 1 aliasing tree_borrows do\n{}\nend\n",
        items
    )
}

fn run_lower(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_themis-lower"))
        .args(args)
        .output()
        .expect("themis-lower runs")
}

const SAMPLE: &str = r#"  record point { x: Int, y: Int }
  enum choice { first, second(Int) }
  fn identity[t] (v: t) -> t effects none do
    ret v
  end
  fn pick (c: choice) -> Int effects none do
    let p: point = { x: 1, y: 2 }
    let a: Int = identity(p.x)
    ret match c { first -> a, second(n) -> n add a }
  end"#;

#[test]
fn cli_json_output_is_canonical_valid_tir() {
    let input = temp_file("sample.themis");
    fs::write(&input, source(SAMPLE)).expect("write input");
    let output = run_lower(&[
        "--json",
        "--source-revision",
        "cli:json",
        input.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = output.stdout;
    let document = parse_json_strict(&stdout).expect("json parses");
    let value: &Value = document.get("tir_schema_version").expect("version");
    assert_eq!(value.as_str(), Some("0.0.2"));
    assert_eq!(
        document.get("source_revision").and_then(Value::as_str),
        Some("cli:json")
    );
    // Written to a file the document must pass the canonical TIR byte check.
    let doc_path = temp_file("sample.tir.json");
    fs::write(&doc_path, &stdout).expect("write document");
    let bytes = fs::read(&doc_path).expect("read document");
    let checked = check_bytes("sample.tir.json", &bytes).expect("valid canonical TIR");
    assert_eq!(checked.digest_record.hash_algorithm.as_str(), "sha-256");
    let _ = fs::remove_file(&input);
    let _ = fs::remove_file(&doc_path);
}

#[test]
fn cli_hash_and_default_digest_are_deterministic() {
    let input = temp_file("determinism.themis");
    fs::write(&input, source(SAMPLE)).expect("write input");
    let path = input.to_str().unwrap();
    let first = run_lower(&["--hash", path]);
    let second = run_lower(&["--hash", path]);
    assert_eq!(first.status.code(), Some(0));
    assert_eq!(second.status.code(), Some(0));
    assert_eq!(first.stdout, second.stdout);
    let text = String::from_utf8(first.stdout.clone()).expect("utf8");
    assert!(text.contains("\"hash_algorithm\":\"sha-256\""));
    assert!(text.contains("\"canonicalization_version\":\"0.0.2\""));

    let default = run_lower(&[path]);
    assert_eq!(default.status.code(), Some(0));
    let default_text = String::from_utf8(default.stdout).expect("utf8");
    assert!(default_text.starts_with("ok "));
    let digest = default_text.trim_end().trim_start_matches("ok ");
    assert_eq!(digest.len(), 64);
    assert!(digest
        .chars()
        .all(|ch| ch.is_ascii_hexdigit() && !ch.is_ascii_uppercase()));
    assert!(text.contains(&format!("\"digest\":\"{}\"", digest)));
    let _ = fs::remove_file(&input);
}

#[test]
fn cli_type_error_exits_one_with_typ_code() {
    let input = temp_file("bad.themis");
    fs::write(
        &input,
        source("  fn f () -> Int effects none do\n    ret true\n  end"),
    )
    .expect("write input");
    let output = run_lower(&[input.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).expect("utf8");
    assert!(stderr.contains("TYP-"), "stderr was: {}", stderr);
    let _ = fs::remove_file(&input);
}

#[test]
fn cli_load_construct_emits_valid_unsupported_marker_document() {
    let input = temp_file("load.themis");
    fs::write(
        &input,
        source(
            "  fn f () -> Unit effects io do\n    load \"themis.ext.mod\"\n    unload ext_mod\n    ret unit\n  end",
        ),
    )
    .expect("write input");
    let output = run_lower(&["--json", input.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = output.stdout;
    let text = String::from_utf8(stdout.clone()).expect("utf8");
    assert!(text.contains("\"kind\":\"unsupported_construct\""));
    assert!(text.contains("\"construct\":\"load\""));
    assert!(text.contains("\"source_text\":\"unload ext_mod\""));
    check_bytes("load.tir.json", &stdout).expect("document validates");
    let _ = fs::remove_file(&input);
}

#[test]
fn cli_usage_errors_exit_two() {
    let output = run_lower(&["--json", "--hash", "-"]);
    assert_eq!(output.status.code(), Some(2));
    let output = run_lower(&["--definitely-not-a-flag"]);
    assert_eq!(output.status.code(), Some(2));
    let output = run_lower(&["/nonexistent/themis/file.themis"]);
    assert_eq!(output.status.code(), Some(2));
}

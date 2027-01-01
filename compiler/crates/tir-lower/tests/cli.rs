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
    assert_eq!(value.as_str(), Some("0.0.9"));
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
    assert!(text.contains("\"canonicalization_version\":\"0.0.9\""));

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
            "  fn f () -> Unit effects filesystem do\n    load \"themis.ext.mod\"\n    unload ext_mod\n    ret unit\n  end",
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

fn run_print(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_themis-print"))
        .args(args)
        .output()
        .expect("themis-print runs")
}

#[test]
fn cli_print_round_trips_to_same_tir_digest() {
    let input = temp_file("print-sample.themis");
    fs::write(&input, source(SAMPLE)).expect("write input");
    let source_path = input.to_str().unwrap();
    let lowered = run_lower(&["--json", "--source-revision", "cli:print", source_path]);
    assert_eq!(lowered.status.code(), Some(0));
    let tir_path = temp_file("print-sample.tir.json");
    fs::write(&tir_path, &lowered.stdout).expect("write tir");

    let printed = run_print(&[tir_path.to_str().unwrap()]);
    assert_eq!(printed.status.code(), Some(0));
    assert!(printed.stderr.is_empty());
    let printed_text = String::from_utf8(printed.stdout).expect("utf8");
    assert!(printed_text.ends_with('\n'));
    let parsed = themis_parser::parse_module(printed_text.as_bytes(), "printed.themis");
    assert!(parsed.ok, "diagnostics: {:?}", parsed.diagnostics);
    let module = parsed.module.expect("module");
    assert_eq!(themis_parser::canonical_text(&module), printed_text);

    let printed_path = temp_file("print-sample.printed.themis");
    fs::write(&printed_path, &printed_text).expect("write printed");
    let original_hash = run_lower(&["--hash", "--source-revision", "cli:print", source_path]);
    let printed_hash = run_lower(&[
        "--hash",
        "--source-revision",
        "cli:print",
        printed_path.to_str().unwrap(),
    ]);
    assert_eq!(original_hash.status.code(), Some(0));
    assert_eq!(printed_hash.status.code(), Some(0));
    assert_eq!(original_hash.stdout, printed_hash.stdout);

    let stdin_output = Command::new(env!("CARGO_BIN_EXE_themis-print"))
        .arg("-")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            child
                .stdin
                .take()
                .expect("stdin")
                .write_all(&lowered.stdout)?;
            child.wait_with_output()
        })
        .expect("stdin print");
    assert_eq!(stdin_output.status.code(), Some(0));
    assert_eq!(stdin_output.stdout, printed_text.as_bytes());

    let _ = fs::remove_file(&input);
    let _ = fs::remove_file(&tir_path);
    let _ = fs::remove_file(&printed_path);
}

#[test]
fn cli_print_rejects_bad_json_and_invalid_tir() {
    let bad_json = temp_file("print-bad-json.json");
    fs::write(&bad_json, b"{").expect("write bad json");
    let output = run_print(&[bad_json.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).expect("utf8");
    assert!(
        stderr.starts_with("themis-print: "),
        "stderr was: {}",
        stderr
    );

    let bad_tir = temp_file("print-bad-tir.json");
    fs::write(&bad_tir, b"{}").expect("write bad tir");
    let output = run_print(&[bad_tir.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).expect("utf8");
    assert!(
        stderr.starts_with("themis-print: "),
        "stderr was: {}",
        stderr
    );

    let _ = fs::remove_file(&bad_json);
    let _ = fs::remove_file(&bad_tir);
}

#[test]
fn cli_print_usage_errors_exit_two() {
    let output = run_print(&[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let output = run_print(&["--definitely-not-a-flag"]);
    assert_eq!(output.status.code(), Some(2));
    let output = run_print(&["/nonexistent/themis/document.json"]);
    assert_eq!(output.status.code(), Some(2));
    let help = run_print(&["--help"]);
    assert_eq!(help.status.code(), Some(0));
    assert!(String::from_utf8(help.stdout)
        .expect("utf8")
        .contains("usage: themis-print"));
}

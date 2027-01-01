// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::io::{Cursor, Write};
use std::process::{Command, Stdio};

use themis_lsp::{
    handle_message_log, read_message, write_message, Action, DocumentStore, ServerState,
};
use themis_tir::{parse_json_strict, Value};

const URI: &str = "file:///tmp/themis-lsp-diag.themis";

fn obj(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (k, v) in pairs {
        map.insert(k.to_string(), v);
    }
    Value::Object(map)
}

fn module(items: &str) -> String {
    format!(
        "module t id \"themis.test.m\" generation 1 aliasing tree_borrows do\n{}\nend\n",
        items
    )
}

fn syntax_error_program() -> String {
    module(
        r#"  fn f (cell: atomic Int) -> Int effects none do
    let old: Int = atomic acquire load cell
    ret old
  end"#,
    )
}

fn valid_program() -> String {
    module(
        r#"  fn f () -> Int effects none do
    ret 1
  end"#,
    )
}

fn type_error_program() -> String {
    module(
        r#"  fn f () -> Int effects none do
    let x: Int = true
    ret x
  end"#,
    )
}

fn initialize_msg() -> Value {
    obj(vec![
        ("jsonrpc", Value::String("2.0".to_string())),
        ("id", Value::Int(1)),
        ("method", Value::String("initialize".to_string())),
    ])
}

fn did_open(uri: &str, version: i64, text: &str) -> Value {
    obj(vec![
        ("jsonrpc", Value::String("2.0".to_string())),
        ("method", Value::String("textDocument/didOpen".to_string())),
        (
            "params",
            obj(vec![(
                "textDocument",
                obj(vec![
                    ("uri", Value::String(uri.to_string())),
                    ("languageId", Value::String("themis".to_string())),
                    ("version", Value::Int(version)),
                    ("text", Value::String(text.to_string())),
                ]),
            )]),
        ),
    ])
}

fn did_change_full(uri: &str, version: i64, text: &str) -> Value {
    obj(vec![
        ("jsonrpc", Value::String("2.0".to_string())),
        (
            "method",
            Value::String("textDocument/didChange".to_string()),
        ),
        (
            "params",
            obj(vec![
                (
                    "textDocument",
                    obj(vec![
                        ("uri", Value::String(uri.to_string())),
                        ("version", Value::Int(version)),
                    ]),
                ),
                (
                    "contentChanges",
                    Value::Array(vec![obj(vec![("text", Value::String(text.to_string()))])]),
                ),
            ]),
        ),
    ])
}

fn did_change_with_range(uri: &str, version: i64, text: &str) -> Value {
    obj(vec![
        ("jsonrpc", Value::String("2.0".to_string())),
        (
            "method",
            Value::String("textDocument/didChange".to_string()),
        ),
        (
            "params",
            obj(vec![
                (
                    "textDocument",
                    obj(vec![
                        ("uri", Value::String(uri.to_string())),
                        ("version", Value::Int(version)),
                    ]),
                ),
                (
                    "contentChanges",
                    Value::Array(vec![obj(vec![
                        (
                            "range",
                            parse_json_strict(
                                br#"{"start":{"line":0,"character":0},"end":{"line":0,"character":0}}"#,
                            )
                            .unwrap(),
                        ),
                        ("text", Value::String(text.to_string())),
                    ])]),
                ),
            ]),
        ),
    ])
}

fn did_close(uri: &str) -> Value {
    obj(vec![
        ("jsonrpc", Value::String("2.0".to_string())),
        ("method", Value::String("textDocument/didClose".to_string())),
        (
            "params",
            obj(vec![(
                "textDocument",
                obj(vec![("uri", Value::String(uri.to_string()))]),
            )]),
        ),
    ])
}

fn initialized_state() -> ServerState {
    ServerState {
        initialized: true,
        shutdown: false,
        documents: DocumentStore::default(),
        ..ServerState::default()
    }
}

fn send(state: &mut ServerState, msg: &Value) -> (Action, String) {
    let mut log = Vec::new();
    let action = handle_message_log(state, msg, &mut log);
    (action, String::from_utf8(log).unwrap())
}

fn expect_notify(action: Action) -> Value {
    match action {
        Action::Notify(value) => value,
        other => panic!("expected notification, got {other:?}"),
    }
}

fn publish_params(value: &Value) -> &Value {
    assert_eq!(
        value.get("method").and_then(Value::as_str),
        Some("textDocument/publishDiagnostics")
    );
    value.get("params").expect("publish params")
}

fn diagnostics_of(value: &Value) -> &Vec<Value> {
    publish_params(value)
        .get("diagnostics")
        .and_then(Value::as_array)
        .expect("diagnostics array")
}

#[test]
fn did_open_valid_empty_diagnostics() {
    let mut state = initialized_state();
    let (action, log) = send(&mut state, &did_open(URI, 1, &valid_program()));
    assert!(log.is_empty(), "unexpected log: {log}");
    let msg = expect_notify(action);
    let params = publish_params(&msg);
    assert_eq!(params.get("uri").and_then(Value::as_str), Some(URI));
    assert_eq!(params.get("version").and_then(Value::as_i64), Some(1));
    assert!(diagnostics_of(&msg).is_empty());
    assert!(state.documents.get(URI).is_some());
}

#[test]
fn did_open_syntax_error_range_and_fields() {
    let mut state = initialized_state();
    let (action, _) = send(&mut state, &did_open(URI, 1, &syntax_error_program()));
    let msg = expect_notify(action);
    let diags = diagnostics_of(&msg);
    assert!(!diags.is_empty());
    let d = &diags[0];
    let code = d.get("code").and_then(Value::as_str).unwrap();
    assert!(code.starts_with("SYN-"), "code was {code}");
    assert_eq!(d.get("severity").and_then(Value::as_i64), Some(1));
    assert_eq!(d.get("source").and_then(Value::as_str), Some("themis-lang"));
    // Program line 3 (index 2): "    let old: Int = atomic acquire load cell"
    // The `acquire` token starts at zero-based character 26 and is 7 bytes long.
    let expected_range = parse_json_strict(
        br#"{"start":{"line":2,"character":26},"end":{"line":2,"character":33}}"#,
    )
    .unwrap();
    assert_eq!(d.get("range"), Some(&expected_range));
    let src = syntax_error_program();
    let line = src.lines().nth(2).unwrap();
    assert!(line[26..].starts_with("acquire"));
}

#[test]
fn did_change_fixes_syntax_error() {
    let mut state = initialized_state();
    let _ = send(&mut state, &did_open(URI, 1, &syntax_error_program()));
    let (action, _) = send(&mut state, &did_change_full(URI, 2, &valid_program()));
    let msg = expect_notify(action);
    let params = publish_params(&msg);
    assert_eq!(params.get("version").and_then(Value::as_i64), Some(2));
    assert!(diagnostics_of(&msg).is_empty());
}

#[test]
fn did_change_introduces_type_error() {
    let mut state = initialized_state();
    let _ = send(&mut state, &did_open(URI, 1, &valid_program()));
    let (action, _) = send(&mut state, &did_change_full(URI, 2, &type_error_program()));
    let msg = expect_notify(action);
    assert_eq!(
        publish_params(&msg).get("version").and_then(Value::as_i64),
        Some(2)
    );
    let codes: Vec<String> = diagnostics_of(&msg)
        .iter()
        .filter_map(|d| d.get("code").and_then(Value::as_str).map(str::to_string))
        .collect();
    assert!(
        codes.iter().any(|c| c.starts_with("TYP-")),
        "codes: {codes:?}"
    );
}

#[test]
fn did_close_publishes_empty_and_change_after_close_ignored() {
    let mut state = initialized_state();
    let _ = send(&mut state, &did_open(URI, 2, &syntax_error_program()));
    let (action, _) = send(&mut state, &did_close(URI));
    let msg = expect_notify(action);
    let params = publish_params(&msg);
    assert_eq!(params.get("uri").and_then(Value::as_str), Some(URI));
    assert_eq!(params.get("version").and_then(Value::as_i64), Some(2));
    assert!(diagnostics_of(&msg).is_empty());
    assert!(state.documents.get(URI).is_none());

    let (action, log) = send(&mut state, &did_change_full(URI, 3, &valid_program()));
    assert!(matches!(action, Action::None));
    assert!(!log.is_empty());
}

#[test]
fn two_uris_are_independent() {
    let uri_a = "file:///tmp/themis-lsp-a.themis";
    let uri_b = "file:///tmp/themis-lsp-b.themis";
    let mut state = initialized_state();

    let (a_open, _) = send(&mut state, &did_open(uri_a, 1, &syntax_error_program()));
    let a_msg = expect_notify(a_open);
    assert_eq!(
        publish_params(&a_msg).get("uri").and_then(Value::as_str),
        Some(uri_a)
    );
    assert!(!diagnostics_of(&a_msg).is_empty());

    let (b_open, _) = send(&mut state, &did_open(uri_b, 1, &valid_program()));
    let b_msg = expect_notify(b_open);
    assert_eq!(
        publish_params(&b_msg).get("uri").and_then(Value::as_str),
        Some(uri_b)
    );
    assert!(diagnostics_of(&b_msg).is_empty());

    let (a_change, _) = send(&mut state, &did_change_full(uri_a, 2, &valid_program()));
    let a_msg = expect_notify(a_change);
    let a_params = publish_params(&a_msg);
    assert_eq!(a_params.get("uri").and_then(Value::as_str), Some(uri_a));
    assert_eq!(a_params.get("version").and_then(Value::as_i64), Some(2));
    assert!(diagnostics_of(&a_msg).is_empty());
    assert_eq!(state.documents.get(uri_b).unwrap().version, 1);
    assert_eq!(state.documents.get(uri_b).unwrap().text, valid_program());

    let (b_change, _) = send(
        &mut state,
        &did_change_full(uri_b, 2, &type_error_program()),
    );
    let b_msg = expect_notify(b_change);
    let b_params = publish_params(&b_msg);
    assert_eq!(b_params.get("uri").and_then(Value::as_str), Some(uri_b));
    assert_eq!(b_params.get("version").and_then(Value::as_i64), Some(2));
    assert!(state.documents.get(uri_a).unwrap().version == 2);
}

#[test]
fn non_ascii_source_publishes_then_valid_open_works() {
    let mut state = initialized_state();
    let non_ascii = module(
        r#"  fn f () -> Int effects none do
    let x: Int = "héllo"
    ret x
  end"#,
    );
    let (action, _) = send(&mut state, &did_open(URI, 1, &non_ascii));
    let msg = expect_notify(action);
    assert_eq!(
        publish_params(&msg).get("uri").and_then(Value::as_str),
        Some(URI)
    );

    let other = "file:///tmp/themis-lsp-other.themis";
    let (action, _) = send(&mut state, &did_open(other, 1, &valid_program()));
    let msg = expect_notify(action);
    assert!(diagnostics_of(&msg).is_empty());
}

#[test]
fn empty_text_publishes() {
    let mut state = initialized_state();
    let (action, _) = send(&mut state, &did_open(URI, 1, ""));
    let msg = expect_notify(action);
    assert_eq!(
        publish_params(&msg).get("uri").and_then(Value::as_str),
        Some(URI)
    );
}

#[test]
fn non_file_uri_ignored_with_log() {
    let mut state = initialized_state();
    let (action, log) = send(&mut state, &did_open("untitled:foo", 1, &valid_program()));
    assert!(matches!(action, Action::None));
    assert!(!log.is_empty());
    assert!(state.documents.get("untitled:foo").is_none());
}

#[test]
fn percent_encoded_file_uri_decoded_in_store() {
    let mut state = initialized_state();
    let uri = "file:///tmp/themis%20lsp/a.themis";
    let (action, _) = send(&mut state, &did_open(uri, 1, &valid_program()));
    let _ = expect_notify(action);
    assert_eq!(
        state.documents.get(uri).unwrap().fs_path,
        "/tmp/themis lsp/a.themis"
    );
}

#[test]
fn did_change_with_range_skipped() {
    let mut state = initialized_state();
    let _ = send(&mut state, &did_open(URI, 1, &valid_program()));
    let (action, log) = send(&mut state, &did_change_with_range(URI, 2, &valid_program()));
    assert!(matches!(action, Action::None));
    assert!(!log.is_empty());
    assert_eq!(state.documents.get(URI).unwrap().version, 1);
}

#[test]
fn did_change_unopened_uri_ignored() {
    let mut state = initialized_state();
    let (action, log) = send(&mut state, &did_change_full(URI, 2, &valid_program()));
    assert!(matches!(action, Action::None));
    assert!(!log.is_empty());
}

fn frame_to_bytes(value: &Value) -> Vec<u8> {
    let mut buf = Vec::new();
    write_message(&mut buf, value).unwrap();
    buf
}

#[test]
fn binary_e2e_document_sync() {
    let mut input = Vec::new();
    input.extend(frame_to_bytes(&initialize_msg()));
    input.extend(frame_to_bytes(&obj(vec![
        ("jsonrpc", Value::String("2.0".to_string())),
        ("method", Value::String("initialized".to_string())),
    ])));
    input.extend(frame_to_bytes(&did_open(URI, 1, &syntax_error_program())));
    input.extend(frame_to_bytes(&did_change_full(URI, 2, &valid_program())));
    input.extend(frame_to_bytes(&did_close(URI)));
    input.extend(frame_to_bytes(&obj(vec![
        ("jsonrpc", Value::String("2.0".to_string())),
        ("id", Value::Int(2)),
        ("method", Value::String("shutdown".to_string())),
    ])));
    input.extend(frame_to_bytes(&obj(vec![
        ("jsonrpc", Value::String("2.0".to_string())),
        ("method", Value::String("exit".to_string())),
    ])));

    let mut child = Command::new(env!("CARGO_BIN_EXE_themis-lsp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&input).unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));

    let mut cursor = Cursor::new(output.stdout);
    let first = read_message(&mut cursor).unwrap().unwrap();
    assert_eq!(first.get("id").and_then(Value::as_i64), Some(1));
    assert!(first.get("result").is_some());

    let publish_v1 = read_message(&mut cursor).unwrap().unwrap();
    let p1 = publish_params(&publish_v1);
    assert_eq!(p1.get("uri").and_then(Value::as_str), Some(URI));
    assert_eq!(p1.get("version").and_then(Value::as_i64), Some(1));
    let p1_diags = diagnostics_of(&publish_v1);
    assert!(!p1_diags.is_empty());
    assert!(p1_diags.iter().any(|d| {
        d.get("code")
            .and_then(Value::as_str)
            .map(|c| c.starts_with("SYN-"))
            .unwrap_or(false)
    }));

    let publish_v2 = read_message(&mut cursor).unwrap().unwrap();
    let p2 = publish_params(&publish_v2);
    assert_eq!(p2.get("uri").and_then(Value::as_str), Some(URI));
    assert_eq!(p2.get("version").and_then(Value::as_i64), Some(2));
    assert!(diagnostics_of(&publish_v2).is_empty());

    let publish_close = read_message(&mut cursor).unwrap().unwrap();
    let pc = publish_params(&publish_close);
    assert_eq!(pc.get("uri").and_then(Value::as_str), Some(URI));
    assert_eq!(pc.get("version").and_then(Value::as_i64), Some(2));
    assert!(diagnostics_of(&publish_close).is_empty());

    let shutdown_resp = read_message(&mut cursor).unwrap().unwrap();
    assert_eq!(shutdown_resp.get("id").and_then(Value::as_i64), Some(2));
    assert_eq!(shutdown_resp.get("result"), Some(&Value::Null));
    assert_eq!(read_message(&mut cursor).unwrap(), None);
}

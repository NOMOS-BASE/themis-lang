// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::io::{Cursor, Write};
use std::process::{Command, Stdio};

use themis_lsp::{handle_message, read_message, serve, Action, ServerState};
use themis_tir::{parse_json_strict, Value};

fn json(text: &str) -> Value {
    parse_json_strict(text.as_bytes()).unwrap()
}

fn frame(body: &str) -> Vec<u8> {
    format!("Content-Length: {}\r\n\r\n{}", body.len(), body).into_bytes()
}

fn respond(state: &mut ServerState, msg: &str) -> Value {
    match handle_message(state, &json(msg)) {
        Action::Respond(value) => value,
        other => panic!("expected response, got {other:?}"),
    }
}

#[test]
fn initialize_response() {
    let mut state = ServerState::default();
    let v = respond(
        &mut state,
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#,
    );
    assert_eq!(v.get("jsonrpc").and_then(Value::as_str), Some("2.0"));
    assert_eq!(v.get("id").and_then(Value::as_i64), Some(1));
    let result = v.get("result").unwrap();
    assert_eq!(
        result
            .get("capabilities")
            .and_then(|c| c.get("textDocumentSync"))
            .and_then(Value::as_i64),
        Some(1)
    );
    let info = result.get("serverInfo").unwrap();
    assert_eq!(info.get("name").and_then(Value::as_str), Some("themis-lsp"));
    assert_eq!(info.get("version").and_then(Value::as_str), Some("0.0.1"));
    assert!(state.initialized);
}

#[test]
fn request_before_initialize() {
    let mut state = ServerState::default();
    let v = respond(
        &mut state,
        r#"{"jsonrpc":"2.0","id":7,"method":"textDocument/foo"}"#,
    );
    assert_eq!(
        v.get("error")
            .and_then(|e| e.get("code"))
            .and_then(Value::as_i64),
        Some(-32002)
    );
    assert_eq!(v.get("id").and_then(Value::as_i64), Some(7));
}

#[test]
fn second_initialize_rejected() {
    let mut state = ServerState::default();
    let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#;
    respond(&mut state, init);
    let v = respond(&mut state, init);
    assert_eq!(
        v.get("error")
            .and_then(|e| e.get("code"))
            .and_then(Value::as_i64),
        Some(-32600)
    );
}

#[test]
fn unknown_request_method() {
    let mut state = ServerState {
        initialized: true,
        shutdown: false,
        ..ServerState::default()
    };
    let v = respond(&mut state, r#"{"jsonrpc":"2.0","id":3,"method":"bogus"}"#);
    assert_eq!(
        v.get("error")
            .and_then(|e| e.get("code"))
            .and_then(Value::as_i64),
        Some(-32601)
    );
}

#[test]
fn unknown_notification_ignored() {
    let mut state = ServerState {
        initialized: true,
        shutdown: false,
        ..ServerState::default()
    };
    let action = handle_message(&mut state, &json(r#"{"jsonrpc":"2.0","method":"bogus"}"#));
    assert!(matches!(action, Action::None));
}

#[test]
fn malformed_json_through_serve() {
    let input = b"Content-Length: 3\r\n\r\n{ ]";
    let mut out = Vec::new();
    let mut log = Vec::new();
    let rc = serve(Cursor::new(&input[..]), &mut out, &mut log);
    assert_eq!(rc, 0);
    let mut cursor = Cursor::new(out);
    let value = read_message(&mut cursor).unwrap().unwrap();
    assert_eq!(value.get("id"), Some(&Value::Null));
    let err = value.get("error").unwrap();
    assert_eq!(err.get("code").and_then(Value::as_i64), Some(-32700));
}

#[test]
fn shutdown_and_exit() {
    let mut state = ServerState {
        initialized: true,
        shutdown: false,
        ..ServerState::default()
    };
    let v = respond(
        &mut state,
        r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#,
    );
    assert_eq!(v.get("result"), Some(&Value::Null));
    assert!(state.shutdown);
    let action = handle_message(&mut state, &json(r#"{"jsonrpc":"2.0","method":"exit"}"#));
    assert!(matches!(action, Action::Exit(0)));
}

#[test]
fn exit_before_shutdown() {
    let mut state = ServerState::default();
    let action = handle_message(&mut state, &json(r#"{"jsonrpc":"2.0","method":"exit"}"#));
    assert!(matches!(action, Action::Exit(1)));
}

#[test]
fn invalid_messages() {
    let mut state = ServerState::default();
    let cases = [
        (Value::Array(Vec::new()), Value::Null),
        (json(r#"{"method":"initialize"}"#), Value::Null),
        (json(r#"{"jsonrpc":"2.0","id":1}"#), Value::Int(1)),
    ];
    for (msg, expected_id) in cases {
        match handle_message(&mut state, &msg) {
            Action::Respond(v) => {
                assert_eq!(v.get("id"), Some(&expected_id));
                assert_eq!(
                    v.get("error")
                        .and_then(|e| e.get("code"))
                        .and_then(Value::as_i64),
                    Some(-32600)
                );
            }
            other => panic!("expected error response, got {other:?}"),
        }
    }
}

#[test]
fn full_in_process_session() {
    let mut input = Vec::new();
    input.extend(frame(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#));
    input.extend(frame(r#"{"jsonrpc":"2.0","method":"initialized"}"#));
    input.extend(frame(r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#));
    input.extend(frame(r#"{"jsonrpc":"2.0","method":"exit"}"#));
    let mut out = Vec::new();
    let mut log = Vec::new();
    let rc = serve(Cursor::new(input), &mut out, &mut log);
    assert_eq!(rc, 0);
    assert!(log.is_empty());
    let mut cursor = Cursor::new(out);
    let first = read_message(&mut cursor).unwrap().unwrap();
    assert_eq!(first.get("id").and_then(Value::as_i64), Some(1));
    assert!(first.get("result").is_some());
    let second = read_message(&mut cursor).unwrap().unwrap();
    assert_eq!(second.get("id").and_then(Value::as_i64), Some(2));
    assert_eq!(second.get("result"), Some(&Value::Null));
    assert_eq!(read_message(&mut cursor).unwrap(), None);
}

#[test]
fn binary_session() {
    let mut input = Vec::new();
    input.extend(frame(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#));
    input.extend(frame(r#"{"jsonrpc":"2.0","method":"initialized"}"#));
    input.extend(frame(r#"{"jsonrpc":"2.0","id":2,"method":"shutdown"}"#));
    input.extend(frame(r#"{"jsonrpc":"2.0","method":"exit"}"#));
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
    let second = read_message(&mut cursor).unwrap().unwrap();
    assert_eq!(second.get("id").and_then(Value::as_i64), Some(2));
    assert_eq!(second.get("result"), Some(&Value::Null));
    assert_eq!(read_message(&mut cursor).unwrap(), None);
}

#[test]
fn binary_exit_without_shutdown() {
    let input = frame(r#"{"jsonrpc":"2.0","method":"exit"}"#);
    let mut child = Command::new(env!("CARGO_BIN_EXE_themis-lsp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&input).unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn binary_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_themis-lsp"))
        .arg("--version")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "themis-lsp 0.0.1\n"
    );
}

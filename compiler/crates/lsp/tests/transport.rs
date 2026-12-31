// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::io::Cursor;

use themis_lsp::{read_message, write_message, FrameError};
use themis_tir::{parse_json_strict, Value};

fn json(text: &str) -> Value {
    parse_json_strict(text.as_bytes()).unwrap()
}

fn frame(body: &str) -> Vec<u8> {
    format!("Content-Length: {}\r\n\r\n{}", body.len(), body).into_bytes()
}

#[test]
fn pipelined_frames() {
    let mut buf = frame(r#"{"a":1}"#);
    buf.extend(frame(r#"{"b":2}"#));
    let mut cursor = Cursor::new(buf);
    assert_eq!(read_message(&mut cursor).unwrap(), Some(json(r#"{"a":1}"#)));
    assert_eq!(read_message(&mut cursor).unwrap(), Some(json(r#"{"b":2}"#)));
    assert_eq!(read_message(&mut cursor).unwrap(), None);
}

#[test]
fn extra_header_ignored() {
    let buf =
        b"Content-Type: application/vscode-jsonrpc; charset=utf-8\r\nContent-Length: 2\r\n\r\n{}";
    let mut cursor = Cursor::new(&buf[..]);
    assert_eq!(read_message(&mut cursor).unwrap(), Some(json("{}")));
}

#[test]
fn missing_content_length() {
    let buf = b"Content-Type: application/json\r\n\r\n{}";
    let mut cursor = Cursor::new(&buf[..]);
    assert!(matches!(
        read_message(&mut cursor),
        Err(FrameError::MissingContentLength)
    ));
}

#[test]
fn clean_eof() {
    let mut cursor = Cursor::new(Vec::new());
    assert_eq!(read_message(&mut cursor).unwrap(), None);
}

#[test]
fn write_is_canonical_and_round_trips() {
    let mut value_obj = std::collections::BTreeMap::new();
    value_obj.insert("b".to_string(), Value::Int(2));
    value_obj.insert("a".to_string(), Value::Int(1));
    let value = Value::Object(value_obj);
    let mut out = Vec::new();
    write_message(&mut out, &value).unwrap();
    assert_eq!(out, b"Content-Length: 13\r\n\r\n{\"a\":1,\"b\":2}");
    let mut cursor = Cursor::new(out);
    assert_eq!(read_message(&mut cursor).unwrap(), Some(value));
}

#[test]
fn non_numeric_content_length() {
    let buf = b"Content-Length: abc\r\n\r\n{}";
    let mut cursor = Cursor::new(&buf[..]);
    assert!(matches!(
        read_message(&mut cursor),
        Err(FrameError::InvalidContentLength)
    ));
}

#[test]
fn malformed_json_body() {
    let buf = b"Content-Length: 3\r\n\r\n{ ]";
    let mut cursor = Cursor::new(&buf[..]);
    assert!(matches!(
        read_message(&mut cursor),
        Err(FrameError::InvalidJson(_))
    ));
}

#[test]
fn truncated_body() {
    let buf = b"Content-Length: 5\r\n\r\n{}";
    let mut cursor = Cursor::new(&buf[..]);
    assert!(matches!(
        read_message(&mut cursor),
        Err(FrameError::IncompleteBody)
    ));
}

// SPDX-License-Identifier: Apache-2.0
//! Small JSON helpers shared by the distributed runtime records.

use std::collections::BTreeMap;

use themis_tir::{canonical_json, parse_json_strict, Value};

use crate::error::{DistError, Result, DIST_ERR_SCHEMA};

pub fn obj(entries: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in entries {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

pub fn schema(message: impl Into<String>) -> DistError {
    DistError::new(DIST_ERR_SCHEMA, message)
}

pub fn need_str<'a>(value: &'a Value, key: &str, ctx: &str) -> Result<&'a str> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| schema(format!("{}: missing or non-string member '{}'", ctx, key)))
}

pub fn need_value<'a>(value: &'a Value, key: &str, ctx: &str) -> Result<&'a Value> {
    value
        .get(key)
        .ok_or_else(|| schema(format!("{}: missing member '{}'", ctx, key)))
}

pub fn need_bool(value: &Value, key: &str, ctx: &str) -> Result<bool> {
    need_value(value, key, ctx)?
        .as_bool()
        .ok_or_else(|| schema(format!("{}: member '{}' must be a boolean", ctx, key)))
}

pub fn need_u64(value: &Value, key: &str, ctx: &str) -> Result<u64> {
    let number = need_value(value, key, ctx)?
        .as_i64()
        .ok_or_else(|| schema(format!("{}: member '{}' must be an integer", ctx, key)))?;
    if number < 0 {
        return Err(schema(format!(
            "{}: member '{}' must be a non-negative integer",
            ctx, key
        )));
    }
    Ok(number as u64)
}

pub fn check_closed(value: &Value, allowed: &[&str], ctx: &str) -> Result<()> {
    let map = value
        .as_object()
        .ok_or_else(|| schema(format!("{}: expected JSON object", ctx)))?;
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(schema(format!("{}: unknown member '{}'", ctx, key)));
        }
    }
    Ok(())
}

pub fn parse_json(bytes: &[u8]) -> Result<Value> {
    parse_json_strict(bytes).map_err(|e| schema(format!("JSON error: {}", e)))
}

pub fn canonical(value: &Value) -> Result<Vec<u8>> {
    canonical_json(value).map_err(|e| schema(format!("canonicalization failed: {}", e)))
}

pub fn canonical_string(value: &Value) -> Result<String> {
    let bytes = canonical(value)?;
    String::from_utf8(bytes).map_err(|e| schema(format!("canonical JSON is not UTF-8: {}", e)))
}

pub fn is_ascii_non_empty(text: &str) -> bool {
    !text.is_empty() && text.is_ascii()
}

/// `^[a-z][a-z0-9_-]*$` with a length bound.
pub fn is_caller_id(text: &str) -> bool {
    if text.is_empty() || text.len() > 32 {
        return false;
    }
    let mut bytes = text.bytes();
    match bytes.next() {
        Some(first) if first.is_ascii_lowercase() => {}
        _ => return false,
    }
    bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// `^[a-z][a-z0-9-]*$` with a length bound; the node identifier form.
pub fn is_node_id(text: &str) -> bool {
    if text.is_empty() || text.len() > 32 {
        return false;
    }
    let mut bytes = text.bytes();
    match bytes.next() {
        Some(first) if first.is_ascii_lowercase() => {}
        _ => return false,
    }
    bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// `^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$`; the dispatch request identifier form.
pub fn is_request_id(text: &str) -> bool {
    if text.is_empty() || text.len() > 64 {
        return false;
    }
    let mut bytes = text.bytes();
    match bytes.next() {
        Some(first) if first.is_ascii_alphanumeric() => {}
        _ => return false,
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
}

/// `^[a-z][a-z0-9_.-]*$` with a length bound; export and module identifiers.
pub fn is_export_name(text: &str) -> bool {
    if text.is_empty() || text.len() > 64 {
        return false;
    }
    let mut bytes = text.bytes();
    match bytes.next() {
        Some(first) if first.is_ascii_lowercase() => {}
        _ => return false,
    }
    bytes.all(|b| {
        b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.' || b == b'-'
    })
}

/// A capability token: bounded printable ASCII without whitespace or quotes.
pub fn is_token_form(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 128
        && text
            .bytes()
            .all(|b| b.is_ascii_graphic() && b != b' ' && b != b'"' && b != b'\\')
}

/// `^[a-z][a-z0-9_]*$` with a length bound; the parameter identifier form.
pub fn is_param_name(text: &str) -> bool {
    if text.is_empty() || text.len() > 32 {
        return false;
    }
    let mut bytes = text.bytes();
    match bytes.next() {
        Some(first) if first.is_ascii_lowercase() => {}
        _ => return false,
    }
    bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

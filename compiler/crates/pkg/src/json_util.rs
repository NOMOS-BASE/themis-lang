use std::collections::BTreeMap;

use themis_tir::{canonical_json, Value};

use crate::error::{schema, Result};

pub fn obj(entries: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in entries {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

pub fn need_str<'a>(v: &'a Value, key: &str, ctx: &str) -> Result<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| schema(format!("{}: missing or non-string member '{}'", ctx, key)))
}

pub fn need_value<'a>(v: &'a Value, key: &str, ctx: &str) -> Result<&'a Value> {
    v.get(key)
        .ok_or_else(|| schema(format!("{}: missing member '{}'", ctx, key)))
}

pub fn check_closed(v: &Value, allowed: &[&str], ctx: &str) -> Result<()> {
    let map = v
        .as_object()
        .ok_or_else(|| schema(format!("{}: expected JSON object", ctx)))?;
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(schema(format!("{}: unknown member '{}'", ctx, key)));
        }
    }
    Ok(())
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

pub fn is_lower_hex_64(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Small constructors for the `themis_tir::Value` JSON tree.

use std::collections::BTreeMap;

use themis_tir::Value;

pub fn s(value: &str) -> Value {
    Value::String(value.to_string())
}

pub fn i(value: i64) -> Value {
    Value::Int(value)
}

pub fn b(value: bool) -> Value {
    Value::Bool(value)
}

pub fn arr(items: Vec<Value>) -> Value {
    Value::Array(items)
}

pub fn obj(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in pairs {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

pub fn opt_str(value: Option<&str>) -> Value {
    match value {
        Some(value) => Value::String(value.to_string()),
        None => Value::Null,
    }
}

pub fn usize_i(value: usize) -> Value {
    Value::Int(value as i64)
}

pub fn u64_i(value: u64) -> Value {
    Value::Int(value as i64)
}

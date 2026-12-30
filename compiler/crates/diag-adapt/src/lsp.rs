// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use themis_diag::Span;
use themis_tir::Value;

use crate::diagnostic::{expect_object, Related};
use crate::Diagnostic;

fn zero_based_range(span: &Span) -> Value {
    let mut start = BTreeMap::new();
    start.insert("line".to_string(), Value::Int(span.start_line as i64 - 1));
    start.insert(
        "character".to_string(),
        Value::Int(span.start_col as i64 - 1),
    );
    let mut end = BTreeMap::new();
    end.insert("line".to_string(), Value::Int(span.end_line as i64 - 1));
    end.insert("character".to_string(), Value::Int(span.end_col as i64 - 1));
    let mut range = BTreeMap::new();
    range.insert("start".to_string(), Value::Object(start));
    range.insert("end".to_string(), Value::Object(end));
    Value::Object(range)
}

fn severity_number(severity: &str) -> i64 {
    match severity {
        "error" => 1,
        "warning" => 2,
        "info" => 3,
        "hint" => 4,
        _ => 1,
    }
}

pub fn to_lsp(diag: &Diagnostic) -> Value {
    let mut object = BTreeMap::new();
    object.insert("range".to_string(), zero_based_range(&diag.span));
    object.insert(
        "severity".to_string(),
        Value::Int(severity_number(&diag.severity)),
    );
    object.insert("code".to_string(), Value::String(diag.code.clone()));
    object.insert(
        "source".to_string(),
        Value::String("themis-lang".to_string()),
    );
    object.insert("message".to_string(), Value::String(diag.rendered.clone()));
    if !diag.related.is_empty() {
        let mut related_info = Vec::new();
        for item in &diag.related {
            let (span, code) = match item {
                Related::Span(span) => (span, diag.code.as_str()),
                Related::Diagnostic(nested) => (&nested.span, nested.code.as_str()),
            };
            let mut location = BTreeMap::new();
            location.insert("uri".to_string(), Value::String(span.file.clone()));
            location.insert("range".to_string(), zero_based_range(span));
            let mut entry = BTreeMap::new();
            entry.insert("location".to_string(), Value::Object(location));
            entry.insert(
                "message".to_string(),
                Value::String(format!("related: {}", code)),
            );
            related_info.push(Value::Object(entry));
        }
        object.insert("relatedInformation".to_string(), Value::Array(related_info));
    }
    object.insert("data".to_string(), diag.to_value());
    Value::Object(object)
}

const COMPARED_KEYS: [&str; 6] = [
    "range",
    "severity",
    "code",
    "source",
    "message",
    "relatedInformation",
];

pub fn unproject_lsp(value: &Value) -> Result<Diagnostic, String> {
    let map = expect_object(value, "LSP diagnostic")?;
    let data = map
        .get("data")
        .ok_or_else(|| "LSP diagnostic is missing required key \"data\"".to_string())?;
    if data.as_object().is_none() {
        return Err("LSP diagnostic \"data\" must be an object".to_string());
    }
    let diagnostic = Diagnostic::from_json(data).map_err(|e| format!("LSP data: {}", e))?;
    let expected = to_lsp(&diagnostic);
    let expected_map = expected.as_object().unwrap();
    for key in COMPARED_KEYS {
        let actual_value = map.get(key);
        let expected_value = expected_map.get(key);
        if actual_value != expected_value {
            return Err(format!(
                "LSP diagnostic \"{}\" does not match the projection of data: expected {:?}, got {:?}",
                key, expected_value, actual_value
            ));
        }
    }
    Ok(diagnostic)
}

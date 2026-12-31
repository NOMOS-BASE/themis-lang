// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use themis_tir::Value;

use crate::document::path_to_uri;

fn position(line: u64, character: u64) -> Value {
    let mut map = BTreeMap::new();
    map.insert(
        "line".to_string(),
        Value::Int(line.saturating_sub(1) as i64),
    );
    map.insert(
        "character".to_string(),
        Value::Int(character.saturating_sub(1) as i64),
    );
    Value::Object(map)
}

fn zero_based_range(start_line: u64, start_col: u64, end_line: u64, end_col: u64) -> Value {
    let mut range = BTreeMap::new();
    range.insert("start".to_string(), position(start_line, start_col));
    range.insert("end".to_string(), position(end_line, end_col));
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

pub fn diagnostic_to_lsp(diag: &themis_typeck::Diagnostic) -> Value {
    let mut object = BTreeMap::new();
    object.insert(
        "range".to_string(),
        zero_based_range(
            diag.span.start_line,
            diag.span.start_col,
            diag.span.end_line,
            diag.span.end_col,
        ),
    );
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
        for span in &diag.related {
            let mut location = BTreeMap::new();
            location.insert("uri".to_string(), Value::String(path_to_uri(&span.file)));
            location.insert(
                "range".to_string(),
                zero_based_range(span.start_line, span.start_col, span.end_line, span.end_col),
            );
            let mut entry = BTreeMap::new();
            entry.insert("location".to_string(), Value::Object(location));
            entry.insert(
                "message".to_string(),
                Value::String(format!("related: {}", diag.code)),
            );
            related_info.push(Value::Object(entry));
        }
        object.insert("relatedInformation".to_string(), Value::Array(related_info));
    }
    let data = themis_tir::parse_json_strict(diag.to_json().as_bytes()).unwrap_or(Value::Null);
    object.insert("data".to_string(), data);
    Value::Object(object)
}

pub fn diagnostics_for_source(fs_path: &str, text: &str) -> Vec<Value> {
    let result =
        themis_typeck::check_sources_with_profile(&[(fs_path.to_string(), text.to_string())], None);
    result.diagnostics.iter().map(diagnostic_to_lsp).collect()
}

pub fn publish_diagnostics(uri: &str, version: Value, diagnostics: Vec<Value>) -> Value {
    let mut params = BTreeMap::new();
    params.insert("uri".to_string(), Value::String(uri.to_string()));
    params.insert("version".to_string(), version);
    params.insert("diagnostics".to_string(), Value::Array(diagnostics));
    let mut map = BTreeMap::new();
    map.insert("jsonrpc".to_string(), Value::String("2.0".to_string()));
    map.insert(
        "method".to_string(),
        Value::String("textDocument/publishDiagnostics".to_string()),
    );
    map.insert("params".to_string(), Value::Object(params));
    Value::Object(map)
}

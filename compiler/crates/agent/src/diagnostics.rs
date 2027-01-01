// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use themis_diag_adapt::diagnostic::APPLICABILITY_GRADES;
use themis_tir::{parse_json_strict, Value};

pub const REGISTRY_JSON: &str = include_str!("../../../../spec/diagnostics/registry.json");
pub const EXPECTED_REGISTRY_VERSION: &str = "0.0.8";

pub struct RegistryInfo {
    pub version: String,
    pub codes: BTreeSet<String>,
}

pub fn load_registry() -> Result<RegistryInfo, String> {
    let value = parse_json_strict(REGISTRY_JSON.as_bytes()).map_err(|error| error.0)?;
    let root = value
        .as_object()
        .ok_or_else(|| "registry must be a JSON object".to_string())?;
    let version = root
        .get("registry_version")
        .and_then(Value::as_str)
        .ok_or_else(|| "registry is missing registry_version".to_string())?
        .to_string();
    let codes_array = root
        .get("codes")
        .and_then(Value::as_array)
        .ok_or_else(|| "registry is missing codes".to_string())?;
    let mut codes = BTreeSet::new();
    for item in codes_array {
        let code = item
            .as_object()
            .and_then(|entry| entry.get("code"))
            .and_then(Value::as_str)
            .ok_or_else(|| "registry code entry is missing code".to_string())?;
        codes.insert(code.to_string());
    }
    Ok(RegistryInfo { version, codes })
}

pub fn check_registered(code: &str, registry: &RegistryInfo) -> Result<(), String> {
    if registry.codes.contains(code) {
        Ok(())
    } else {
        Err(format!("unregistered diagnostic code {}", code))
    }
}

pub fn span_value(
    file: &str,
    start_byte: u64,
    end_byte: u64,
    start_line: u64,
    start_col: u64,
    end_line: u64,
    end_col: u64,
) -> Value {
    let mut map = BTreeMap::new();
    let file = if file.is_empty() { "main.ans" } else { file };
    map.insert("file".to_string(), Value::String(file.to_string()));
    map.insert("start_byte".to_string(), Value::Int(start_byte as i64));
    map.insert("end_byte".to_string(), Value::Int(end_byte as i64));
    map.insert("start_line".to_string(), Value::Int(start_line as i64));
    map.insert("start_col".to_string(), Value::Int(start_col as i64));
    map.insert("end_line".to_string(), Value::Int(end_line as i64));
    map.insert("end_col".to_string(), Value::Int(end_col as i64));
    Value::Object(map)
}

pub fn lexer_span_value(span: &themis_lexer::Span) -> Value {
    span_value(
        &span.file,
        span.start_byte,
        span.end_byte,
        span.start_line,
        span.start_col,
        span.end_line,
        span.end_col,
    )
}

pub fn diag_span_value(span: &themis_diag::Span) -> Value {
    span_value(
        &span.file,
        span.start_byte,
        span.end_byte,
        span.start_line,
        span.start_col,
        span.end_line,
        span.end_col,
    )
}

pub fn project_lexer_diagnostic(d: &themis_lexer::Diagnostic) -> Value {
    let mut object = BTreeMap::new();
    object.insert(
        "schema_version".to_string(),
        Value::String(d.schema_version.clone()),
    );
    object.insert("code".to_string(), Value::String(d.code.clone()));
    object.insert("severity".to_string(), Value::String(d.severity.clone()));
    object.insert("category".to_string(), Value::String(d.category.clone()));
    object.insert("span".to_string(), lexer_span_value(&d.span));
    object.insert(
        "subject".to_string(),
        match &d.subject {
            Some(subject) => Value::String(subject.clone()),
            None => Value::Null,
        },
    );
    object.insert(
        "expected".to_string(),
        Value::Array(d.expected.iter().cloned().map(Value::String).collect()),
    );
    object.insert("actual".to_string(), Value::String(d.actual.clone()));
    object.insert(
        "constraints".to_string(),
        Value::Array(d.constraints.iter().cloned().map(Value::String).collect()),
    );
    object.insert(
        "related".to_string(),
        Value::Array(d.related.iter().map(lexer_span_value).collect()),
    );
    object.insert(
        "remediation".to_string(),
        match &d.remediation {
            None => Value::Null,
            Some(rem) => {
                let mut span = BTreeMap::new();
                span.insert("file".to_string(), Value::Null);
                span.insert(
                    "start_byte".to_string(),
                    Value::Int(rem.span.start_byte as i64),
                );
                span.insert("end_byte".to_string(), Value::Int(rem.span.end_byte as i64));
                let applicability = if APPLICABILITY_GRADES.contains(&rem.applicability.as_str()) {
                    rem.applicability.clone()
                } else {
                    "Unspecified".to_string()
                };
                let mut object = BTreeMap::new();
                object.insert("span".to_string(), Value::Object(span));
                object.insert(
                    "replacement".to_string(),
                    Value::String(rem.replacement.clone()),
                );
                object.insert("applicability".to_string(), Value::String(applicability));
                Value::Object(object)
            }
        },
    );
    object.insert("rendered".to_string(), Value::String(d.rendered.clone()));
    Value::Object(object)
}

pub fn project_diag_diagnostic(d: &themis_diag::Diagnostic) -> Value {
    let mut object = BTreeMap::new();
    object.insert(
        "schema_version".to_string(),
        Value::String(d.schema_version.clone()),
    );
    object.insert(
        "code".to_string(),
        Value::String(d.code.as_str().to_string()),
    );
    object.insert(
        "severity".to_string(),
        Value::String(d.severity.as_str().to_string()),
    );
    object.insert(
        "category".to_string(),
        Value::String(d.category.as_str().to_string()),
    );
    object.insert("span".to_string(), diag_span_value(&d.span));
    object.insert(
        "subject".to_string(),
        match &d.subject {
            Some(subject) => Value::String(subject.clone()),
            None => Value::Null,
        },
    );
    object.insert(
        "expected".to_string(),
        Value::Array(d.expected.iter().cloned().map(Value::String).collect()),
    );
    object.insert("actual".to_string(), Value::String(d.actual.clone()));
    object.insert(
        "constraints".to_string(),
        Value::Array(d.constraints.iter().cloned().map(Value::String).collect()),
    );
    object.insert(
        "related".to_string(),
        Value::Array(d.related.iter().map(diag_span_value).collect()),
    );
    object.insert(
        "remediation".to_string(),
        match &d.remediation {
            None => Value::Null,
            Some(rem) => {
                let mut span = BTreeMap::new();
                span.insert("file".to_string(), Value::Null);
                span.insert(
                    "start_byte".to_string(),
                    Value::Int(rem.span.start_byte as i64),
                );
                span.insert("end_byte".to_string(), Value::Int(rem.span.end_byte as i64));
                let applicability = if APPLICABILITY_GRADES.contains(&rem.applicability.as_str()) {
                    rem.applicability.as_str().to_string()
                } else {
                    "Unspecified".to_string()
                };
                let mut object = BTreeMap::new();
                object.insert("span".to_string(), Value::Object(span));
                object.insert(
                    "replacement".to_string(),
                    Value::String(rem.replacement.clone()),
                );
                object.insert("applicability".to_string(), Value::String(applicability));
                Value::Object(object)
            }
        },
    );
    object.insert("rendered".to_string(), Value::String(d.rendered.clone()));
    Value::Object(object)
}

pub fn project_lexer_diagnostics(
    diagnostics: &[themis_lexer::Diagnostic],
    registry: &RegistryInfo,
) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    for diagnostic in diagnostics {
        check_registered(&diagnostic.code, registry)?;
        out.push(project_lexer_diagnostic(diagnostic));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_registry_version_matches_file() {
        let registry = load_registry().expect("registry parses");
        assert_eq!(registry.version, EXPECTED_REGISTRY_VERSION);
        assert!(registry.codes.contains("SYN-EXPECTED-TOKEN"));
        assert!(registry.codes.contains("TYP-MISMATCH"));
        assert!(registry.codes.contains("TIR-21"));
    }
}

// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use themis_diag::{rendered_text, Span, DIAGNOSTIC_SCHEMA_VERSION};
use themis_tir::Value;

use crate::diagnostic::{APPLICABILITY_GRADES, ENVELOPE_KEYS, SPAN_KEYS};
use crate::registry::Registry;

const SEVERITIES: [&str; 4] = ["error", "warning", "info", "hint"];

pub fn validate_diagnostic(diag_json: &Value, registry: &Registry) -> Vec<String> {
    let mut errors = Vec::new();
    let map = match diag_json.as_object() {
        Some(map) => map,
        None => return vec!["diagnostic must be a JSON object".to_string()],
    };
    for key in ENVELOPE_KEYS {
        if !map.contains_key(key) {
            errors.push(format!("missing required key \"{}\"", key));
        }
    }
    for key in map.keys() {
        if !ENVELOPE_KEYS.contains(&key.as_str()) {
            errors.push(format!("unknown key \"{}\"", key));
        }
    }

    match map.get("schema_version") {
        Some(Value::String(version)) => {
            if version != &registry.schema_version || version != DIAGNOSTIC_SCHEMA_VERSION {
                errors.push(format!(
                    "schema_version must be \"{}\", got \"{}\"",
                    registry.schema_version, version
                ));
            }
        }
        Some(_) => errors.push("schema_version must be a string".to_string()),
        None => {}
    }

    let mut code_text: Option<String> = None;
    match map.get("code") {
        Some(Value::String(code)) => {
            code_text = Some(code.clone());
            match registry.entry(code) {
                None => errors.push(format!("code \"{}\" is not in the registry", code)),
                Some(entry) => match map.get("category") {
                    Some(Value::String(category)) if category != &entry.category => {
                        errors.push(format!(
                            "category \"{}\" does not match registry category \"{}\" for code \"{}\"",
                            category, entry.category, code
                        ));
                    }
                    _ => {}
                },
            }
        }
        Some(_) => errors.push("code must be a string".to_string()),
        None => {}
    }

    match map.get("severity") {
        Some(Value::String(severity)) => {
            if !SEVERITIES.contains(&severity.as_str()) {
                errors.push(format!(
                    "severity \"{}\" is not one of error, warning, info, hint",
                    severity
                ));
            }
        }
        Some(_) => errors.push("severity must be a string".to_string()),
        None => {}
    }

    match map.get("category") {
        Some(Value::String(category)) => {
            if !registry
                .codes
                .values()
                .any(|entry| &entry.category == category)
            {
                errors.push(format!(
                    "category \"{}\" is not a registry category in schema {}",
                    category, registry.schema_version
                ));
            }
        }
        Some(_) => errors.push("category must be a string".to_string()),
        None => {}
    }

    let span_struct = match map.get("span") {
        Some(span_value) => validate_span_value(span_value, "span", &mut errors),
        None => None,
    };

    match map.get("subject") {
        Some(Value::Null) | Some(Value::String(_)) | None => {}
        Some(_) => errors.push("subject must be a string or null".to_string()),
    }

    let expected_list = match map.get("expected") {
        Some(value) => validate_string_array(value, "expected", &mut errors),
        None => None,
    };

    let actual_text = match map.get("actual") {
        Some(Value::String(actual)) => Some(actual.clone()),
        Some(_) => {
            errors.push("actual must be a string".to_string());
            None
        }
        None => None,
    };

    match map.get("constraints") {
        Some(value) => {
            validate_string_array(value, "constraints", &mut errors);
        }
        None => {}
    }

    match map.get("related") {
        Some(Value::Array(items)) => {
            for (index, item) in items.iter().enumerate() {
                let item_object = match item.as_object() {
                    Some(object) => object,
                    None => {
                        errors.push(format!("related[{}] must be a JSON object", index));
                        continue;
                    }
                };
                if item_object.contains_key("code") {
                    for error in validate_diagnostic(item, registry) {
                        errors.push(format!("related[{}]: {}", index, error));
                    }
                } else {
                    validate_span_value(item, &format!("related[{}]", index), &mut errors);
                }
            }
        }
        Some(_) => errors.push("related must be an array".to_string()),
        None => {}
    }

    match map.get("remediation") {
        Some(Value::Null) | None => {}
        Some(Value::Object(rem)) => validate_remediation(rem, &mut errors),
        Some(_) => errors.push("remediation must be null or an object".to_string()),
    }

    match map.get("rendered") {
        Some(Value::String(rendered)) => {
            if let (Some(code), Some(span), Some(expected), Some(actual)) =
                (&code_text, &span_struct, &expected_list, &actual_text)
            {
                let formula = rendered_text(code, span, expected, actual);
                if rendered != &formula {
                    errors.push(format!(
                        "rendered does not match the schema {} formula: expected \"{}\", got \"{}\"",
                        registry.schema_version,
                        formula, rendered
                    ));
                }
            }
        }
        Some(_) => errors.push("rendered must be a string".to_string()),
        None => {}
    }

    errors
}

fn validate_string_array(
    value: &Value,
    what: &str,
    errors: &mut Vec<String>,
) -> Option<Vec<String>> {
    let items = match value.as_array() {
        Some(items) => items,
        None => {
            errors.push(format!("{} must be an array of strings", what));
            return None;
        }
    };
    let mut out = Vec::new();
    let mut ok = true;
    for (index, item) in items.iter().enumerate() {
        match item.as_str() {
            Some(text) => out.push(text.to_string()),
            None => {
                errors.push(format!("{}[{}] must be a string", what, index));
                ok = false;
            }
        }
    }
    if ok {
        Some(out)
    } else {
        None
    }
}

fn validate_span_value(value: &Value, what: &str, errors: &mut Vec<String>) -> Option<Span> {
    let map: &BTreeMap<String, Value> = match value.as_object() {
        Some(map) => map,
        None => {
            errors.push(format!("{} must be a JSON object", what));
            return None;
        }
    };
    let before = errors.len();
    for key in SPAN_KEYS {
        if !map.contains_key(key) {
            errors.push(format!("{} is missing required key \"{}\"", what, key));
        }
    }
    for key in map.keys() {
        if !SPAN_KEYS.contains(&key.as_str()) {
            errors.push(format!("{} has unknown key \"{}\"", what, key));
        }
    }
    let file = match map.get("file") {
        Some(Value::String(file)) => Some(file.clone()),
        Some(_) => {
            errors.push(format!("{}.file must be a string", what));
            None
        }
        None => None,
    };
    let start_byte = span_offset(map, "start_byte", what, false, errors);
    let end_byte = span_offset(map, "end_byte", what, false, errors);
    let start_line = span_offset(map, "start_line", what, true, errors);
    let start_col = span_offset(map, "start_col", what, true, errors);
    let end_line = span_offset(map, "end_line", what, true, errors);
    let end_col = span_offset(map, "end_col", what, true, errors);
    if errors.len() != before {
        return None;
    }
    Some(Span {
        file: file?,
        start_byte: start_byte?,
        end_byte: end_byte?,
        start_line: start_line?,
        start_col: start_col?,
        end_line: end_line?,
        end_col: end_col?,
    })
}

fn span_offset(
    map: &BTreeMap<String, Value>,
    key: &str,
    what: &str,
    one_based: bool,
    errors: &mut Vec<String>,
) -> Option<u64> {
    match map.get(key) {
        Some(Value::Int(0)) if one_based => {
            errors.push(format!("{}.{} must be at least 1", what, key));
            None
        }
        Some(Value::Int(n)) if *n >= 0 => Some(*n as u64),
        Some(Value::Int(_)) => {
            errors.push(format!("{}.{} must be non-negative", what, key));
            None
        }
        Some(_) => {
            errors.push(format!("{}.{} must be an integer", what, key));
            None
        }
        None => None,
    }
}

fn validate_remediation(map: &BTreeMap<String, Value>, errors: &mut Vec<String>) {
    for key in ["span", "replacement", "applicability"] {
        if !map.contains_key(key) {
            errors.push(format!("remediation is missing required key \"{}\"", key));
        }
    }
    for key in map.keys() {
        if !["span", "replacement", "applicability"].contains(&key.as_str()) {
            errors.push(format!("remediation has unknown key \"{}\"", key));
        }
    }
    let mut start_byte: Option<u64> = None;
    let mut end_byte: Option<u64> = None;
    match map.get("span") {
        Some(Value::Object(span)) => {
            for key in ["start_byte", "end_byte"] {
                if !span.contains_key(key) {
                    errors.push(format!(
                        "remediation.span is missing required key \"{}\"",
                        key
                    ));
                }
            }
            for key in span.keys() {
                if !["file", "start_byte", "end_byte"].contains(&key.as_str()) {
                    errors.push(format!("remediation.span has unknown key \"{}\"", key));
                }
            }
            if let Some(file) = span.get("file") {
                if file.as_str().is_none() {
                    errors.push("remediation.span.file must be a string".to_string());
                }
            }
            start_byte = remediation_offset(span, "start_byte", errors);
            end_byte = remediation_offset(span, "end_byte", errors);
        }
        Some(_) => errors.push("remediation.span must be a JSON object".to_string()),
        None => {}
    }
    let replacement = match map.get("replacement") {
        Some(Value::String(replacement)) => Some(replacement.clone()),
        Some(_) => {
            errors.push("remediation.replacement must be a string".to_string());
            None
        }
        None => None,
    };
    match map.get("applicability") {
        Some(Value::String(applicability)) => {
            if !APPLICABILITY_GRADES.contains(&applicability.as_str()) {
                errors.push(format!(
                    "remediation.applicability \"{}\" is not one of MachineApplicable, MaybeIncorrect, HasPlaceholders, Unspecified",
                    applicability
                ));
            } else if applicability == "Unspecified" {
                if let Some(replacement) = &replacement {
                    if !replacement.is_empty() {
                        errors.push(
                            "remediation.replacement must be empty when applicability is Unspecified"
                                .to_string(),
                        );
                    }
                }
                if let (Some(start), Some(end)) = (start_byte, end_byte) {
                    if start != end {
                        errors.push(
                            "remediation.span must have start_byte equal to end_byte when applicability is Unspecified"
                                .to_string(),
                        );
                    }
                }
            }
        }
        Some(_) => errors.push("remediation.applicability must be a string".to_string()),
        None => {}
    }
}

fn remediation_offset(
    span: &BTreeMap<String, Value>,
    key: &str,
    errors: &mut Vec<String>,
) -> Option<u64> {
    match span.get(key) {
        Some(Value::Int(n)) if *n >= 0 => Some(*n as u64),
        Some(Value::Int(_)) => {
            errors.push(format!("remediation.span.{} must be non-negative", key));
            None
        }
        Some(_) => {
            errors.push(format!("remediation.span.{} must be an integer", key));
            None
        }
        None => None,
    }
}

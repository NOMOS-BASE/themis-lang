// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use themis_diag::DIAGNOSTIC_SCHEMA_VERSION;
use themis_tir::Value;

use crate::registry::Registry;
use crate::validate::validate_diagnostic;
use crate::Diagnostic;

pub const RECORD_KEYS: [&str; 13] = [
    "schema_version",
    "record_kind",
    "check_id",
    "check_kind",
    "condition",
    "program_point",
    "inputs",
    "failure_behavior",
    "mandatory",
    "policy_selected",
    "removable_under",
    "evidence_ref",
    "diagnostic",
];

const CHECK_KINDS: [&str; 10] = [
    "bounds",
    "range",
    "divide_by_zero",
    "overflow",
    "atomic_alignment",
    "region_escape",
    "generation_reachability",
    "capability_rights",
    "external_condition",
    "resource_quota",
];

const INPUT_ROLES: [&str; 8] = [
    "operand",
    "index",
    "extent",
    "divisor",
    "base",
    "capacity",
    "generation",
    "handle",
];

const FAILURE_BEHAVIORS: [&str; 4] = ["trap", "panic_record", "return_error", "abort"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramPoint {
    pub function: String,
    pub block: String,
    pub instruction: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckInput {
    pub value: String,
    pub role: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceRef {
    pub artifact: String,
    pub section: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeCheckRecord {
    pub check_id: String,
    pub check_kind: String,
    pub condition: String,
    pub program_point: ProgramPoint,
    pub inputs: Vec<CheckInput>,
    pub failure_behavior: String,
    pub mandatory: bool,
    pub policy_selected: bool,
    pub removable_under: Option<String>,
    pub evidence_ref: EvidenceRef,
    pub diagnostic: Diagnostic,
}

pub fn runtime_check_record_json(record: &RuntimeCheckRecord) -> Value {
    let mut object = BTreeMap::new();
    object.insert(
        "schema_version".to_string(),
        Value::String(DIAGNOSTIC_SCHEMA_VERSION.to_string()),
    );
    object.insert(
        "record_kind".to_string(),
        Value::String("runtime_check".to_string()),
    );
    object.insert(
        "check_id".to_string(),
        Value::String(record.check_id.clone()),
    );
    object.insert(
        "check_kind".to_string(),
        Value::String(record.check_kind.clone()),
    );
    object.insert(
        "condition".to_string(),
        Value::String(record.condition.clone()),
    );
    let mut point = BTreeMap::new();
    point.insert(
        "function".to_string(),
        Value::String(record.program_point.function.clone()),
    );
    point.insert(
        "block".to_string(),
        Value::String(record.program_point.block.clone()),
    );
    if let Some(instruction) = &record.program_point.instruction {
        point.insert(
            "instruction".to_string(),
            Value::String(instruction.clone()),
        );
    }
    object.insert("program_point".to_string(), Value::Object(point));
    let inputs: Vec<Value> = record
        .inputs
        .iter()
        .map(|input| {
            let mut item = BTreeMap::new();
            item.insert("value".to_string(), Value::String(input.value.clone()));
            item.insert("role".to_string(), Value::String(input.role.clone()));
            Value::Object(item)
        })
        .collect();
    object.insert("inputs".to_string(), Value::Array(inputs));
    object.insert(
        "failure_behavior".to_string(),
        Value::String(record.failure_behavior.clone()),
    );
    object.insert("mandatory".to_string(), Value::Bool(record.mandatory));
    object.insert(
        "policy_selected".to_string(),
        Value::Bool(record.policy_selected),
    );
    object.insert(
        "removable_under".to_string(),
        match &record.removable_under {
            Some(value) => Value::String(value.clone()),
            None => Value::Null,
        },
    );
    let mut evidence = BTreeMap::new();
    evidence.insert(
        "artifact".to_string(),
        Value::String(record.evidence_ref.artifact.clone()),
    );
    evidence.insert(
        "section".to_string(),
        Value::String(record.evidence_ref.section.clone()),
    );
    object.insert("evidence_ref".to_string(), Value::Object(evidence));
    object.insert("diagnostic".to_string(), record.diagnostic.to_value());
    Value::Object(object)
}

pub fn validate_runtime_check_record(value: &Value, registry: &Registry) -> Vec<String> {
    let mut errors = Vec::new();
    let map = match value.as_object() {
        Some(map) => map,
        None => return vec!["runtime_check record must be a JSON object".to_string()],
    };
    for key in RECORD_KEYS {
        if !map.contains_key(key) {
            errors.push(format!("missing required key \"{}\"", key));
        }
    }
    for key in map.keys() {
        if !RECORD_KEYS.contains(&key.as_str()) {
            errors.push(format!("unknown key \"{}\"", key));
        }
    }

    match map.get("schema_version") {
        Some(Value::String(version)) => {
            if version != DIAGNOSTIC_SCHEMA_VERSION {
                errors.push(format!(
                    "schema_version must be \"{}\", got \"{}\"",
                    DIAGNOSTIC_SCHEMA_VERSION, version
                ));
            }
        }
        Some(_) => errors.push("schema_version must be a string".to_string()),
        None => {}
    }
    match map.get("record_kind") {
        Some(Value::String(kind)) => {
            if kind != "runtime_check" {
                errors.push(format!(
                    "record_kind must be \"runtime_check\", got \"{}\"",
                    kind
                ));
            }
        }
        Some(_) => errors.push("record_kind must be a string".to_string()),
        None => {}
    }
    match map.get("check_id") {
        Some(Value::String(check_id)) => {
            if !valid_check_id(check_id) {
                errors.push(format!(
                    "check_id \"{}\" must match ^rc\\.[A-Za-z0-9_]+\\.[A-Za-z0-9_]+\\.[0-9]+$",
                    check_id
                ));
            }
        }
        Some(_) => errors.push("check_id must be a string".to_string()),
        None => {}
    }
    match map.get("check_kind") {
        Some(Value::String(kind)) => {
            if !CHECK_KINDS.contains(&kind.as_str()) {
                errors.push(format!(
                    "check_kind \"{}\" is not a closed check kind",
                    kind
                ));
            }
        }
        Some(_) => errors.push("check_kind must be a string".to_string()),
        None => {}
    }
    match map.get("condition") {
        Some(Value::String(condition)) => {
            if condition.is_empty() || !condition.is_ascii() {
                errors.push("condition must be a non-empty ASCII string".to_string());
            }
        }
        Some(_) => errors.push("condition must be a string".to_string()),
        None => {}
    }

    match map.get("program_point") {
        Some(point_value) => {
            let point = match point_value.as_object() {
                Some(point) => Some(point),
                None => {
                    errors.push("program_point must be a JSON object".to_string());
                    None
                }
            };
            if let Some(point) = point {
                for key in ["function", "block"] {
                    if !point.contains_key(key) {
                        errors.push(format!("program_point is missing required key \"{}\"", key));
                    }
                }
                for key in point.keys() {
                    if !["function", "block", "instruction"].contains(&key.as_str()) {
                        errors.push(format!("program_point has unknown key \"{}\"", key));
                    }
                }
                if let Some(value) = point.get("function") {
                    match value.as_str() {
                        Some(function) if is_prefixed_digits(function, b'f') => {}
                        Some(function) => errors.push(format!(
                            "program_point.function \"{}\" must match ^f[0-9]+$",
                            function
                        )),
                        None => errors.push("program_point.function must be a string".to_string()),
                    }
                }
                if let Some(value) = point.get("block") {
                    match value.as_str() {
                        Some(block) if is_prefixed_digits(block, b'b') => {}
                        Some(block) => errors.push(format!(
                            "program_point.block \"{}\" must match ^b[0-9]+$",
                            block
                        )),
                        None => errors.push("program_point.block must be a string".to_string()),
                    }
                }
                if let Some(value) = point.get("instruction") {
                    match value.as_str() {
                        Some(instruction) if is_prefixed_digits(instruction, b'v') => {}
                        Some(instruction) => errors.push(format!(
                            "program_point.instruction \"{}\" must match ^v[0-9]+$",
                            instruction
                        )),
                        None => {
                            errors.push("program_point.instruction must be a string".to_string())
                        }
                    }
                }
            }
        }
        None => {}
    }

    match map.get("inputs") {
        Some(Value::Array(items)) => {
            for (index, item) in items.iter().enumerate() {
                let object = match item.as_object() {
                    Some(object) => object,
                    None => {
                        errors.push(format!("inputs[{}] must be a JSON object", index));
                        continue;
                    }
                };
                for key in ["value", "role"] {
                    if !object.contains_key(key) {
                        errors.push(format!(
                            "inputs[{}] is missing required key \"{}\"",
                            index, key
                        ));
                    }
                }
                for key in object.keys() {
                    if !["value", "role"].contains(&key.as_str()) {
                        errors.push(format!("inputs[{}] has unknown key \"{}\"", index, key));
                    }
                }
                if let Some(value) = object.get("value") {
                    match value.as_str() {
                        Some(text) if is_prefixed_digits(text, b'v') => {}
                        Some(text) => errors.push(format!(
                            "inputs[{}].value \"{}\" must match ^v[0-9]+$",
                            index, text
                        )),
                        None => errors.push(format!("inputs[{}].value must be a string", index)),
                    }
                }
                if let Some(role) = object.get("role") {
                    match role.as_str() {
                        Some(text) if INPUT_ROLES.contains(&text) => {}
                        Some(text) => errors.push(format!(
                            "inputs[{}].role \"{}\" is not a closed role",
                            index, text
                        )),
                        None => errors.push(format!("inputs[{}].role must be a string", index)),
                    }
                }
            }
        }
        Some(_) => errors.push("inputs must be an array".to_string()),
        None => {}
    }

    match map.get("failure_behavior") {
        Some(Value::String(behavior)) => {
            if !FAILURE_BEHAVIORS.contains(&behavior.as_str()) {
                errors.push(format!(
                    "failure_behavior \"{}\" is not one of trap, panic_record, return_error, abort",
                    behavior
                ));
            }
        }
        Some(_) => errors.push("failure_behavior must be a string".to_string()),
        None => {}
    }

    let mandatory = map.get("mandatory").and_then(Value::as_bool);
    if let Some(value) = map.get("mandatory") {
        if value.as_bool().is_none() {
            errors.push("mandatory must be a boolean".to_string());
        }
    }
    let policy_selected = map.get("policy_selected").and_then(Value::as_bool);
    if let Some(value) = map.get("policy_selected") {
        if value.as_bool().is_none() {
            errors.push("policy_selected must be a boolean".to_string());
        }
    }
    if let (Some(mandatory), Some(policy_selected)) = (mandatory, policy_selected) {
        if mandatory == policy_selected {
            errors.push("exactly one of mandatory and policy_selected must be true".to_string());
        }
    }

    match map.get("removable_under") {
        Some(Value::Null) | None => {}
        Some(Value::String(text)) => {
            if text.is_empty() || !text.is_ascii() {
                errors.push("removable_under must be a non-empty ASCII string or null".to_string());
            }
        }
        Some(_) => errors.push("removable_under must be a string or null".to_string()),
    }

    match map.get("evidence_ref") {
        Some(evidence_value) => match evidence_value.as_object() {
            Some(evidence) => {
                for key in ["artifact", "section"] {
                    if !evidence.contains_key(key) {
                        errors.push(format!("evidence_ref is missing required key \"{}\"", key));
                    }
                }
                for key in evidence.keys() {
                    if !["artifact", "section"].contains(&key.as_str()) {
                        errors.push(format!("evidence_ref has unknown key \"{}\"", key));
                    }
                }
                for key in ["artifact", "section"] {
                    if let Some(value) = evidence.get(key) {
                        match value.as_str() {
                            Some(text) if !text.is_empty() && text.is_ascii() => {}
                            Some(_) => errors.push(format!(
                                "evidence_ref.{} must be a non-empty ASCII string",
                                key
                            )),
                            None => errors.push(format!("evidence_ref.{} must be a string", key)),
                        }
                    }
                }
            }
            None => errors.push("evidence_ref must be a JSON object".to_string()),
        },
        None => {}
    }

    if let Some(diagnostic) = map.get("diagnostic") {
        for error in validate_diagnostic(diagnostic, registry) {
            errors.push(format!("diagnostic: {}", error));
        }
    }

    errors
}

fn valid_check_id(value: &str) -> bool {
    let parts: Vec<&str> = value.split('.').collect();
    if parts.len() != 4 {
        return false;
    }
    if parts[0] != "rc" {
        return false;
    }
    if !is_identifier_part(parts[1]) || !is_identifier_part(parts[2]) {
        return false;
    }
    !parts[3].is_empty() && parts[3].bytes().all(|b| b.is_ascii_digit())
}

fn is_identifier_part(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn is_prefixed_digits(value: &str, prefix: u8) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes[0] != prefix {
        return false;
    }
    bytes.len() > 1 && bytes[1..].iter().all(|b| b.is_ascii_digit())
}

// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use themis_diag::Span;
use themis_tir::Value;

use crate::diagnostic::{expect_object, Related};
use crate::registry::Registry;
use crate::Diagnostic;

fn one_based_region(span: &Span) -> Value {
    let mut region = BTreeMap::new();
    region.insert("startLine".to_string(), Value::Int(span.start_line as i64));
    region.insert("startColumn".to_string(), Value::Int(span.start_col as i64));
    region.insert("endLine".to_string(), Value::Int(span.end_line as i64));
    region.insert("endColumn".to_string(), Value::Int(span.end_col as i64));
    Value::Object(region)
}

fn physical_location(span: &Span) -> Value {
    let mut artifact = BTreeMap::new();
    artifact.insert("uri".to_string(), Value::String(span.file.clone()));
    let mut physical = BTreeMap::new();
    physical.insert("artifactLocation".to_string(), Value::Object(artifact));
    physical.insert("region".to_string(), one_based_region(span));
    let mut location = BTreeMap::new();
    location.insert("physicalLocation".to_string(), Value::Object(physical));
    Value::Object(location)
}

fn sarif_level(severity: &str) -> &'static str {
    match severity {
        "error" => "error",
        "warning" => "warning",
        "info" => "note",
        "hint" => "note",
        _ => "error",
    }
}

pub fn sarif_result(diag: &Diagnostic) -> Value {
    let mut result = BTreeMap::new();
    result.insert("ruleId".to_string(), Value::String(diag.code.clone()));
    result.insert(
        "level".to_string(),
        Value::String(sarif_level(&diag.severity).to_string()),
    );
    let mut message = BTreeMap::new();
    message.insert("text".to_string(), Value::String(diag.rendered.clone()));
    result.insert("message".to_string(), Value::Object(message));
    result.insert(
        "locations".to_string(),
        Value::Array(vec![physical_location(&diag.span)]),
    );
    if !diag.related.is_empty() {
        let mut related_locations = Vec::new();
        for (index, item) in diag.related.iter().enumerate() {
            let (span, code) = match item {
                Related::Span(span) => (span, diag.code.as_str()),
                Related::Diagnostic(nested) => (&nested.span, nested.code.as_str()),
            };
            let mut physical = BTreeMap::new();
            let mut artifact = BTreeMap::new();
            artifact.insert("uri".to_string(), Value::String(span.file.clone()));
            physical.insert("artifactLocation".to_string(), Value::Object(artifact));
            physical.insert("region".to_string(), one_based_region(span));
            let mut message = BTreeMap::new();
            message.insert(
                "text".to_string(),
                Value::String(format!("related: {}", code)),
            );
            let mut entry = BTreeMap::new();
            entry.insert("id".to_string(), Value::Int(index as i64 + 1));
            entry.insert("physicalLocation".to_string(), Value::Object(physical));
            entry.insert("message".to_string(), Value::Object(message));
            related_locations.push(Value::Object(entry));
        }
        result.insert(
            "relatedLocations".to_string(),
            Value::Array(related_locations),
        );
    }
    if let Some(remediation) = &diag.remediation {
        let uri = remediation
            .span
            .file
            .clone()
            .unwrap_or_else(|| diag.span.file.clone());
        let mut artifact = BTreeMap::new();
        artifact.insert("uri".to_string(), Value::String(uri));
        let mut deleted_region = BTreeMap::new();
        deleted_region.insert(
            "charOffset".to_string(),
            Value::Int(remediation.span.start_byte as i64),
        );
        deleted_region.insert(
            "charLength".to_string(),
            Value::Int(
                remediation
                    .span
                    .end_byte
                    .saturating_sub(remediation.span.start_byte) as i64,
            ),
        );
        let mut inserted_content = BTreeMap::new();
        inserted_content.insert(
            "text".to_string(),
            Value::String(remediation.replacement.clone()),
        );
        let mut replacement = BTreeMap::new();
        replacement.insert("deletedRegion".to_string(), Value::Object(deleted_region));
        replacement.insert(
            "insertedContent".to_string(),
            Value::Object(inserted_content),
        );
        let mut artifact_change = BTreeMap::new();
        artifact_change.insert("artifactLocation".to_string(), Value::Object(artifact));
        artifact_change.insert(
            "replacements".to_string(),
            Value::Array(vec![Value::Object(replacement)]),
        );
        let mut properties = BTreeMap::new();
        properties.insert(
            "applicability".to_string(),
            Value::String(remediation.applicability.clone()),
        );
        let mut fix = BTreeMap::new();
        fix.insert(
            "artifactChanges".to_string(),
            Value::Array(vec![Value::Object(artifact_change)]),
        );
        fix.insert("properties".to_string(), Value::Object(properties));
        result.insert("fixes".to_string(), Value::Array(vec![Value::Object(fix)]));
    }
    result.insert("properties".to_string(), diag.to_value());
    Value::Object(result)
}

pub fn to_sarif(diags: &[Diagnostic], registry: &Registry) -> Value {
    let mut codes: BTreeSet<String> = BTreeSet::new();
    for diag in diags {
        codes.insert(diag.code.clone());
    }
    let rules: Vec<Value> = codes
        .into_iter()
        .map(|code| {
            let mut description = BTreeMap::new();
            description.insert(
                "text".to_string(),
                Value::String(registry.title(&code).to_string()),
            );
            let mut rule = BTreeMap::new();
            rule.insert("id".to_string(), Value::String(code));
            rule.insert("shortDescription".to_string(), Value::Object(description));
            Value::Object(rule)
        })
        .collect();
    let mut driver = BTreeMap::new();
    driver.insert("name".to_string(), Value::String("themis-lang".to_string()));
    driver.insert("rules".to_string(), Value::Array(rules));
    let mut tool = BTreeMap::new();
    tool.insert("driver".to_string(), Value::Object(driver));
    let mut run = BTreeMap::new();
    run.insert("tool".to_string(), Value::Object(tool));
    run.insert(
        "results".to_string(),
        Value::Array(diags.iter().map(sarif_result).collect()),
    );
    let mut log = BTreeMap::new();
    log.insert(
        "$schema".to_string(),
        Value::String(
            "https://docs.oasis-open.org/sarif/sarif/v2.1.0/cs01/schemas/sarif-schema-2.1.0.json"
                .to_string(),
        ),
    );
    log.insert("version".to_string(), Value::String("2.1.0".to_string()));
    log.insert("runs".to_string(), Value::Array(vec![Value::Object(run)]));
    Value::Object(log)
}

const COMPARED_KEYS: [&str; 6] = [
    "ruleId",
    "level",
    "message",
    "locations",
    "relatedLocations",
    "fixes",
];

pub fn unproject_sarif(result: &Value) -> Result<Diagnostic, String> {
    let map = expect_object(result, "SARIF result")?;
    let properties = map
        .get("properties")
        .ok_or_else(|| "SARIF result is missing required key \"properties\"".to_string())?;
    if properties.as_object().is_none() {
        return Err("SARIF result \"properties\" must be an object".to_string());
    }
    let diagnostic =
        Diagnostic::from_json(properties).map_err(|e| format!("SARIF properties: {}", e))?;
    let expected = sarif_result(&diagnostic);
    let expected_map = expected.as_object().unwrap();
    for key in COMPARED_KEYS {
        let actual_value = map.get(key);
        let expected_value = expected_map.get(key);
        if actual_value != expected_value {
            return Err(format!(
                "SARIF result \"{}\" does not match the projection of properties: expected {:?}, got {:?}",
                key, expected_value, actual_value
            ));
        }
    }
    Ok(diagnostic)
}

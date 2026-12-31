use std::collections::BTreeMap;

use themis_tir::json::Value;

use crate::util::{jcs_digest_record, obj, obj_mut};

const KEPT_KEYS: [&str; 16] = [
    "record_kind",
    "schema_version",
    "canonicalization_version",
    "package_id",
    "package_version",
    "assurance_profile",
    "target_profile",
    "policy_version",
    "source_revision",
    "tir_hash",
    "tir_schema_version",
    "tcb_manifest_ref",
    "coverage",
    "promotion_relevant_configuration",
    "claims",
    "evidence",
];

fn sort_array_by_key(map: &mut BTreeMap<String, Value>, key: &str, field: &str) {
    if let Some(Value::Array(items)) = map.get_mut(key) {
        items.sort_by(|a, b| {
            let ia = a.get(field).and_then(Value::as_str).unwrap_or("");
            let ib = b.get(field).and_then(Value::as_str).unwrap_or("");
            ia.cmp(ib)
        });
    }
}

pub fn evidence_package_hash(package: &Value) -> Result<Value, String> {
    let Some(source) = package.as_object() else {
        return Err("evidence package must be a JSON object".to_string());
    };
    let mut filtered = BTreeMap::new();
    for key in KEPT_KEYS {
        if let Some(value) = source.get(key) {
            filtered.insert(key.to_string(), value.clone());
        }
    }
    if let Some(Value::Array(items)) = source.get("assumptions") {
        filtered.insert("assumptions".to_string(), Value::Array(items.clone()));
    }
    sort_array_by_key(&mut filtered, "claims", "claim_id");
    sort_array_by_key(&mut filtered, "evidence", "evidence_id");
    sort_array_by_key(&mut filtered, "assumptions", "assumption_id");
    if let Some(Value::Array(items)) = filtered.get_mut("evidence") {
        for item in items.iter_mut() {
            if item.get("evidence_kind").and_then(Value::as_str) == Some("operational") {
                if let Some(operational) = crate::util::get_mut(item, "operational") {
                    if let Some(map) = obj_mut(operational) {
                        map.remove("operational_log");
                    }
                }
            }
        }
    }
    let input = Value::Object(filtered);
    jcs_digest_record(&input)
}

pub fn empty_evidence_package(source_revision: &str, tir_hash: &Value) -> Value {
    obj(vec![
        (
            "record_kind",
            Value::String("themis.evidence_package.v1".to_string()),
        ),
        ("schema_version", Value::String("1.0".to_string())),
        (
            "canonicalization_version",
            Value::String("jcs-rfc8785-1".to_string()),
        ),
        ("package_id", Value::String("pkg_empty_0001".to_string())),
        ("package_version", Value::String("1.0.0".to_string())),
        (
            "source_revision",
            Value::String(source_revision.to_string()),
        ),
        ("tir_hash", tir_hash.clone()),
        ("claims", Value::Array(Vec::new())),
        ("evidence", Value::Array(Vec::new())),
        ("assumptions", Value::Array(Vec::new())),
        ("coverage", obj(vec![("domains", Value::Array(Vec::new()))])),
        (
            "created_at",
            Value::String("2026-12-31T00:00:00Z".to_string()),
        ),
    ])
}

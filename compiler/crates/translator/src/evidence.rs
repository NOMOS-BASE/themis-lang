use themis_tir::json::Value;

use crate::util::{digest_record, obj};

pub fn evidence_package_hash(package: &Value) -> Result<Value, String> {
    let bytes = themis_tir::jcs::canonical_json(package)
        .map_err(|e| format!("canonicalization failed: {}", e))?;
    let assurance_package = themis_assurance::parse_json_strict(&bytes)
        .map_err(|e| format!("evidence package parse failed: {:?}", e))?;
    let digest = themis_assurance::package_hash_digest(&assurance_package)
        .map_err(|e| format!("evidence package hash failed: {} ({})", e.message, e.code))?;
    Ok(digest_record(digest))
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

//! Shared value helpers, canonical hashing and identifier checks.

use std::collections::BTreeMap;

use themis_assurance::sha256_hex;
pub use themis_assurance::{canonical_json, parse_json_strict, Value};

pub const STATUSES: [&str; 8] = [
    "proven_static",
    "checked_static",
    "checked_runtime",
    "tested",
    "assumed",
    "unknown",
    "rejected",
    "not_applicable",
];

pub const PROFILES: [&str; 3] = ["development", "staging", "production"];

pub const DOMAINS: [&str; 14] = [
    "struct", "type", "mem", "life", "res", "eff", "cap", "conc", "errpath", "abi", "trans",
    "target", "dep", "runtime",
];

pub const TRANSLATOR_KINDS: [&str; 3] = [
    "themis.translation_report.v1",
    "themis.review_comment.v1",
    "themis.review_decision.v1",
];

pub fn as_str<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    match value.get(key)? {
        Value::String(s) => Some(s),
        _ => None,
    }
}

pub fn as_bool(value: &Value, key: &str) -> Option<bool> {
    match value.get(key)? {
        Value::Bool(b) => Some(*b),
        _ => None,
    }
}

pub fn as_i64(value: &Value, key: &str) -> Option<i64> {
    match value.get(key)? {
        Value::Int(n) => Some(*n),
        _ => None,
    }
}

pub fn as_arr<'a>(value: &'a Value, key: &str) -> Option<&'a Vec<Value>> {
    match value.get(key)? {
        Value::Array(items) => Some(items),
        _ => None,
    }
}

pub fn as_obj<'a>(value: &'a Value, key: &str) -> Option<&'a BTreeMap<String, Value>> {
    match value.get(key)? {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

pub fn non_empty_str<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    as_str(value, key).filter(|s| !s.is_empty())
}

pub fn str_list(value: &Value, key: &str) -> Option<Vec<String>> {
    let items = as_arr(value, key)?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        out.push(item.as_str()?.to_string());
    }
    Some(out)
}

pub fn digest_record(hex: &str) -> Value {
    let mut map = BTreeMap::new();
    map.insert(
        "canonicalization_version".to_string(),
        Value::String("jcs-rfc8785-1".to_string()),
    );
    map.insert(
        "hash_algorithm".to_string(),
        Value::String("sha-256".to_string()),
    );
    map.insert("digest".to_string(), Value::String(hex.to_string()));
    Value::Object(map)
}

pub fn digest_of(bytes: &[u8]) -> Value {
    digest_record(&sha256_hex(bytes))
}

pub fn is_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

pub fn is_digest_record(value: &Value) -> bool {
    let Some(obj) = value.as_object() else {
        return false;
    };
    let keys_ok = obj.len() == 3
        && obj.contains_key("canonicalization_version")
        && obj.contains_key("hash_algorithm")
        && obj.contains_key("digest");
    if !keys_ok {
        return false;
    }
    let canon = as_str(value, "canonicalization_version")
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    let algo_ok = matches!(
        as_str(value, "hash_algorithm"),
        Some("sha-256") | Some("blake3")
    );
    let digest_ok = as_str(value, "digest").map(is_hex64).unwrap_or(false);
    canon && algo_ok && digest_ok
}

/// Compares two digest records: canonicalization_version, algorithm and digest
/// must all match. A bare digest string never compares equal.
pub fn digest_equal(left: &Value, right: &Value) -> bool {
    if !is_digest_record(left) || !is_digest_record(right) {
        return false;
    }
    as_str(left, "canonicalization_version") == as_str(right, "canonicalization_version")
        && as_str(left, "hash_algorithm") == as_str(right, "hash_algorithm")
        && as_str(left, "digest") == as_str(right, "digest")
}

pub fn digest_hex(value: &Value) -> Option<&str> {
    if !is_digest_record(value) {
        return None;
    }
    as_str(value, "digest")
}

fn without_top_keys(value: &Value, keys: &[&str]) -> Value {
    match value {
        Value::Object(map) => {
            let mut copy = map.clone();
            for key in keys {
                copy.remove(*key);
            }
            Value::Object(copy)
        }
        other => other.clone(),
    }
}

/// Policy record hash per THEMIS-POLICY-001 section 4.4.
pub fn policy_record_hash(policy: &Value) -> Value {
    let body = without_top_keys(policy, &["policy_record_hash", "signatures", "created_at"]);
    digest_of(&canonical_json(&body))
}

/// Decision record content hash per section 9.2.
pub fn decision_record_hash(decision: &Value) -> Value {
    let body = without_top_keys(
        decision,
        &[
            "record_content_hash",
            "signatures",
            "timestamp",
            "explanation_reference",
        ],
    );
    digest_of(&canonical_json(&body))
}

/// Evaluation input replay key per section 9.1 (`POL-VR-24`).
pub fn input_record_hash(input: &Value) -> Value {
    let body = without_top_keys(input, &["created_at"]);
    digest_of(&canonical_json(&body))
}

/// TCB manifest content hash per THEMIS-PRES-001 section 3.7.
pub fn manifest_content_hash(manifest: &Value) -> Value {
    let body = without_top_keys(manifest, &["manifest_hash", "signatures"]);
    digest_of(&canonical_json(&body))
}

pub fn is_policy_id(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() < 3 || bytes.len() > 64 {
        return false;
    }
    if !bytes[0].is_ascii_lowercase() {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_' || *b == b'-')
}

pub fn is_decision_id(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("dec-") else {
        return false;
    };
    let bytes = rest.as_bytes();
    if bytes.len() < 4 || bytes.len() > 60 {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_' || *b == b'-')
}

pub fn is_rule_id(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("POL-") else {
        return false;
    };
    if rest.is_empty() {
        return false;
    }
    rest.split('-').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    })
}

pub fn is_semver(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.bytes().all(|b| b.is_ascii_digit())
                && (p.len() == 1 || !p.starts_with('0'))
        })
}

pub fn is_timestamp(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 20 {
        return false;
    }
    let shape_ok = bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[10] == b'T'
        && bytes[13] == b':'
        && bytes[16] == b':'
        && bytes[19] == b'Z';
    if !shape_ok {
        return false;
    }
    for (index, byte) in bytes.iter().enumerate() {
        if matches!(index, 4 | 7 | 10 | 13 | 16 | 19) {
            continue;
        }
        if !byte.is_ascii_digit() {
            return false;
        }
    }
    let month: u32 = s[5..7].parse().unwrap_or(0);
    let day: u32 = s[8..10].parse().unwrap_or(0);
    let hour: u32 = s[11..13].parse().unwrap_or(99);
    let minute: u32 = s[14..16].parse().unwrap_or(99);
    let second: u32 = s[17..19].parse().unwrap_or(99);
    (1..=12).contains(&month) && (1..=31).contains(&day) && hour < 24 && minute < 60 && second < 60
}

/// Recomputes and stores `package_hash` on a package record. Test and
/// fixture-building helper; the evaluator only reads the recomputed digest and
/// compares it with the recorded one.
pub fn refresh_package_hash(package: &mut Value) {
    let recomputed = themis_assurance::package_hash_digest(package)
        .ok()
        .map(|hex| digest_record(&hex));
    if let (Some(hash), Value::Object(map)) = (recomputed, package) {
        map.insert("package_hash".to_string(), hash);
    }
}

/// Recomputes and stores `policy_record_hash` on a policy record (used by
/// tests and fixture builders; never by the evaluator, which recomputes).
pub fn refresh_policy_hash(policy: &mut Value) {
    let hash = policy_record_hash(policy);
    if let Value::Object(map) = policy {
        map.insert("policy_record_hash".to_string(), hash);
    }
}

pub fn sha256_hex_of(bytes: &[u8]) -> String {
    sha256_hex(bytes)
}

pub fn parse_json(bytes: &[u8]) -> Result<Value, String> {
    parse_json_strict(bytes).map_err(|error| error.0)
}

pub fn parse_json_file(path: &std::path::Path) -> Result<Value, String> {
    let bytes = std::fs::read(path)
        .map_err(|error| format!("cannot read '{}': {}", path.display(), error))?;
    parse_json(&bytes)
}

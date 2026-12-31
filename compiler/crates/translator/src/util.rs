use std::collections::BTreeMap;

use themis_tir::jcs::canonical_json;
use themis_tir::json::Value;
use themis_tir::sha256::sha256_hex;

pub const JCS_VERSION: &str = "jcs-rfc8785-1";
pub const HASH_ALGORITHM: &str = "sha-256";

pub fn obj(entries: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in entries {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

pub fn string(s: &str) -> Value {
    Value::String(s.to_string())
}

// Themis TIR's Value only exposes immutable accessors; these helpers give
// mutable object access for report assembly.
pub fn obj_mut(value: &mut Value) -> Option<&mut BTreeMap<String, Value>> {
    match value {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

pub fn get_mut<'a>(value: &'a mut Value, key: &str) -> Option<&'a mut Value> {
    match value {
        Value::Object(map) => map.get_mut(key),
        _ => None,
    }
}

pub fn strings(items: &[String]) -> Value {
    Value::Array(items.iter().map(|s| Value::String(s.clone())).collect())
}

pub fn get_str<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

pub fn get_strings(value: &Value, key: &str) -> Vec<String> {
    match value.get(key).and_then(Value::as_array) {
        Some(items) => items
            .iter()
            .filter_map(|item| item.as_str().map(|s| s.to_string()))
            .collect(),
        None => Vec::new(),
    }
}

pub fn sha256_canonical(value: &Value) -> Result<String, String> {
    let bytes = canonical_json(value).map_err(|e| format!("canonicalization failed: {}", e))?;
    Ok(sha256_hex(&bytes))
}

pub fn digest_record(digest: String) -> Value {
    obj(vec![
        ("canonicalization_version", string(JCS_VERSION)),
        ("hash_algorithm", string(HASH_ALGORITHM)),
        ("digest", Value::String(digest)),
    ])
}

pub fn jcs_digest_record(value: &Value) -> Result<Value, String> {
    let digest = sha256_canonical(value)?;
    Ok(digest_record(digest))
}

pub fn is_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn is_digest_record(value: &Value) -> bool {
    let Some(map) = value.as_object() else {
        return false;
    };
    if map.len() != 3 {
        return false;
    }
    let canon = map.get("canonicalization_version").and_then(Value::as_str);
    let alg = map.get("hash_algorithm").and_then(Value::as_str);
    let digest = map.get("digest").and_then(Value::as_str);
    matches!(canon, Some(v) if !v.is_empty())
        && matches!(alg, Some("sha-256" | "blake3"))
        && matches!(digest, Some(d) if is_hex64(d))
}

pub fn id_valid(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 3 || bytes.len() > 64 {
        return false;
    }
    if !bytes[0].is_ascii_lowercase() {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_' || *b == b'-')
}

pub fn sanitize(value: &str, max_len: usize) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push('_');
        }
        if out.len() >= max_len {
            break;
        }
    }
    if out.is_empty() {
        out.push('x');
    }
    out
}

pub fn valid_id_with_prefix(prefix: &str, value: &str, max_len: usize) -> String {
    let remaining = 64usize.saturating_sub(prefix.len()).max(1);
    let max_body = max_len.min(remaining);
    let body = sanitize(value, max_body);
    let mut id = format!("{}{}", prefix, body);
    if id.len() > 64 {
        id.truncate(64);
    }
    id
}

pub fn is_timestamp_record(value: &Value) -> bool {
    let Some(map) = value.as_object() else {
        return false;
    };
    let clock = map.get("clock_source").and_then(Value::as_str);
    let timestamp = map.get("timestamp").and_then(Value::as_str);
    let Some(timestamp) = timestamp else {
        return false;
    };
    matches!(clock, Some(c) if !c.is_empty())
        && timestamp.len() >= 20
        && timestamp.as_bytes().get(4) == Some(&b'-')
        && timestamp.as_bytes().get(7) == Some(&b'-')
        && timestamp.as_bytes().get(10) == Some(&b'T')
        && (timestamp.ends_with('Z')
            || timestamp
                .rfind(['+', '-'])
                .map(|i| timestamp.len() >= i + 6 && timestamp.as_bytes()[i + 3] == b':')
                .unwrap_or(false))
}

pub fn whole_word_contains(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let hay = haystack.to_ascii_lowercase();
    let needle = needle.to_ascii_lowercase();
    let hay_bytes = hay.as_bytes();
    let needle_bytes = needle.as_bytes();
    if needle_bytes.len() > hay_bytes.len() {
        return false;
    }
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut start = 0usize;
    while start + needle_bytes.len() <= hay_bytes.len() {
        if &hay_bytes[start..start + needle_bytes.len()] == needle_bytes {
            let before = if start == 0 {
                false
            } else {
                is_word(hay_bytes[start - 1])
            };
            let after_index = start + needle_bytes.len();
            let after = if after_index >= hay_bytes.len() {
                false
            } else {
                is_word(hay_bytes[after_index])
            };
            if !before && !after {
                return true;
            }
        }
        start += 1;
    }
    false
}

pub fn contains_substring_ci(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    haystack
        .to_ascii_lowercase()
        .contains(&needle.to_ascii_lowercase())
}

pub fn finding(rule_id: &str, subject: &str, message: &str) -> Value {
    obj(vec![
        ("rule_id", string(rule_id)),
        ("severity", string("error")),
        ("subject", string(subject)),
        ("message", string(message)),
    ])
}

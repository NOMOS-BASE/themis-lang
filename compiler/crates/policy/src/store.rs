//! Append-only promotion decision audit store (section 10, D-08 / D-18
//! naming convention `decisions/<YYYY-MM-DD>/<decision_id>.json` plus
//! `decisions/index.jsonl`).

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::util::{
    as_str, canonical_json, decision_record_hash, digest_equal, is_timestamp, Value,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreError {
    pub code: &'static str,
    pub message: String,
}

impl StoreError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        StoreError {
            code,
            message: message.into(),
        }
    }
}

/// Audit path relative to the store root: `decisions/<date>/<decision_id>.json`.
pub fn audit_path_for(record: &Value) -> Result<String, StoreError> {
    let timestamp = as_str(record, "timestamp").unwrap_or("");
    if !is_timestamp(timestamp) {
        return Err(StoreError::new(
            "POL-VR-22",
            "decision record timestamp is missing or malformed",
        ));
    }
    let decision_id = as_str(record, "decision_id").unwrap_or("");
    if !crate::util::is_decision_id(decision_id) {
        return Err(StoreError::new(
            "POL-VR-22",
            "decision record decision_id is missing or malformed",
        ));
    }
    let date = &timestamp[..10];
    Ok(format!("decisions/{}/{}.json", date, decision_id))
}

fn build_index_entry(record: &Value, audit_path: &str) -> Value {
    let mut map = BTreeMap::new();
    map.insert(
        "record_kind".to_string(),
        Value::String("themis.promotion_decision_index_entry.v1".to_string()),
    );
    map.insert(
        "schema_version".to_string(),
        Value::String("1.0".to_string()),
    );
    map.insert(
        "canonicalization_version".to_string(),
        Value::String("jcs-rfc8785-1".to_string()),
    );
    map.insert(
        "decision_id".to_string(),
        Value::String(as_str(record, "decision_id").unwrap_or("").to_string()),
    );
    map.insert(
        "audit_path".to_string(),
        Value::String(audit_path.to_string()),
    );
    map.insert(
        "record_content_hash".to_string(),
        record
            .get("record_content_hash")
            .cloned()
            .unwrap_or(Value::Null),
    );
    map.insert(
        "timestamp".to_string(),
        Value::String(as_str(record, "timestamp").unwrap_or("").to_string()),
    );
    map.insert(
        "decision".to_string(),
        Value::String(as_str(record, "decision").unwrap_or("").to_string()),
    );
    map.insert(
        "assurance_profile".to_string(),
        Value::String(
            as_str(record, "assurance_profile")
                .unwrap_or("")
                .to_string(),
        ),
    );
    map.insert(
        "supersedes_decision_id".to_string(),
        record
            .get("supersedes_decision_id")
            .cloned()
            .unwrap_or(Value::Null),
    );
    Value::Object(map)
}

/// Writes the decision record into the audit store under `root`, preserving
/// write-once semantics, and appends the index entry. Identical replay is
/// idempotent; different bytes at an existing path or a conflicting index
/// entry is `POL-E-AUDIT-CONFLICT`.
pub fn write_decision_store(root: &Path, record: &Value) -> Result<String, StoreError> {
    let relative = audit_path_for(record)?;
    let target = root.join(&relative);
    let bytes = canonical_json(record);

    // Verify the record content hash before storing (POL-VR-04).
    let recomputed = decision_record_hash(record);
    if !record
        .get("record_content_hash")
        .map(|h| digest_equal(h, &recomputed))
        .unwrap_or(false)
    {
        return Err(StoreError::new(
            "POL-VR-04",
            "record_content_hash does not recompute; refusing to store",
        ));
    }

    if target.exists() {
        let existing = fs::read(&target).map_err(|error| {
            StoreError::new(
                "POL-E-AUDIT-CONFLICT",
                format!("cannot read existing record: {}", error),
            )
        })?;
        if existing != bytes {
            return Err(StoreError::new(
                "POL-E-AUDIT-CONFLICT",
                format!("existing audit path '{}' holds different bytes", relative),
            ));
        }
    } else {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| {
                StoreError::new(
                    "POL-E-FIELD",
                    format!("cannot create audit directory: {}", error),
                )
            })?;
        }
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(|error| {
                StoreError::new(
                    "POL-E-AUDIT-CONFLICT",
                    format!("cannot create audit record: {}", error),
                )
            })?;
        file.write_all(&bytes).map_err(|error| {
            StoreError::new(
                "POL-E-FIELD",
                format!("cannot write audit record: {}", error),
            )
        })?;
    }

    append_index(root, record, &relative)?;
    Ok(relative)
}

fn append_index(root: &Path, record: &Value, relative: &str) -> Result<(), StoreError> {
    let index_dir = root.join("decisions");
    fs::create_dir_all(&index_dir).map_err(|error| {
        StoreError::new(
            "POL-E-FIELD",
            format!("cannot create decisions directory: {}", error),
        )
    })?;
    let index_path: PathBuf = index_dir.join("index.jsonl");
    let decision_id = as_str(record, "decision_id").unwrap_or("");
    let content_hash = record
        .get("record_content_hash")
        .cloned()
        .unwrap_or(Value::Null);
    let entry = build_index_entry(record, relative);
    let entry_bytes = canonical_json(&entry);

    if index_path.exists() {
        let text = fs::read_to_string(&index_path).map_err(|error| {
            StoreError::new(
                "POL-E-AUDIT-CONFLICT",
                format!("cannot read index: {}", error),
            )
        })?;
        for line in text.lines() {
            if line.trim().is_empty() {
                continue;
            }
            let existing = crate::util::parse_json(line.as_bytes()).map_err(|error| {
                StoreError::new(
                    "POL-E-AUDIT-CONFLICT",
                    format!("malformed index line: {}", error),
                )
            })?;
            if as_str(&existing, "decision_id") == Some(decision_id) {
                let same_hash = existing
                    .get("record_content_hash")
                    .map(|h| digest_equal(h, &content_hash))
                    .unwrap_or(false);
                let same_path = as_str(&existing, "audit_path") == Some(relative);
                if same_hash && same_path {
                    // Idempotent replay: the index already names this record.
                    return Ok(());
                }
                return Err(StoreError::new(
                    "POL-E-AUDIT-CONFLICT",
                    format!(
                        "index already contains a conflicting entry for {}",
                        decision_id
                    ),
                ));
            }
        }
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&index_path)
        .map_err(|error| {
            StoreError::new(
                "POL-E-FIELD",
                format!("cannot open index for append: {}", error),
            )
        })?;
    file.write_all(&entry_bytes).map_err(|error| {
        StoreError::new(
            "POL-E-FIELD",
            format!("cannot append index entry: {}", error),
        )
    })?;
    file.write_all(b"\n").map_err(|error| {
        StoreError::new(
            "POL-E-FIELD",
            format!("cannot append index newline: {}", error),
        )
    })?;
    Ok(())
}

/// Reads the audit store index entries for verification (tests and probes).
pub fn read_index(root: &Path) -> Result<Vec<Value>, StoreError> {
    let path = root.join("decisions").join("index.jsonl");
    let text = fs::read_to_string(&path)
        .map_err(|error| StoreError::new("POL-E-FIELD", format!("cannot read index: {}", error)))?;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        out.push(crate::util::parse_json(line.as_bytes()).map_err(|error| {
            StoreError::new(
                "POL-E-AUDIT-CONFLICT",
                format!("malformed index line: {}", error),
            )
        })?);
    }
    Ok(out)
}

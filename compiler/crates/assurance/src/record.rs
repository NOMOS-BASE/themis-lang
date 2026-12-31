use std::collections::BTreeMap;

use crate::json::Value;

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

pub const BASIS_KINDS: [&str; 8] = [
    "proof",
    "static_analysis",
    "runtime",
    "test",
    "mutation",
    "assumption",
    "manual_review",
    "tool",
];

pub const DOMAINS: [&str; 14] = [
    "struct", "type", "mem", "life", "res", "eff", "cap", "conc", "errpath", "abi", "trans",
    "target", "dep", "runtime",
];

pub const PROFILES: [&str; 3] = ["development", "staging", "production"];

pub const EVIDENCE_KINDS: [&str; 7] = [
    "proof",
    "test",
    "runtime_check",
    "mutation",
    "tcb",
    "transformation",
    "operational",
];

pub const HEALTH_STATUSES: [&str; 4] = [
    "valid",
    "incomplete",
    "invalidated",
    "artifact_unretrievable",
];

pub const TRIGGERS: [&str; 6] = [
    "source_revision_change",
    "tir_hash_change",
    "verifier_version_change",
    "ruleset_change",
    "evidence_invalidated",
    "assumption_withdrawn",
];

pub const FRESHNESS_STATES: [&str; 4] = ["fresh", "stale", "invalidated", "unverified"];

pub const ACCEPTANCE_STATES: [&str; 4] = ["accepted", "unaccepted", "pending", "expired"];

pub const ACTIVE_RULES: [&str; 4] = ["NA-mem-001", "NA-life-001", "NA-cap-001", "NA-conc-001"];
pub const ACTIVE_REGISTRY_VERSION: &str = "0.1.0";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleError {
    pub code: String,
    pub message: String,
    pub record_id: Option<String>,
}

impl RuleError {
    pub fn new(code: &str, message: impl Into<String>, record_id: Option<&str>) -> Self {
        RuleError {
            code: code.to_string(),
            message: message.into(),
            record_id: record_id.map(|s| s.to_string()),
        }
    }
}

pub fn is_identifier(s: &str) -> bool {
    let bytes = s.as_bytes();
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

pub fn is_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn is_rule_id(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("NA-") else {
        return false;
    };
    let bytes = rest.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_lowercase() {
        i += 1;
    }
    if i == 0 || i >= bytes.len() || bytes[i] != b'-' {
        return false;
    }
    let tail = &bytes[i + 1..];
    tail.len() == 3 && tail.iter().all(|b| b.is_ascii_digit())
}

pub fn is_registry_version(s: &str) -> bool {
    version_like(s, "0")
}

pub fn is_tir_schema_version(s: &str) -> bool {
    version_like(s, "0")
}

pub fn is_package_version(s: &str) -> bool {
    semver_like(s, None)
}

fn version_like(s: &str, major: &str) -> bool {
    semver_like(s, Some(major))
}

fn semver_like(s: &str, fixed_major: Option<&str>) -> bool {
    let mut parts = s.split('.');
    let first = match parts.next() {
        Some(p) if !p.is_empty() => p,
        _ => return false,
    };
    if let Some(fixed) = fixed_major {
        if first != fixed {
            return false;
        }
    } else if !first.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    for _ in 0..2 {
        match parts.next() {
            Some(p) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => {}
            _ => return false,
        }
    }
    parts.next().is_none()
}

pub fn is_manifest_id(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("TCB-MAN-") else {
        return false;
    };
    let bytes = rest.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let ok_first = bytes[0].is_ascii_uppercase() || bytes[0].is_ascii_digit();
    ok_first
        && bytes[1..]
            .iter()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'-')
}

pub fn is_expiry(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 10 {
        return false;
    }
    for (i, b) in bytes.iter().enumerate() {
        if i == 4 || i == 7 {
            if *b != b'-' {
                return false;
            }
        } else if !b.is_ascii_digit() {
            return false;
        }
    }
    true
}

pub struct Checker<'a> {
    pub errors: &'a mut Vec<RuleError>,
    pub rid: Option<String>,
}

impl<'a> Checker<'a> {
    pub fn new(errors: &'a mut Vec<RuleError>, rid: Option<String>) -> Self {
        Checker { errors, rid }
    }

    pub fn err(&mut self, code: &str, message: impl Into<String>) {
        self.errors.push(RuleError {
            code: code.to_string(),
            message: message.into(),
            record_id: self.rid.clone(),
        });
    }

    fn closed(&mut self, obj: &BTreeMap<String, Value>, allowed: &[&str], code: &str) {
        for key in obj.keys() {
            if !allowed.contains(&key.as_str()) {
                self.err(code, format!("unknown field '{}'", key));
                if code != "EVP-VR-01" {
                    self.err("EVP-VR-01", format!("unknown field '{}'", key));
                }
            }
        }
    }

    fn require<'b>(
        &mut self,
        obj: &'b BTreeMap<String, Value>,
        key: &str,
        code: &str,
    ) -> Option<&'b Value> {
        match obj.get(key) {
            Some(v) => Some(v),
            None => {
                self.err(code, format!("missing required field '{}'", key));
                None
            }
        }
    }

    fn check_object<'b>(
        &mut self,
        v: &'b Value,
        name: &str,
        allowed: &[&str],
        required: &[&str],
        close_code: &str,
        req_code: &str,
    ) -> Option<&'b BTreeMap<String, Value>> {
        let Some(obj) = v.as_object() else {
            self.err(req_code, format!("{} must be an object", name));
            return None;
        };
        self.closed(obj, allowed, close_code);
        for key in required {
            let _ = self.require(obj, key, req_code);
        }
        Some(obj)
    }

    fn check_string(&mut self, v: &Value, name: &str, min_len: usize) {
        match v {
            Value::String(s) => {
                if s.chars().count() < min_len {
                    self.err(
                        "EVP-VR-01",
                        format!("{} must have length at least {}", name, min_len),
                    );
                }
            }
            _ => self.err("EVP-VR-01", format!("{} must be a string", name)),
        }
    }

    fn check_nullable_string(&mut self, v: &Value, name: &str, min_len: usize) {
        if matches!(v, Value::Null) {
            return;
        }
        self.check_string(v, name, min_len);
    }

    fn check_bool(&mut self, v: &Value, name: &str) {
        if v.as_bool().is_none() {
            self.err("EVP-VR-01", format!("{} must be a boolean", name));
        }
    }

    fn check_int(&mut self, v: &Value, name: &str, min: Option<i64>) {
        match v.as_i64() {
            Some(n) => {
                if let Some(minimum) = min {
                    if n < minimum {
                        self.err(
                            "EVP-VR-01",
                            format!("{} must be at least {}", name, minimum),
                        );
                    }
                }
            }
            None => self.err("EVP-VR-01", format!("{} must be an integer", name)),
        }
    }

    fn check_enum(&mut self, v: &Value, name: &str, allowed: &[&str], code: &str) {
        match v.as_str() {
            Some(s) if allowed.contains(&s) => {}
            Some(s) => self.err(code, format!("{} has invalid value '{}'", name, s)),
            None => self.err("EVP-VR-01", format!("{} must be a string", name)),
        }
    }

    fn check_pattern(&mut self, v: &Value, name: &str, ok: bool, code: &str) {
        match v.as_str() {
            Some(_) => {
                if !ok {
                    self.err(code, format!("{} has invalid format", name));
                }
            }
            None => self.err("EVP-VR-01", format!("{} must be a string", name)),
        }
    }

    fn check_identifier(&mut self, v: &Value, name: &str) {
        match v.as_str() {
            Some(s) if is_identifier(s) => {}
            Some(s) => self.err(
                "EVP-VR-09",
                format!("{} '{}' is not a valid identifier", name, s),
            ),
            None => self.err("EVP-VR-01", format!("{} must be a string", name)),
        }
    }

    fn check_id_array(&mut self, v: &Value, name: &str, min_items: usize, unique: bool) {
        let Some(items) = v.as_array() else {
            self.err("EVP-VR-01", format!("{} must be an array", name));
            return;
        };
        if items.len() < min_items {
            self.err(
                "EVP-VR-01",
                format!("{} must have at least {} item(s)", name, min_items),
            );
        }
        for item in items {
            self.check_identifier(item, name);
        }
        if unique {
            self.check_unique_strings(items, name);
        }
    }

    fn check_string_array(&mut self, v: &Value, name: &str, min_items: usize, min_len: usize) {
        let Some(items) = v.as_array() else {
            self.err("EVP-VR-01", format!("{} must be an array", name));
            return;
        };
        if items.len() < min_items {
            self.err(
                "EVP-VR-01",
                format!("{} must have at least {} item(s)", name, min_items),
            );
        }
        for item in items {
            self.check_string(item, name, min_len);
        }
    }

    fn check_unique_strings(&mut self, items: &[Value], name: &str) {
        let mut seen = std::collections::BTreeSet::new();
        for item in items {
            if let Some(s) = item.as_str() {
                if !seen.insert(s.to_string()) {
                    self.err(
                        "EVP-VR-01",
                        format!("{} must not contain duplicates ('{}')", name, s),
                    );
                }
            }
        }
    }

    fn check_sha_record(&mut self, v: &Value, name: &str) {
        let Some(obj) = v.as_object() else {
            self.err(
                "EVP-VR-19",
                format!(
                    "{} must be a digest record object; a bare digest string is rejected",
                    name
                ),
            );
            return;
        };
        self.closed(
            obj,
            &["canonicalization_version", "hash_algorithm", "digest"],
            "EVP-VR-19",
        );
        for key in ["canonicalization_version", "hash_algorithm", "digest"] {
            if !obj.contains_key(key) {
                self.err(
                    "EVP-VR-19",
                    format!("{} digest record is missing '{}'", name, key),
                );
            }
        }
        if let Some(cv) = obj.get("canonicalization_version") {
            match cv {
                Value::String(s) if !s.is_empty() => {}
                _ => self.err(
                    "EVP-VR-19",
                    format!(
                        "{} canonicalization_version must be a non-empty string",
                        name
                    ),
                ),
            }
        }
        if let Some(algo) = obj.get("hash_algorithm") {
            self.check_enum(algo, "hash_algorithm", &["sha-256", "blake3"], "EVP-VR-19");
        }
        if let Some(digest) = obj.get("digest") {
            self.check_pattern(
                digest,
                "digest",
                digest.as_str().map(is_hex64).unwrap_or(false),
                "EVP-VR-19",
            );
        }
    }

    fn validate_scope(&mut self, v: &Value, name: &str) {
        let Some(obj) = self.check_object(
            v,
            name,
            &["subject_ids", "paths", "note"],
            &["subject_ids", "paths", "note"],
            "EVP-VR-01",
            "EVP-VR-01",
        ) else {
            return;
        };
        if let Some(s) = obj.get("subject_ids") {
            self.check_id_array(s, "scope.subject_ids", 0, false);
        }
        if let Some(p) = obj.get("paths") {
            self.check_string_array(p, "scope.paths", 0, 1);
        }
        if let Some(n) = obj.get("note") {
            self.check_string(n, "scope.note", 0);
        }
    }

    fn validate_subject(&mut self, v: &Value, name: &str) {
        let Some(obj) = self.check_object(
            v,
            name,
            &["component", "module", "function", "obligation"],
            &["component"],
            "EVP-VR-01",
            "EVP-VR-01",
        ) else {
            return;
        };
        for key in ["component", "module", "function", "obligation"] {
            if let Some(val) = obj.get(key) {
                self.check_string(val, &format!("{}.{}", name, key), 1);
            }
        }
    }

    fn validate_derived_from_entry(&mut self, v: &Value, name: &str) {
        let Some(obj) = self.check_object(
            v,
            name,
            &["kind", "id"],
            &["kind", "id"],
            "EVP-VR-01",
            "EVP-VR-01",
        ) else {
            return;
        };
        if let Some(k) = obj.get("kind") {
            self.check_enum(k, "kind", &["claim", "evidence", "assumption"], "EVP-VR-01");
        }
        if let Some(id) = obj.get("id") {
            self.check_string(id, "derived_from.id", 1);
        }
    }

    fn validate_evidence_ref(&mut self, v: &Value, name: &str) {
        let Some(obj) = self.check_object(
            v,
            name,
            &["evidence_id", "output_digest"],
            &["evidence_id", "output_digest"],
            "EVP-VR-01",
            "EVP-VR-01",
        ) else {
            return;
        };
        if let Some(id) = obj.get("evidence_id") {
            self.check_identifier(id, "evidence_ref.evidence_id");
        }
        if let Some(d) = obj.get("output_digest") {
            self.check_sha_record(d, "evidence_ref.output_digest");
        }
    }

    fn validate_freshness(&mut self, v: &Value) {
        let Some(obj) = self.check_object(
            v,
            "freshness",
            &[
                "freshness_state",
                "last_validated_at",
                "invalidated_by_event_id",
            ],
            &[
                "freshness_state",
                "last_validated_at",
                "invalidated_by_event_id",
            ],
            "EVP-VR-01",
            "EVP-VR-01",
        ) else {
            return;
        };
        if let Some(fs) = obj.get("freshness_state") {
            self.check_enum(fs, "freshness_state", &FRESHNESS_STATES, "EVP-VR-01");
        }
        if let Some(lv) = obj.get("last_validated_at") {
            self.check_string(lv, "last_validated_at", 1);
        }
        if let Some(ev) = obj.get("invalidated_by_event_id") {
            self.check_string(ev, "invalidated_by_event_id", 0);
        }
    }

    fn validate_validity_condition(&mut self, v: &Value, name: &str) {
        let Some(obj) = self.check_object(
            v,
            name,
            &["kind", "ref", "value", "state"],
            &["kind"],
            "EVP-VR-01",
            "EVP-VR-01",
        ) else {
            return;
        };
        if let Some(k) = obj.get("kind") {
            self.check_string(k, "validity_condition.kind", 1);
        }
        for key in ["ref", "value", "state"] {
            if let Some(val) = obj.get(key) {
                self.check_nullable_string(val, &format!("validity_condition.{}", key), 0);
            }
        }
    }

    pub fn validate_claim(&mut self, v: &Value) {
        let allowed = [
            "assumption_ids",
            "assurance_profile",
            "claim_id",
            "claim_kind",
            "created_at",
            "derived_from",
            "domain",
            "evidence_ids",
            "evidence_refs",
            "exclusions",
            "failed_obligation_ids",
            "freshness",
            "invalidation_triggers",
            "owner",
            "policy_version",
            "producer_id",
            "producer_version",
            "proposition",
            "record_kind",
            "registry_version",
            "required_status",
            "rule_id",
            "runtime_check_ids",
            "scope",
            "source_revision",
            "status",
            "status_basis",
            "subject",
            "subject_id",
            "target_profile",
            "test_run_ids",
            "tir_hash",
            "tir_schema_version",
            "validity_conditions",
        ];
        let Some(obj) = v.as_object() else {
            self.err("EVP-VR-01", "claim record must be an object");
            return;
        };
        self.closed(obj, &allowed, "EVP-VR-01");
        let required = [
            "assumption_ids",
            "assurance_profile",
            "claim_id",
            "claim_kind",
            "created_at",
            "derived_from",
            "domain",
            "evidence_ids",
            "evidence_refs",
            "exclusions",
            "failed_obligation_ids",
            "invalidation_triggers",
            "owner",
            "policy_version",
            "producer_id",
            "producer_version",
            "proposition",
            "record_kind",
            "registry_version",
            "required_status",
            "rule_id",
            "runtime_check_ids",
            "scope",
            "source_revision",
            "status",
            "status_basis",
            "subject",
            "subject_id",
            "target_profile",
            "test_run_ids",
            "tir_hash",
            "tir_schema_version",
            "validity_conditions",
        ];
        for key in required {
            let code = if key == "status_basis" {
                "EVP-VR-04"
            } else {
                "EVP-VR-01"
            };
            let _ = self.require(obj, key, code);
        }

        if let Some(rk) = obj.get("record_kind") {
            match rk.as_str() {
                Some("themis.claim.v1") => {}
                Some(s) => self.err(
                    "EVP-VR-01",
                    format!("record_kind must be themis.claim.v1, got '{}'", s),
                ),
                None => self.err("EVP-VR-01", "record_kind must be a string"),
            }
        }
        if let Some(id) = obj.get("claim_id") {
            self.check_identifier(id, "claim_id");
        }
        if let Some(id) = obj.get("subject_id") {
            self.check_identifier(id, "subject_id");
        }
        for key in ["status", "required_status", "claim_kind"] {
            if let Some(val) = obj.get(key) {
                self.check_enum(val, key, &STATUSES, "EVP-VR-03");
            }
        }
        if let Some(val) = obj.get("domain") {
            self.check_enum(val, "domain", &DOMAINS, "EVP-VR-01");
        }
        if let Some(val) = obj.get("assurance_profile") {
            self.check_enum(val, "assurance_profile", &PROFILES, "EVP-VR-01");
        }
        for key in [
            "created_at",
            "owner",
            "producer_id",
            "producer_version",
            "proposition",
            "source_revision",
            "target_profile",
        ] {
            if let Some(val) = obj.get(key) {
                self.check_string(val, key, 1);
            }
        }
        if let Some(val) = obj.get("policy_version") {
            self.check_nullable_string(val, "policy_version", 1);
        }
        if let Some(val) = obj.get("rule_id") {
            let status_is_na = obj.get("status").and_then(Value::as_str) == Some("not_applicable");
            match val {
                Value::Null => {}
                Value::String(s) => {
                    if !is_rule_id(s) {
                        self.err("EVP-VR-01", "rule_id has invalid format");
                        if status_is_na {
                            self.err("EVP-VR-15", "not_applicable rule_id is malformed");
                        }
                    }
                }
                _ => self.err("EVP-VR-01", "rule_id must be a string or null"),
            }
        }
        if let Some(val) = obj.get("registry_version") {
            let status_is_na = obj.get("status").and_then(Value::as_str) == Some("not_applicable");
            match val {
                Value::Null => {}
                Value::String(s) => {
                    if !is_registry_version(s) {
                        self.err("EVP-VR-01", "registry_version has invalid format");
                        if status_is_na {
                            self.err("EVP-VR-15", "not_applicable registry_version is malformed");
                        }
                    }
                }
                _ => self.err("EVP-VR-01", "registry_version must be a string or null"),
            }
        }
        for (key, min_items) in [
            ("assumption_ids", 0usize),
            ("evidence_ids", 0),
            ("failed_obligation_ids", 0),
            ("runtime_check_ids", 0),
            ("test_run_ids", 0),
        ] {
            if let Some(val) = obj.get(key) {
                self.check_id_array(val, key, min_items, false);
            }
        }
        if let Some(val) = obj.get("exclusions") {
            self.check_string_array(val, "exclusions", 0, 0);
        }
        if let Some(val) = obj.get("validity_conditions") {
            if let Some(items) = val.as_array() {
                for (i, item) in items.iter().enumerate() {
                    self.validate_validity_condition(item, &format!("validity_conditions[{}]", i));
                }
            } else {
                self.err("EVP-VR-01", "validity_conditions must be an array");
            }
        }
        if let Some(val) = obj.get("derived_from") {
            if let Some(items) = val.as_array() {
                for (i, item) in items.iter().enumerate() {
                    self.validate_derived_from_entry(item, &format!("derived_from[{}]", i));
                }
            } else {
                self.err("EVP-VR-01", "derived_from must be an array");
            }
        }
        if let Some(val) = obj.get("evidence_refs") {
            if let Some(items) = val.as_array() {
                for (i, item) in items.iter().enumerate() {
                    self.validate_evidence_ref(item, &format!("evidence_refs[{}]", i));
                }
            } else {
                self.err("EVP-VR-01", "evidence_refs must be an array");
            }
        }
        if let Some(val) = obj.get("invalidation_triggers") {
            if let Some(items) = val.as_array() {
                if items.len() < 6 {
                    self.err(
                        "EVP-VR-01",
                        "invalidation_triggers must contain at least 6 items",
                    );
                }
                for item in items {
                    self.check_enum(item, "invalidation_triggers", &TRIGGERS, "EVP-VR-01");
                }
                self.check_unique_strings(items, "invalidation_triggers");
            } else {
                self.err("EVP-VR-01", "invalidation_triggers must be an array");
            }
        }
        if let Some(val) = obj.get("scope") {
            self.validate_scope(val, "scope");
        }
        if let Some(val) = obj.get("subject") {
            self.validate_subject(val, "subject");
        }
        if let Some(val) = obj.get("freshness") {
            self.validate_freshness(val);
        }
        if let Some(val) = obj.get("tir_hash") {
            self.check_sha_record(val, "tir_hash");
        }
        if let Some(val) = obj.get("tir_schema_version") {
            self.check_pattern(
                val,
                "tir_schema_version",
                val.as_str().map(is_tir_schema_version).unwrap_or(false),
                "EVP-VR-01",
            );
        }

        let status = obj.get("status").and_then(Value::as_str);
        if let Some(val) = obj.get("status_basis") {
            if let Some(basis) = val.as_object() {
                if let Some(status) = status {
                    if STATUSES.contains(&status) {
                        self.validate_status_basis(status, basis);
                    }
                }
            } else {
                self.err("EVP-VR-04", "status_basis must be an object");
            }
        }

        if let Some(status) = status {
            if STATUSES.contains(&status) {
                let rc = obj.get("runtime_check_ids").and_then(Value::as_array);
                let tr = obj.get("test_run_ids").and_then(Value::as_array);
                let fo = obj.get("failed_obligation_ids").and_then(Value::as_array);
                if status == "checked_runtime" {
                    if rc.map(|a| a.is_empty()).unwrap_or(true) {
                        self.err(
                            "EVP-VR-05",
                            "checked_runtime requires non-empty runtime_check_ids",
                        );
                    }
                } else if rc.map(|a| !a.is_empty()).unwrap_or(false) {
                    self.err(
                        "EVP-VR-05",
                        "runtime_check_ids must be empty unless status is checked_runtime",
                    );
                }
                if status == "tested" {
                    if tr.map(|a| a.is_empty()).unwrap_or(true) {
                        self.err("EVP-VR-05", "tested requires non-empty test_run_ids");
                    }
                } else if tr.map(|a| !a.is_empty()).unwrap_or(false) {
                    self.err(
                        "EVP-VR-05",
                        "test_run_ids must be empty unless status is tested",
                    );
                }
                if status == "rejected" {
                    if fo.map(|a| a.is_empty()).unwrap_or(true) {
                        self.err(
                            "EVP-VR-05",
                            "rejected requires non-empty failed_obligation_ids",
                        );
                    }
                } else if fo.map(|a| !a.is_empty()).unwrap_or(false) {
                    self.err(
                        "EVP-VR-05",
                        "failed_obligation_ids must be empty unless status is rejected",
                    );
                }
                let rule = obj.get("rule_id");
                let registry = obj.get("registry_version");
                if status == "not_applicable" {
                    if !matches!(rule, Some(Value::String(_))) {
                        self.err("EVP-VR-05", "not_applicable requires non-null rule_id");
                        self.err("EVP-VR-15", "not_applicable requires rule_id (D-14)");
                    }
                    if !matches!(registry, Some(Value::String(_))) {
                        self.err(
                            "EVP-VR-05",
                            "not_applicable requires non-null registry_version",
                        );
                        self.err(
                            "EVP-VR-15",
                            "not_applicable requires registry_version (D-14)",
                        );
                    }
                } else {
                    if !matches!(rule, Some(Value::Null)) {
                        if rule.is_some() {
                            self.err(
                                "EVP-VR-05",
                                "rule_id must be null unless status is not_applicable",
                            );
                        }
                    }
                    if !matches!(registry, Some(Value::Null)) {
                        if registry.is_some() {
                            self.err(
                                "EVP-VR-05",
                                "registry_version must be null unless status is not_applicable",
                            );
                        }
                    }
                }
            }
        }
    }

    fn validate_status_basis(&mut self, status: &str, basis: &BTreeMap<String, Value>) {
        let code = "EVP-VR-04";
        match status {
            "proven_static" => {
                let allowed = [
                    "basis_kind",
                    "proposition",
                    "verifier_id",
                    "verifier_version",
                    "ruleset_version",
                    "proof_logic_name",
                    "proof_logic_version",
                    "proof_object_format",
                    "proof_object_format_version",
                    "checker_id",
                    "checker_version",
                    "proof_artifact_id",
                    "proof_method",
                    "assumption_ids",
                    "scope",
                ];
                self.closed(basis, &allowed, code);
                let required = [
                    "basis_kind",
                    "proposition",
                    "verifier_id",
                    "verifier_version",
                    "ruleset_version",
                    "proof_logic_name",
                    "proof_logic_version",
                    "proof_object_format",
                    "proof_object_format_version",
                    "checker_id",
                    "checker_version",
                    "assumption_ids",
                    "scope",
                ];
                for key in required {
                    if !basis.contains_key(key) {
                        self.err(
                            code,
                            format!("status_basis missing required field '{}'", key),
                        );
                    }
                }
                if !basis.contains_key("proof_artifact_id") && !basis.contains_key("proof_method") {
                    self.err(
                        code,
                        "proven_static status_basis requires proof_artifact_id or proof_method",
                    );
                }
                if let Some(bk) = basis.get("basis_kind") {
                    match bk.as_str() {
                        Some("proof") => {}
                        Some(s) => self.err(
                            code,
                            format!("proven_static basis_kind must be proof, got '{}'", s),
                        ),
                        None => self.err(code, "basis_kind must be a string"),
                    }
                }
                for key in [
                    "proposition",
                    "verifier_id",
                    "verifier_version",
                    "ruleset_version",
                    "proof_logic_name",
                    "proof_logic_version",
                    "proof_object_format",
                    "proof_object_format_version",
                    "checker_id",
                    "checker_version",
                ] {
                    if let Some(val) = basis.get(key) {
                        self.check_string(val, &format!("status_basis.{}", key), 1);
                    }
                }
                if let Some(val) = basis.get("proof_artifact_id") {
                    self.check_identifier(val, "status_basis.proof_artifact_id");
                }
                if let Some(val) = basis.get("proof_method") {
                    self.check_string(val, "status_basis.proof_method", 1);
                }
                if let Some(val) = basis.get("assumption_ids") {
                    self.check_id_array(val, "status_basis.assumption_ids", 0, false);
                }
                if let Some(val) = basis.get("scope") {
                    self.validate_scope(val, "status_basis.scope");
                }
            }
            "checked_static" => {
                let allowed = [
                    "basis_kind",
                    "analysis_id",
                    "analysis_version",
                    "ruleset_version",
                    "conservativeness",
                    "precision",
                    "scope",
                ];
                self.closed(basis, &allowed, code);
                for key in [
                    "basis_kind",
                    "analysis_id",
                    "analysis_version",
                    "ruleset_version",
                    "scope",
                ] {
                    if !basis.contains_key(key) {
                        self.err(
                            code,
                            format!("status_basis missing required field '{}'", key),
                        );
                    }
                }
                if !basis.contains_key("conservativeness") && !basis.contains_key("precision") {
                    self.err(
                        code,
                        "checked_static status_basis requires conservativeness or precision",
                    );
                }
                if let Some(bk) = basis.get("basis_kind") {
                    match bk.as_str() {
                        Some("static_analysis") | Some("tool") => {}
                        Some(s) => {
                            self.err(code, format!("checked_static basis_kind invalid: '{}'", s))
                        }
                        None => self.err(code, "basis_kind must be a string"),
                    }
                }
                for key in ["analysis_id", "analysis_version", "ruleset_version"] {
                    if let Some(val) = basis.get(key) {
                        self.check_string(val, &format!("status_basis.{}", key), 1);
                    }
                }
                if let Some(val) = basis.get("conservativeness") {
                    self.check_bool(val, "status_basis.conservativeness");
                }
                if let Some(val) = basis.get("precision") {
                    self.check_string(val, "status_basis.precision", 1);
                }
                if let Some(val) = basis.get("scope") {
                    self.validate_scope(val, "status_basis.scope");
                }
            }
            "checked_runtime" => {
                let allowed = [
                    "basis_kind",
                    "runtime_check_ids",
                    "program_points",
                    "in_tir",
                    "in_final_artifact",
                ];
                self.closed(basis, &allowed, code);
                for key in allowed {
                    if !basis.contains_key(key) {
                        self.err(
                            code,
                            format!("status_basis missing required field '{}'", key),
                        );
                    }
                }
                if let Some(bk) = basis.get("basis_kind") {
                    match bk.as_str() {
                        Some("runtime") => {}
                        Some(s) => self.err(
                            code,
                            format!("checked_runtime basis_kind must be runtime, got '{}'", s),
                        ),
                        None => self.err(code, "basis_kind must be a string"),
                    }
                }
                if let Some(val) = basis.get("runtime_check_ids") {
                    self.check_id_array(val, "status_basis.runtime_check_ids", 1, true);
                }
                if let Some(val) = basis.get("program_points") {
                    self.check_string_array(val, "status_basis.program_points", 1, 1);
                }
                if let Some(val) = basis.get("in_tir") {
                    self.check_bool(val, "status_basis.in_tir");
                }
                if let Some(val) = basis.get("in_final_artifact") {
                    self.check_string(val, "status_basis.in_final_artifact", 1);
                }
            }
            "tested" => {
                let allowed = [
                    "basis_kind",
                    "test_run_ids",
                    "test_corpus_id",
                    "environment_hashes",
                    "failure_count",
                    "coverage_ref",
                    "seed",
                    "replay_ref",
                ];
                self.closed(basis, &allowed, code);
                for key in [
                    "basis_kind",
                    "test_run_ids",
                    "test_corpus_id",
                    "environment_hashes",
                    "failure_count",
                ] {
                    if !basis.contains_key(key) {
                        self.err(
                            code,
                            format!("status_basis missing required field '{}'", key),
                        );
                    }
                }
                if let Some(bk) = basis.get("basis_kind") {
                    match bk.as_str() {
                        Some("test") | Some("mutation") => {}
                        Some(s) => self.err(code, format!("tested basis_kind invalid: '{}'", s)),
                        None => self.err(code, "basis_kind must be a string"),
                    }
                }
                if let Some(val) = basis.get("test_run_ids") {
                    self.check_id_array(val, "status_basis.test_run_ids", 1, true);
                }
                if let Some(val) = basis.get("test_corpus_id") {
                    self.check_string(val, "status_basis.test_corpus_id", 1);
                }
                if let Some(val) = basis.get("environment_hashes") {
                    if val.as_object().is_none() {
                        self.err(code, "status_basis.environment_hashes must be an object");
                    }
                }
                if let Some(val) = basis.get("failure_count") {
                    self.check_int(val, "status_basis.failure_count", Some(0));
                }
                for key in ["coverage_ref", "seed", "replay_ref"] {
                    if let Some(val) = basis.get(key) {
                        self.check_string(val, &format!("status_basis.{}", key), 1);
                    }
                }
            }
            "assumed" => {
                self.closed(basis, &["basis_kind", "assumption_ids"], code);
                for key in ["basis_kind", "assumption_ids"] {
                    if !basis.contains_key(key) {
                        self.err(
                            code,
                            format!("status_basis missing required field '{}'", key),
                        );
                    }
                }
                if let Some(bk) = basis.get("basis_kind") {
                    match bk.as_str() {
                        Some("assumption") => {}
                        Some(s) => self.err(
                            code,
                            format!("assumed basis_kind must be assumption, got '{}'", s),
                        ),
                        None => self.err(code, "basis_kind must be a string"),
                    }
                }
                if let Some(val) = basis.get("assumption_ids") {
                    self.check_id_array(val, "status_basis.assumption_ids", 1, true);
                }
            }
            "unknown" => {
                self.closed(
                    basis,
                    &["basis_kind", "reason_code", "analysis_scope", "review_ref"],
                    code,
                );
                for key in ["basis_kind", "reason_code", "analysis_scope"] {
                    if !basis.contains_key(key) {
                        self.err(
                            code,
                            format!("status_basis missing required field '{}'", key),
                        );
                    }
                }
                if let Some(bk) = basis.get("basis_kind") {
                    match bk.as_str() {
                        Some("tool") | Some("manual_review") => {}
                        Some(s) => self.err(code, format!("unknown basis_kind invalid: '{}'", s)),
                        None => self.err(code, "basis_kind must be a string"),
                    }
                }
                for key in ["reason_code", "analysis_scope", "review_ref"] {
                    if let Some(val) = basis.get(key) {
                        self.check_string(val, &format!("status_basis.{}", key), 1);
                    }
                }
            }
            "rejected" => {
                self.closed(
                    basis,
                    &["basis_kind", "failed_obligation_ids", "diagnostic_ref"],
                    code,
                );
                for key in ["basis_kind", "failed_obligation_ids", "diagnostic_ref"] {
                    if !basis.contains_key(key) {
                        self.err(
                            code,
                            format!("status_basis missing required field '{}'", key),
                        );
                    }
                }
                if let Some(bk) = basis.get("basis_kind") {
                    self.check_enum(
                        bk,
                        "status_basis.basis_kind",
                        &["proof", "static_analysis", "runtime", "test", "tool"],
                        code,
                    );
                }
                if let Some(val) = basis.get("failed_obligation_ids") {
                    self.check_id_array(val, "status_basis.failed_obligation_ids", 1, true);
                }
                if let Some(val) = basis.get("diagnostic_ref") {
                    self.check_string(val, "status_basis.diagnostic_ref", 1);
                }
            }
            "not_applicable" => {
                self.closed(basis, &["basis_kind", "rule_id", "registry_version"], code);
                for key in ["basis_kind", "rule_id", "registry_version"] {
                    if !basis.contains_key(key) {
                        self.err(
                            code,
                            format!("status_basis missing required field '{}'", key),
                        );
                    }
                }
                if let Some(bk) = basis.get("basis_kind") {
                    match bk.as_str() {
                        Some("tool") => {}
                        Some(s) => self.err(
                            code,
                            format!("not_applicable basis_kind must be tool, got '{}'", s),
                        ),
                        None => self.err(code, "basis_kind must be a string"),
                    }
                }
                if let Some(val) = basis.get("rule_id") {
                    self.check_pattern(
                        val,
                        "status_basis.rule_id",
                        val.as_str().map(is_rule_id).unwrap_or(false),
                        code,
                    );
                }
                if let Some(val) = basis.get("registry_version") {
                    self.check_pattern(
                        val,
                        "status_basis.registry_version",
                        val.as_str().map(is_registry_version).unwrap_or(false),
                        code,
                    );
                }
            }
            _ => {}
        }
    }

    pub fn validate_evidence(&mut self, v: &Value) {
        let allowed = [
            "artifact_retrievable",
            "artifact_uri",
            "configuration",
            "created_at",
            "dependencies",
            "evidence_id",
            "evidence_kind",
            "evidence_type",
            "inline_payload",
            "input_hashes",
            "limitations",
            "output",
            "output_digest",
            "producer",
            "record_kind",
            "signature_ref",
            "status",
            "version",
            "proof",
            "test",
            "runtime_check",
            "mutation",
            "tcb",
            "transformation",
            "operational",
        ];
        let Some(obj) = v.as_object() else {
            self.err("EVP-VR-01", "evidence record must be an object");
            return;
        };
        self.closed(obj, &allowed, "EVP-VR-01");
        let required = [
            "artifact_retrievable",
            "artifact_uri",
            "configuration",
            "created_at",
            "dependencies",
            "evidence_id",
            "evidence_kind",
            "evidence_type",
            "inline_payload",
            "input_hashes",
            "limitations",
            "output",
            "output_digest",
            "producer",
            "record_kind",
            "signature_ref",
            "status",
            "version",
        ];
        for key in required {
            let _ = self.require(obj, key, "EVP-VR-01");
        }
        if let Some(rk) = obj.get("record_kind") {
            match rk.as_str() {
                Some("themis.evidence_record.v1") => {}
                Some(s) => self.err(
                    "EVP-VR-01",
                    format!("record_kind must be themis.evidence_record.v1, got '{}'", s),
                ),
                None => self.err("EVP-VR-01", "record_kind must be a string"),
            }
        }
        if let Some(id) = obj.get("evidence_id") {
            self.check_identifier(id, "evidence_id");
        }
        let kind = obj.get("evidence_kind").and_then(Value::as_str);
        if let Some(k) = obj.get("evidence_kind") {
            self.check_enum(k, "evidence_kind", &EVIDENCE_KINDS, "EVP-VR-01");
        }
        if let Some(et) = obj.get("evidence_type") {
            if et.as_str().is_none() {
                self.err("EVP-VR-01", "evidence_type must be a string");
            }
        }
        for key in ["created_at", "signature_ref", "version"] {
            if let Some(val) = obj.get(key) {
                self.check_string(val, key, 1);
            }
        }
        if let Some(val) = obj.get("status") {
            self.check_enum(val, "status", &HEALTH_STATUSES, "EVP-VR-03");
        }
        if let Some(val) = obj.get("artifact_retrievable") {
            self.check_bool(val, "artifact_retrievable");
        }
        if let Some(val) = obj.get("artifact_uri") {
            self.check_nullable_string(val, "artifact_uri", 0);
        }
        if let Some(val) = obj.get("inline_payload") {
            if !matches!(val, Value::Null) && val.as_object().is_none() {
                self.err("EVP-VR-01", "inline_payload must be an object or null");
            }
        }
        if let Some(val) = obj.get("output") {
            if !matches!(val, Value::Null) && val.as_object().is_none() {
                self.err("EVP-VR-01", "output must be an object or null");
            }
        }
        if let Some(val) = obj.get("output_digest") {
            self.check_sha_record(val, "output_digest");
        }
        if let Some(val) = obj.get("producer") {
            if let Some(p) = self.check_object(
                val,
                "producer",
                &["id", "version", "kind"],
                &["id", "version", "kind"],
                "EVP-VR-01",
                "EVP-VR-01",
            ) {
                if let Some(id) = p.get("id") {
                    self.check_string(id, "producer.id", 1);
                }
                if let Some(ver) = p.get("version") {
                    self.check_string(ver, "producer.version", 1);
                }
                if let Some(k) = p.get("kind") {
                    self.check_enum(
                        k,
                        "producer.kind",
                        &["tool", "person", "service"],
                        "EVP-VR-01",
                    );
                }
            }
        }
        if let Some(val) = obj.get("configuration") {
            if let Some(c) = self.check_object(
                val,
                "configuration",
                &["command", "ruleset_version", "flags"],
                &["command"],
                "EVP-VR-01",
                "EVP-VR-01",
            ) {
                if let Some(cmd) = c.get("command") {
                    self.check_nullable_string(cmd, "configuration.command", 0);
                }
                if let Some(rs) = c.get("ruleset_version") {
                    self.check_nullable_string(rs, "configuration.ruleset_version", 0);
                }
                if let Some(fl) = c.get("flags") {
                    self.check_string_array(fl, "configuration.flags", 0, 0);
                }
            }
        }
        if let Some(val) = obj.get("input_hashes") {
            if let Some(ih) = self.check_object(
                val,
                "input_hashes",
                &[
                    "source_revision",
                    "tir_hash",
                    "corpus",
                    "environment",
                    "artifacts",
                    "upstream_evidence",
                ],
                &["source_revision", "tir_hash"],
                "EVP-VR-01",
                "EVP-VR-01",
            ) {
                if let Some(sr) = ih.get("source_revision") {
                    self.check_string(sr, "input_hashes.source_revision", 1);
                }
                if let Some(th) = ih.get("tir_hash") {
                    self.check_sha_record(th, "input_hashes.tir_hash");
                }
                for key in ["corpus", "environment"] {
                    if let Some(d) = ih.get(key) {
                        self.check_sha_record(d, &format!("input_hashes.{}", key));
                    }
                }
                if let Some(arts) = ih.get("artifacts") {
                    if let Some(items) = arts.as_array() {
                        for (i, item) in items.iter().enumerate() {
                            let name = format!("input_hashes.artifacts[{}]", i);
                            if let Some(a) = self.check_object(
                                item,
                                &name,
                                &["role", "digest"],
                                &["role", "digest"],
                                "EVP-VR-01",
                                "EVP-VR-01",
                            ) {
                                if let Some(role) = a.get("role") {
                                    self.check_string(role, "artifact.role", 1);
                                }
                                if let Some(d) = a.get("digest") {
                                    self.check_sha_record(d, "artifact.digest");
                                }
                            }
                        }
                    } else {
                        self.err("EVP-VR-01", "input_hashes.artifacts must be an array");
                    }
                }
                if let Some(up) = ih.get("upstream_evidence") {
                    if let Some(items) = up.as_array() {
                        for item in items {
                            self.check_sha_record(item, "input_hashes.upstream_evidence");
                        }
                    } else {
                        self.err(
                            "EVP-VR-01",
                            "input_hashes.upstream_evidence must be an array",
                        );
                    }
                }
            }
        }
        if let Some(val) = obj.get("limitations") {
            if let Some(items) = val.as_array() {
                for (i, item) in items.iter().enumerate() {
                    let name = format!("limitations[{}]", i);
                    if let Some(l) = self.check_object(
                        item,
                        &name,
                        &["id", "text"],
                        &["id", "text"],
                        "EVP-VR-01",
                        "EVP-VR-01",
                    ) {
                        if let Some(id) = l.get("id") {
                            self.check_identifier(id, "limitation.id");
                        }
                        if let Some(text) = l.get("text") {
                            self.check_string(text, "limitation.text", 1);
                        }
                    }
                }
            } else {
                self.err("EVP-VR-01", "limitations must be an array");
            }
        }
        if let Some(val) = obj.get("dependencies") {
            if let Some(items) = val.as_array() {
                for (i, item) in items.iter().enumerate() {
                    self.validate_derived_from_entry(item, &format!("dependencies[{}]", i));
                }
            } else {
                self.err("EVP-VR-01", "dependencies must be an array");
            }
        }

        if let Some(uri) = obj.get("artifact_uri") {
            if let Some(inline) = obj.get("inline_payload") {
                if !matches!(uri, Value::Null) && !matches!(inline, Value::Null) {
                    self.err(
                        "EVP-VR-12",
                        "artifact_uri and inline_payload are mutually exclusive",
                    );
                }
            }
        }

        if let Some(kind) = kind {
            let (payload_key, allowed_types): (&str, &[&str]) = match kind {
                "proof" => (
                    "proof",
                    &[
                        "formal_proof_object",
                        "proof_checker_result",
                        "static_analysis_result",
                        "compiler_diagnostic_result",
                    ],
                ),
                "test" => (
                    "test",
                    &[
                        "property_based_test_report",
                        "fuzzing_report",
                        "differential_execution_report",
                        "unit_integration_system_test_result",
                    ],
                ),
                "runtime_check" => ("runtime_check", &["runtime_check_record", "runtime_trace"]),
                "mutation" => ("mutation", &["mutation_test_report"]),
                "tcb" => ("tcb", &["tcb_manifest_reference"]),
                "transformation" => (
                    "transformation",
                    &["translation_validation_result", "transformation_record"],
                ),
                "operational" => (
                    "operational",
                    &["operational_runtime_evidence", "benchmark_report"],
                ),
                _ => return,
            };
            if let Some(et) = obj.get("evidence_type") {
                match et.as_str() {
                    Some(s) if allowed_types.contains(&s) => {}
                    Some(s) => self.err(
                        "EVP-VR-01",
                        format!(
                            "evidence_type '{}' is invalid for evidence_kind '{}'",
                            s, kind
                        ),
                    ),
                    None => {}
                }
            }
            let Some(payload_val) = obj.get(payload_key) else {
                self.err(
                    "EVP-VR-01",
                    format!(
                        "evidence record of kind '{}' is missing payload '{}'",
                        kind, payload_key
                    ),
                );
                return;
            };
            match kind {
                "proof" => self.validate_ev_proof(payload_val),
                "test" => self.validate_ev_test(payload_val),
                "runtime_check" => self.validate_ev_runtime_check(payload_val),
                "mutation" => self.validate_ev_mutation(payload_val),
                "tcb" => self.validate_ev_tcb(payload_val),
                "transformation" => self.validate_ev_transformation(payload_val),
                "operational" => self.validate_ev_operational(payload_val),
                _ => {}
            }
            if kind == "transformation"
                && obj.get("evidence_type").and_then(Value::as_str)
                    == Some("translation_validation_result")
            {
                let missing = match payload_val.get("translation_validation") {
                    Some(Value::Object(_)) => false,
                    _ => true,
                };
                if missing {
                    self.err(
                        "EVP-VR-01",
                        "translation_validation_result requires translation_validation object",
                    );
                }
            }
        }
    }

    fn validate_ev_proof(&mut self, v: &Value) {
        let Some(obj) = self.check_object(
            v,
            "proof",
            &[
                "obligation_id",
                "verifier_id",
                "verifier_version",
                "ruleset_version",
                "verdict",
            ],
            &[
                "obligation_id",
                "verifier_id",
                "verifier_version",
                "ruleset_version",
                "verdict",
            ],
            "EVP-VR-01",
            "EVP-VR-01",
        ) else {
            return;
        };
        for key in [
            "obligation_id",
            "verifier_id",
            "verifier_version",
            "ruleset_version",
        ] {
            if let Some(val) = obj.get(key) {
                self.check_string(val, &format!("proof.{}", key), 1);
            }
        }
        if let Some(val) = obj.get("verdict") {
            self.check_enum(
                val,
                "proof.verdict",
                &[
                    "proven_static",
                    "checked_static",
                    "rejected",
                    "unknown",
                    "unsupported",
                ],
                "EVP-VR-01",
            );
        }
    }

    fn validate_ev_test(&mut self, v: &Value) {
        let Some(obj) = self.check_object(
            v,
            "test",
            &[
                "suite",
                "case_ids",
                "run_digest",
                "coverage",
                "failure_count",
            ],
            &["suite", "case_ids", "run_digest", "failure_count"],
            "EVP-VR-01",
            "EVP-VR-01",
        ) else {
            return;
        };
        if let Some(val) = obj.get("suite") {
            self.check_string(val, "test.suite", 1);
        }
        if let Some(val) = obj.get("case_ids") {
            self.check_string_array(val, "test.case_ids", 1, 1);
        }
        if let Some(val) = obj.get("run_digest") {
            self.check_sha_record(val, "test.run_digest");
        }
        if let Some(val) = obj.get("failure_count") {
            self.check_int(val, "test.failure_count", Some(0));
        }
        if let Some(cov) = obj.get("coverage") {
            if !matches!(cov, Value::Null) {
                if let Some(c) = self.check_object(
                    cov,
                    "test.coverage",
                    &["scope_hash", "status", "included", "excluded"],
                    &["status", "included", "excluded"],
                    "EVP-VR-01",
                    "EVP-VR-01",
                ) {
                    if let Some(st) = c.get("status") {
                        self.check_enum(
                            st,
                            "coverage.status",
                            &["full", "partial", "none"],
                            "EVP-VR-01",
                        );
                    }
                    for key in ["included", "excluded"] {
                        if let Some(arr) = c.get(key) {
                            self.check_string_array(arr, &format!("coverage.{}", key), 0, 0);
                        }
                    }
                    if let Some(sh) = c.get("scope_hash") {
                        if !matches!(sh, Value::Null) {
                            self.check_sha_record(sh, "coverage.scope_hash");
                        }
                    }
                }
            }
        }
    }

    fn validate_ev_runtime_check(&mut self, v: &Value) {
        let Some(obj) = self.check_object(
            v,
            "runtime_check",
            &["plan_id", "schema_version", "runtime_checks"],
            &["schema_version", "runtime_checks"],
            "EVP-VR-01",
            "EVP-VR-01",
        ) else {
            return;
        };
        if let Some(pid) = obj.get("plan_id") {
            self.check_nullable_string(pid, "runtime_check.plan_id", 0);
        }
        if let Some(sv) = obj.get("schema_version") {
            self.check_string(sv, "runtime_check.schema_version", 1);
        }
        if let Some(rc) = obj.get("runtime_checks") {
            if let Some(items) = rc.as_array() {
                if items.is_empty() {
                    self.err("EVP-VR-01", "runtime_checks must contain at least 1 item");
                }
                for (i, item) in items.iter().enumerate() {
                    let name = format!("runtime_checks[{}]", i);
                    let required = [
                        "check_id",
                        "kind",
                        "condition",
                        "program_point",
                        "inputs_dependencies",
                        "failure_behavior",
                        "mandatory",
                        "removable_under_proof",
                        "present_in_final_artifact",
                    ];
                    if let Some(c) = self.check_object(
                        item,
                        &name,
                        &required,
                        &required,
                        "EVP-VR-01",
                        "EVP-VR-01",
                    ) {
                        if let Some(id) = c.get("check_id") {
                            self.check_identifier(id, "runtime_check.check_id");
                        }
                        for key in [
                            "kind",
                            "condition",
                            "program_point",
                            "failure_behavior",
                            "present_in_final_artifact",
                        ] {
                            if let Some(val) = c.get(key) {
                                self.check_string(val, &format!("runtime_check.{}", key), 1);
                            }
                        }
                        if let Some(inp) = c.get("inputs_dependencies") {
                            self.check_string_array(inp, "runtime_check.inputs_dependencies", 0, 0);
                        }
                        for key in ["mandatory", "removable_under_proof"] {
                            if let Some(val) = c.get(key) {
                                self.check_bool(val, &format!("runtime_check.{}", key));
                            }
                        }
                    }
                }
            } else {
                self.err("EVP-VR-01", "runtime_check.runtime_checks must be an array");
            }
        }
    }

    pub fn validate_ev_mutation(&mut self, v: &Value) {
        let allowed = [
            "mutation_operator_set",
            "equivalent_mutant_policy",
            "mutants_generated",
            "mutants_killed",
            "mutants_survived",
            "mutants_equivalent",
            "survived_mutant_ids",
            "excluded_equivalent_mutant_ids",
            "mutation_score",
            "scope_targets",
            "target_class",
            "domain",
            "assurance_profile",
            "threshold_reference",
            "test_run_ids",
            "test_corpus_id",
            "environment_hashes",
            "seed",
            "replay_ref",
        ];
        let required = [
            "mutation_operator_set",
            "equivalent_mutant_policy",
            "mutants_generated",
            "mutants_killed",
            "mutants_survived",
            "mutants_equivalent",
            "survived_mutant_ids",
            "excluded_equivalent_mutant_ids",
            "mutation_score",
            "scope_targets",
            "target_class",
            "domain",
            "assurance_profile",
            "test_run_ids",
            "test_corpus_id",
            "environment_hashes",
        ];
        let Some(obj) =
            self.check_object(v, "mutation", &allowed, &required, "EVP-VR-01", "EVP-VR-01")
        else {
            return;
        };
        if let Some(val) = obj.get("mutation_operator_set") {
            if let Some(os) = self.check_object(
                val,
                "mutation_operator_set",
                &["operator_set_id", "version", "operators"],
                &["operator_set_id", "version", "operators"],
                "EVP-VR-01",
                "EVP-VR-01",
            ) {
                for key in ["operator_set_id", "version"] {
                    if let Some(x) = os.get(key) {
                        self.check_string(x, &format!("mutation_operator_set.{}", key), 1);
                    }
                }
                if let Some(ops) = os.get("operators") {
                    if let Some(items) = ops.as_array() {
                        if items.is_empty() {
                            self.err(
                                "EVP-VR-01",
                                "mutation_operator_set.operators must be non-empty",
                            );
                        }
                        for (i, item) in items.iter().enumerate() {
                            let name = format!("operators[{}]", i);
                            if let Some(op) = self.check_object(
                                item,
                                &name,
                                &["name", "definition", "default", "rationale"],
                                &["name", "definition", "default"],
                                "EVP-VR-01",
                                "EVP-VR-01",
                            ) {
                                for key in ["name", "definition"] {
                                    if let Some(x) = op.get(key) {
                                        self.check_string(x, &format!("operator.{}", key), 1);
                                    }
                                }
                                if let Some(d) = op.get("default") {
                                    self.check_bool(d, "operator.default");
                                }
                                if let Some(r) = op.get("rationale") {
                                    self.check_nullable_string(r, "operator.rationale", 0);
                                }
                            }
                        }
                    } else {
                        self.err(
                            "EVP-VR-01",
                            "mutation_operator_set.operators must be an array",
                        );
                    }
                }
            }
        }
        if let Some(val) = obj.get("equivalent_mutant_policy") {
            if let Some(p) = self.check_object(
                val,
                "equivalent_mutant_policy",
                &["triage_rule", "exclusions"],
                &["triage_rule", "exclusions"],
                "EVP-VR-01",
                "EVP-VR-01",
            ) {
                if let Some(t) = p.get("triage_rule") {
                    self.check_string(t, "equivalent_mutant_policy.triage_rule", 1);
                }
                if let Some(ex) = p.get("exclusions") {
                    if let Some(items) = ex.as_array() {
                        for (i, item) in items.iter().enumerate() {
                            let name = format!("exclusions[{}]", i);
                            if let Some(e) = self.check_object(
                                item,
                                &name,
                                &["mutant_id", "justification"],
                                &["mutant_id", "justification"],
                                "EVP-VR-01",
                                "EVP-VR-01",
                            ) {
                                for key in ["mutant_id", "justification"] {
                                    if let Some(x) = e.get(key) {
                                        self.check_string(x, &format!("exclusion.{}", key), 1);
                                    }
                                }
                            }
                        }
                    } else {
                        self.err(
                            "EVP-VR-01",
                            "equivalent_mutant_policy.exclusions must be an array",
                        );
                    }
                }
            }
        }
        for key in [
            "mutants_generated",
            "mutants_killed",
            "mutants_survived",
            "mutants_equivalent",
        ] {
            if let Some(val) = obj.get(key) {
                self.check_int(val, &format!("mutation.{}", key), Some(0));
            }
        }
        for key in ["survived_mutant_ids", "excluded_equivalent_mutant_ids"] {
            if let Some(val) = obj.get(key) {
                self.check_string_array(val, &format!("mutation.{}", key), 0, 1);
            }
        }
        if let Some(val) = obj.get("mutation_score") {
            if let Some(ms) = self.check_object(
                val,
                "mutation_score",
                &["numerator", "denominator"],
                &["numerator", "denominator"],
                "EVP-VR-01",
                "EVP-VR-01",
            ) {
                if let Some(n) = ms.get("numerator") {
                    self.check_int(n, "mutation_score.numerator", Some(0));
                }
                if let Some(d) = ms.get("denominator") {
                    self.check_int(d, "mutation_score.denominator", Some(1));
                }
            }
        }
        if let Some(val) = obj.get("scope_targets") {
            self.check_string_array(val, "mutation.scope_targets", 1, 1);
        }
        if let Some(val) = obj.get("target_class") {
            self.check_enum(
                val,
                "target_class",
                &[
                    "verifier_rules",
                    "tctl_validator_rules",
                    "claim_mapping_rules",
                    "application_code",
                ],
                "EVP-VR-01",
            );
        }
        if let Some(val) = obj.get("domain") {
            self.check_enum(val, "domain", &DOMAINS, "EVP-VR-01");
        }
        if let Some(val) = obj.get("assurance_profile") {
            self.check_enum(val, "assurance_profile", &PROFILES, "EVP-VR-01");
        }
        for key in ["threshold_reference", "seed", "replay_ref"] {
            if let Some(val) = obj.get(key) {
                self.check_nullable_string(val, &format!("mutation.{}", key), 0);
            }
        }
        if let Some(val) = obj.get("test_run_ids") {
            self.check_id_array(val, "mutation.test_run_ids", 1, true);
        }
        if let Some(val) = obj.get("test_corpus_id") {
            self.check_string(val, "mutation.test_corpus_id", 1);
        }
        if let Some(val) = obj.get("environment_hashes") {
            if val.as_object().is_none() {
                self.err("EVP-VR-01", "mutation.environment_hashes must be an object");
            }
        }
    }

    fn validate_ev_tcb(&mut self, v: &Value) {
        let Some(obj) = self.check_object(
            v,
            "tcb",
            &[
                "manifest_id",
                "manifest_hash",
                "assurance_profile",
                "accepted_assumption_ids",
            ],
            &[
                "manifest_id",
                "manifest_hash",
                "assurance_profile",
                "accepted_assumption_ids",
            ],
            "EVP-VR-01",
            "EVP-VR-01",
        ) else {
            return;
        };
        if let Some(mid) = obj.get("manifest_id") {
            let ok = mid.as_str().map(is_manifest_id).unwrap_or(false);
            self.check_pattern(mid, "tcb.manifest_id", ok, "EVP-VR-01");
            if mid.as_str().is_some() && !ok {
                self.err(
                    "EVP-VR-18",
                    "tcb.manifest_id does not match TCB manifest ID pattern",
                );
            }
        }
        if let Some(mh) = obj.get("manifest_hash") {
            self.check_sha_record(mh, "tcb.manifest_hash");
        }
        if let Some(profile) = obj.get("assurance_profile") {
            self.check_enum(profile, "tcb.assurance_profile", &PROFILES, "EVP-VR-01");
        }
        if let Some(ids) = obj.get("accepted_assumption_ids") {
            self.check_id_array(ids, "tcb.accepted_assumption_ids", 0, false);
        }
    }

    fn validate_ev_transformation(&mut self, v: &Value) {
        let Some(obj) = self.check_object(
            v,
            "transformation",
            &[
                "pass_id",
                "pass_version",
                "mechanism",
                "contract_ref",
                "input_hash",
                "output_hash",
                "translation_validation",
            ],
            &[
                "pass_id",
                "pass_version",
                "mechanism",
                "input_hash",
                "output_hash",
            ],
            "EVP-VR-01",
            "EVP-VR-01",
        ) else {
            return;
        };
        for key in ["pass_id", "pass_version"] {
            if let Some(val) = obj.get(key) {
                self.check_string(val, &format!("transformation.{}", key), 1);
            }
        }
        if let Some(val) = obj.get("mechanism") {
            self.check_enum(
                val,
                "transformation.mechanism",
                &[
                    "differential_execution",
                    "bounded_translation_validation",
                    "transformation_record",
                ],
                "EVP-VR-01",
            );
        }
        if let Some(val) = obj.get("contract_ref") {
            self.check_nullable_string(val, "transformation.contract_ref", 0);
        }
        for key in ["input_hash", "output_hash"] {
            if let Some(val) = obj.get(key) {
                self.check_sha_record(val, &format!("transformation.{}", key));
            }
        }
        if let Some(tv) = obj.get("translation_validation") {
            if !matches!(tv, Value::Null) {
                if let Some(t) = self.check_object(
                    tv,
                    "transformation.translation_validation",
                    &[
                        "validator_id",
                        "validator_version",
                        "bounds",
                        "result",
                        "bounded",
                    ],
                    &["validator_id", "validator_version", "bounds", "result"],
                    "EVP-VR-01",
                    "EVP-VR-01",
                ) {
                    for key in ["validator_id", "validator_version", "bounds"] {
                        if let Some(val) = t.get(key) {
                            self.check_string(val, &format!("translation_validation.{}", key), 1);
                        }
                    }
                    if let Some(r) = t.get("result") {
                        self.check_enum(
                            r,
                            "translation_validation.result",
                            &["pass", "fail", "unknown"],
                            "EVP-VR-01",
                        );
                    }
                    if let Some(b) = t.get("bounded") {
                        if b.as_bool() != Some(true) {
                            self.err("EVP-VR-01", "translation_validation.bounded must be true");
                        }
                    }
                }
            }
        }
    }

    fn validate_ev_operational(&mut self, v: &Value) {
        let Some(obj) = self.check_object(
            v,
            "operational",
            &[
                "runtime_evidence_schema_version",
                "coverage_classes",
                "operational_log",
            ],
            &["runtime_evidence_schema_version", "coverage_classes"],
            "EVP-VR-01",
            "EVP-VR-01",
        ) else {
            return;
        };
        if let Some(sv) = obj.get("runtime_evidence_schema_version") {
            self.check_string(sv, "operational.runtime_evidence_schema_version", 1);
        }
        if let Some(val) = obj.get("coverage_classes") {
            if let Some(items) = val.as_array() {
                if items.is_empty() {
                    self.err(
                        "EVP-VR-01",
                        "operational.coverage_classes must be non-empty",
                    );
                }
                for (i, item) in items.iter().enumerate() {
                    let name = format!("coverage_classes[{}]", i);
                    if let Some(c) = self.check_object(
                        item,
                        &name,
                        &["class_id", "covered", "record_ref"],
                        &["class_id", "covered", "record_ref"],
                        "EVP-VR-01",
                        "EVP-VR-01",
                    ) {
                        if let Some(cid) = c.get("class_id") {
                            self.check_string(cid, "coverage_class.class_id", 1);
                        }
                        if let Some(cov) = c.get("covered") {
                            self.check_bool(cov, "coverage_class.covered");
                        }
                        if let Some(rr) = c.get("record_ref") {
                            self.check_sha_record(rr, "coverage_class.record_ref");
                        }
                    }
                }
            } else {
                self.err("EVP-VR-01", "operational.coverage_classes must be an array");
            }
        }
        if let Some(val) = obj.get("operational_log") {
            if let Some(items) = val.as_array() {
                for (i, item) in items.iter().enumerate() {
                    let name = format!("operational_log[{}]", i);
                    if let Some(l) = self.check_object(
                        item,
                        &name,
                        &["sequence", "timestamp", "duration_ms", "event"],
                        &["sequence", "timestamp", "duration_ms", "event"],
                        "EVP-VR-01",
                        "EVP-VR-01",
                    ) {
                        if let Some(seq) = l.get("sequence") {
                            self.check_int(seq, "operational_log.sequence", Some(0));
                        }
                        if let Some(d) = l.get("duration_ms") {
                            self.check_int(d, "operational_log.duration_ms", Some(0));
                        }
                        for key in ["timestamp", "event"] {
                            if let Some(val) = l.get(key) {
                                self.check_string(val, &format!("operational_log.{}", key), 1);
                            }
                        }
                    }
                }
            } else {
                self.err("EVP-VR-01", "operational.operational_log must be an array");
            }
        }
    }

    pub fn validate_assumption(&mut self, v: &Value) {
        let allowed = [
            "acceptance_state",
            "assumption_id",
            "canonicalization_version",
            "dependent_claim_ids",
            "expiry",
            "owner",
            "provenance",
            "rationale",
            "record_kind",
            "review_trigger",
            "schema_version",
            "scope",
        ];
        let Some(obj) = v.as_object() else {
            self.err("EVP-VR-01", "assumption record must be an object");
            return;
        };
        self.closed(obj, &allowed, "EVP-VR-01");
        for key in allowed {
            let _ = self.require(obj, key, "EVP-VR-01");
        }
        if let Some(rk) = obj.get("record_kind") {
            match rk.as_str() {
                Some("themis.assumption_record.v1") => {}
                Some(s) => self.err(
                    "EVP-VR-01",
                    format!(
                        "record_kind must be themis.assumption_record.v1, got '{}'",
                        s
                    ),
                ),
                None => self.err("EVP-VR-01", "record_kind must be a string"),
            }
        }
        if let Some(sv) = obj.get("schema_version") {
            match sv.as_str() {
                Some("1.0") => {}
                Some(s) => self.err(
                    "EVP-VR-02",
                    format!("assumption schema_version must be 1.0, got '{}'", s),
                ),
                None => self.err("EVP-VR-01", "schema_version must be a string"),
            }
        }
        if let Some(cv) = obj.get("canonicalization_version") {
            match cv.as_str() {
                Some("jcs-rfc8785-1") => {}
                Some(s) => self.err(
                    "EVP-VR-02",
                    format!(
                        "assumption canonicalization_version must be jcs-rfc8785-1, got '{}'",
                        s
                    ),
                ),
                None => self.err("EVP-VR-01", "canonicalization_version must be a string"),
            }
        }
        if let Some(id) = obj.get("assumption_id") {
            self.check_identifier(id, "assumption_id");
        }
        for key in ["owner", "scope", "rationale"] {
            if let Some(val) = obj.get(key) {
                self.check_string(val, &format!("assumption.{}", key), 1);
            }
        }
        if let Some(rt) = obj.get("review_trigger") {
            self.check_nullable_string(rt, "assumption.review_trigger", 0);
        }
        if let Some(ex) = obj.get("expiry") {
            if let Some(s) = ex.as_str() {
                if !is_expiry(s) {
                    self.err("EVP-VR-01", "assumption.expiry has invalid date format");
                }
            } else if !matches!(ex, Value::Null) {
                self.err("EVP-VR-01", "assumption.expiry must be a string or null");
            }
        }
        let review_ok = matches!(obj.get("review_trigger"), Some(Value::String(_)));
        let expiry_ok = matches!(obj.get("expiry"), Some(Value::String(_)));
        if !review_ok && !expiry_ok {
            self.err(
                "EVP-VR-17",
                "assumption requires non-null review_trigger or expiry",
            );
        }
        if let Some(ids) = obj.get("dependent_claim_ids") {
            self.check_id_array(ids, "assumption.dependent_claim_ids", 0, false);
        }
        if let Some(state) = obj.get("acceptance_state") {
            self.check_enum(state, "acceptance_state", &ACCEPTANCE_STATES, "EVP-VR-01");
        }
        if let Some(pv) = obj.get("provenance") {
            if let Some(p) = self.check_object(
                pv,
                "provenance",
                &["source", "locator", "artifact_digest"],
                &["source"],
                "EVP-VR-01",
                "EVP-VR-01",
            ) {
                if let Some(source) = p.get("source") {
                    self.check_string(source, "provenance.source", 1);
                }
                if let Some(loc) = p.get("locator") {
                    self.check_nullable_string(loc, "provenance.locator", 0);
                }
                if let Some(ad) = p.get("artifact_digest") {
                    if !matches!(ad, Value::Null) {
                        self.check_sha_record(ad, "provenance.artifact_digest");
                    }
                }
            }
        }
    }

    pub fn validate_package_record(&mut self, v: &Value) {
        let allowed = [
            "assumptions",
            "assurance_profile",
            "canonicalization_version",
            "claims",
            "coverage",
            "created_at",
            "evidence",
            "freshness_state",
            "invalidated_by_event_id",
            "last_validated_at",
            "package_hash",
            "package_id",
            "package_version",
            "policy_version",
            "promotion_relevant_configuration",
            "provenance",
            "record_kind",
            "schema_version",
            "source_revision",
            "supersedes",
            "target_profile",
            "tcb_manifest_ref",
            "tir_hash",
            "tir_schema_version",
        ];
        let required = [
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
            "claims",
            "evidence",
            "assumptions",
            "tcb_manifest_ref",
            "coverage",
            "promotion_relevant_configuration",
            "provenance",
            "package_hash",
            "created_at",
            "supersedes",
            "freshness_state",
            "last_validated_at",
            "invalidated_by_event_id",
        ];
        let Some(obj) = v.as_object() else {
            self.err("EVP-VR-01", "package must be an object");
            return;
        };
        self.closed(obj, &allowed, "EVP-VR-01");
        for key in required {
            let _ = self.require(obj, key, "EVP-VR-01");
        }
        if let Some(rk) = obj.get("record_kind") {
            match rk.as_str() {
                Some("themis.evidence_package.v1") => {}
                Some(s) => self.err(
                    "EVP-VR-01",
                    format!(
                        "record_kind must be themis.evidence_package.v1, got '{}'",
                        s
                    ),
                ),
                None => self.err("EVP-VR-01", "record_kind must be a string"),
            }
        }
        if let Some(sv) = obj.get("schema_version") {
            match sv.as_str() {
                Some("1.0") => {}
                Some(s) => self.err(
                    "EVP-VR-02",
                    format!("package schema_version must be 1.0, got '{}'", s),
                ),
                None => self.err("EVP-VR-01", "schema_version must be a string"),
            }
        }
        if let Some(cv) = obj.get("canonicalization_version") {
            match cv.as_str() {
                Some("jcs-rfc8785-1") => {}
                Some(s) => self.err(
                    "EVP-VR-02",
                    format!(
                        "package canonicalization_version must be jcs-rfc8785-1, got '{}'",
                        s
                    ),
                ),
                None => self.err("EVP-VR-01", "canonicalization_version must be a string"),
            }
        }
        if let Some(id) = obj.get("package_id") {
            self.check_identifier(id, "package_id");
        }
        if let Some(pv) = obj.get("package_version") {
            self.check_pattern(
                pv,
                "package_version",
                pv.as_str().map(is_package_version).unwrap_or(false),
                "EVP-VR-01",
            );
        }
        if let Some(val) = obj.get("assurance_profile") {
            self.check_enum(val, "assurance_profile", &PROFILES, "EVP-VR-01");
        }
        for key in [
            "target_profile",
            "source_revision",
            "created_at",
            "last_validated_at",
        ] {
            if let Some(val) = obj.get(key) {
                self.check_string(val, key, 1);
            }
        }
        if let Some(val) = obj.get("policy_version") {
            self.check_nullable_string(val, "policy_version", 1);
        }
        if let Some(val) = obj.get("supersedes") {
            self.check_nullable_string(val, "supersedes", 0);
        }
        if let Some(val) = obj.get("invalidated_by_event_id") {
            self.check_nullable_string(val, "invalidated_by_event_id", 0);
        }
        if let Some(val) = obj.get("freshness_state") {
            self.check_enum(val, "freshness_state", &FRESHNESS_STATES, "EVP-VR-01");
        }
        if let Some(val) = obj.get("tir_hash") {
            self.check_sha_record(val, "tir_hash");
        }
        if let Some(val) = obj.get("tir_schema_version") {
            self.check_pattern(
                val,
                "tir_schema_version",
                val.as_str().map(is_tir_schema_version).unwrap_or(false),
                "EVP-VR-01",
            );
        }
        if let Some(val) = obj.get("package_hash") {
            self.check_sha_record(val, "package_hash");
        }
        if let Some(val) = obj.get("tcb_manifest_ref") {
            if let Some(t) = self.check_object(
                val,
                "tcb_manifest_ref",
                &["manifest_id", "manifest_hash", "assurance_profile"],
                &["manifest_id", "manifest_hash", "assurance_profile"],
                "EVP-VR-01",
                "EVP-VR-01",
            ) {
                if let Some(mid) = t.get("manifest_id") {
                    let ok = mid.as_str().map(is_manifest_id).unwrap_or(false);
                    self.check_pattern(mid, "tcb_manifest_ref.manifest_id", ok, "EVP-VR-01");
                    if mid.as_str().is_some() && !ok {
                        self.err(
                            "EVP-VR-18",
                            "tcb_manifest_ref.manifest_id does not match TCB manifest ID pattern",
                        );
                    }
                }
                if let Some(mh) = t.get("manifest_hash") {
                    self.check_sha_record(mh, "tcb_manifest_ref.manifest_hash");
                }
                if let Some(profile) = t.get("assurance_profile") {
                    self.check_enum(
                        profile,
                        "tcb_manifest_ref.assurance_profile",
                        &PROFILES,
                        "EVP-VR-01",
                    );
                }
            }
        }
        if let Some(val) = obj.get("coverage") {
            if let Some(c) = self.check_object(
                val,
                "coverage",
                &["domains"],
                &["domains"],
                "EVP-VR-01",
                "EVP-VR-01",
            ) {
                if let Some(domains) = c.get("domains") {
                    if let Some(items) = domains.as_array() {
                        for (i, item) in items.iter().enumerate() {
                            let name = format!("coverage.domains[{}]", i);
                            if let Some(d) = self.check_object(
                                item,
                                &name,
                                &["domain", "supported", "claim_ids"],
                                &["domain", "supported", "claim_ids"],
                                "EVP-VR-01",
                                "EVP-VR-01",
                            ) {
                                if let Some(dom) = d.get("domain") {
                                    self.check_enum(dom, "coverage.domain", &DOMAINS, "EVP-VR-01");
                                }
                                if let Some(sup) = d.get("supported") {
                                    self.check_bool(sup, "coverage.supported");
                                }
                                if let Some(ids) = d.get("claim_ids") {
                                    self.check_id_array(ids, "coverage.claim_ids", 0, false);
                                }
                            }
                        }
                    } else {
                        self.err("EVP-VR-01", "coverage.domains must be an array");
                    }
                }
            }
        }
        if let Some(val) = obj.get("promotion_relevant_configuration") {
            if let Some(p) = self.check_object(
                val,
                "promotion_relevant_configuration",
                &[
                    "assurance_profile",
                    "target_profile",
                    "verifier_id",
                    "verifier_version",
                    "ruleset_version",
                    "policy_id",
                ],
                &["assurance_profile", "target_profile"],
                "EVP-VR-01",
                "EVP-VR-01",
            ) {
                if let Some(ap) = p.get("assurance_profile") {
                    self.check_enum(
                        ap,
                        "promotion_relevant_configuration.assurance_profile",
                        &PROFILES,
                        "EVP-VR-01",
                    );
                }
                for key in [
                    "target_profile",
                    "verifier_id",
                    "verifier_version",
                    "ruleset_version",
                    "policy_id",
                ] {
                    if let Some(x) = p.get(key) {
                        self.check_string(
                            x,
                            &format!("promotion_relevant_configuration.{}", key),
                            1,
                        );
                    }
                }
            }
        }
        if let Some(val) = obj.get("provenance") {
            if let Some(p) = self.check_object(
                val,
                "provenance",
                &[
                    "attestation_ref",
                    "signer_identity",
                    "signature",
                    "signed_at",
                ],
                &[
                    "attestation_ref",
                    "signer_identity",
                    "signature",
                    "signed_at",
                ],
                "EVP-VR-01",
                "EVP-VR-01",
            ) {
                for key in [
                    "attestation_ref",
                    "signer_identity",
                    "signature",
                    "signed_at",
                ] {
                    if let Some(x) = p.get(key) {
                        self.check_string(x, &format!("provenance.{}", key), 1);
                    }
                }
            }
        }

        match obj.get("claims") {
            Some(Value::Array(items)) => {
                for (i, item) in items.iter().enumerate() {
                    let rid = item
                        .get("claim_id")
                        .and_then(Value::as_str)
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| format!("claims[{}]", i));
                    let mut sub = Checker::new(&mut *self.errors, Some(rid));
                    sub.validate_claim(item);
                }
            }
            Some(_) => self.err("EVP-VR-01", "package.claims must be an array"),
            None => {}
        }
        match obj.get("evidence") {
            Some(Value::Array(items)) => {
                for (i, item) in items.iter().enumerate() {
                    let rid = item
                        .get("evidence_id")
                        .and_then(Value::as_str)
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| format!("evidence[{}]", i));
                    let mut sub = Checker::new(&mut *self.errors, Some(rid));
                    sub.validate_evidence(item);
                }
            }
            Some(_) => self.err("EVP-VR-01", "package.evidence must be an array"),
            None => {}
        }
        match obj.get("assumptions") {
            Some(Value::Array(items)) => {
                for (i, item) in items.iter().enumerate() {
                    let rid = item
                        .get("assumption_id")
                        .and_then(Value::as_str)
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| format!("assumption[{}]", i));
                    let mut sub = Checker::new(&mut *self.errors, Some(rid));
                    sub.validate_assumption(item);
                }
            }
            Some(_) => self.err("EVP-VR-01", "package.assumptions must be an array"),
            None => {}
        }
    }
}

pub fn validate_package_schema(pkg: &Value) -> Vec<RuleError> {
    let mut errors = Vec::new();
    let mut checker = Checker::new(&mut errors, Some("package".to_string()));
    checker.validate_package_record(pkg);
    errors
}

pub fn validate_claim_record(claim: &Value, rid: Option<&str>) -> Vec<RuleError> {
    let mut errors = Vec::new();
    let mut checker = Checker::new(&mut errors, rid.map(|s| s.to_string()));
    checker.validate_claim(claim);
    errors
}

pub fn validate_evidence_record(evidence: &Value, rid: Option<&str>) -> Vec<RuleError> {
    let mut errors = Vec::new();
    let mut checker = Checker::new(&mut errors, rid.map(|s| s.to_string()));
    checker.validate_evidence(evidence);
    errors
}

pub fn validate_assumption_record(assumption: &Value, rid: Option<&str>) -> Vec<RuleError> {
    let mut errors = Vec::new();
    let mut checker = Checker::new(&mut errors, rid.map(|s| s.to_string()));
    checker.validate_assumption(assumption);
    errors
}

pub fn validate_mutation_shape(value: &Value, rid: Option<&str>) -> Vec<RuleError> {
    let mut errors = Vec::new();
    let mut checker = Checker::new(&mut errors, rid.map(|s| s.to_string()));
    checker.validate_ev_mutation(value);
    errors
}

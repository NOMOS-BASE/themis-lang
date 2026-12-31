//! Policy record loader/validator for `themis.promotion_policy.v1`.
//!
//! Implements THEMIS-POLICY-001 section 4 (closed record shape), section 5.4
//! (floor table, weakening rejection `POL-E-WEAKEN`), section 5.5 (added rules
//! require a rationale) and section 6 (policy error codes).

use std::collections::BTreeSet;

use crate::util::{
    as_bool, as_i64, as_obj, as_str, digest_equal, is_digest_record, is_policy_id, is_rule_id,
    is_semver, non_empty_str, policy_record_hash, str_list, Value, DOMAINS, PROFILES, STATUSES,
};

pub const REQUIREMENTS: [&str; 17] = [
    "mandatory_domain",
    "min_status",
    "status_prohibition",
    "dependency_status",
    "capability_grant",
    "target_compatibility",
    "tests_pass",
    "mutation_score",
    "assumptions_accepted",
    "freshness",
    "signature",
    "rollback_readiness",
    "provenance_level",
    "tcb_manifest",
    "independent_reviewer",
    "evidence_source",
    "rule_evaluability",
];

pub const SUBJECTS: [&str; 20] = [
    "mandatory_claims",
    "proven_static_claims",
    "runtime_checked_claims",
    "tested_claims",
    "assumptions",
    "evidence_package",
    "policy_and_decision_signatures",
    "mutation_evidence",
    "dependency_advisories",
    "runtime_evidence",
    "package_provenance",
    "declared_domains",
    "claim_dependencies",
    "capability_grants",
    "target_binding",
    "evaluation_input",
    "rule_set",
    "independent_verifier_obligations",
    "tcb_manifest_binding",
    "independent_reviewer_record",
];

pub const DEFAULT_RULES: [&str; 22] = [
    "POL-REJECTED-BLOCKS",
    "POL-UNKNOWN-BLOCKS",
    "POL-PROVEN-STATIC",
    "POL-RUNTIME-CHECK",
    "POL-TESTS-PASS",
    "POL-ASSUMPTIONS-ACCEPTED",
    "POL-STALE-BLOCK",
    "POL-UNSIGNED-BLOCK",
    "POL-MUTATION",
    "POL-KNOWN-VULN-EXCLUSIONS",
    "POL-ROLLBACK-READINESS",
    "POL-PROVENANCE",
    "POL-MANDATORY-DOMAIN",
    "POL-DEPENDENCY-STATUS",
    "POL-CAPABILITY-GRANT",
    "POL-TARGET-COMPATIBILITY",
    "POL-TRANSLATOR-NOT-EVIDENCE",
    "POL-INPUT-MISSING",
    "POL-RULE-UNEVALUABLE",
    "POL-INDEPENDENT-VERIFIER",
    "POL-TCB-MANIFEST",
    "POL-INDEPENDENT-REVIEWER",
];

pub const V1_MUTATION_CLASSES: [&str; 3] = [
    "verifier_rules",
    "tctl_validator_rules",
    "claim_mapping_rules",
];

pub const VR_OBLIGATIONS: [&str; 7] = [
    "VR-STRUCT",
    "VR-OWN",
    "VR-LIFE",
    "VR-EFF",
    "VR-CAP",
    "VR-EXH",
    "VR-ABI",
];

pub const TRANSLATOR_KINDS: [&str; 3] = [
    "themis.translation_report.v1",
    "themis.review_comment.v1",
    "themis.review_decision.v1",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyError {
    pub code: &'static str,
    pub message: String,
    pub input_ref: String,
}

impl PolicyError {
    fn new(code: &'static str, message: impl Into<String>, input_ref: impl Into<String>) -> Self {
        PolicyError {
            code,
            message: message.into(),
            input_ref: input_ref.into(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct FloorContext {
    /// Optional recognized assurance profiles (from `--profiles`). When set, a
    /// policy profile outside the list is rejected with `POL-E-PROFILE`.
    pub recognized_assurance_profiles: Option<Vec<String>>,
    /// Optional recognized target profiles (from `--profiles`). When set, a
    /// policy `target_profile` outside the list is rejected with
    /// `POL-E-PROFILE` (fail closed).
    pub recognized_target_profiles: Option<Vec<String>>,
}

/// Default definition `(requirement, subject, min_status)` of the 22 rule IDs.
pub fn default_rule_definition(
    rule_id: &str,
) -> Option<(&'static str, &'static str, Option<&'static str>)> {
    match rule_id {
        "POL-REJECTED-BLOCKS" => Some(("status_prohibition", "mandatory_claims", None)),
        "POL-UNKNOWN-BLOCKS" => Some(("status_prohibition", "mandatory_claims", None)),
        "POL-PROVEN-STATIC" => Some(("min_status", "proven_static_claims", Some("proven_static"))),
        "POL-RUNTIME-CHECK" => Some((
            "min_status",
            "runtime_checked_claims",
            Some("checked_runtime"),
        )),
        "POL-TESTS-PASS" => Some(("tests_pass", "tested_claims", None)),
        "POL-ASSUMPTIONS-ACCEPTED" => Some(("assumptions_accepted", "assumptions", None)),
        "POL-STALE-BLOCK" => Some(("freshness", "evidence_package", None)),
        "POL-UNSIGNED-BLOCK" => Some(("signature", "policy_and_decision_signatures", None)),
        "POL-MUTATION" => Some(("mutation_score", "mutation_evidence", None)),
        "POL-KNOWN-VULN-EXCLUSIONS" => Some(("dependency_status", "dependency_advisories", None)),
        "POL-ROLLBACK-READINESS" => Some(("rollback_readiness", "runtime_evidence", None)),
        "POL-PROVENANCE" => Some(("provenance_level", "package_provenance", None)),
        "POL-MANDATORY-DOMAIN" => Some(("mandatory_domain", "declared_domains", None)),
        "POL-DEPENDENCY-STATUS" => Some(("dependency_status", "claim_dependencies", None)),
        "POL-CAPABILITY-GRANT" => Some(("capability_grant", "capability_grants", None)),
        "POL-TARGET-COMPATIBILITY" => Some(("target_compatibility", "target_binding", None)),
        "POL-TRANSLATOR-NOT-EVIDENCE" => Some(("evidence_source", "evaluation_input", None)),
        "POL-INPUT-MISSING" => Some(("evidence_source", "evaluation_input", None)),
        "POL-RULE-UNEVALUABLE" => Some(("rule_evaluability", "rule_set", None)),
        "POL-INDEPENDENT-VERIFIER" => Some((
            "min_status",
            "independent_verifier_obligations",
            Some("checked_static"),
        )),
        "POL-TCB-MANIFEST" => Some(("tcb_manifest", "tcb_manifest_binding", None)),
        "POL-INDEPENDENT-REVIEWER" => {
            Some(("independent_reviewer", "independent_reviewer_record", None))
        }
        _ => None,
    }
}

pub fn is_default_rule(rule_id: &str) -> bool {
    default_rule_definition(rule_id).is_some()
}

/// Rules excluded for a profile (section 5.3 `profile_excludes_requirement`).
pub fn profile_excludes(rule_id: &str, profile: &str) -> bool {
    match profile {
        "development" => matches!(
            rule_id,
            "POL-MUTATION"
                | "POL-INDEPENDENT-VERIFIER"
                | "POL-TCB-MANIFEST"
                | "POL-INDEPENDENT-REVIEWER"
        ),
        "staging" => matches!(rule_id, "POL-TCB-MANIFEST" | "POL-INDEPENDENT-REVIEWER"),
        _ => false,
    }
}

/// Closed not_applicable reasons permitted per rule ID (section 5.3).
pub fn permitted_na_reasons(rule_id: &str) -> &'static [&'static str] {
    match rule_id {
        "POL-MUTATION"
        | "POL-INDEPENDENT-VERIFIER"
        | "POL-TCB-MANIFEST"
        | "POL-INDEPENDENT-REVIEWER" => &["profile_excludes_requirement"],
        "POL-PROVEN-STATIC" | "POL-RUNTIME-CHECK" | "POL-TESTS-PASS" => {
            &["no_claim_with_required_status"]
        }
        "POL-ROLLBACK-READINESS" => &["no_runtime_change"],
        "POL-CAPABILITY-GRANT" => &["no_capability_grants_declared"],
        "POL-KNOWN-VULN-EXCLUSIONS" => &["no_dependency_advisories"],
        _ => &[],
    }
}

pub fn resolve_policy_profile(policy: &Value) -> Option<&str> {
    as_str(policy, "assurance_profile")
}

/// Validates a policy record; an empty result means the policy is accepted.
pub fn validate_policy(policy: &Value, ctx: &FloorContext) -> Vec<PolicyError> {
    let mut errors: Vec<PolicyError> = Vec::new();
    let Some(obj) = policy.as_object() else {
        errors.push(PolicyError::new(
            "POL-E-FIELD",
            "policy record must be a JSON object",
            "policy",
        ));
        return errors;
    };

    // Closed top-level member set (section 4.1).
    let allowed_top = [
        "record_kind",
        "schema_version",
        "canonicalization_version",
        "policy_id",
        "policy_version",
        "policy_record_hash",
        "assurance_profile",
        "target_profile",
        "supported_target_profiles",
        "signature_policy",
        "rules",
        "rationale",
        "created_at",
        "signatures",
    ];
    for key in obj.keys() {
        if !allowed_top.contains(&key.as_str()) {
            errors.push(PolicyError::new(
                "POL-E-FIELD",
                format!("unknown top-level policy field '{}'", key),
                format!("policy.{}", key),
            ));
        }
    }
    for key in allowed_top {
        if !obj.contains_key(key) {
            errors.push(PolicyError::new(
                "POL-E-FIELD",
                format!("missing required policy field '{}'", key),
                format!("policy.{}", key),
            ));
        }
    }

    if as_str(policy, "record_kind") != Some("themis.promotion_policy.v1") {
        errors.push(PolicyError::new(
            "POL-E-FIELD",
            "record_kind must be themis.promotion_policy.v1",
            "policy.record_kind",
        ));
    }
    if as_str(policy, "schema_version") != Some("1.0")
        || as_str(policy, "canonicalization_version") != Some("jcs-rfc8785-1")
    {
        errors.push(PolicyError::new(
            "POL-E-VERSION",
            "schema_version must be 1.0 and canonicalization_version jcs-rfc8785-1",
            "policy.schema_version",
        ));
    }

    match as_str(policy, "policy_id") {
        Some(id) if is_policy_id(id) => {}
        _ => errors.push(PolicyError::new(
            "POL-E-FIELD",
            "policy_id missing or malformed",
            "policy.policy_id",
        )),
    }
    match as_str(policy, "policy_version") {
        Some(version) if is_semver(version) => {}
        _ => errors.push(PolicyError::new(
            "POL-E-VERSION",
            "policy_version must be a SemVer triple",
            "policy.policy_version",
        )),
    }

    let profile = as_str(policy, "assurance_profile").unwrap_or("");
    if !PROFILES.contains(&profile) {
        errors.push(PolicyError::new(
            "POL-E-PROFILE",
            format!("unrecognized assurance_profile '{}'", profile),
            "policy.assurance_profile",
        ));
    } else if let Some(allowed) = &ctx.recognized_assurance_profiles {
        if !allowed.iter().any(|p| p == profile) {
            errors.push(PolicyError::new(
                "POL-E-PROFILE",
                format!(
                    "assurance_profile '{}' is not recognized by --profiles",
                    profile
                ),
                "policy.assurance_profile",
            ));
        }
    }

    let target_profile = as_str(policy, "target_profile").unwrap_or("");
    if target_profile.is_empty() {
        errors.push(PolicyError::new(
            "POL-E-FIELD",
            "target_profile must be non-empty",
            "policy.target_profile",
        ));
    }
    let supported = str_list(policy, "supported_target_profiles").unwrap_or_default();
    if supported.is_empty() {
        errors.push(PolicyError::new(
            "POL-E-FIELD",
            "supported_target_profiles must be non-empty",
            "policy.supported_target_profiles",
        ));
    }
    let mut seen_targets = BTreeSet::new();
    for target in &supported {
        if target.is_empty() || !seen_targets.insert(target.clone()) {
            errors.push(PolicyError::new(
                "POL-E-FIELD",
                "supported_target_profiles entries must be unique non-empty strings",
                "policy.supported_target_profiles",
            ));
            break;
        }
    }
    if !target_profile.is_empty() && !supported.iter().any(|t| t == target_profile) {
        errors.push(PolicyError::new(
            "POL-E-FIELD",
            "policy target_profile is not in supported_target_profiles",
            "policy.target_profile",
        ));
    }
    if let Some(allowed) = &ctx.recognized_target_profiles {
        if !target_profile.is_empty() && !allowed.iter().any(|t| t == target_profile) {
            errors.push(PolicyError::new(
                "POL-E-PROFILE",
                format!(
                    "target_profile '{}' is not recognized by --profiles",
                    target_profile
                ),
                "policy.target_profile",
            ));
        }
    }

    if non_empty_str(policy, "rationale").is_none() {
        errors.push(PolicyError::new(
            "POL-E-FIELD",
            "rationale must be a non-empty string",
            "policy.rationale",
        ));
    }
    if as_str(policy, "created_at").is_none() {
        errors.push(PolicyError::new(
            "POL-E-FIELD",
            "created_at must be present",
            "policy.created_at",
        ));
    }

    // Hash (POL-VR-03, POL-E-HASH).
    match policy.get("policy_record_hash") {
        Some(recorded) if is_digest_record(recorded) => {
            let recomputed = policy_record_hash(policy);
            if !digest_equal(recorded, &recomputed) {
                errors.push(PolicyError::new(
                    "POL-E-HASH",
                    "policy_record_hash does not recompute per section 4.4",
                    "policy.policy_record_hash",
                ));
            }
        }
        _ => errors.push(PolicyError::new(
            "POL-E-HASH",
            "policy_record_hash must be a digest record",
            "policy.policy_record_hash",
        )),
    }

    validate_signature_policy(policy, &mut errors);
    validate_signatures(policy, &mut errors);
    validate_rules(policy, profile, target_profile, &mut errors);
    validate_level_names(policy, &mut errors);

    errors
}

fn validate_signature_policy(policy: &Value, errors: &mut Vec<PolicyError>) {
    let Some(sp) = policy.get("signature_policy").and_then(Value::as_object) else {
        errors.push(PolicyError::new(
            "POL-E-SIGNATURE",
            "signature_policy must be an object",
            "policy.signature_policy",
        ));
        return;
    };
    let allowed = ["root", "policy", "decision_record"];
    for key in sp.keys() {
        if !allowed.contains(&key.as_str()) {
            errors.push(PolicyError::new(
                "POL-E-FIELD",
                format!("unknown signature_policy member '{}'", key),
                format!("policy.signature_policy.{}", key),
            ));
        }
    }
    let mut root_ok = false;
    if let Some(root) = sp.get("root").and_then(Value::as_object) {
        let root_allowed = ["role", "offline", "key_ids"];
        if root.len() == 3 && root.keys().all(|k| root_allowed.contains(&k.as_str())) {
            let keys = root.get("key_ids").and_then(Value::as_array);
            let non_empty_unique = keys
                .map(|items| {
                    let mut seen = BTreeSet::new();
                    !items.is_empty()
                        && items.iter().all(|item| {
                            item.as_str()
                                .map(|s| !s.is_empty() && seen.insert(s.to_string()))
                                .unwrap_or(false)
                        })
                })
                .unwrap_or(false);
            if root.get("role").and_then(Value::as_str) == Some("root")
                && root.get("offline").and_then(Value::as_bool) == Some(true)
                && non_empty_unique
            {
                root_ok = true;
            }
        }
    }
    if !root_ok {
        errors.push(PolicyError::new(
            "POL-E-SIGNATURE",
            "signature_policy.root must be {role: root, offline: true, key_ids[]} non-empty unique",
            "policy.signature_policy.root",
        ));
    }

    let mut role_keys: Vec<(String, Vec<String>)> = Vec::new();
    for role in ["policy", "decision_record"] {
        let mut role_ok = false;
        if let Some(entry) = sp.get(role).and_then(Value::as_object) {
            let allowed = ["role", "threshold", "key_ids", "key_record_ref"];
            let shape_ok = entry.len() == 4 && entry.keys().all(|k| allowed.contains(&k.as_str()));
            let role_name_ok = entry.get("role").and_then(Value::as_str) == Some(role);
            let key_ids: Option<Vec<String>> =
                entry.get("key_ids").and_then(Value::as_array).map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.as_str().map(|s| s.to_string()))
                        .collect()
                });
            let keys_ok = key_ids
                .as_ref()
                .map(|ids| {
                    let mut seen = BTreeSet::new();
                    !ids.is_empty()
                        && ids.len()
                            == entry
                                .get("key_ids")
                                .and_then(Value::as_array)
                                .map(|a| a.len())
                                .unwrap_or(0)
                        && ids
                            .iter()
                            .all(|id| !id.is_empty() && seen.insert(id.clone()))
                })
                .unwrap_or(false);
            let threshold = entry.get("threshold").and_then(Value::as_i64);
            let threshold_ok = match (threshold, key_ids.as_ref()) {
                (Some(t), Some(ids)) => t >= 1 && t <= ids.len() as i64,
                _ => false,
            };
            let key_ref_ok = entry
                .get("key_record_ref")
                .and_then(Value::as_object)
                .map(|kr| {
                    kr.len() == 2
                        && kr.keys().all(|k| k == "kind" || k == "id")
                        && matches!(
                            kr.get("kind").and_then(Value::as_str),
                            Some("tcb_entry") | Some("assumption_record")
                        )
                        && kr
                            .get("id")
                            .and_then(Value::as_str)
                            .map(|s| !s.is_empty())
                            .unwrap_or(false)
                })
                .unwrap_or(false);
            role_ok = shape_ok && role_name_ok && keys_ok && threshold_ok && key_ref_ok;
            if let Some(ids) = key_ids {
                role_keys.push((role.to_string(), ids));
            }
        }
        if !role_ok {
            errors.push(PolicyError::new(
                "POL-E-SIGNATURE",
                format!(
                    "signature_policy.{} role invalid (threshold, key_ids, key_record_ref)",
                    role
                ),
                format!("policy.signature_policy.{}", role),
            ));
        }
    }
    if role_keys.len() == 2 {
        let left: BTreeSet<&String> = role_keys[0].1.iter().collect();
        if role_keys[1].1.iter().any(|key| left.contains(key)) {
            errors.push(PolicyError::new(
                "POL-E-SIGNATURE",
                "policy and decision_record roles share a key_id",
                "policy.signature_policy",
            ));
        }
    }
}

fn validate_signatures(policy: &Value, errors: &mut Vec<PolicyError>) {
    let Some(items) = policy.get("signatures").and_then(Value::as_array) else {
        errors.push(PolicyError::new(
            "POL-E-FIELD",
            "signatures must be an array",
            "policy.signatures",
        ));
        return;
    };
    for (index, entry) in items.iter().enumerate() {
        let path = format!("policy.signatures[{}]", index);
        let Some(obj) = entry.as_object() else {
            errors.push(PolicyError::new(
                "POL-E-FIELD",
                "signature entry must be an object",
                &path,
            ));
            continue;
        };
        let allowed = [
            "role",
            "key_id",
            "algorithm",
            "signature",
            "signed_by",
            "signed_input_digest",
        ];
        if obj.len() != allowed.len() || !obj.keys().all(|k| allowed.contains(&k.as_str())) {
            errors.push(PolicyError::new(
                "POL-E-FIELD",
                "signature entry is not the closed signature object",
                &path,
            ));
            continue;
        }
        let role_ok = matches!(
            as_str(entry, "role"),
            Some("policy") | Some("decision_record")
        );
        let key_ok = non_empty_str(entry, "key_id").is_some();
        let algorithm_ok = matches!(
            as_str(entry, "algorithm"),
            Some("ed25519") | Some("ecdsa-p256-sha256") | Some("rsa-pss-sha256")
        );
        let signature_ok = as_str(entry, "signature")
            .map(|s| {
                s.len() >= 16
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            })
            .unwrap_or(false);
        let signed_by_ok = non_empty_str(entry, "signed_by").is_some();
        let digest_ok = entry
            .get("signed_input_digest")
            .map(is_digest_record)
            .unwrap_or(false);
        if !(role_ok && key_ok && algorithm_ok && signature_ok && signed_by_ok && digest_ok) {
            errors.push(PolicyError::new(
                "POL-E-FIELD",
                "signature entry field invalid",
                &path,
            ));
        }
    }
}

fn validate_rules(
    policy: &Value,
    profile: &str,
    target_profile: &str,
    errors: &mut Vec<PolicyError>,
) {
    let Some(rules) = policy.get("rules").and_then(Value::as_array) else {
        errors.push(PolicyError::new(
            "POL-E-FIELD",
            "rules must be a non-empty array",
            "policy.rules",
        ));
        return;
    };
    if rules.is_empty() {
        errors.push(PolicyError::new(
            "POL-E-FIELD",
            "rules must be a non-empty array",
            "policy.rules",
        ));
        return;
    }
    let mut seen_rules: BTreeSet<String> = BTreeSet::new();
    for (index, rule) in rules.iter().enumerate() {
        let Some(obj) = rule.as_object() else {
            errors.push(PolicyError::new(
                "POL-E-FIELD",
                "rule must be an object",
                format!("policy.rules[{}]", index),
            ));
            continue;
        };
        let rule_id = as_str(rule, "rule_id").unwrap_or("").to_string();
        let path = if rule_id.is_empty() {
            format!("policy.rules[{}]", index)
        } else {
            format!("policy.rules[{}]", rule_id)
        };
        let allowed = [
            "rule_id",
            "requirement",
            "subject",
            "min_status",
            "parameters",
            "rationale",
        ];
        for key in obj.keys() {
            if !allowed.contains(&key.as_str()) {
                errors.push(PolicyError::new(
                    "POL-E-FIELD",
                    format!("unknown rule field '{}'", key),
                    format!("{}.{}", path, key),
                ));
            }
        }
        let mut required_ok = true;
        for key in ["rule_id", "requirement", "subject", "parameters"] {
            if !obj.contains_key(key) {
                errors.push(PolicyError::new(
                    "POL-E-FIELD",
                    format!("rule missing required field '{}'", key),
                    format!("{}.{}", path, key),
                ));
                required_ok = false;
            }
        }
        if !required_ok {
            continue;
        }
        if rule_id.is_empty() || !is_rule_id(&rule_id) {
            errors.push(PolicyError::new(
                "POL-E-RULE-ID",
                format!("malformed rule_id '{}'", rule_id),
                format!("{}.rule_id", path),
            ));
        }
        if !seen_rules.insert(rule_id.clone()) {
            errors.push(PolicyError::new(
                "POL-E-RULE-ID",
                format!("duplicate rule_id '{}'", rule_id),
                format!("{}.rule_id", path),
            ));
            continue;
        }
        let requirement = as_str(rule, "requirement").unwrap_or("");
        if !REQUIREMENTS.contains(&requirement) {
            errors.push(PolicyError::new(
                "POL-E-REQUIREMENT",
                format!(
                    "requirement '{}' outside the closed 17-value enum",
                    requirement
                ),
                format!("{}.requirement", path),
            ));
            continue;
        }
        let subject = as_str(rule, "subject").unwrap_or("");
        if !SUBJECTS.contains(&subject) {
            errors.push(PolicyError::new(
                "POL-E-FIELD",
                format!("subject '{}' outside the closed 20-value enum", subject),
                format!("{}.subject", path),
            ));
        }
        let min_status = match rule.get("min_status") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) => Some(s.as_str()),
            Some(_) => {
                errors.push(PolicyError::new(
                    "POL-E-FIELD",
                    "min_status must be a string or null",
                    format!("{}.min_status", path),
                ));
                None
            }
        };
        if requirement == "min_status" {
            match min_status {
                Some(status) if STATUSES.contains(&status) => {}
                _ => errors.push(PolicyError::new(
                    "POL-E-FIELD",
                    "min_status is required non-null for requirement min_status",
                    format!("{}.min_status", path),
                )),
            }
        } else if min_status.is_some() {
            errors.push(PolicyError::new(
                "POL-E-FIELD",
                "min_status must be null when requirement is not min_status",
                format!("{}.min_status", path),
            ));
        }

        let params = rule.get("parameters");
        let params_ok = params.map(Value::as_object).flatten().is_some();
        if !params_ok {
            errors.push(PolicyError::new(
                "POL-E-FIELD",
                "parameters must be an object",
                format!("{}.parameters", path),
            ));
            continue;
        }
        let params = params.unwrap().as_object().unwrap();

        let default_def = default_rule_definition(&rule_id);
        if let Some((def_requirement, def_subject, def_min_status)) = default_def {
            if requirement != def_requirement {
                errors.push(PolicyError::new(
                    "POL-E-RULE-ID",
                    format!(
                        "default rule_id reused with requirement '{}' (expected '{}')",
                        requirement, def_requirement
                    ),
                    format!("{}.requirement", path),
                ));
                continue;
            }
            if subject != def_subject {
                errors.push(PolicyError::new(
                    "POL-E-RULE-ID",
                    format!(
                        "default rule_id reused with subject '{}' (expected '{}')",
                        subject, def_subject
                    ),
                    format!("{}.subject", path),
                ));
                continue;
            }
            if min_status != def_min_status {
                errors.push(PolicyError::new(
                    "POL-E-RULE-ID",
                    format!(
                        "default rule_id reused with a different min_status (expected {:?})",
                        def_min_status
                    ),
                    format!("{}.min_status", path),
                ));
                continue;
            }
            validate_params(requirement, params, true, &path, errors);
            if let Some(reason) = floor_violation(&rule_id, params, profile, policy, target_profile)
            {
                errors.push(PolicyError::new(
                    "POL-E-WEAKEN",
                    format!("{}: {}", rule_id, reason),
                    path.clone(),
                ));
            }
        } else {
            let rationale_ok = non_empty_str(rule, "rationale").is_some();
            if !rationale_ok {
                errors.push(PolicyError::new(
                    "POL-E-RULE-ID",
                    format!("added rule '{}' without a non-empty rationale", rule_id),
                    format!("{}.rationale", path),
                ));
            }
            validate_params(requirement, params, false, &path, errors);
        }
    }

    // Every default rule mandatory for the profile must be present (POL-VR-09).
    for default_id in DEFAULT_RULES {
        if profile_excludes(default_id, profile) {
            continue;
        }
        if !seen_rules.contains(default_id) {
            errors.push(PolicyError::new(
                "POL-E-WEAKEN",
                format!(
                    "mandatory default rule '{}' missing for profile '{}'",
                    default_id, profile
                ),
                "policy.rules",
            ));
        }
    }
}

fn check_keys(
    params: &std::collections::BTreeMap<String, Value>,
    allowed: &[&str],
    required: &[&str],
    path: &str,
    errors: &mut Vec<PolicyError>,
) {
    for key in params.keys() {
        if !allowed.contains(&key.as_str()) {
            errors.push(PolicyError::new(
                "POL-E-FIELD",
                format!("unknown parameter member '{}'", key),
                format!("{}.parameters.{}", path, key),
            ));
        }
    }
    for key in required {
        if !params.contains_key(*key) {
            errors.push(PolicyError::new(
                "POL-E-FIELD",
                format!("missing parameter member '{}'", key),
                format!("{}.parameters.{}", path, key),
            ));
        }
    }
}

fn expect_string(
    params: &std::collections::BTreeMap<String, Value>,
    key: &str,
    path: &str,
    errors: &mut Vec<PolicyError>,
) {
    if let Some(value) = params.get(key) {
        if value.as_str().is_none() {
            errors.push(PolicyError::new(
                "POL-E-FIELD",
                format!("parameter '{}' must be a string", key),
                format!("{}.parameters.{}", path, key),
            ));
        }
    }
}

fn expect_bool(
    params: &std::collections::BTreeMap<String, Value>,
    key: &str,
    path: &str,
    errors: &mut Vec<PolicyError>,
) {
    if params.contains_key(key) {
        if as_bool(&Value::Object(params.clone()), key).is_none() {
            errors.push(PolicyError::new(
                "POL-E-FIELD",
                format!("parameter '{}' must be a boolean", key),
                format!("{}.parameters.{}", path, key),
            ));
        }
    }
}

fn expect_string_array(
    params: &std::collections::BTreeMap<String, Value>,
    key: &str,
    allowed_values: Option<&[&str]>,
    path: &str,
    errors: &mut Vec<PolicyError>,
) {
    if let Some(value) = params.get(key) {
        match value.as_array() {
            Some(items) => {
                for item in items {
                    match item.as_str() {
                        Some(s) if !s.is_empty() => {
                            if let Some(enum_values) = allowed_values {
                                if !enum_values.contains(&s) {
                                    errors.push(PolicyError::new(
                                        "POL-E-FIELD",
                                        format!(
                                            "parameter '{}' value '{}' outside the closed enum",
                                            key, s
                                        ),
                                        format!("{}.parameters.{}", path, key),
                                    ));
                                }
                            }
                        }
                        _ => errors.push(PolicyError::new(
                            "POL-E-FIELD",
                            format!("parameter '{}' must be an array of non-empty strings", key),
                            format!("{}.parameters.{}", path, key),
                        )),
                    }
                }
            }
            None => errors.push(PolicyError::new(
                "POL-E-FIELD",
                format!("parameter '{}' must be an array", key),
                format!("{}.parameters.{}", path, key),
            )),
        }
    }
}

fn validate_params(
    requirement: &str,
    params: &std::collections::BTreeMap<String, Value>,
    is_default: bool,
    path: &str,
    errors: &mut Vec<PolicyError>,
) {
    let mut required: Vec<&str> = Vec::new();
    if is_default {
        // Required members per default rule are fixed in section 5.2.
        required = match requirement {
            "status_prohibition" => vec!["forbidden_statuses"],
            "min_status" => vec!["accepted_statuses"],
            "dependency_status" => vec![],
            "capability_grant" => vec!["required_grants", "forbid_undeclared_grants"],
            "target_compatibility" => {
                vec!["supported_target_profiles", "required_abi_profile_version"]
            }
            "tests_pass" => vec!["required_suites", "failure_count_max"],
            "mutation_score" => vec!["gated_classes", "mutation_thresholds"],
            "assumptions_accepted" => {
                vec!["accepted_assumption_ids", "require_all_in_scope_accepted"]
            }
            "freshness" => vec![
                "freshness_states_allowed",
                "require_revision_binding",
                "require_package_hash_recompute",
            ],
            "signature" => vec!["roles_required"],
            "rollback_readiness" => vec!["requirement_level"],
            "provenance_level" => vec![
                "required_provenance_level",
                "allow_declared_gap",
                "gap_requires_reviewer_acceptance",
            ],
            "tcb_manifest" => vec![
                "manifest_hash_bound",
                "accept_entry_states",
                "require_profile_match",
            ],
            "independent_reviewer" => vec![
                "distinct_from_author",
                "reviewer_kind_required",
                "require_reviewer_did_not_produce_evidence",
            ],
            "evidence_source" => vec![],
            "rule_evaluability" => vec!["on_unknown_rule_id", "on_not_evaluable"],
            "mandatory_domain" => vec!["domains"],
            _ => vec![],
        };
    }
    // Rule-specific default parameter requirements (dependency_status and
    // evidence_source carry two different default rules).
    let rule_id = path
        .rsplit('[')
        .next()
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or("");
    if is_default {
        match rule_id {
            "POL-KNOWN-VULN-EXCLUSIONS" => {
                required = vec!["vulnerability_source", "exclusions", "blocking_severities"]
            }
            "POL-DEPENDENCY-STATUS" => required = vec!["require_established_dependencies"],
            "POL-TRANSLATOR-NOT-EVIDENCE" | "POL-INPUT-MISSING" => {
                required = vec![
                    "required_inputs",
                    "forbidden_record_kinds",
                    "forbidden_producer_kinds",
                    "on_forbidden_present",
                ]
            }
            "POL-INDEPENDENT-VERIFIER" => {
                required = vec!["accepted_statuses", "verified_obligation_ids"]
            }
            _ => {}
        }
    }
    let use_required: &[&str] = if is_default { &required } else { &[] };

    match requirement {
        "mandatory_domain" => {
            check_keys(params, &["domains"], use_required, path, errors);
            expect_string_array(params, "domains", Some(&DOMAINS), path, errors);
        }
        "min_status" => {
            check_keys(
                params,
                &["accepted_statuses", "verified_obligation_ids"],
                use_required,
                path,
                errors,
            );
            expect_string_array(params, "accepted_statuses", Some(&STATUSES), path, errors);
            expect_string_array(params, "verified_obligation_ids", None, path, errors);
        }
        "status_prohibition" => {
            check_keys(params, &["forbidden_statuses"], use_required, path, errors);
            expect_string_array(params, "forbidden_statuses", Some(&STATUSES), path, errors);
        }
        "dependency_status" => {
            check_keys(
                params,
                &[
                    "require_established_dependencies",
                    "vulnerability_source",
                    "exclusions",
                    "blocking_severities",
                ],
                use_required,
                path,
                errors,
            );
            expect_bool(params, "require_established_dependencies", path, errors);
            expect_string(params, "vulnerability_source", path, errors);
            expect_string_array(
                params,
                "blocking_severities",
                Some(&["critical", "high", "medium", "low", "unknown"]),
                path,
                errors,
            );
            if let Some(value) = params.get("exclusions") {
                match value.as_array() {
                    Some(items) => {
                        for (i, item) in items.iter().enumerate() {
                            let obj_ok = item
                                .as_object()
                                .map(|obj| {
                                    obj.len() == 3
                                        && obj.keys().all(|k| {
                                            matches!(
                                                k.as_str(),
                                                "advisory_id" | "justification" | "approver_role"
                                            )
                                        })
                                        && obj.values().all(|v| {
                                            v.as_str().map(|s| !s.is_empty()).unwrap_or(false)
                                        })
                                })
                                .unwrap_or(false);
                            if !obj_ok {
                                errors.push(PolicyError::new(
                                    "POL-E-FIELD",
                                    "exclusion entry must be {advisory_id, justification, approver_role} non-empty",
                                    format!("{}.parameters.exclusions[{}]", path, i),
                                ));
                            }
                        }
                    }
                    None => errors.push(PolicyError::new(
                        "POL-E-FIELD",
                        "exclusions must be an array",
                        format!("{}.parameters.exclusions", path),
                    )),
                }
            }
        }
        "capability_grant" => {
            check_keys(
                params,
                &["required_grants", "forbid_undeclared_grants"],
                use_required,
                path,
                errors,
            );
            expect_bool(params, "forbid_undeclared_grants", path, errors);
            validate_grant_array(params, "required_grants", path, errors);
        }
        "target_compatibility" => {
            check_keys(
                params,
                &["supported_target_profiles", "required_abi_profile_version"],
                use_required,
                path,
                errors,
            );
            expect_string_array(params, "supported_target_profiles", None, path, errors);
            expect_string(params, "required_abi_profile_version", path, errors);
        }
        "tests_pass" => {
            check_keys(
                params,
                &["required_suites", "failure_count_max"],
                use_required,
                path,
                errors,
            );
            expect_string_array(params, "required_suites", None, path, errors);
            if let Some(value) = params.get("failure_count_max") {
                if value.as_i64().map(|n| n < 0).unwrap_or(true) {
                    errors.push(PolicyError::new(
                        "POL-E-FIELD",
                        "failure_count_max must be an integer >= 0",
                        format!("{}.parameters.failure_count_max", path),
                    ));
                }
            }
        }
        "mutation_score" => {
            check_keys(
                params,
                &["gated_classes", "mutation_thresholds"],
                use_required,
                path,
                errors,
            );
            expect_string_array(
                params,
                "gated_classes",
                Some(&[
                    "verifier_rules",
                    "tctl_validator_rules",
                    "claim_mapping_rules",
                    "application_code",
                ]),
                path,
                errors,
            );
            if let Some(value) = params.get("mutation_thresholds") {
                match value.as_object() {
                    Some(map) => {
                        for (class, entry) in map {
                            let class_ok = matches!(
                                class.as_str(),
                                "verifier_rules"
                                    | "tctl_validator_rules"
                                    | "claim_mapping_rules"
                                    | "application_code"
                            );
                            let entry_ok = entry
                                .as_object()
                                .map(|obj| {
                                    obj.len() == 2
                                        && obj.contains_key("minimum_score")
                                        && obj.contains_key("threshold_reference")
                                })
                                .unwrap_or(false);
                            let score_ok = entry
                                .get("minimum_score")
                                .and_then(Value::as_object)
                                .map(|obj| {
                                    obj.len() == 2
                                        && obj
                                            .get("numerator")
                                            .and_then(Value::as_i64)
                                            .map(|n| n >= 0)
                                            .unwrap_or(false)
                                        && obj
                                            .get("denominator")
                                            .and_then(Value::as_i64)
                                            .map(|d| d >= 1)
                                            .unwrap_or(false)
                                })
                                .unwrap_or(false);
                            let reference_ok = as_str(entry, "threshold_reference").is_some();
                            if !class_ok || !entry_ok || !score_ok || !reference_ok {
                                errors.push(PolicyError::new(
                                    "POL-E-FIELD",
                                    format!("malformed mutation_thresholds entry '{}'", class),
                                    format!("{}.parameters.mutation_thresholds.{}", path, class),
                                ));
                            }
                        }
                    }
                    None => errors.push(PolicyError::new(
                        "POL-E-FIELD",
                        "mutation_thresholds must be an object",
                        format!("{}.parameters.mutation_thresholds", path),
                    )),
                }
            }
        }
        "assumptions_accepted" => {
            check_keys(
                params,
                &["accepted_assumption_ids", "require_all_in_scope_accepted"],
                use_required,
                path,
                errors,
            );
            expect_string_array(params, "accepted_assumption_ids", None, path, errors);
            expect_bool(params, "require_all_in_scope_accepted", path, errors);
        }
        "freshness" => {
            check_keys(
                params,
                &[
                    "freshness_states_allowed",
                    "require_revision_binding",
                    "require_package_hash_recompute",
                ],
                use_required,
                path,
                errors,
            );
            expect_string_array(
                params,
                "freshness_states_allowed",
                Some(&["fresh", "stale", "invalidated", "unverified"]),
                path,
                errors,
            );
            expect_bool(params, "require_revision_binding", path, errors);
            expect_bool(params, "require_package_hash_recompute", path, errors);
        }
        "signature" => {
            check_keys(params, &["roles_required"], use_required, path, errors);
            expect_string_array(
                params,
                "roles_required",
                Some(&["policy", "decision_record"]),
                path,
                errors,
            );
        }
        "rollback_readiness" => {
            check_keys(params, &["requirement_level"], use_required, path, errors);
            expect_string(params, "requirement_level", path, errors);
            if let Some(value) = params.get("requirement_level") {
                match value.as_str() {
                    Some("required") | Some("when_runtime_change") => {}
                    _ => errors.push(PolicyError::new(
                        "POL-E-FIELD",
                        "requirement_level must be required or when_runtime_change",
                        format!("{}.parameters.requirement_level", path),
                    )),
                }
            }
        }
        "provenance_level" => {
            check_keys(
                params,
                &[
                    "required_provenance_level",
                    "allow_declared_gap",
                    "gap_requires_reviewer_acceptance",
                ],
                use_required,
                path,
                errors,
            );
            if let Some(value) = params.get("required_provenance_level") {
                match value.as_str() {
                    Some("L1") | Some("L2") | Some("L3") => {}
                    _ => errors.push(PolicyError::new(
                        "POL-E-FIELD",
                        "required_provenance_level must be L1, L2 or L3",
                        format!("{}.parameters.required_provenance_level", path),
                    )),
                }
            }
            expect_bool(params, "allow_declared_gap", path, errors);
            expect_bool(params, "gap_requires_reviewer_acceptance", path, errors);
        }
        "tcb_manifest" => {
            check_keys(
                params,
                &[
                    "manifest_hash_bound",
                    "accept_entry_states",
                    "require_profile_match",
                ],
                use_required,
                path,
                errors,
            );
            expect_bool(params, "manifest_hash_bound", path, errors);
            expect_bool(params, "require_profile_match", path, errors);
            expect_string_array(
                params,
                "accept_entry_states",
                Some(&[
                    "validated",
                    "explicitly_accepted",
                    "development_only",
                    "planned",
                ]),
                path,
                errors,
            );
            if let Some(value) = params.get("accept_entry_states") {
                if value.as_array().map(|a| a.is_empty()).unwrap_or(false) {
                    errors.push(PolicyError::new(
                        "POL-E-FIELD",
                        "accept_entry_states must be non-empty",
                        format!("{}.parameters.accept_entry_states", path),
                    ));
                }
            }
        }
        "independent_reviewer" => {
            check_keys(
                params,
                &[
                    "distinct_from_author",
                    "reviewer_kind_required",
                    "require_reviewer_did_not_produce_evidence",
                ],
                use_required,
                path,
                errors,
            );
            expect_bool(params, "distinct_from_author", path, errors);
            expect_bool(
                params,
                "require_reviewer_did_not_produce_evidence",
                path,
                errors,
            );
            if let Some(value) = params.get("reviewer_kind_required") {
                match value.as_str() {
                    Some("human") | Some("agent") => {}
                    _ => errors.push(PolicyError::new(
                        "POL-E-FIELD",
                        "reviewer_kind_required must be human or agent",
                        format!("{}.parameters.reviewer_kind_required", path),
                    )),
                }
            }
        }
        "evidence_source" => {
            check_keys(
                params,
                &[
                    "required_inputs",
                    "forbidden_record_kinds",
                    "forbidden_producer_kinds",
                    "on_forbidden_present",
                ],
                use_required,
                path,
                errors,
            );
            expect_string_array(
                params,
                "required_inputs",
                Some(&[
                    "policy_record",
                    "evaluation_input",
                    "evidence_package",
                    "evaluated_artifact_hash",
                ]),
                path,
                errors,
            );
            expect_string_array(params, "forbidden_record_kinds", None, path, errors);
            expect_string_array(params, "forbidden_producer_kinds", None, path, errors);
            if let Some(value) = params.get("on_forbidden_present") {
                match value.as_str() {
                    Some("block") | Some("ignore") => {}
                    _ => errors.push(PolicyError::new(
                        "POL-E-FIELD",
                        "on_forbidden_present must be block or ignore",
                        format!("{}.parameters.on_forbidden_present", path),
                    )),
                }
            }
        }
        "rule_evaluability" => {
            check_keys(
                params,
                &["on_unknown_rule_id", "on_not_evaluable"],
                use_required,
                path,
                errors,
            );
            for key in ["on_unknown_rule_id", "on_not_evaluable"] {
                if let Some(value) = params.get(key) {
                    match value.as_str() {
                        Some("block") | Some("allow") => {}
                        _ => errors.push(PolicyError::new(
                            "POL-E-FIELD",
                            format!("{} must be block or allow", key),
                            format!("{}.parameters.{}", path, key),
                        )),
                    }
                }
            }
        }
        _ => {}
    }
}

fn validate_grant_array(
    params: &std::collections::BTreeMap<String, Value>,
    key: &str,
    path: &str,
    errors: &mut Vec<PolicyError>,
) {
    let Some(value) = params.get(key) else {
        return;
    };
    match value.as_array() {
        Some(items) => {
            for (i, item) in items.iter().enumerate() {
                let ok = item
                    .as_object()
                    .map(|obj| {
                        obj.len() == 3
                            && obj.keys().all(|k| {
                                matches!(k.as_str(), "capability_class" | "rights" | "boundary")
                            })
                            && obj
                                .get("capability_class")
                                .and_then(Value::as_str)
                                .map(|s| !s.is_empty())
                                .unwrap_or(false)
                            && obj
                                .get("boundary")
                                .and_then(Value::as_str)
                                .map(|s| !s.is_empty())
                                .unwrap_or(false)
                            && obj
                                .get("rights")
                                .and_then(Value::as_array)
                                .map(|arr| {
                                    arr.iter()
                                        .all(|v| v.as_str().map(|s| !s.is_empty()).unwrap_or(false))
                                })
                                .unwrap_or(false)
                    })
                    .unwrap_or(false);
                if !ok {
                    errors.push(PolicyError::new(
                        "POL-E-FIELD",
                        "grant entry must be {capability_class, rights[], boundary}",
                        format!("{}.parameters.{}[{}]", path, key, i),
                    ));
                }
            }
        }
        None => errors.push(PolicyError::new(
            "POL-E-FIELD",
            format!("{} must be an array", key),
            format!("{}.parameters.{}", path, key),
        )),
    }
}

fn fraction(score: &Value) -> Option<(i64, i64)> {
    let num = score.get("numerator")?.as_i64()?;
    let den = score.get("denominator")?.as_i64()?;
    if den < 1 {
        return None;
    }
    Some((num, den))
}

fn frac_ge(left: (i64, i64), right: (i64, i64)) -> bool {
    (left.0 as i128) * (right.1 as i128) >= (right.0 as i128) * (left.1 as i128)
}

fn floor_violation(
    rule_id: &str,
    params: &std::collections::BTreeMap<String, Value>,
    profile: &str,
    policy: &Value,
    target_profile: &str,
) -> Option<String> {
    let p = Value::Object(params.clone());
    let list = |key: &str| -> Vec<String> { str_list(&p, key).unwrap_or_default() };
    match rule_id {
        "POL-REJECTED-BLOCKS" => {
            if !list("forbidden_statuses").iter().any(|s| s == "rejected") {
                return Some("forbidden_statuses does not contain rejected".to_string());
            }
        }
        "POL-UNKNOWN-BLOCKS" => {
            if !list("forbidden_statuses").iter().any(|s| s == "unknown") {
                return Some("forbidden_statuses does not contain unknown".to_string());
            }
        }
        "POL-PROVEN-STATIC" => {
            let accepted = list("accepted_statuses");
            if !accepted.iter().any(|s| s == "proven_static")
                || !accepted
                    .iter()
                    .all(|s| s == "proven_static" || s == "checked_static")
            {
                return Some("accepted_statuses weakened for proven_static".to_string());
            }
        }
        "POL-RUNTIME-CHECK" => {
            let accepted = list("accepted_statuses");
            if accepted.len() != 1 || accepted[0] != "checked_runtime" {
                return Some("accepted_statuses must equal [checked_runtime]".to_string());
            }
        }
        "POL-TESTS-PASS" => {
            if as_i64(&p, "failure_count_max") != Some(0) {
                return Some("failure_count_max must equal 0".to_string());
            }
        }
        "POL-ASSUMPTIONS-ACCEPTED" => {
            if profile == "production" && as_bool(&p, "require_all_in_scope_accepted") != Some(true)
            {
                return Some("production requires require_all_in_scope_accepted true".to_string());
            }
        }
        "POL-STALE-BLOCK" => {
            let allowed = list("freshness_states_allowed");
            if allowed.len() != 1 || allowed[0] != "fresh" {
                return Some("freshness_states_allowed must equal [fresh]".to_string());
            }
            if as_bool(&p, "require_revision_binding") != Some(true) {
                return Some("require_revision_binding must be true".to_string());
            }
            if as_bool(&p, "require_package_hash_recompute") != Some(true) {
                return Some("require_package_hash_recompute must be true".to_string());
            }
        }
        "POL-UNSIGNED-BLOCK" => {
            let roles = list("roles_required");
            if !roles.iter().any(|r| r == "policy") || !roles.iter().any(|r| r == "decision_record")
            {
                return Some("roles_required must contain policy and decision_record".to_string());
            }
        }
        "POL-MUTATION" => {
            let gated = list("gated_classes");
            let thresholds = p.get("mutation_thresholds").and_then(Value::as_object);
            if profile == "development"
                && gated.is_empty()
                && thresholds.map(|m| m.is_empty()).unwrap_or(false)
            {
                return None;
            }
            if !V1_MUTATION_CLASSES
                .iter()
                .all(|c| gated.iter().any(|g| g == c))
            {
                return Some("gated_classes misses a V1 class".to_string());
            }
            if gated.iter().any(|g| g == "application_code") {
                return Some("application_code must not be gated".to_string());
            }
            let Some(thresholds) = thresholds else {
                return Some("mutation_thresholds must be an object".to_string());
            };
            for class in V1_MUTATION_CLASSES {
                let Some(entry) = thresholds.get(class) else {
                    return Some(format!("missing threshold for {}", class));
                };
                let reference = as_str(entry, "threshold_reference").unwrap_or("");
                if reference.is_empty() {
                    return Some(format!("missing threshold_reference for {}", class));
                }
                let Some(score) = entry.get("minimum_score").and_then(fraction) else {
                    return Some(format!("invalid minimum_score for {}", class));
                };
                if score.0 < 0 || score.0 > score.1 || score.1 < 1 {
                    return Some(format!("invalid minimum_score for {}", class));
                }
            }
            if let Some(app) = thresholds.get("application_code") {
                if as_str(app, "threshold_reference").unwrap_or("").is_empty() {
                    return Some("missing threshold_reference for application_code".to_string());
                }
                let Some(app_score) = app.get("minimum_score").and_then(fraction) else {
                    return Some("invalid application_code minimum_score".to_string());
                };
                for class in V1_MUTATION_CLASSES {
                    if let Some(base_score) = thresholds
                        .get(class)
                        .and_then(|e| e.get("minimum_score"))
                        .and_then(fraction)
                    {
                        if frac_ge(app_score, base_score) {
                            return Some(
                                "application_code threshold not strictly lower".to_string(),
                            );
                        }
                    }
                }
            }
        }
        "POL-KNOWN-VULN-EXCLUSIONS" => {
            if non_empty_str(&p, "vulnerability_source").is_none() {
                return Some("vulnerability_source must be non-empty".to_string());
            }
            let severities = list("blocking_severities");
            if !severities.iter().any(|s| s == "critical")
                || !severities.iter().any(|s| s == "high")
            {
                return Some("blocking_severities must contain critical and high".to_string());
            }
            if let Some(items) = p.get("exclusions").and_then(Value::as_array) {
                for item in items {
                    if non_empty_str(item, "advisory_id").is_none()
                        || non_empty_str(item, "justification").is_none()
                        || non_empty_str(item, "approver_role").is_none()
                    {
                        return Some("exclusion entry missing a non-empty field".to_string());
                    }
                }
            }
        }
        "POL-ROLLBACK-READINESS" => {
            let level = as_str(&p, "requirement_level").unwrap_or("");
            if profile == "production" && level != "required" {
                return Some("production requires requirement_level required".to_string());
            }
            if level != "when_runtime_change" && level != "required" {
                return Some("requirement_level outside the closed set".to_string());
            }
        }
        "POL-PROVENANCE" => {
            let required = as_str(&p, "required_provenance_level").unwrap_or("");
            let ok = match profile {
                "development" => matches!(required, "L1" | "L2" | "L3"),
                "staging" => matches!(required, "L2" | "L3"),
                _ => required == "L3",
            };
            if !ok {
                return Some(format!(
                    "required_provenance_level below the {} floor",
                    profile
                ));
            }
            let allow_gap = as_bool(&p, "allow_declared_gap") == Some(true);
            let gap_reviewer = as_bool(&p, "gap_requires_reviewer_acceptance") == Some(true);
            if allow_gap && profile != "production" {
                return Some("allow_declared_gap is not permitted outside production".to_string());
            }
            if allow_gap && !gap_reviewer {
                return Some(
                    "allow_declared_gap requires gap_requires_reviewer_acceptance".to_string(),
                );
            }
            if profile == "production" && !allow_gap {
                return Some("production L3 requires the declared gap path".to_string());
            }
        }
        "POL-MANDATORY-DOMAIN" => {
            let domains = list("domains");
            let mut unique: BTreeSet<&str> = BTreeSet::new();
            for d in &domains {
                unique.insert(d.as_str());
            }
            if unique.len() != DOMAINS.len() || !DOMAINS.iter().all(|d| unique.contains(d)) {
                return Some("domains must equal the fourteen domain codes".to_string());
            }
        }
        "POL-DEPENDENCY-STATUS" => {
            if as_bool(&p, "require_established_dependencies") != Some(true) {
                return Some("require_established_dependencies must be true".to_string());
            }
        }
        "POL-CAPABILITY-GRANT" => {
            if as_bool(&p, "forbid_undeclared_grants") != Some(true) {
                return Some("forbid_undeclared_grants must be true".to_string());
            }
        }
        "POL-TARGET-COMPATIBILITY" => {
            let supported = list("supported_target_profiles");
            if !supported.iter().any(|t| t == target_profile) {
                return Some(
                    "policy target_profile missing from supported_target_profiles".to_string(),
                );
            }
            if non_empty_str(&p, "required_abi_profile_version").is_none() {
                return Some("required_abi_profile_version must be non-empty".to_string());
            }
        }
        "POL-TRANSLATOR-NOT-EVIDENCE" => {
            let kinds = list("forbidden_record_kinds");
            if !TRANSLATOR_KINDS
                .iter()
                .all(|k| kinds.iter().any(|x| x == k))
            {
                return Some("forbidden_record_kinds drops a translator record kind".to_string());
            }
            if as_str(&p, "on_forbidden_present") != Some("block") {
                return Some("on_forbidden_present must be block".to_string());
            }
        }
        "POL-INPUT-MISSING" => {
            let inputs = list("required_inputs");
            for needed in ["policy_record", "evaluation_input", "evidence_package"] {
                if !inputs.iter().any(|x| x == needed) {
                    return Some(format!("required_inputs drops {}", needed));
                }
            }
            if as_str(&p, "on_forbidden_present") != Some("block") {
                return Some("on_forbidden_present must be block".to_string());
            }
        }
        "POL-RULE-UNEVALUABLE" => {
            if as_str(&p, "on_unknown_rule_id") != Some("block")
                || as_str(&p, "on_not_evaluable") != Some("block")
            {
                return Some("rule_evaluability must be fail closed (block)".to_string());
            }
        }
        "POL-INDEPENDENT-VERIFIER" => {
            let accepted = list("accepted_statuses");
            if !accepted.iter().any(|s| s == "checked_static")
                || !accepted
                    .iter()
                    .all(|s| s == "proven_static" || s == "checked_static")
            {
                return Some("accepted_statuses weakened for independent verifier".to_string());
            }
            let obligations = list("verified_obligation_ids");
            if !VR_OBLIGATIONS
                .iter()
                .all(|o| obligations.iter().any(|x| x == o))
            {
                return Some("verified_obligation_ids drops a D-03 obligation".to_string());
            }
        }
        "POL-TCB-MANIFEST" => {
            if as_bool(&p, "manifest_hash_bound") != Some(true)
                || as_bool(&p, "require_profile_match") != Some(true)
            {
                return Some("tcb manifest flags must be true".to_string());
            }
            let states = list("accept_entry_states");
            if states.is_empty()
                || !states
                    .iter()
                    .all(|s| s == "validated" || s == "explicitly_accepted")
            {
                return Some("accept_entry_states admits an unaccepted state".to_string());
            }
        }
        "POL-INDEPENDENT-REVIEWER" => {
            if as_bool(&p, "distinct_from_author") != Some(true) {
                return Some("distinct_from_author must be true".to_string());
            }
            if as_str(&p, "reviewer_kind_required") != Some("human") {
                return Some("reviewer_kind_required must be human".to_string());
            }
            if as_bool(&p, "require_reviewer_did_not_produce_evidence") != Some(true) {
                return Some("require_reviewer_did_not_produce_evidence must be true".to_string());
            }
        }
        _ => {
            // Added rules cannot carry permissive options of the default floor
            // where the requirement is a default requirement (section 5.5).
            let _ = policy;
        }
    }
    None
}

fn validate_level_names(policy: &Value, errors: &mut Vec<PolicyError>) {
    fn strings(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::String(s) => out.push(s.clone()),
            Value::Array(items) => {
                for item in items {
                    strings(item, out);
                }
            }
            Value::Object(map) => {
                for (key, item) in map {
                    out.push(key.clone());
                    strings(item, out);
                }
            }
            _ => {}
        }
    }
    let mut all = Vec::new();
    strings(policy, &mut all);
    let needles = [
        "DO-178",
        "DO178",
        "IEC 61508",
        "IEC-61508",
        "IEC61508",
        "ISO 26262",
        "ISO-26262",
        "ISO26262",
        "DAL A",
        "DAL B",
        "DAL C",
        "DAL D",
        "SIL 1",
        "SIL 2",
        "SIL 3",
        "SIL 4",
        "ASIL",
    ];
    for text in all {
        if needles.iter().any(|needle| text.contains(needle)) {
            errors.push(PolicyError::new(
                "POL-E-LEVEL-NAME",
                format!(
                    "policy string names an external assurance level: {}",
                    &text[..text.len().min(80)]
                ),
                "policy",
            ));
            break;
        }
    }
}

/// Lists the parameter members allowed per requirement (used by the evaluator
/// to detect incomplete added-rule parameters).
pub fn requirement_param_keys(requirement: &str) -> &'static [&'static str] {
    match requirement {
        "mandatory_domain" => &["domains"],
        "min_status" => &["accepted_statuses", "verified_obligation_ids"],
        "status_prohibition" => &["forbidden_statuses"],
        "dependency_status" => &[
            "require_established_dependencies",
            "vulnerability_source",
            "exclusions",
            "blocking_severities",
        ],
        "capability_grant" => &["required_grants", "forbid_undeclared_grants"],
        "target_compatibility" => &["supported_target_profiles", "required_abi_profile_version"],
        "tests_pass" => &["required_suites", "failure_count_max"],
        "mutation_score" => &["gated_classes", "mutation_thresholds"],
        "assumptions_accepted" => &["accepted_assumption_ids", "require_all_in_scope_accepted"],
        "freshness" => &[
            "freshness_states_allowed",
            "require_revision_binding",
            "require_package_hash_recompute",
        ],
        "signature" => &["roles_required"],
        "rollback_readiness" => &["requirement_level"],
        "provenance_level" => &[
            "required_provenance_level",
            "allow_declared_gap",
            "gap_requires_reviewer_acceptance",
        ],
        "tcb_manifest" => &[
            "manifest_hash_bound",
            "accept_entry_states",
            "require_profile_match",
        ],
        "independent_reviewer" => &[
            "distinct_from_author",
            "reviewer_kind_required",
            "require_reviewer_did_not_produce_evidence",
        ],
        "evidence_source" => &[
            "required_inputs",
            "forbidden_record_kinds",
            "forbidden_producer_kinds",
            "on_forbidden_present",
        ],
        "rule_evaluability" => &["on_unknown_rule_id", "on_not_evaluable"],
        _ => &[],
    }
}

// Re-exported helper for the evaluator to read a nested parameter object.
pub fn params_object(rule: &Value) -> Option<&std::collections::BTreeMap<String, Value>> {
    as_obj(rule, "parameters")
}

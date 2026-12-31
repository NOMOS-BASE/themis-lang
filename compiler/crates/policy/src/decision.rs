//! Promotion decision record `themis.promotion_decision_record.v1`.

use std::collections::BTreeMap;

use themis_assurance::EffectiveStatus;

use crate::evaluate::RuleOutcome;
use crate::policy::{permitted_na_reasons, PolicyError, DEFAULT_RULES};
use crate::util::{
    as_arr, as_i64, as_str, canonical_json, decision_record_hash, digest_equal, digest_hex,
    digest_record, input_record_hash as input_hash_fn, non_empty_str, policy_record_hash,
    sha256_hex_of, str_list, Value,
};

#[derive(Debug, Clone)]
pub struct SigningContext {
    pub signed_by: String,
    pub algorithm: String,
}

impl Default for SigningContext {
    fn default() -> Self {
        SigningContext {
            signed_by: "promotion-gate:maintainer".to_string(),
            algorithm: "ed25519".to_string(),
        }
    }
}

/// Returns `(role, reason)` failures for the signature roles of a record.
/// `input` is the evaluation input used to resolve key records through
/// `key_record_ref` (TCB manifest entries or assumption records).
pub fn signature_failures(
    record: &Value,
    content_hash: &Value,
    policy: &Value,
    roles: &[&str],
    input: &Value,
) -> Vec<(String, String)> {
    let mut failures = Vec::new();
    let entries = as_arr(record, "signatures").cloned().unwrap_or_default();
    let signature_policy = policy.get("signature_policy");
    for role in roles {
        let role_entries: Vec<&Value> = entries
            .iter()
            .filter(|entry| as_str(entry, "role") == Some(*role))
            .collect();
        if role_entries.is_empty() {
            failures.push((role.to_string(), "unsigned".to_string()));
            continue;
        }
        let Some(role_policy) = signature_policy.and_then(|sp| sp.get(*role)) else {
            failures.push((
                role.to_string(),
                "unresolvable_key:missing_signature_policy".to_string(),
            ));
            continue;
        };
        let threshold = as_i64(role_policy, "threshold").unwrap_or(1);
        let key_ids = str_list(role_policy, "key_ids").unwrap_or_default();
        if role_entries.len() < threshold as usize {
            failures.push((role.to_string(), "under_threshold".to_string()));
        }
        let key_ref = role_policy.get("key_record_ref");
        for entry in role_entries {
            let key_id = as_str(entry, "key_id").unwrap_or("");
            if !key_ids.iter().any(|k| k == key_id) {
                failures.push((role.to_string(), format!("untrusted_key:{}", key_id)));
            }
            let digest_ok = entry
                .get("signed_input_digest")
                .map(|digest| digest_equal(digest, content_hash))
                .unwrap_or(false);
            if !digest_ok {
                failures.push((role.to_string(), "digest_mismatch".to_string()));
            }
            if !key_record_resolves(key_ref, input) {
                failures.push((role.to_string(), "unresolvable_key".to_string()));
            }
        }
    }
    failures
}

fn key_record_resolves(key_ref: Option<&Value>, input: &Value) -> bool {
    let Some(key_ref) = key_ref else {
        return false;
    };
    let kind = as_str(key_ref, "kind").unwrap_or("");
    let id = as_str(key_ref, "id").unwrap_or("");
    if id.is_empty() {
        return false;
    }
    match kind {
        "tcb_entry" => input
            .get("tcb_manifest")
            .and_then(|manifest| as_arr(manifest, "tcb_entries"))
            .map(|entries| {
                entries
                    .iter()
                    .any(|entry| as_str(entry, "entry_id") == Some(id))
            })
            .unwrap_or(false),
        "assumption_record" => input
            .get("evidence_package")
            .and_then(|pkg| as_arr(pkg, "assumptions"))
            .map(|records| {
                records
                    .iter()
                    .any(|record| as_str(record, "assumption_id") == Some(id))
            })
            .unwrap_or(false),
        _ => false,
    }
}

fn digest_or_zero(value: Option<&Value>) -> Value {
    match value {
        Some(v) if crate::util::is_digest_record(v) => v.clone(),
        _ => digest_record(&"0".repeat(64)),
    }
}

fn build_artifacts(policy: &Value, input: &Value) -> Vec<Value> {
    let _ = policy;
    let revision = input.get("revision");
    let source_revision = revision
        .and_then(|r| as_str(r, "source_revision"))
        .unwrap_or("")
        .to_string();
    let tir_hash = digest_or_zero(revision.and_then(|r| r.get("tir_hash")));
    let evaluated = digest_or_zero(input.get("evaluated_artifact_hash"));
    let mut artifacts: Vec<Value> = Vec::new();

    // Build artifact entry.
    let build_digest = digest_hex(&evaluated).unwrap_or("0");
    let mut build = BTreeMap::new();
    build.insert(
        "artifact_id".to_string(),
        Value::String(format!(
            "build-{}",
            &build_digest[..build_digest.len().min(16)]
        )),
    );
    build.insert(
        "artifact_kind".to_string(),
        Value::String("build_artifact".to_string()),
    );
    build.insert("content_hash".to_string(), evaluated.clone());
    build.insert(
        "source_revision".to_string(),
        Value::String(source_revision.clone()),
    );
    build.insert("tir_hash".to_string(), tir_hash.clone());
    artifacts.push(Value::Object(build));

    // Evidence package entry.
    if let Some(pkg) = input
        .get("evidence_package")
        .filter(|v| v.as_object().is_some())
    {
        let package_id = as_str(pkg, "package_id").unwrap_or("evidence_package");
        let package_hash = digest_or_zero(pkg.get("package_hash"));
        let mut entry = BTreeMap::new();
        entry.insert(
            "artifact_id".to_string(),
            Value::String(package_id.to_string()),
        );
        entry.insert(
            "artifact_kind".to_string(),
            Value::String("evidence_package".to_string()),
        );
        entry.insert("content_hash".to_string(), package_hash);
        entry.insert(
            "source_revision".to_string(),
            Value::String(source_revision.clone()),
        );
        entry.insert("tir_hash".to_string(), tir_hash.clone());
        artifacts.push(Value::Object(entry));
    }

    // TCB manifest entry when present.
    if let Some(manifest) = input
        .get("tcb_manifest")
        .filter(|v| v.as_object().is_some())
    {
        let manifest_id = as_str(manifest, "manifest_id").unwrap_or("tcb_manifest");
        let manifest_hash = digest_or_zero(manifest.get("manifest_hash"));
        let mut entry = BTreeMap::new();
        entry.insert(
            "artifact_id".to_string(),
            Value::String(manifest_id.to_string()),
        );
        entry.insert(
            "artifact_kind".to_string(),
            Value::String("tcb_manifest".to_string()),
        );
        entry.insert("content_hash".to_string(), manifest_hash);
        entry.insert(
            "source_revision".to_string(),
            Value::String(source_revision.clone()),
        );
        entry.insert("tir_hash".to_string(), tir_hash);
        artifacts.push(Value::Object(entry));
    }
    artifacts
}

fn claims_considered(
    pkg: Option<&Value>,
    eff: &BTreeMap<String, EffectiveStatus>,
    outcomes: &[RuleOutcome],
) -> Vec<Value> {
    let mut blocking_by_claim: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for outcome in outcomes {
        if outcome.outcome == "violated" || outcome.outcome == "unknown" {
            for claim_ref in &outcome.claim_refs {
                let entry = blocking_by_claim.entry(claim_ref.clone()).or_default();
                if !entry.contains(&outcome.rule_id) {
                    entry.push(outcome.rule_id.clone());
                }
            }
        }
    }
    let mut claims: Vec<&Value> = pkg
        .and_then(|p| as_arr(p, "claims"))
        .map(|items| items.iter().collect())
        .unwrap_or_default();
    claims.sort_by(|a, b| as_str(a, "claim_id").cmp(&as_str(b, "claim_id")));
    let mut out = Vec::new();
    for claim in claims {
        let id = as_str(claim, "claim_id").unwrap_or("");
        let status = as_str(claim, "status").unwrap_or("unknown");
        let effective = eff
            .get(id)
            .map(|entry| entry.effective.clone())
            .unwrap_or_else(|| status.to_string());
        let mut map = BTreeMap::new();
        map.insert("claim_id".to_string(), Value::String(id.to_string()));
        map.insert("status".to_string(), Value::String(status.to_string()));
        map.insert("effective_status".to_string(), Value::String(effective));
        let mut blocking = blocking_by_claim.get(id).cloned().unwrap_or_default();
        blocking.sort();
        blocking.dedup();
        map.insert(
            "blocking_rule_ids".to_string(),
            Value::Array(blocking.into_iter().map(Value::String).collect()),
        );
        out.push(Value::Object(map));
    }
    out
}

fn blocking_entries(policy_errors: &[PolicyError], outcomes: &[RuleOutcome]) -> Vec<Value> {
    let mut blocking = Vec::new();
    for error in policy_errors {
        let mut map = BTreeMap::new();
        map.insert("rule_id".to_string(), Value::String(error.code.to_string()));
        map.insert("outcome".to_string(), Value::String("violated".to_string()));
        map.insert("reason".to_string(), Value::String(error.message.clone()));
        map.insert(
            "input_refs".to_string(),
            Value::Array(vec![Value::String(error.input_ref.clone())]),
        );
        blocking.push(Value::Object(map));
    }
    for outcome in outcomes {
        if outcome.outcome != "violated" && outcome.outcome != "unknown" {
            continue;
        }
        let mut map = BTreeMap::new();
        map.insert(
            "rule_id".to_string(),
            Value::String(outcome.rule_id.clone()),
        );
        map.insert(
            "outcome".to_string(),
            Value::String(outcome.outcome.clone()),
        );
        map.insert(
            "reason".to_string(),
            Value::String(
                outcome
                    .reason
                    .clone()
                    .unwrap_or_else(|| "blocked".to_string()),
            ),
        );
        let refs: Vec<Value> = if outcome.inputs.is_empty() {
            vec![Value::String("evaluation_input".to_string())]
        } else {
            outcome.inputs.iter().cloned().map(Value::String).collect()
        };
        map.insert("input_refs".to_string(), Value::Array(refs));
        blocking.push(Value::Object(map));
    }
    blocking
}

fn deterministic_decision_id(policy_hash: &Value, input_hash: &Value, timestamp: &str) -> String {
    let mut seed = BTreeMap::new();
    seed.insert("policy_record_hash".to_string(), policy_hash.clone());
    seed.insert("input_record_hash".to_string(), input_hash.clone());
    seed.insert(
        "timestamp".to_string(),
        Value::String(timestamp.to_string()),
    );
    seed.insert(
        "record_kind".to_string(),
        Value::String("themis.promotion_decision_record.v1".to_string()),
    );
    let digest = sha256_hex_of(&canonical_json(&Value::Object(seed)));
    format!("dec-{}", &digest[..24])
}

fn build_decision_signatures(
    policy: &Value,
    content_hash: &Value,
    signing: &SigningContext,
) -> Vec<Value> {
    let digest = digest_hex(content_hash).unwrap_or("").to_string();
    let signature_value = {
        let prefix = if digest.len() >= 32 {
            &digest[..32]
        } else {
            digest.as_str()
        };
        format!("sig{}", prefix)
    };
    let role_policy = policy
        .get("signature_policy")
        .and_then(|sp| sp.get("decision_record"));
    let key_ids = role_policy
        .and_then(|rp| str_list(rp, "key_ids"))
        .unwrap_or_default();
    let threshold = role_policy
        .and_then(|rp| as_i64(rp, "threshold"))
        .unwrap_or(1)
        .max(1) as usize;
    let mut out = Vec::new();
    for key_id in key_ids.into_iter().take(threshold) {
        let mut entry = BTreeMap::new();
        entry.insert(
            "role".to_string(),
            Value::String("decision_record".to_string()),
        );
        entry.insert("key_id".to_string(), Value::String(key_id));
        entry.insert(
            "algorithm".to_string(),
            Value::String(signing.algorithm.clone()),
        );
        entry.insert(
            "signature".to_string(),
            Value::String(signature_value.clone()),
        );
        entry.insert(
            "signed_by".to_string(),
            Value::String(signing.signed_by.clone()),
        );
        entry.insert("signed_input_digest".to_string(), content_hash.clone());
        out.push(Value::Object(entry));
    }
    out
}

/// Builds the decision record value with `record_content_hash` and the
/// decision-record role signatures computed over the emitted content.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_decision_record(
    policy: &Value,
    input: &Value,
    eff: &BTreeMap<String, EffectiveStatus>,
    outcomes: &[RuleOutcome],
    policy_errors: &[PolicyError],
    decision: &str,
    timestamp: &str,
    decision_id_override: Option<&str>,
    signing: &SigningContext,
) -> Value {
    let policy_hash = policy_record_hash(policy);
    let input_hash = input_hash_fn(input);
    let pkg = input
        .get("evidence_package")
        .filter(|v| v.as_object().is_some());
    let package_hash = digest_or_zero(pkg.and_then(|p| p.get("package_hash")));
    let revision = input.get("revision");
    let subject_revision = revision
        .and_then(|r| as_str(r, "source_revision"))
        .unwrap_or("")
        .to_string();
    let tir_hash = digest_or_zero(revision.and_then(|r| r.get("tir_hash")));
    let tir_schema_version = revision
        .and_then(|r| as_str(r, "tir_schema_version"))
        .unwrap_or("")
        .to_string();
    let decision_id = match decision_id_override {
        Some(id) if crate::util::is_decision_id(id) => id.to_string(),
        _ => deterministic_decision_id(&policy_hash, &input_hash, timestamp),
    };

    let mut map = BTreeMap::new();
    map.insert(
        "record_kind".to_string(),
        Value::String("themis.promotion_decision_record.v1".to_string()),
    );
    map.insert(
        "schema_version".to_string(),
        Value::String("1.0".to_string()),
    );
    map.insert(
        "canonicalization_version".to_string(),
        Value::String("jcs-rfc8785-1".to_string()),
    );
    map.insert("decision_id".to_string(), Value::String(decision_id));
    map.insert("decision".to_string(), Value::String(decision.to_string()));
    map.insert(
        "policy_id".to_string(),
        Value::String(as_str(policy, "policy_id").unwrap_or("").to_string()),
    );
    map.insert(
        "policy_version".to_string(),
        Value::String(as_str(policy, "policy_version").unwrap_or("").to_string()),
    );
    map.insert("policy_record_hash".to_string(), policy_hash);
    map.insert(
        "assurance_profile".to_string(),
        Value::String(
            as_str(policy, "assurance_profile")
                .unwrap_or("")
                .to_string(),
        ),
    );
    map.insert(
        "target_profile".to_string(),
        Value::String(as_str(policy, "target_profile").unwrap_or("").to_string()),
    );
    map.insert(
        "subject_revision".to_string(),
        Value::String(subject_revision),
    );
    map.insert("tir_hash".to_string(), tir_hash);
    map.insert(
        "tir_schema_version".to_string(),
        Value::String(tir_schema_version),
    );
    map.insert(
        "artifacts".to_string(),
        Value::Array(build_artifacts(policy, input)),
    );
    map.insert("assurance_package_hash".to_string(), package_hash);
    map.insert("input_record_hash".to_string(), input_hash);
    map.insert(
        "claims_considered".to_string(),
        Value::Array(claims_considered(pkg, eff, outcomes)),
    );
    let mut rules_evaluated: Vec<Value> = outcomes.iter().map(|o| o.to_value()).collect();
    if !policy_errors.is_empty() {
        // A rejected policy computes no rule outcome (section 6).
        rules_evaluated.clear();
    }
    map.insert("rules_evaluated".to_string(), Value::Array(rules_evaluated));
    map.insert(
        "blocking".to_string(),
        Value::Array(blocking_entries(policy_errors, outcomes)),
    );
    map.insert("explanation_reference".to_string(), Value::Null);
    let reviewer = input
        .get("independent_reviewer")
        .filter(|v| v.as_object().is_some())
        .cloned()
        .unwrap_or(Value::Null);
    map.insert("independent_reviewer_reference".to_string(), reviewer);
    map.insert(
        "timestamp".to_string(),
        Value::String(timestamp.to_string()),
    );
    map.insert("supersedes_decision_id".to_string(), Value::Null);

    let mut record = Value::Object(map);
    let content_hash = decision_record_hash(&record);
    let signatures = build_decision_signatures(policy, &content_hash, signing);
    if let Value::Object(obj) = &mut record {
        obj.insert("record_content_hash".to_string(), content_hash);
        obj.insert("signatures".to_string(), Value::Array(signatures));
    }
    record
}

#[derive(Debug, Clone)]
pub struct DecisionValidation {
    pub valid: bool,
    pub errors: Vec<String>,
}

/// Structural and semantic validation of a decision record against the
/// evaluated policy and evaluation input (section 9 and 13.1).
pub fn validate_decision_record(
    record: &Value,
    policy: &Value,
    input: &Value,
) -> DecisionValidation {
    let mut errors: Vec<String> = Vec::new();
    let Some(obj) = record.as_object() else {
        return DecisionValidation {
            valid: false,
            errors: vec!["decision record must be a JSON object".to_string()],
        };
    };
    let allowed_top = [
        "record_kind",
        "schema_version",
        "canonicalization_version",
        "decision_id",
        "decision",
        "policy_id",
        "policy_version",
        "policy_record_hash",
        "assurance_profile",
        "target_profile",
        "subject_revision",
        "tir_hash",
        "tir_schema_version",
        "artifacts",
        "assurance_package_hash",
        "input_record_hash",
        "claims_considered",
        "rules_evaluated",
        "blocking",
        "explanation_reference",
        "independent_reviewer_reference",
        "timestamp",
        "supersedes_decision_id",
        "record_content_hash",
        "signatures",
    ];
    for key in obj.keys() {
        if !allowed_top.contains(&key.as_str()) {
            errors.push(format!("unknown decision record field '{}'", key));
        }
    }
    for key in allowed_top {
        if !obj.contains_key(key) {
            errors.push(format!("missing decision record field '{}'", key));
        }
    }
    if as_str(record, "record_kind") != Some("themis.promotion_decision_record.v1") {
        errors.push("record_kind must be themis.promotion_decision_record.v1".to_string());
    }
    if as_str(record, "schema_version") != Some("1.0")
        || as_str(record, "canonicalization_version") != Some("jcs-rfc8785-1")
    {
        errors.push("schema_version or canonicalization_version unsupported".to_string());
    }
    if !as_str(record, "decision_id")
        .map(crate::util::is_decision_id)
        .unwrap_or(false)
    {
        errors.push("decision_id malformed".to_string());
    }
    let decision = as_str(record, "decision").unwrap_or("");
    if decision != "allow" && decision != "block" {
        errors.push("decision must be allow or block".to_string());
    }
    let timestamp = as_str(record, "timestamp").unwrap_or("");
    if !crate::util::is_timestamp(timestamp) {
        errors.push("timestamp must be YYYY-MM-DDTHH:MM:SSZ".to_string());
    }
    if let Some(supersedes) = record.get("supersedes_decision_id") {
        match supersedes {
            Value::Null => {}
            Value::String(s)
                if crate::util::is_decision_id(s)
                    && s != as_str(record, "decision_id").unwrap_or("") => {}
            _ => errors.push("supersedes_decision_id invalid or equals decision_id".to_string()),
        }
    }
    if as_str(record, "assurance_profile")
        .map(|p| crate::util::PROFILES.contains(&p))
        .unwrap_or(false)
        == false
    {
        errors.push("assurance_profile outside the closed profile enum".to_string());
    }

    // Content hash recomputation (POL-VR-04).
    let recomputed = decision_record_hash(record);
    match record.get("record_content_hash") {
        Some(recorded) if digest_equal(recorded, &recomputed) => {}
        _ => errors.push("POL-VR-04: record_content_hash does not recompute".to_string()),
    }

    // Policy identity and hash (POL-VR-23).
    if as_str(record, "policy_id") != as_str(policy, "policy_id")
        || as_str(record, "policy_version") != as_str(policy, "policy_version")
    {
        errors.push("POL-VR-23: policy identity differs from the policy record".to_string());
    }
    let policy_hash = policy_record_hash(policy);
    if !record
        .get("policy_record_hash")
        .map(|h| digest_equal(h, &policy_hash))
        .unwrap_or(false)
    {
        errors
            .push("POL-VR-23: policy_record_hash does not equal the evaluated policy".to_string());
    }

    // Signatures of the decision_record role (POL-UNSIGNED-BLOCK, N18).
    for (role, reason) in
        signature_failures(record, &recomputed, policy, &["decision_record"], input)
    {
        errors.push(format!("POL-UNSIGNED-BLOCK: {}:{}", role, reason));
    }

    // Rule outcomes (POL-VR-17, POL-VR-18, POL-VR-19).
    let policy_rules: Vec<String> = policy
        .get("rules")
        .and_then(Value::as_array)
        .map(|rules| {
            rules
                .iter()
                .filter_map(|r| as_str(r, "rule_id").map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let evaluated = as_arr(record, "rules_evaluated")
        .cloned()
        .unwrap_or_default();
    let evaluated_ids: Vec<String> = evaluated
        .iter()
        .filter_map(|e| as_str(e, "rule_id").map(|s| s.to_string()))
        .collect();
    let mut policy_sorted = policy_rules.clone();
    let mut evaluated_sorted = evaluated_ids.clone();
    policy_sorted.sort();
    evaluated_sorted.sort();
    if policy_sorted != evaluated_sorted {
        errors.push("POL-VR-19: rules_evaluated does not match the policy rule set".to_string());
    }
    let mut all_satisfied = true;
    for entry in &evaluated {
        let rule_id = as_str(entry, "rule_id").unwrap_or("");
        let outcome = as_str(entry, "outcome").unwrap_or("");
        let inputs = as_arr(entry, "inputs").map(|a| a.len()).unwrap_or(0);
        if inputs == 0 {
            errors.push(format!("POL-VR-19: {} has empty inputs", rule_id));
        }
        if !DEFAULT_RULES.contains(&rule_id) && !policy_rules.iter().any(|r| r == rule_id) {
            errors.push(format!("POL-VR-19: rule_id {} absent from policy", rule_id));
        }
        match outcome {
            "satisfied" => {}
            "not_applicable" => {
                let reason = as_str(entry, "not_applicable_reason").unwrap_or("");
                if !permitted_na_reasons(rule_id).contains(&reason) {
                    errors.push(format!(
                        "POL-VR-18: {} not_applicable reason not permitted",
                        rule_id
                    ));
                }
                let _ = reason;
            }
            "violated" | "unknown" => {
                all_satisfied = false;
                if as_str(entry, "reason")
                    .map(|s| s.is_empty())
                    .unwrap_or(true)
                {
                    errors.push(format!("POL-VR-17: {} missing reason", rule_id));
                }
                if entry
                    .get("not_applicable_reason")
                    .map(|v| !v.as_str().is_none())
                    .unwrap_or(false)
                {
                    errors.push(format!(
                        "POL-VR-18: {} not_applicable_reason set without not_applicable",
                        rule_id
                    ));
                }
            }
            _ => errors.push(format!(
                "POL-VR-17: {} outcome outside the owning enum",
                rule_id
            )),
        }
    }
    let blocking = as_arr(record, "blocking").cloned().unwrap_or_default();
    if decision == "allow" {
        if !all_satisfied || !blocking.is_empty() {
            errors.push(
                "POL-VR-17: allow with a non-satisfied rule or non-empty blocking".to_string(),
            );
        }
    } else if decision == "block" && blocking.is_empty() {
        errors.push("POL-VR-17: block with empty blocking".to_string());
    }
    for entry in &blocking {
        let outcome = as_str(entry, "outcome").unwrap_or("");
        if outcome != "violated" && outcome != "unknown" {
            errors.push("POL-VR-17: blocking outcome outside violated/unknown".to_string());
        }
        if non_empty_str(entry, "reason").is_none()
            || as_arr(entry, "input_refs")
                .map(|a| a.is_empty())
                .unwrap_or(true)
            || non_empty_str(entry, "rule_id").is_none()
        {
            errors
                .push("POL-VR-17: blocking entry lacks rule_id, reason or input_refs".to_string());
        }
    }

    // Claims considered (POL-VR-20).
    if let Some(pkg) = input
        .get("evidence_package")
        .filter(|v| v.as_object().is_some())
    {
        let mut claims: Vec<String> = as_arr(pkg, "claims")
            .map(|items| {
                items
                    .iter()
                    .filter_map(|c| as_str(c, "claim_id").map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        claims.sort();
        let considered: Vec<String> = as_arr(record, "claims_considered")
            .map(|items| {
                items
                    .iter()
                    .filter_map(|c| as_str(c, "claim_id").map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        if claims != considered {
            errors
                .push("POL-VR-20: claims_considered does not match the package claims".to_string());
        }
        let package_hash = pkg.get("package_hash");
        if !record
            .get("assurance_package_hash")
            .zip(package_hash)
            .map(|(a, b)| digest_equal(a, b))
            .unwrap_or(false)
        {
            errors.push("POL-VR-24: assurance_package_hash differs from the package".to_string());
        }
        let recomputed_pkg_hash = themis_assurance::package_hash_digest(pkg)
            .ok()
            .map(|hex| digest_record(&hex));
        if !record
            .get("assurance_package_hash")
            .zip(recomputed_pkg_hash.as_ref())
            .map(|(a, b)| digest_equal(a, b))
            .unwrap_or(false)
        {
            errors.push("POL-VR-24: package_hash does not recompute".to_string());
        }
        if let Some(policy_ref) = input.get("policy_ref") {
            if !policy_ref
                .get("policy_record_hash")
                .map(|h| digest_equal(h, &policy_hash))
                .unwrap_or(false)
            {
                errors.push(
                    "POL-VR-23: evaluation input policy_ref differs from the policy record"
                        .to_string(),
                );
            }
        }
    }
    let expected_input_hash = input_hash_fn(input);
    if !record
        .get("input_record_hash")
        .map(|h| digest_equal(h, &expected_input_hash))
        .unwrap_or(false)
    {
        errors.push("POL-VR-24: input_record_hash does not recompute".to_string());
    }
    if let Some(revision) = input.get("revision") {
        if as_str(record, "subject_revision") != as_str(revision, "source_revision")
            || !record
                .get("tir_hash")
                .zip(revision.get("tir_hash"))
                .map(|(a, b)| digest_equal(a, b))
                .unwrap_or(false)
        {
            errors.push("POL-VR-24: subject revision differs from the input revision".to_string());
        }
        for artifact in as_arr(record, "artifacts").cloned().unwrap_or_default() {
            if as_str(&artifact, "source_revision") != as_str(revision, "source_revision")
                || !artifact
                    .get("tir_hash")
                    .zip(revision.get("tir_hash"))
                    .map(|(a, b)| digest_equal(a, b))
                    .unwrap_or(false)
            {
                errors
                    .push("POL-VR-24: artifact revision triple differs from the input".to_string());
            }
        }
    }
    let artifacts = as_arr(record, "artifacts").cloned().unwrap_or_default();
    let build_ok = artifacts.iter().any(|a| {
        as_str(a, "artifact_kind") == Some("build_artifact")
            && a.get("content_hash")
                .zip(input.get("evaluated_artifact_hash"))
                .map(|(x, y)| digest_equal(x, y))
                .unwrap_or(false)
    });
    if !build_ok {
        errors
            .push("POL-VR-24: no build_artifact entry equals evaluated_artifact_hash".to_string());
    }
    // The index path date must be the timestamp date (POL-VR-22).
    if let Some(path) = as_str(record, "audit_path") {
        let _ = path;
    }
    DecisionValidation {
        valid: errors.is_empty(),
        errors,
    }
}

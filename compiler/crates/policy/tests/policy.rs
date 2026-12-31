//! Contract tests for `themis-policy` (>= 24 tests): policy validation and
//! weakening rejection, truth table T01-T24 cases, fail-closed inputs,
//! translator isolation, decision record validation, determinism and the
//! append-only audit store.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Barrier};
use std::thread;

use themis_policy::util::{
    canonical_json, digest_record, manifest_content_hash, refresh_package_hash,
    refresh_policy_hash, Value,
};
use themis_policy::{
    evaluate, parse_json_strict, validate_decision_record, validate_policy, write_decision_store,
    EvaluationOptions, EvaluationResult, FloorContext, SigningContext, StoreError,
};

fn spec_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../spec")
}

fn fixture(name: &str) -> Value {
    let path = spec_root().join("policy/fixtures").join(name);
    let bytes = fs::read(&path).unwrap_or_else(|e| panic!("read {}: {}", path.display(), e));
    parse_json_strict(&bytes).unwrap_or_else(|e| panic!("parse {}: {}", path.display(), e.0))
}

fn spec_json(rel: &str) -> Value {
    let path = spec_root().join(rel);
    let bytes = fs::read(&path).unwrap_or_else(|e| panic!("read {}: {}", path.display(), e));
    parse_json_strict(&bytes).unwrap_or_else(|e| panic!("parse {}: {}", path.display(), e.0))
}

fn tcb_profile(name: &str) -> Value {
    spec_json(&format!("preservation/tcb-manifest.{}.json", name))
}

fn options(now: &str) -> EvaluationOptions {
    EvaluationOptions {
        now: Some(now.to_string()),
        ..EvaluationOptions::default()
    }
}

fn evaluate_at(policy: &Value, input: &Value, now: &str) -> EvaluationResult {
    evaluate(policy, input, &options(now))
}

fn refresh_policy(policy: &mut Value) {
    refresh_policy_hash(policy);
    let hash = policy
        .get("policy_record_hash")
        .cloned()
        .unwrap_or(Value::Null);
    if let Some(signatures) = policy.get_mut("signatures").and_then(Value::as_array_mut) {
        for entry in signatures {
            if let Value::Object(map) = entry {
                map.insert("signed_input_digest".to_string(), hash.clone());
                if let Some(Value::String(signature)) = map.get_mut("signature") {
                    if let Some(digest) = hash.get("digest").and_then(Value::as_str) {
                        *signature = format!("sig{}", &digest[..32]);
                    }
                }
            }
        }
    }
}

fn refresh_input_package(input: &mut Value) {
    if let Some(pkg) = input.get_mut("evidence_package") {
        refresh_package_hash(pkg);
    }
}

fn rule_mut<'a>(policy: &'a mut Value, rule_id: &str) -> &'a mut BTreeMap<String, Value> {
    let rules = policy
        .get_mut("rules")
        .and_then(Value::as_array_mut)
        .expect("rules array");
    for rule in rules {
        if rule.get("rule_id").and_then(Value::as_str) == Some(rule_id) {
            return rule
                .get_mut("parameters")
                .and_then(Value::as_object_mut)
                .expect("parameters object");
        }
    }
    panic!("rule {} not found", rule_id)
}

fn set_param(policy: &mut Value, rule_id: &str, key: &str, value: Value) {
    rule_mut(policy, rule_id).insert(key.to_string(), value);
    refresh_policy(policy);
}

fn dev_input_with_tcb() -> Value {
    let mut input = fixture("evaluation-input.development.json");
    if let Some(map) = input.as_object_mut() {
        map.insert("tcb_manifest".to_string(), tcb_profile("development"));
    }
    input
}

fn blocking_ids(record: &Value) -> Vec<String> {
    record
        .get("blocking")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    item.get("rule_id")
                        .and_then(Value::as_str)
                        .map(|s| s.to_string())
                })
                .collect()
        })
        .unwrap_or_default()
}

fn blocking_has(record: &Value, rule_id: &str) -> bool {
    blocking_ids(record).iter().any(|id| id == rule_id)
}

fn blocking_reason_contains(record: &Value, rule_id: &str, needle: &str) -> bool {
    record
        .get("blocking")
        .and_then(Value::as_array)
        .map(|items| {
            items.iter().any(|item| {
                item.get("rule_id").and_then(Value::as_str) == Some(rule_id)
                    && item
                        .get("reason")
                        .and_then(Value::as_str)
                        .map(|reason| reason.contains(needle))
                        .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

fn rule_outcome(record: &Value, rule_id: &str) -> Option<String> {
    record
        .get("rules_evaluated")
        .and_then(Value::as_array)
        .and_then(|items| {
            items
                .iter()
                .find(|item| item.get("rule_id").and_then(Value::as_str) == Some(rule_id))
                .and_then(|item| item.get("outcome").and_then(Value::as_str))
                .map(|s| s.to_string())
        })
}

fn policy_codes(policy: &Value) -> Vec<String> {
    validate_policy(policy, &FloorContext::default())
        .into_iter()
        .map(|e| e.code.to_string())
        .collect()
}

fn find_rule<'a>(policy: &'a Value, rule_id: &str) -> &'a Value {
    policy
        .get("rules")
        .and_then(Value::as_array)
        .and_then(|rules| {
            rules
                .iter()
                .find(|r| r.get("rule_id").and_then(Value::as_str) == Some(rule_id))
        })
        .expect("rule present")
}

fn staging_input(staging_policy: &Value, base: &Value) -> Value {
    let mut input = base.clone();
    {
        let map = input.as_object_mut().unwrap();
        map.insert(
            "assurance_profile".to_string(),
            Value::String("staging".to_string()),
        );
        let mut policy_ref = BTreeMap::new();
        policy_ref.insert(
            "policy_id".to_string(),
            staging_policy.get("policy_id").cloned().unwrap(),
        );
        policy_ref.insert(
            "policy_version".to_string(),
            staging_policy.get("policy_version").cloned().unwrap(),
        );
        policy_ref.insert(
            "policy_record_hash".to_string(),
            staging_policy.get("policy_record_hash").cloned().unwrap(),
        );
        map.insert("policy_ref".to_string(), Value::Object(policy_ref));
        let mut declaration = BTreeMap::new();
        declaration.insert(
            "declared_level".to_string(),
            Value::String("L2".to_string()),
        );
        declaration.insert(
            "achieved_level".to_string(),
            Value::String("L2".to_string()),
        );
        declaration.insert("gap".to_string(), Value::Null);
        map.insert(
            "provenance_declaration".to_string(),
            Value::Object(declaration),
        );
    }
    if let Some(pkg) = input
        .get_mut("evidence_package")
        .and_then(Value::as_object_mut)
    {
        pkg.insert(
            "assurance_profile".to_string(),
            Value::String("staging".to_string()),
        );
        if let Some(Value::Object(config)) = pkg.get_mut("promotion_relevant_configuration") {
            config.insert(
                "assurance_profile".to_string(),
                Value::String("staging".to_string()),
            );
        }
        let evidence = pkg
            .get_mut("evidence")
            .and_then(Value::as_array_mut)
            .unwrap();
        for (class, numerator) in [
            ("verifier_rules", 9),
            ("tctl_validator_rules", 9),
            ("claim_mapping_rules", 9),
        ] {
            let mut mutation = BTreeMap::new();
            mutation.insert("target_class".to_string(), Value::String(class.to_string()));
            let mut score = BTreeMap::new();
            score.insert("numerator".to_string(), Value::Int(numerator));
            score.insert("denominator".to_string(), Value::Int(10));
            mutation.insert("mutation_score".to_string(), Value::Object(score));
            mutation.insert(
                "threshold_reference".to_string(),
                Value::String("e14-campaign-pending-uncalibrated".to_string()),
            );
            let mut record = BTreeMap::new();
            record.insert(
                "evidence_id".to_string(),
                Value::String(format!("evd_mutation_{}_0001", class)),
            );
            record.insert(
                "evidence_kind".to_string(),
                Value::String("mutation".to_string()),
            );
            record.insert("mutation".to_string(), Value::Object(mutation));
            record.insert("status".to_string(), Value::String("valid".to_string()));
            record.insert("artifact_retrievable".to_string(), Value::Bool(true));
            let mut producer = BTreeMap::new();
            producer.insert("id".to_string(), Value::String("tool.mutator".to_string()));
            producer.insert("kind".to_string(), Value::String("tool".to_string()));
            producer.insert("version".to_string(), Value::String("0.1.0".to_string()));
            record.insert("producer".to_string(), Value::Object(producer));
            evidence.push(Value::Object(record));
        }
    }
    refresh_input_package(&mut input);
    input
}

fn staging_tcb() -> Value {
    tcb_profile("staging")
}

fn production_input(prod_policy: &Value, base: &Value) -> Value {
    let mut input = base.clone();
    {
        let map = input.as_object_mut().unwrap();
        map.insert(
            "assurance_profile".to_string(),
            Value::String("production".to_string()),
        );
        let mut policy_ref = BTreeMap::new();
        policy_ref.insert(
            "policy_id".to_string(),
            prod_policy.get("policy_id").cloned().unwrap(),
        );
        policy_ref.insert(
            "policy_version".to_string(),
            prod_policy.get("policy_version").cloned().unwrap(),
        );
        policy_ref.insert(
            "policy_record_hash".to_string(),
            prod_policy.get("policy_record_hash").cloned().unwrap(),
        );
        map.insert("policy_ref".to_string(), Value::Object(policy_ref));
        map.insert("tcb_manifest".to_string(), tcb_profile("production"));
        let mut reviewer = BTreeMap::new();
        reviewer.insert(
            "reviewer_ref".to_string(),
            Value::String("human.reviewer.01".to_string()),
        );
        reviewer.insert(
            "author_ref".to_string(),
            Value::String("author.dev.01".to_string()),
        );
        reviewer.insert("distinct".to_string(), Value::Bool(true));
        reviewer.insert(
            "reviewer_kind".to_string(),
            Value::String("human".to_string()),
        );
        map.insert("independent_reviewer".to_string(), Value::Object(reviewer));
        let mut gap = BTreeMap::new();
        gap.insert(
            "justification".to_string(),
            Value::String("declared L3 gap accepted by reviewer".to_string()),
        );
        gap.insert(
            "reviewer_acceptance_ref".to_string(),
            Value::String("human.reviewer.01".to_string()),
        );
        let mut declaration = BTreeMap::new();
        declaration.insert(
            "declared_level".to_string(),
            Value::String("L3".to_string()),
        );
        declaration.insert(
            "achieved_level".to_string(),
            Value::String("L2".to_string()),
        );
        declaration.insert("gap".to_string(), Value::Object(gap));
        map.insert(
            "provenance_declaration".to_string(),
            Value::Object(declaration),
        );
    }
    if let Some(pkg) = input
        .get_mut("evidence_package")
        .and_then(Value::as_object_mut)
    {
        pkg.insert(
            "assurance_profile".to_string(),
            Value::String("production".to_string()),
        );
        if let Some(Value::Object(config)) = pkg.get_mut("promotion_relevant_configuration") {
            config.insert(
                "assurance_profile".to_string(),
                Value::String("production".to_string()),
            );
        }
        let manifest = tcb_profile("production");
        let mut reference = BTreeMap::new();
        reference.insert(
            "manifest_id".to_string(),
            manifest.get("manifest_id").cloned().unwrap(),
        );
        reference.insert(
            "manifest_hash".to_string(),
            manifest.get("manifest_hash").cloned().unwrap(),
        );
        reference.insert(
            "assurance_profile".to_string(),
            Value::String("production".to_string()),
        );
        pkg.insert("tcb_manifest_ref".to_string(), Value::Object(reference));
    }
    refresh_input_package(&mut input);
    input
}

// ---------------------------------------------------------------------------
// T01 allow baseline, decision record validity and determinism
// ---------------------------------------------------------------------------

#[test]
fn t01_development_allow_and_decision_record_valid() {
    let policy = fixture("policy.development.json");
    let input = dev_input_with_tcb();
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(
        result.decision,
        "allow",
        "blocking: {:?}",
        blocking_ids(&result.decision_record)
    );
    assert!(blocking_ids(&result.decision_record).is_empty());
    assert_eq!(
        result
            .decision_record
            .get("decision")
            .and_then(Value::as_str),
        Some("allow")
    );
    let validation = validate_decision_record(&result.decision_record, &policy, &input);
    assert!(validation.valid, "errors: {:?}", validation.errors);
    assert_eq!(
        rule_outcome(&result.decision_record, "POL-REJECTED-BLOCKS").as_deref(),
        Some("satisfied")
    );
    assert_eq!(
        rule_outcome(&result.decision_record, "POL-MUTATION").as_deref(),
        Some("not_applicable")
    );
    assert_eq!(
        result.decision_record.get("policy_record_hash"),
        policy.get("policy_record_hash")
    );
    // content hash is a digest record with 64 lowercase hex characters
    let digest = result
        .decision_record
        .get("record_content_hash")
        .and_then(|h| h.get("digest"))
        .and_then(Value::as_str)
        .unwrap();
    assert_eq!(digest.len(), 64);
}

#[test]
fn evaluate_is_deterministic_with_now() {
    let policy = fixture("policy.development.json");
    let input = dev_input_with_tcb();
    let first = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    let second = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(
        canonical_json(&first.decision_record),
        canonical_json(&second.decision_record)
    );
    let later = evaluate_at(&policy, &input, "2026-12-31T12:11:00Z");
    assert_ne!(
        canonical_json(&first.decision_record),
        canonical_json(&later.decision_record)
    );
    assert_ne!(
        first.decision_record.get("decision_id"),
        later.decision_record.get("decision_id")
    );
}

#[test]
fn decision_record_signatures_verify_and_schema_fields_closed() {
    let policy = fixture("policy.development.json");
    let input = dev_input_with_tcb();
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    let record = &result.decision_record;
    let signatures = record.get("signatures").and_then(Value::as_array).unwrap();
    assert_eq!(signatures.len(), 1);
    assert_eq!(
        signatures[0].get("signed_input_digest"),
        record.get("record_content_hash")
    );
    let validation = validate_decision_record(record, &policy, &input);
    assert!(validation.valid, "errors: {:?}", validation.errors);
}

// ---------------------------------------------------------------------------
// Truth table T02-T24 default rule block cases
// ---------------------------------------------------------------------------

#[test]
fn t02_rejected_claim_blocks_with_pol_rejected_blocks() {
    let policy = fixture("policy.development.json");
    let mut input = dev_input_with_tcb();
    if let Some(Value::Array(claims)) = input
        .get_mut("evidence_package")
        .and_then(|p| p.get_mut("claims"))
    {
        claims[0]
            .as_object_mut()
            .unwrap()
            .insert("status".to_string(), Value::String("rejected".to_string()));
    }
    refresh_input_package(&mut input);
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(blocking_has(&result.decision_record, "POL-REJECTED-BLOCKS"));
    assert_eq!(
        rule_outcome(&result.decision_record, "POL-REJECTED-BLOCKS").as_deref(),
        Some("violated")
    );
}

#[test]
fn t03_unknown_claim_blocks_with_pol_unknown_blocks() {
    let policy = fixture("policy.development.json");
    let mut input = dev_input_with_tcb();
    if let Some(Value::Array(claims)) = input
        .get_mut("evidence_package")
        .and_then(|p| p.get_mut("claims"))
    {
        claims[0]
            .as_object_mut()
            .unwrap()
            .insert("status".to_string(), Value::String("unknown".to_string()));
    }
    refresh_input_package(&mut input);
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(blocking_has(&result.decision_record, "POL-UNKNOWN-BLOCKS"));
}

#[test]
fn t04_proven_static_claim_with_checked_static_blocks() {
    let policy = fixture("policy.development.json");
    let mut input = dev_input_with_tcb();
    if let Some(Value::Array(claims)) = input
        .get_mut("evidence_package")
        .and_then(|p| p.get_mut("claims"))
    {
        claims[0].as_object_mut().unwrap().insert(
            "required_status".to_string(),
            Value::String("proven_static".to_string()),
        );
    }
    refresh_input_package(&mut input);
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(blocking_has(&result.decision_record, "POL-PROVEN-STATIC"));
}

#[test]
fn t05_runtime_check_not_present_in_final_artifact_blocks() {
    let policy = fixture("policy.development.json");
    let mut input = dev_input_with_tcb();
    if let Some(pkg) = input
        .get_mut("evidence_package")
        .and_then(Value::as_object_mut)
    {
        if let Some(Value::Array(claims)) = pkg.get_mut("claims") {
            let claim = claims[0].as_object_mut().unwrap();
            claim.insert(
                "required_status".to_string(),
                Value::String("checked_runtime".to_string()),
            );
            claim.insert(
                "status".to_string(),
                Value::String("checked_runtime".to_string()),
            );
            if let Some(Value::Array(ids)) = claim.get_mut("evidence_ids") {
                ids.push(Value::String("evd_runtime_check_0001".to_string()));
            }
        }
        let mut check = BTreeMap::new();
        check.insert("check_id".to_string(), Value::String("rc-0001".to_string()));
        check.insert("mandatory".to_string(), Value::Bool(true));
        check.insert("present_in_final_artifact".to_string(), Value::Bool(false));
        let mut payload = BTreeMap::new();
        payload.insert(
            "runtime_checks".to_string(),
            Value::Array(vec![Value::Object(check)]),
        );
        let mut record = BTreeMap::new();
        record.insert(
            "evidence_id".to_string(),
            Value::String("evd_runtime_check_0001".to_string()),
        );
        record.insert(
            "evidence_kind".to_string(),
            Value::String("runtime_check".to_string()),
        );
        record.insert("runtime_check".to_string(), Value::Object(payload));
        record.insert("status".to_string(), Value::String("valid".to_string()));
        record.insert("artifact_retrievable".to_string(), Value::Bool(true));
        if let Some(Value::Array(evidence)) = pkg.get_mut("evidence") {
            evidence.push(Value::Object(record));
        }
    }
    refresh_input_package(&mut input);
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(blocking_has(&result.decision_record, "POL-RUNTIME-CHECK"));
}

#[test]
fn t06_test_evidence_failure_count_blocks() {
    let policy = fixture("policy.development.json");
    let mut input = dev_input_with_tcb();
    if let Some(pkg) = input
        .get_mut("evidence_package")
        .and_then(Value::as_object_mut)
    {
        if let Some(Value::Array(claims)) = pkg.get_mut("claims") {
            let claim = claims[0].as_object_mut().unwrap();
            claim.insert(
                "required_status".to_string(),
                Value::String("tested".to_string()),
            );
            claim.insert("status".to_string(), Value::String("tested".to_string()));
            if let Some(Value::Array(ids)) = claim.get_mut("evidence_ids") {
                ids.push(Value::String("evd_test_0001".to_string()));
            }
        }
        let mut test = BTreeMap::new();
        test.insert("suite".to_string(), Value::String("core".to_string()));
        test.insert("failure_count".to_string(), Value::Int(1));
        let mut record = BTreeMap::new();
        record.insert(
            "evidence_id".to_string(),
            Value::String("evd_test_0001".to_string()),
        );
        record.insert(
            "evidence_kind".to_string(),
            Value::String("test".to_string()),
        );
        record.insert("test".to_string(), Value::Object(test));
        record.insert("status".to_string(), Value::String("valid".to_string()));
        record.insert("artifact_retrievable".to_string(), Value::Bool(true));
        if let Some(Value::Array(evidence)) = pkg.get_mut("evidence") {
            evidence.push(Value::Object(record));
        }
    }
    refresh_input_package(&mut input);
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(blocking_has(&result.decision_record, "POL-TESTS-PASS"));
}

#[test]
fn t07_pending_assumption_blocks_with_assumptions_accepted() {
    let policy = fixture("policy.development.json");
    let mut input = dev_input_with_tcb();
    if let Some(Value::Array(assumptions)) = input
        .get_mut("evidence_package")
        .and_then(|p| p.get_mut("assumptions"))
    {
        assumptions[0].as_object_mut().unwrap().insert(
            "acceptance_state".to_string(),
            Value::String("pending".to_string()),
        );
    }
    refresh_input_package(&mut input);
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(blocking_has(
        &result.decision_record,
        "POL-ASSUMPTIONS-ACCEPTED"
    ));
}

#[test]
fn t08_stale_package_blocks_with_pol_stale_block() {
    let policy = fixture("policy.development.json");
    let mut input = dev_input_with_tcb();
    input
        .get_mut("evidence_package")
        .and_then(Value::as_object_mut)
        .unwrap()
        .insert(
            "freshness_state".to_string(),
            Value::String("stale".to_string()),
        );
    refresh_input_package(&mut input);
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(blocking_reason_contains(
        &result.decision_record,
        "POL-STALE-BLOCK",
        "evidence_not_fresh"
    ));
}

#[test]
fn t09_unsigned_policy_blocks_with_pol_unsigned_block() {
    let policy = fixture("policy.development.json");
    let input = dev_input_with_tcb();
    let mut unsigned = policy.clone();
    unsigned
        .as_object_mut()
        .unwrap()
        .insert("signatures".to_string(), Value::Array(Vec::new()));
    let result = evaluate_at(&unsigned, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(blocking_reason_contains(
        &result.decision_record,
        "POL-UNSIGNED-BLOCK",
        "unsigned"
    ));
}

#[test]
fn t10_mutation_below_threshold_blocks_staging() {
    let policy = fixture("policy.staging.json");
    let base = dev_input_with_tcb();
    let mut input = staging_input(&policy, &base);
    if let Some(map) = input.as_object_mut() {
        map.insert("tcb_manifest".to_string(), staging_tcb());
    }
    // Lower the verifier_rules mutation score below the declared threshold.
    if let Some(Value::Array(evidence)) = input
        .get_mut("evidence_package")
        .and_then(|p| p.get_mut("evidence"))
    {
        for record in evidence {
            if record.get("evidence_id").and_then(Value::as_str)
                == Some("evd_mutation_verifier_rules_0001")
            {
                let score = record
                    .get_mut("mutation")
                    .and_then(|m| m.get_mut("mutation_score"))
                    .and_then(Value::as_object_mut)
                    .unwrap();
                score.insert("numerator".to_string(), Value::Int(1));
                score.insert("denominator".to_string(), Value::Int(2));
            }
        }
    }
    refresh_input_package(&mut input);
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(
        blocking_reason_contains(
            &result.decision_record,
            "POL-MUTATION",
            "mutation_below_threshold"
        ),
        "blocking: {:?}",
        result.decision_record.get("blocking")
    );
}

#[test]
fn t11_unexcluded_critical_advisory_blocks() {
    let policy = fixture("policy.development.json");
    let mut input = dev_input_with_tcb();
    let mut advisory = BTreeMap::new();
    advisory.insert(
        "advisory_id".to_string(),
        Value::String("adv-0001".to_string()),
    );
    advisory.insert(
        "dependency_id".to_string(),
        Value::String("dep-0001".to_string()),
    );
    advisory.insert(
        "severity".to_string(),
        Value::String("critical".to_string()),
    );
    advisory.insert(
        "advisory_source".to_string(),
        Value::String("themis-advisory-feed-v1".to_string()),
    );
    input.as_object_mut().unwrap().insert(
        "dependency_advisories".to_string(),
        Value::Array(vec![Value::Object(advisory)]),
    );
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(
        blocking_reason_contains(
            &result.decision_record,
            "POL-KNOWN-VULN-EXCLUSIONS",
            "advisory_not_excluded"
        ),
        "blocking: {:?}",
        result.decision_record.get("blocking")
    );
}

#[test]
fn t12_production_runtime_change_without_rollback_evidence_blocks() {
    let policy = fixture("policy.production.json");
    let base = dev_input_with_tcb();
    let mut input = production_input(&policy, &base);
    let map = input.as_object_mut().unwrap();
    map.insert("runtime_change".to_string(), Value::Bool(true));
    map.insert("runtime_evidence".to_string(), Value::Null);
    map.insert("deployment_record".to_string(), Value::Null);
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(
        blocking_reason_contains(
            &result.decision_record,
            "POL-ROLLBACK-READINESS",
            "runtime_evidence_missing"
        ),
        "blocking: {:?}",
        result.decision_record.get("blocking")
    );
}

#[test]
fn t13_staging_declared_l1_provenance_blocks() {
    let policy = fixture("policy.staging.json");
    let base = dev_input_with_tcb();
    let mut input = staging_input(&policy, &base);
    if let Some(map) = input.as_object_mut() {
        map.insert("tcb_manifest".to_string(), staging_tcb());
        let mut declaration = BTreeMap::new();
        declaration.insert(
            "declared_level".to_string(),
            Value::String("L1".to_string()),
        );
        declaration.insert(
            "achieved_level".to_string(),
            Value::String("L1".to_string()),
        );
        declaration.insert("gap".to_string(), Value::Null);
        map.insert(
            "provenance_declaration".to_string(),
            Value::Object(declaration),
        );
    }
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(
        blocking_reason_contains(
            &result.decision_record,
            "POL-PROVENANCE",
            "declared_provenance_level_below_required"
        ),
        "blocking: {:?}",
        result.decision_record.get("blocking")
    );
}

#[test]
fn t14_missing_domain_coverage_blocks_mandatory_domain() {
    let policy = fixture("policy.development.json");
    let mut input = dev_input_with_tcb();
    if let Some(pkg) = input
        .get_mut("evidence_package")
        .and_then(Value::as_object_mut)
    {
        if let Some(Value::Array(domains)) =
            pkg.get_mut("coverage").and_then(|c| c.get_mut("domains"))
        {
            domains.retain(|entry| entry.get("domain").and_then(Value::as_str) != Some("dep"));
        }
    }
    refresh_input_package(&mut input);
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(
        blocking_reason_contains(&result.decision_record, "POL-MANDATORY-DOMAIN", "dep"),
        "blocking: {:?}",
        result.decision_record.get("blocking")
    );
}

#[test]
fn t15_dependency_on_unknown_claim_blocks_dependency_status() {
    let policy = fixture("policy.development.json");
    let mut input = dev_input_with_tcb();
    if let Some(Value::Array(claims)) = input
        .get_mut("evidence_package")
        .and_then(|p| p.get_mut("claims"))
    {
        for claim in claims.iter_mut() {
            if claim.get("claim_id").and_then(Value::as_str) == Some("clm_struct_0001") {
                let mut edge = BTreeMap::new();
                edge.insert("kind".to_string(), Value::String("claim".to_string()));
                edge.insert("id".to_string(), Value::String("clm_type_0001".to_string()));
                claim
                    .get_mut("derived_from")
                    .and_then(Value::as_array_mut)
                    .unwrap()
                    .push(Value::Object(edge));
            }
            if claim.get("claim_id").and_then(Value::as_str) == Some("clm_type_0001") {
                claim
                    .as_object_mut()
                    .unwrap()
                    .insert("status".to_string(), Value::String("unknown".to_string()));
            }
        }
    }
    refresh_input_package(&mut input);
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(blocking_has(
        &result.decision_record,
        "POL-DEPENDENCY-STATUS"
    ));
}

#[test]
fn t16_undeclared_capability_grant_blocks() {
    let policy = fixture("policy.development.json");
    let mut input = dev_input_with_tcb();
    let mut grant = BTreeMap::new();
    grant.insert(
        "grant_id".to_string(),
        Value::String("grant-0001".to_string()),
    );
    grant.insert(
        "capability_class".to_string(),
        Value::String("net".to_string()),
    );
    grant.insert(
        "rights".to_string(),
        Value::Array(vec![Value::String("connect".to_string())]),
    );
    grant.insert("boundary".to_string(), Value::String("egress".to_string()));
    grant.insert("tir_hash".to_string(), digest_record(&"a".repeat(64)));
    input.as_object_mut().unwrap().insert(
        "capability_grants".to_string(),
        Value::Array(vec![Value::Object(grant)]),
    );
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(
        blocking_reason_contains(
            &result.decision_record,
            "POL-CAPABILITY-GRANT",
            "undeclared_grant"
        ),
        "blocking: {:?}",
        result.decision_record.get("blocking")
    );
}

#[test]
fn t17_claim_target_profile_mismatch_blocks() {
    let policy = fixture("policy.development.json");
    let mut input = dev_input_with_tcb();
    if let Some(Value::Array(claims)) = input
        .get_mut("evidence_package")
        .and_then(|p| p.get_mut("claims"))
    {
        claims[0].as_object_mut().unwrap().insert(
            "target_profile".to_string(),
            Value::String("x86_64-linux".to_string()),
        );
    }
    refresh_input_package(&mut input);
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(blocking_has(
        &result.decision_record,
        "POL-TARGET-COMPATIBILITY"
    ));
}

#[test]
fn t18_translator_report_presented_as_evidence_blocks() {
    let policy = fixture("policy.development.json");
    let mut input = dev_input_with_tcb();
    let mut report = BTreeMap::new();
    report.insert(
        "record_kind".to_string(),
        Value::String("themis.translation_report.v1".to_string()),
    );
    report.insert(
        "report_id".to_string(),
        Value::String("tr-0001".to_string()),
    );
    input.as_object_mut().unwrap().insert(
        "presented_records".to_string(),
        Value::Array(vec![Value::Object(report)]),
    );
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(
        blocking_reason_contains(
            &result.decision_record,
            "POL-TRANSLATOR-NOT-EVIDENCE",
            "translator_report_presented_as_evidence"
        ),
        "blocking: {:?}",
        result.decision_record.get("blocking")
    );
}

#[test]
fn t19_missing_evidence_package_blocks_with_input_missing() {
    let policy = fixture("policy.development.json");
    let mut input = dev_input_with_tcb();
    input.as_object_mut().unwrap().remove("evidence_package");
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(
        blocking_reason_contains(
            &result.decision_record,
            "POL-INPUT-MISSING",
            "required_input_missing:evidence_package"
        ),
        "blocking: {:?}",
        result.decision_record.get("blocking")
    );
}

#[test]
fn t20_unevaluable_added_rule_blocks_with_rule_unevaluable() {
    let policy = fixture("policy.development.json");
    let input = dev_input_with_tcb();
    let mut with_rule = policy.clone();
    let mut added = BTreeMap::new();
    added.insert(
        "rule_id".to_string(),
        Value::String("POL-EXTRA-001".to_string()),
    );
    added.insert(
        "requirement".to_string(),
        Value::String("mutation_score".to_string()),
    );
    added.insert(
        "subject".to_string(),
        Value::String("mutation_evidence".to_string()),
    );
    added.insert("parameters".to_string(), Value::Object(BTreeMap::new()));
    added.insert(
        "rationale".to_string(),
        Value::String("Added mutation rule missing its thresholds; must fail closed".to_string()),
    );
    with_rule
        .get_mut("rules")
        .and_then(Value::as_array_mut)
        .unwrap()
        .push(Value::Object(added));
    refresh_policy(&mut with_rule);
    let result = evaluate_at(&with_rule, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(blocking_has(&result.decision_record, "POL-EXTRA-001"));
    assert!(blocking_has(
        &result.decision_record,
        "POL-RULE-UNEVALUABLE"
    ));
    assert_eq!(
        rule_outcome(&result.decision_record, "POL-EXTRA-001").as_deref(),
        Some("unknown")
    );
}

#[test]
fn t21_default_profile_is_rejected_with_profile_error() {
    let policy = fixture("policy.production.json");
    let input = dev_input_with_tcb();
    let mut with_default = policy.clone();
    with_default.as_object_mut().unwrap().insert(
        "assurance_profile".to_string(),
        Value::String("default".to_string()),
    );
    refresh_policy(&mut with_default);
    let result = evaluate_at(&with_default, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(blocking_has(&result.decision_record, "POL-E-PROFILE"));
    assert!(result
        .decision_record
        .get("rules_evaluated")
        .and_then(Value::as_array)
        .unwrap()
        .is_empty());
}

#[test]
fn t22_tcb_manifest_hash_mismatch_blocks() {
    let policy = fixture("policy.production.json");
    let base = dev_input_with_tcb();
    let mut input = production_input(&policy, &base);
    if let Some(Value::Object(reference)) = input
        .get_mut("evidence_package")
        .and_then(|p| p.get_mut("tcb_manifest_ref"))
    {
        reference.insert("manifest_hash".to_string(), digest_record(&"b".repeat(64)));
    }
    refresh_input_package(&mut input);
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(
        blocking_reason_contains(
            &result.decision_record,
            "POL-TCB-MANIFEST",
            "tcb_manifest_hash_mismatch"
        ),
        "blocking: {:?}",
        result.decision_record.get("blocking")
    );
}

#[test]
fn t23_production_self_reviewer_blocks() {
    let policy = fixture("policy.production.json");
    let base = dev_input_with_tcb();
    let mut input = production_input(&policy, &base);
    if let Some(Value::Object(reviewer)) = input.get_mut("independent_reviewer") {
        reviewer.insert(
            "reviewer_ref".to_string(),
            Value::String("author.dev.01".to_string()),
        );
    }
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(
        blocking_reason_contains(
            &result.decision_record,
            "POL-INDEPENDENT-REVIEWER",
            "reviewer_is_author"
        ),
        "blocking: {:?}",
        result.decision_record.get("blocking")
    );
}

#[test]
fn t24_staging_missing_verifier_obligation_blocks() {
    let policy = fixture("policy.staging.json");
    let base = dev_input_with_tcb();
    let mut input = staging_input(&policy, &base);
    if let Some(map) = input.as_object_mut() {
        map.insert("tcb_manifest".to_string(), staging_tcb());
    }
    // The proof record covering VR-CAP gets an unsupported verdict.
    if let Some(Value::Array(evidence)) = input
        .get_mut("evidence_package")
        .and_then(|p| p.get_mut("evidence"))
    {
        for record in evidence {
            if record.get("evidence_id").and_then(Value::as_str) == Some("evd_res_0001") {
                if let Some(proof) = record.get_mut("proof").and_then(Value::as_object_mut) {
                    proof.insert(
                        "verdict".to_string(),
                        Value::String("unsupported".to_string()),
                    );
                }
                if let Some(output) = record.get_mut("output").and_then(Value::as_object_mut) {
                    output.insert(
                        "verdict".to_string(),
                        Value::String("unsupported".to_string()),
                    );
                }
            }
        }
    }
    refresh_input_package(&mut input);
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(
        blocking_reason_contains(
            &result.decision_record,
            "POL-INDEPENDENT-VERIFIER",
            "verifier_verdict_not_accepted:VR-CAP"
        ),
        "blocking: {:?}",
        result.decision_record.get("blocking")
    );
}

#[test]
fn staging_baseline_input_allows() {
    let policy = fixture("policy.staging.json");
    let base = dev_input_with_tcb();
    let mut input = staging_input(&policy, &base);
    input
        .as_object_mut()
        .unwrap()
        .insert("tcb_manifest".to_string(), staging_tcb());
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(
        result.decision,
        "allow",
        "blocking: {:?}",
        result.decision_record.get("blocking")
    );
}

// ---------------------------------------------------------------------------
// Policy weakening and closed-world validation (N01-N15 probes)
// ---------------------------------------------------------------------------

#[test]
fn policy_weaken_provenance_and_freshness_rejected() {
    let mut production = fixture("policy.production.json");
    set_param(
        &mut production,
        "POL-PROVENANCE",
        "required_provenance_level",
        Value::String("L1".to_string()),
    );
    assert!(policy_codes(&production).contains(&"POL-E-WEAKEN".to_string()));

    let mut dev = fixture("policy.development.json");
    set_param(
        &mut dev,
        "POL-STALE-BLOCK",
        "freshness_states_allowed",
        Value::Array(vec![
            Value::String("fresh".to_string()),
            Value::String("stale".to_string()),
        ]),
    );
    assert!(policy_codes(&dev).contains(&"POL-E-WEAKEN".to_string()));
}

#[test]
fn policy_weaken_gap_failure_count_domain_ignore_rejected() {
    let mut production = fixture("policy.production.json");
    set_param(
        &mut production,
        "POL-PROVENANCE",
        "allow_declared_gap",
        Value::Bool(false),
    );
    assert!(policy_codes(&production).contains(&"POL-E-WEAKEN".to_string()));

    let mut dev = fixture("policy.development.json");
    set_param(
        &mut dev,
        "POL-TESTS-PASS",
        "failure_count_max",
        Value::Int(1),
    );
    assert!(policy_codes(&dev).contains(&"POL-E-WEAKEN".to_string()));

    let mut dev2 = fixture("policy.development.json");
    set_param(
        &mut dev2,
        "POL-MANDATORY-DOMAIN",
        "domains",
        Value::Array(vec![Value::String("struct".to_string())]),
    );
    assert!(policy_codes(&dev2).contains(&"POL-E-WEAKEN".to_string()));

    let mut dev3 = fixture("policy.development.json");
    set_param(
        &mut dev3,
        "POL-TRANSLATOR-NOT-EVIDENCE",
        "on_forbidden_present",
        Value::String("ignore".to_string()),
    );
    assert!(policy_codes(&dev3).contains(&"POL-E-WEAKEN".to_string()));
}

#[test]
fn policy_weaken_staging_mutation_thresholds_rejected() {
    let mut staging = fixture("policy.staging.json");
    set_param(
        &mut staging,
        "POL-MUTATION",
        "mutation_thresholds",
        Value::Object(BTreeMap::new()),
    );
    assert!(policy_codes(&staging).contains(&"POL-E-WEAKEN".to_string()));

    let mut staging2 = fixture("policy.staging.json");
    let thresholds = rule_mut(&mut staging2, "POL-MUTATION")
        .get_mut("mutation_thresholds")
        .and_then(Value::as_object_mut)
        .unwrap();
    let mut app = BTreeMap::new();
    let mut score = BTreeMap::new();
    score.insert("numerator".to_string(), Value::Int(9));
    score.insert("denominator".to_string(), Value::Int(10));
    app.insert("minimum_score".to_string(), Value::Object(score));
    app.insert(
        "threshold_reference".to_string(),
        Value::String("application-code-threshold".to_string()),
    );
    thresholds.insert("application_code".to_string(), Value::Object(app));
    refresh_policy(&mut staging2);
    assert!(policy_codes(&staging2).contains(&"POL-E-WEAKEN".to_string()));
}

#[test]
fn policy_default_rule_id_reused_or_added_without_rationale_rejected() {
    let mut dev = fixture("policy.development.json");
    {
        let rules = dev.get_mut("rules").and_then(Value::as_array_mut).unwrap();
        for rule in rules.iter_mut() {
            if rule.get("rule_id").and_then(Value::as_str) == Some("POL-REJECTED-BLOCKS") {
                let obj = rule.as_object_mut().unwrap();
                obj.insert(
                    "requirement".to_string(),
                    Value::String("freshness".to_string()),
                );
                let mut params = BTreeMap::new();
                params.insert(
                    "freshness_states_allowed".to_string(),
                    Value::Array(vec![Value::String("fresh".to_string())]),
                );
                params.insert("require_revision_binding".to_string(), Value::Bool(true));
                params.insert(
                    "require_package_hash_recompute".to_string(),
                    Value::Bool(true),
                );
                obj.insert("parameters".to_string(), Value::Object(params));
                obj.remove("min_status");
            }
        }
    }
    refresh_policy(&mut dev);
    assert!(policy_codes(&dev).contains(&"POL-E-RULE-ID".to_string()));

    let mut dev2 = fixture("policy.development.json");
    let mut added = BTreeMap::new();
    added.insert(
        "rule_id".to_string(),
        Value::String("POL-EXTRA-001".to_string()),
    );
    added.insert(
        "requirement".to_string(),
        Value::String("min_status".to_string()),
    );
    added.insert(
        "subject".to_string(),
        Value::String("mandatory_claims".to_string()),
    );
    added.insert(
        "min_status".to_string(),
        Value::String("checked_static".to_string()),
    );
    let mut params = BTreeMap::new();
    params.insert(
        "accepted_statuses".to_string(),
        Value::Array(vec![Value::String("checked_static".to_string())]),
    );
    added.insert("parameters".to_string(), Value::Object(params));
    dev2.get_mut("rules")
        .and_then(Value::as_array_mut)
        .unwrap()
        .push(Value::Object(added));
    refresh_policy(&mut dev2);
    assert!(policy_codes(&dev2).contains(&"POL-E-RULE-ID".to_string()));
}

#[test]
fn policy_level_name_and_unknown_fields_rejected() {
    let mut dev = fixture("policy.development.json");
    dev.as_object_mut().unwrap().insert(
        "rationale".to_string(),
        Value::String("Aligned with DO-178C DAL A and SIL 3.".to_string()),
    );
    refresh_policy(&mut dev);
    assert!(policy_codes(&dev).contains(&"POL-E-LEVEL-NAME".to_string()));

    let mut dev2 = fixture("policy.development.json");
    dev2.as_object_mut()
        .unwrap()
        .insert("waive_defaults".to_string(), Value::Bool(true));
    refresh_policy(&mut dev2);
    assert!(policy_codes(&dev2).contains(&"POL-E-FIELD".to_string()));

    let mut dev3 = fixture("policy.development.json");
    set_param(
        &mut dev3,
        "POL-STALE-BLOCK",
        "allow_stale",
        Value::Bool(true),
    );
    assert!(policy_codes(&dev3).contains(&"POL-E-FIELD".to_string()));
}

#[test]
fn policy_signature_policy_and_version_and_hash_errors() {
    let mut dev = fixture("policy.development.json");
    {
        let sp = dev
            .get_mut("signature_policy")
            .and_then(Value::as_object_mut)
            .unwrap();
        sp.insert(
            "decision_record".to_string(),
            sp.get("policy").cloned().unwrap(),
        );
    }
    refresh_policy(&mut dev);
    assert!(policy_codes(&dev).contains(&"POL-E-SIGNATURE".to_string()));

    let mut dev2 = fixture("policy.development.json");
    dev2.get_mut("signature_policy")
        .and_then(|sp| sp.get_mut("root"))
        .and_then(Value::as_object_mut)
        .unwrap()
        .insert("offline".to_string(), Value::Bool(false));
    refresh_policy(&mut dev2);
    assert!(policy_codes(&dev2).contains(&"POL-E-SIGNATURE".to_string()));

    let mut dev3 = fixture("policy.development.json");
    dev3.as_object_mut().unwrap().insert(
        "schema_version".to_string(),
        Value::String("2.0".to_string()),
    );
    refresh_policy(&mut dev3);
    assert!(policy_codes(&dev3).contains(&"POL-E-VERSION".to_string()));

    let mut dev4 = fixture("policy.development.json");
    dev4.as_object_mut().unwrap().insert(
        "policy_record_hash".to_string(),
        digest_record(&"c".repeat(64)),
    );
    assert!(policy_codes(&dev4).contains(&"POL-E-HASH".to_string()));
}

#[test]
fn policy_missing_mandatory_rule_and_unknown_requirement_rejected() {
    let mut staging = fixture("policy.staging.json");
    staging
        .get_mut("rules")
        .and_then(Value::as_array_mut)
        .unwrap()
        .retain(|rule| rule.get("rule_id").and_then(Value::as_str) != Some("POL-MUTATION"));
    refresh_policy(&mut staging);
    assert!(policy_codes(&staging).contains(&"POL-E-WEAKEN".to_string()));

    let mut dev = fixture("policy.development.json");
    {
        let rules = dev.get_mut("rules").and_then(Value::as_array_mut).unwrap();
        for rule in rules.iter_mut() {
            if rule.get("rule_id").and_then(Value::as_str) == Some("POL-TESTS-PASS") {
                rule.as_object_mut().unwrap().insert(
                    "requirement".to_string(),
                    Value::String("not_a_requirement".to_string()),
                );
            }
        }
    }
    refresh_policy(&mut dev);
    assert!(policy_codes(&dev).contains(&"POL-E-REQUIREMENT".to_string()));
}

#[test]
fn unknown_profile_and_target_profile_fail_closed() {
    let policy = fixture("policy.development.json");
    let mut input = dev_input_with_tcb();
    input.as_object_mut().unwrap().insert(
        "target_profile".to_string(),
        Value::String("unknown-target".to_string()),
    );
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(
        blocking_reason_contains(
            &result.decision_record,
            "POL-TARGET-COMPATIBILITY",
            "unrecognized_target_profile"
        ),
        "blocking: {:?}",
        result.decision_record.get("blocking")
    );

    // --profiles allowlist rejects an assurance profile it does not recognize.
    let ctx = FloorContext {
        recognized_assurance_profiles: Some(vec!["staging".to_string()]),
        recognized_target_profiles: Some(vec!["aarch64-macos".to_string()]),
    };
    let errors = validate_policy(&policy, &ctx);
    assert!(errors.iter().any(|e| e.code == "POL-E-PROFILE"));

    // Input profile differing from the policy profile is rejected.
    let mut dev_policy = fixture("policy.development.json");
    let mut wrong_input = dev_input_with_tcb();
    wrong_input.as_object_mut().unwrap().insert(
        "assurance_profile".to_string(),
        Value::String("staging".to_string()),
    );
    let result = evaluate_at(&dev_policy, &wrong_input, "2026-12-31T12:10:00Z");
    assert!(blocking_has(&result.decision_record, "POL-E-PROFILE"));
    let _ = &mut dev_policy;
}

#[test]
fn translator_producer_id_and_missing_input_fields_fail_closed() {
    let policy = fixture("policy.development.json");
    let mut input = dev_input_with_tcb();
    if let Some(Value::Array(claims)) = input
        .get_mut("evidence_package")
        .and_then(|p| p.get_mut("claims"))
    {
        claims[0].as_object_mut().unwrap().insert(
            "producer_id".to_string(),
            Value::String("producer.translator".to_string()),
        );
    }
    refresh_input_package(&mut input);
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(blocking_has(
        &result.decision_record,
        "POL-TRANSLATOR-NOT-EVIDENCE"
    ));

    // Missing required evaluation input member fails closed.
    let mut incomplete = dev_input_with_tcb();
    incomplete
        .as_object_mut()
        .unwrap()
        .remove("presented_records");
    let result = evaluate_at(&policy, &incomplete, "2026-12-31T12:10:00Z");
    assert_eq!(result.decision, "block");
    assert!(blocking_reason_contains(
        &result.decision_record,
        "POL-INPUT-MISSING",
        "required_input_missing:presented_records"
    ));
}

#[test]
fn validate_decision_record_rejects_tampering() {
    let policy = fixture("policy.development.json");
    let input = dev_input_with_tcb();
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    let record = result.decision_record;

    // Unknown field (N20).
    let mut with_extra = record.clone();
    with_extra
        .as_object_mut()
        .unwrap()
        .insert("extra".to_string(), Value::Int(1));
    let validation = validate_decision_record(&with_extra, &policy, &input);
    assert!(!validation.valid);

    // Decision signature digest mismatch (N18).
    let mut bad_sig = record.clone();
    if let Some(signatures) = bad_sig.get_mut("signatures").and_then(Value::as_array_mut) {
        if let Some(Value::Object(entry)) = signatures.first_mut() {
            entry.insert(
                "signed_input_digest".to_string(),
                digest_record(&"d".repeat(64)),
            );
        }
    }
    let validation = validate_decision_record(&bad_sig, &policy, &input);
    assert!(validation
        .errors
        .iter()
        .any(|e| e.contains("POL-UNSIGNED-BLOCK") && e.contains("digest_mismatch")));

    // Allow with a violated rule is invalid (N16); recompute the hash so the
    // failure is the decision-rule violation, not a hash mismatch.
    let mut allow_violated = record.clone();
    if let Some(rules) = allow_violated
        .get_mut("rules_evaluated")
        .and_then(Value::as_array_mut)
    {
        for entry in rules.iter_mut() {
            if entry.get("rule_id").and_then(Value::as_str) == Some("POL-STALE-BLOCK") {
                let obj = entry.as_object_mut().unwrap();
                obj.insert("outcome".to_string(), Value::String("violated".to_string()));
                obj.insert(
                    "reason".to_string(),
                    Value::String("evidence_not_fresh".to_string()),
                );
            }
        }
    }
    let new_hash = themis_policy::util::decision_record_hash(&allow_violated);
    if let Some(obj) = allow_violated.as_object_mut() {
        obj.insert("record_content_hash".to_string(), new_hash);
    }
    let validation = validate_decision_record(&allow_violated, &policy, &input);
    assert!(
        validation.errors.iter().any(|e| e.contains("POL-VR-17")),
        "errors: {:?}",
        validation.errors
    );
}

// ---------------------------------------------------------------------------
// Audit storage convention (section 10)
// ---------------------------------------------------------------------------

fn test_dir(name: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "policy-{}-{}-{}",
        name,
        std::process::id(),
        nanos
    ));
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::create_dir_all(&dir);
    dir
}

#[test]
fn audit_store_writes_dated_path_and_appends_index() {
    let policy = fixture("policy.development.json");
    let input = dev_input_with_tcb();
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    let root = test_dir("store-basic");
    let relative = write_decision_store(&root, &result.decision_record).unwrap();
    let decision_id = result
        .decision_record
        .get("decision_id")
        .and_then(Value::as_str)
        .unwrap();
    assert_eq!(
        relative,
        format!("decisions/2026-12-31/{}.json", decision_id)
    );
    assert!(root.join(&relative).exists());
    let index_text = fs::read_to_string(root.join("decisions/index.jsonl")).unwrap();
    let lines: Vec<&str> = index_text.lines().collect();
    assert_eq!(lines.len(), 1);
    let entry = parse_json_strict(lines[0].as_bytes()).unwrap();
    assert_eq!(
        entry.get("record_kind").and_then(Value::as_str),
        Some("themis.promotion_decision_index_entry.v1")
    );
    assert_eq!(
        entry.get("audit_path").and_then(Value::as_str),
        Some(relative.as_str())
    );
    assert_eq!(
        entry.get("record_content_hash"),
        result.decision_record.get("record_content_hash")
    );
    // Idempotent replay: identical bytes are accepted, index stays one line.
    let again = write_decision_store(&root, &result.decision_record).unwrap();
    assert_eq!(again, relative);
    let index_text = fs::read_to_string(root.join("decisions/index.jsonl")).unwrap();
    assert_eq!(index_text.lines().count(), 1);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn audit_store_conflicting_bytes_and_hash_refusal() {
    let policy = fixture("policy.development.json");
    let input = dev_input_with_tcb();
    let first = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    let root = test_dir("store-conflict");
    write_decision_store(&root, &first.decision_record).unwrap();

    // Same decision_id and date, different content (different timestamp):
    // write-once conflict.
    let mut options = options("2026-12-31T12:11:00Z");
    options.decision_id = Some(
        first
            .decision_record
            .get("decision_id")
            .and_then(Value::as_str)
            .unwrap()
            .to_string(),
    );
    let second = evaluate(&policy, &input, &options);
    let error = write_decision_store(&root, &second.decision_record).unwrap_err();
    assert_eq!(error.code, "POL-E-AUDIT-CONFLICT");

    // A tampered record whose hash does not recompute is refused.
    let mut tampered = first.decision_record.clone();
    if let Some(obj) = tampered.as_object_mut() {
        obj.insert("decision".to_string(), Value::String("block".to_string()));
    }
    let error = write_decision_store(&root, &tampered).unwrap_err();
    assert_eq!(error.code, "POL-VR-04");
    let _: Result<(), StoreError> = Ok(());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn audit_store_concurrent_identical_writers_replay_without_conflict() {
    let policy = fixture("policy.development.json");
    let input = dev_input_with_tcb();
    let result = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    let record = result.decision_record.clone();
    let root = test_dir("store-concurrent-identical");
    let barrier = Arc::new(Barrier::new(2));
    let mut handles = Vec::new();
    for _ in 0..2 {
        let root = root.clone();
        let record = record.clone();
        let barrier = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            barrier.wait();
            write_decision_store(&root, &record)
        }));
    }
    let mut paths = Vec::new();
    for handle in handles {
        let path = handle
            .join()
            .unwrap()
            .expect("identical writer must succeed");
        paths.push(path);
    }
    assert_eq!(paths[0], paths[1]);
    let stored = fs::read(root.join(&paths[0])).unwrap();
    assert_eq!(stored, canonical_json(&record));
    let entries = themis_policy::store::read_index(&root).unwrap();
    assert!(entries.iter().any(|entry| {
        entry.get("decision_id") == record.get("decision_id")
            && entry.get("record_content_hash") == record.get("record_content_hash")
    }));
    let again = write_decision_store(&root, &record).unwrap();
    assert_eq!(again, paths[0]);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn audit_store_concurrent_conflicting_writer_is_rejected() {
    let policy = fixture("policy.development.json");
    let input = dev_input_with_tcb();
    let first = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    let decision_id = first
        .decision_record
        .get("decision_id")
        .and_then(Value::as_str)
        .unwrap()
        .to_string();
    let mut options = options("2026-12-31T12:11:00Z");
    options.decision_id = Some(decision_id);
    let second = evaluate(&policy, &input, &options);
    let root = test_dir("store-concurrent-conflict");
    let barrier = Arc::new(Barrier::new(2));
    let first_record = first.decision_record.clone();
    let second_record = second.decision_record.clone();
    let root1 = root.clone();
    let barrier1 = Arc::clone(&barrier);
    let h1 = thread::spawn(move || {
        barrier1.wait();
        write_decision_store(&root1, &first_record)
    });
    let root2 = root.clone();
    let barrier2 = Arc::clone(&barrier);
    let h2 = thread::spawn(move || {
        barrier2.wait();
        write_decision_store(&root2, &second_record)
    });
    let results = [h1.join().unwrap(), h2.join().unwrap()];
    let ok_count = results.iter().filter(|r| r.is_ok()).count();
    assert_eq!(ok_count, 1);
    let conflict = results
        .iter()
        .find_map(|r| r.as_ref().err())
        .expect("one writer must conflict");
    assert_eq!(conflict.code, "POL-E-AUDIT-CONFLICT");
    let winning_record = if results[0].is_ok() {
        &first.decision_record
    } else {
        &second.decision_record
    };
    let relative = results.iter().find_map(|r| r.as_ref().ok()).unwrap();
    let stored = fs::read(root.join(relative)).unwrap();
    assert_eq!(stored, canonical_json(winning_record));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn audit_store_concurrent_cross_date_conflicting_writer_is_rejected() {
    let policy = fixture("policy.development.json");
    let input = dev_input_with_tcb();
    let first = evaluate_at(&policy, &input, "2026-12-31T12:10:00Z");
    let decision_id = first
        .decision_record
        .get("decision_id")
        .and_then(Value::as_str)
        .unwrap()
        .to_string();
    let mut options = options("2026-12-30T12:10:00Z");
    options.decision_id = Some(decision_id.clone());
    let second = evaluate(&policy, &input, &options);
    let first_record = first.decision_record.clone();
    let second_record = second.decision_record.clone();
    for round in 0..8 {
        let root = test_dir(&format!("store-concurrent-cross-date-{}", round));
        let barrier = Arc::new(Barrier::new(2));
        let root1 = root.clone();
        let barrier1 = Arc::clone(&barrier);
        let record1 = first_record.clone();
        let h1 = thread::spawn(move || {
            barrier1.wait();
            write_decision_store(&root1, &record1)
        });
        let root2 = root.clone();
        let barrier2 = Arc::clone(&barrier);
        let record2 = second_record.clone();
        let h2 = thread::spawn(move || {
            barrier2.wait();
            write_decision_store(&root2, &record2)
        });
        let results = [h1.join().unwrap(), h2.join().unwrap()];
        let ok_count = results.iter().filter(|r| r.is_ok()).count();
        assert_eq!(ok_count, 1, "round {}", round);
        let conflict = results
            .iter()
            .find_map(|r| r.as_ref().err())
            .expect("one writer must conflict");
        assert_eq!(conflict.code, "POL-E-AUDIT-CONFLICT");
        let relative = results.iter().find_map(|r| r.as_ref().ok()).unwrap();
        let index_text = fs::read_to_string(root.join("decisions/index.jsonl")).unwrap();
        let lines: Vec<&str> = index_text
            .lines()
            .filter(|l| !l.trim().is_empty())
            .collect();
        assert_eq!(lines.len(), 1, "round {}", round);
        let entry = parse_json_strict(lines[0].as_bytes()).unwrap();
        assert_eq!(
            entry.get("decision_id").and_then(Value::as_str),
            Some(decision_id.as_str())
        );
        assert_eq!(
            entry.get("audit_path").and_then(Value::as_str),
            Some(relative.as_str())
        );
        let entries = themis_policy::store::read_index(&root).unwrap();
        assert_eq!(entries.len(), 1);
        let _ = fs::remove_dir_all(&root);
    }
}

#[test]
fn audit_path_naming_rejects_bad_timestamp_or_decision_id() {
    let record = Value::Object(BTreeMap::new());
    assert_eq!(
        themis_policy::audit_path_for(&record).unwrap_err().code,
        "POL-VR-22"
    );
    let mut map = BTreeMap::new();
    map.insert(
        "timestamp".to_string(),
        Value::String("2026-12-31T12:10:00Z".to_string()),
    );
    map.insert(
        "decision_id".to_string(),
        Value::String("bad-id".to_string()),
    );
    assert_eq!(
        themis_policy::audit_path_for(&Value::Object(map))
            .unwrap_err()
            .code,
        "POL-VR-22"
    );
}

#[test]
fn signing_context_default_is_placeholder_structural() {
    let policy = fixture("policy.development.json");
    let input = dev_input_with_tcb();
    let options = EvaluationOptions {
        now: Some("2026-12-31T12:10:00Z".to_string()),
        signing: SigningContext {
            signed_by: "promotion-gate:test".to_string(),
            algorithm: "ed25519".to_string(),
        },
        ..EvaluationOptions::default()
    };
    let result = evaluate(&policy, &input, &options);
    assert_eq!(result.decision, "allow");
    let validation = validate_decision_record(&result.decision_record, &policy, &input);
    assert!(validation.valid, "errors: {:?}", validation.errors);
    assert_eq!(
        result
            .decision_record
            .get("signatures")
            .and_then(Value::as_array)
            .unwrap()[0]
            .get("signed_by")
            .and_then(Value::as_str),
        Some("promotion-gate:test")
    );
}

// Reference helpers kept used so the test file compiles without warnings.
#[allow(dead_code)]
fn unused_helpers(policy: &Value, input: &Value) {
    let _ = find_rule(policy, "POL-PROVENANCE");
    let _ = manifest_content_hash(input);
}

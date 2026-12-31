use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::process::Command;

use themis_assurance::{
    aggregate_mutation_reports, canonical_json, effective_statuses, find_cycle, graph_edges,
    package_hash_digest, parse_json_strict, topological_order, validate_mutation_payload,
    validate_package, verify_package, Value, VerificationReport,
};

const SEED: &str = include_str!("../../../../spec/evidence/example-evidence-package.json");

fn seed() -> Value {
    parse_json_strict(SEED.as_bytes()).unwrap()
}

fn find_rec<'a>(pkg: &'a Value, array: &str, id_key: &str, id: &str) -> &'a Value {
    pkg.get(array)
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .find(|item| item.get(id_key).and_then(Value::as_str) == Some(id))
        .unwrap()
}

fn find_mut<'a>(pkg: &'a mut Value, array: &str, id_key: &str, id: &str) -> &'a mut Value {
    pkg.get_mut(array)
        .unwrap()
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|item| item.get(id_key).and_then(Value::as_str) == Some(id))
        .unwrap()
}

fn sort_records(pkg: &mut Value, array: &str, id_key: &str) {
    let items = pkg.get_mut(array).unwrap().as_array_mut().unwrap();
    items.sort_by(|a, b| {
        a.get(id_key)
            .and_then(Value::as_str)
            .cmp(&b.get(id_key).and_then(Value::as_str))
    });
}

fn rehash(pkg: &mut Value) {
    let digest = package_hash_digest(pkg).unwrap();
    *pkg.get_mut("package_hash")
        .unwrap()
        .get_mut("digest")
        .unwrap() = Value::String(digest);
}

fn has_code(report: &VerificationReport, code: &str) -> bool {
    report.errors.iter().any(|e| e.code == code)
}

fn add_evidence_ref(pkg: &mut Value, claim_id: &str, evidence_id: &str) {
    let digest = find_rec(pkg, "evidence", "evidence_id", evidence_id)
        .get("output_digest")
        .unwrap()
        .clone();
    let claim = find_mut(pkg, "claims", "claim_id", claim_id);
    claim
        .get_mut("evidence_ids")
        .unwrap()
        .as_array_mut()
        .unwrap()
        .push(Value::String(evidence_id.to_string()));
    let mut ref_obj = BTreeMap::new();
    ref_obj.insert(
        "evidence_id".to_string(),
        Value::String(evidence_id.to_string()),
    );
    ref_obj.insert("output_digest".to_string(), digest);
    claim
        .get_mut("evidence_refs")
        .unwrap()
        .as_array_mut()
        .unwrap()
        .push(Value::Object(ref_obj));
}

fn seed_path() -> String {
    format!(
        "{}/../../../spec/evidence/example-evidence-package.json",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn temp_file(name: &str, bytes: &[u8]) -> String {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "themis-assurance-{}-{}.json",
        std::process::id(),
        name
    ));
    fs::write(&path, bytes).unwrap();
    path.to_string_lossy().to_string()
}

fn error_codes_from_stdout(stdout: &[u8]) -> Vec<String> {
    let value = parse_json_strict(stdout).unwrap();
    value
        .get("errors")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .filter_map(|e| e.get("code").and_then(Value::as_str).map(String::from))
        .collect()
}

#[test]
fn seed_package_valid_and_expected_effective_statuses() {
    let pkg = seed();
    let report = verify_package(&pkg, None, None);
    assert!(report.valid, "seed package errors: {:?}", report.errors);
    assert_eq!(
        report.package_hash.as_deref(),
        Some("5afed8dbc5a91d821c11aafc44a222450bbdfc2f40651ac24994b835d014b07c")
    );
    let got: BTreeMap<String, String> = report
        .claims_status
        .iter()
        .map(|e| (e.claim_id.clone(), e.effective_status.clone()))
        .collect();
    let expected = [
        ("clm_own_0001", "proven_static"),
        ("clm_type_0002", "checked_static"),
        ("clm_runtime_0003", "checked_runtime"),
        ("clm_test_0004", "tested"),
        ("clm_mut_0005", "tested"),
        ("clm_cap_0006", "assumed"),
        ("clm_conc_0007", "unknown"),
        ("clm_life_0008", "rejected"),
        ("clm_mem_0009", "not_applicable"),
    ];
    for (id, status) in expected {
        assert_eq!(
            got.get(id).map(String::as_str),
            Some(status),
            "claim {}",
            id
        );
    }
    let statuses: BTreeSet<String> = pkg
        .get("claims")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .filter_map(|c| c.get("status").and_then(Value::as_str).map(String::from))
        .collect();
    assert_eq!(statuses.len(), 8);
}

#[test]
fn package_hash_deterministic_and_stable() {
    let pkg = seed();
    let recorded = find_rec(&pkg, "evidence", "evidence_id", "evd_oper_0011")
        .get("evidence_id")
        .unwrap();
    assert_eq!(recorded.as_str(), Some("evd_oper_0011"));
    let d1 = package_hash_digest(&pkg).unwrap();
    let d2 = package_hash_digest(&pkg).unwrap();
    assert_eq!(d1, d2);
    assert_eq!(
        d1,
        "5afed8dbc5a91d821c11aafc44a222450bbdfc2f40651ac24994b835d014b07c"
    );

    let mut variant = seed();
    {
        let log = find_mut(&mut variant, "evidence", "evidence_id", "evd_oper_0011")
            .get_mut("operational")
            .unwrap()
            .get_mut("operational_log")
            .unwrap()
            .as_array_mut()
            .unwrap();
        for entry in log {
            *entry.get_mut("timestamp").unwrap() =
                Value::String("2027-01-01T00:00:00.000Z".to_string());
            let duration = entry.get("duration_ms").and_then(Value::as_i64).unwrap();
            *entry.get_mut("duration_ms").unwrap() = Value::Int(duration + 500);
        }
    }
    *variant.get_mut("created_at").unwrap() = Value::String("2027-01-01T00:00:00Z".to_string());
    *variant.get_mut("supersedes").unwrap() = Value::String("pkg_evd_0000".to_string());
    {
        let prov = variant
            .get_mut("provenance")
            .unwrap()
            .as_object_mut()
            .unwrap();
        prov.insert(
            "signature".to_string(),
            Value::String("sig:base64:OTHER".to_string()),
        );
        prov.insert(
            "signed_at".to_string(),
            Value::String("2027-01-01T00:00:00Z".to_string()),
        );
    }
    assert_eq!(package_hash_digest(&variant).unwrap(), d1);

    let mut semantic = seed();
    let prop = find_rec(&semantic, "claims", "claim_id", "clm_type_0002")
        .get("proposition")
        .and_then(Value::as_str)
        .unwrap()
        .to_string();
    *find_mut(&mut semantic, "claims", "claim_id", "clm_type_0002")
        .get_mut("proposition")
        .unwrap() = Value::String(format!("{} (changed)", prop));
    assert_ne!(package_hash_digest(&semantic).unwrap(), d1);
}

#[test]
fn package_hash_mismatch_is_evp_vr_11() {
    let mut pkg = seed();
    *pkg.get_mut("package_hash")
        .unwrap()
        .get_mut("digest")
        .unwrap() = Value::String("0".repeat(64));
    let report = validate_package(&pkg);
    assert!(!report.valid);
    assert!(has_code(&report, "EVP-VR-11"));
}

#[test]
fn invalid_claim_and_evidence_dependency_cycles() {
    let mut pkg = seed();
    find_mut(&mut pkg, "claims", "claim_id", "clm_test_0004")
        .get_mut("derived_from")
        .unwrap()
        .as_array_mut()
        .unwrap()
        .push(Value::Object(BTreeMap::from([
            ("kind".to_string(), Value::String("claim".to_string())),
            ("id".to_string(), Value::String("clm_mut_0005".to_string())),
        ])));
    let report = validate_package(&pkg);
    assert!(!report.valid);
    let cycle_error = report
        .errors
        .iter()
        .find(|e| e.code == "ASR-E-DEP-CYCLE")
        .expect("cycle error");
    assert!(cycle_error.message.contains("clm_test_0004"));
    assert!(cycle_error.message.contains("clm_mut_0005"));
    assert!(cycle_error.message.contains("->"));
    let cycle = find_cycle(&pkg).unwrap();
    assert!(cycle.first() == cycle.last());

    let mut evidence_cycle = seed();
    find_mut(
        &mut evidence_cycle,
        "evidence",
        "evidence_id",
        "evd_test_0004",
    )
    .get_mut("dependencies")
    .unwrap()
    .as_array_mut()
    .unwrap()
    .push(Value::Object(BTreeMap::from([
        ("kind".to_string(), Value::String("evidence".to_string())),
        ("id".to_string(), Value::String("evd_test_0005".to_string())),
    ])));
    find_mut(
        &mut evidence_cycle,
        "evidence",
        "evidence_id",
        "evd_test_0005",
    )
    .get_mut("dependencies")
    .unwrap()
    .as_array_mut()
    .unwrap()
    .push(Value::Object(BTreeMap::from([
        ("kind".to_string(), Value::String("evidence".to_string())),
        ("id".to_string(), Value::String("evd_test_0004".to_string())),
    ])));
    let report = validate_package(&evidence_cycle);
    assert!(has_code(&report, "ASR-E-DEP-CYCLE"));
}

#[test]
fn transitive_invalidation_marks_dependents_unknown() {
    let mut pkg = seed();
    *find_mut(&mut pkg, "evidence", "evidence_id", "evd_test_0004")
        .get_mut("status")
        .unwrap() = Value::String("invalidated".to_string());
    let statuses = effective_statuses(&pkg);
    for cid in ["clm_test_0004", "clm_mut_0005"] {
        let eff = statuses.get(cid).unwrap();
        assert_eq!(eff.effective, "unknown", "claim {}", cid);
        assert_eq!(
            eff.reason_code.as_deref(),
            Some("dependency_not_established"),
            "claim {}",
            cid
        );
        assert!(!eff.reason_chain.is_empty(), "claim {}", cid);
    }
}

#[test]
fn dependent_of_rejected_claim_fails_closed() {
    let mut pkg = seed();
    find_mut(&mut pkg, "claims", "claim_id", "clm_own_0001")
        .get_mut("derived_from")
        .unwrap()
        .as_array_mut()
        .unwrap()
        .push(Value::Object(BTreeMap::from([
            ("kind".to_string(), Value::String("claim".to_string())),
            ("id".to_string(), Value::String("clm_life_0008".to_string())),
        ])));
    let statuses = effective_statuses(&pkg);
    let eff = statuses.get("clm_own_0001").unwrap();
    assert_eq!(eff.declared, "proven_static");
    assert_eq!(eff.effective, "unknown");
    assert_eq!(
        eff.reason_code.as_deref(),
        Some("dependency_not_established")
    );
    assert!(!eff.reason_chain.is_empty());
}

#[test]
fn pending_assumption_fails_closed_with_chain() {
    let mut pkg = seed();
    *find_mut(&mut pkg, "assumptions", "assumption_id", "asm_os_cap_01")
        .get_mut("acceptance_state")
        .unwrap() = Value::String("pending".to_string());
    let statuses = effective_statuses(&pkg);
    let cap = statuses.get("clm_cap_0006").unwrap();
    assert_eq!(cap.effective, "unknown");
    assert_eq!(cap.reason_code.as_deref(), Some("unaccepted_assumption"));
    let conc = statuses.get("clm_conc_0007").unwrap();
    assert_eq!(conc.effective, "unknown");
    assert_eq!(
        conc.reason_code.as_deref(),
        Some("dependency_not_established")
    );
    assert!(!conc.reason_chain.is_empty());
}

#[test]
fn stale_source_revision_rejected() {
    let pkg = seed();
    let report = verify_package(&pkg, Some("rev-other"), None);
    assert!(!report.valid);
    assert!(has_code(&report, "ASR-E-STALE"));
    assert!(report.stale.contains(&"clm_own_0001".to_string()));
    assert!(report.stale.contains(&"evd_proof_0001".to_string()));
    assert!(report
        .errors
        .iter()
        .any(|e| e.code == "ASR-E-STALE" && e.message.contains("clm_own_0001")));
}

#[test]
fn tir_hash_mismatch_rejected() {
    let pkg = seed();
    let report = verify_package(&pkg, None, Some(&"0".repeat(64)));
    assert!(!report.valid);
    assert!(has_code(&report, "ASR-E-TIR-HASH-MISMATCH"));
    assert!(report.stale.contains(&"clm_own_0001".to_string()));
    assert!(report.stale.contains(&"pkg_evd_0001".to_string()));
}

#[test]
fn in_package_revision_mismatch() {
    let mut pkg = seed();
    *find_mut(&mut pkg, "claims", "claim_id", "clm_type_0002")
        .get_mut("source_revision")
        .unwrap() = Value::String("rev-other".to_string());
    rehash(&mut pkg);
    let report = validate_package(&pkg);
    assert!(!report.valid);
    assert!(has_code(&report, "EVP-VR-10"));
    assert!(report
        .errors
        .iter()
        .any(|e| e.code == "EVP-VR-10" && e.record_id.as_deref() == Some("clm_type_0002")));
}

#[test]
fn not_applicable_rule_basis_checks() {
    let mut missing_rule = seed();
    {
        let claim = find_mut(&mut missing_rule, "claims", "claim_id", "clm_mem_0009");
        *claim.get_mut("rule_id").unwrap() = Value::Null;
    }
    let report = validate_package(&missing_rule);
    assert!(!report.valid);
    assert!(has_code(&report, "EVP-VR-05") || has_code(&report, "EVP-VR-15"));

    let mut unresolvable = seed();
    {
        let claim = find_mut(&mut unresolvable, "claims", "claim_id", "clm_mem_0009");
        *claim.get_mut("rule_id").unwrap() = Value::String("NA-mem-999".to_string());
        *claim
            .get_mut("status_basis")
            .unwrap()
            .get_mut("rule_id")
            .unwrap() = Value::String("NA-mem-999".to_string());
    }
    rehash(&mut unresolvable);
    let report = validate_package(&unresolvable);
    assert!(report.valid, "errors: {:?}", report.errors);
    let statuses = effective_statuses(&unresolvable);
    let eff = statuses.get("clm_mem_0009").unwrap();
    assert_eq!(eff.effective, "unknown");
    assert_eq!(
        eff.reason_code.as_deref(),
        Some("unresolved_applicability_rule")
    );

    let mut wrong_basis = seed();
    *find_mut(&mut wrong_basis, "claims", "claim_id", "clm_mem_0009")
        .get_mut("status_basis")
        .unwrap()
        .get_mut("basis_kind")
        .unwrap() = Value::String("proof".to_string());
    let report = validate_package(&wrong_basis);
    assert!(has_code(&report, "EVP-VR-04"));
}

#[test]
fn eight_statuses_and_invalid_status_rejected() {
    let mut pkg = seed();
    let mut seen = BTreeSet::new();
    for claim in pkg.get("claims").and_then(Value::as_array).unwrap() {
        seen.insert(
            claim
                .get("status")
                .and_then(Value::as_str)
                .unwrap()
                .to_string(),
        );
    }
    for status in [
        "proven_static",
        "checked_static",
        "checked_runtime",
        "tested",
        "assumed",
        "unknown",
        "rejected",
        "not_applicable",
    ] {
        assert!(seen.contains(status), "missing status {}", status);
    }
    *find_mut(&mut pkg, "claims", "claim_id", "clm_type_0002")
        .get_mut("status")
        .unwrap() = Value::String("verified".to_string());
    let report = validate_package(&pkg);
    assert!(!report.valid);
    assert!(has_code(&report, "EVP-VR-03"));

    let mut health = seed();
    *find_mut(&mut health, "evidence", "evidence_id", "evd_test_0004")
        .get_mut("status")
        .unwrap() = Value::String("tested".to_string());
    let report = validate_package(&health);
    assert!(has_code(&report, "EVP-VR-03"));
}

#[test]
fn no_collapse_tv_differential_and_runtime() {
    let mut tv = seed();
    add_evidence_ref(&mut tv, "clm_own_0001", "evd_trans_0010");
    rehash(&mut tv);
    let report = validate_package(&tv);
    assert!(has_code(&report, "EVP-VR-14"));

    let mut diff = seed();
    {
        let mut clone = find_rec(&diff, "evidence", "evidence_id", "evd_test_0005").clone();
        let obj = clone.as_object_mut().unwrap();
        obj.insert(
            "evidence_id".to_string(),
            Value::String("evd_diff_0013".to_string()),
        );
        obj.insert(
            "evidence_type".to_string(),
            Value::String("differential_execution_report".to_string()),
        );
        diff.get_mut("evidence")
            .unwrap()
            .as_array_mut()
            .unwrap()
            .push(clone);
        sort_records(&mut diff, "evidence", "evidence_id");
    }
    add_evidence_ref(&mut diff, "clm_own_0001", "evd_diff_0013");
    rehash(&mut diff);
    let report = validate_package(&diff);
    assert!(has_code(&report, "EVP-VR-14"));

    let mut runtime = seed();
    add_evidence_ref(&mut runtime, "clm_own_0001", "evd_rc_0003");
    rehash(&mut runtime);
    let report = validate_package(&runtime);
    assert!(has_code(&report, "EVP-VR-14"));
}

#[test]
fn mutation_d15_rules_and_report() {
    let pkg = seed();
    let mutation_payload = find_rec(&pkg, "evidence", "evidence_id", "evd_mut_0005")
        .get("mutation")
        .unwrap()
        .clone();
    assert!(validate_mutation_payload(&mutation_payload, Some("evd_mut_0005"), None).is_empty());

    let mut count_tamper = seed();
    let mut_obj = find_mut(&mut count_tamper, "evidence", "evidence_id", "evd_mut_0005");
    *mut_obj
        .get_mut("mutation")
        .unwrap()
        .get_mut("mutants_killed")
        .unwrap() = Value::Int(16);
    let report = validate_package(&count_tamper);
    assert!(has_code(&report, "EVP-VR-13"));

    let mut score_tamper = seed();
    *find_mut(&mut score_tamper, "evidence", "evidence_id", "evd_mut_0005")
        .get_mut("mutation")
        .unwrap()
        .get_mut("mutation_score")
        .unwrap()
        .get_mut("numerator")
        .unwrap() = Value::Int(16);
    let report = validate_package(&score_tamper);
    assert!(has_code(&report, "EVP-VR-13"));

    let mut operator_tamper = seed();
    {
        let op = &mut find_mut(
            &mut operator_tamper,
            "evidence",
            "evidence_id",
            "evd_mut_0005",
        )
        .get_mut("mutation")
        .unwrap()
        .get_mut("mutation_operator_set")
        .unwrap()
        .get_mut("operators")
        .unwrap()
        .as_array_mut()
        .unwrap()[0];
        *op.get_mut("default").unwrap() = Value::Bool(false);
        *op.get_mut("rationale").unwrap() = Value::Null;
    }
    let report = validate_package(&operator_tamper);
    assert!(has_code(&report, "EVP-VR-13"));

    let mut mutation_proof = seed();
    add_evidence_ref(&mut mutation_proof, "clm_own_0001", "evd_mut_0005");
    rehash(&mut mutation_proof);
    let report = validate_package(&mutation_proof);
    assert!(has_code(&report, "EVP-VR-13") || has_code(&report, "EVP-VR-14"));

    let aggregate =
        aggregate_mutation_reports(&[("evd_mut_0005".to_string(), mutation_payload.clone())]);
    let score = aggregate.get("score").unwrap();
    assert_eq!(score.get("numerator").and_then(Value::as_i64), Some(17));
    assert_eq!(score.get("denominator").and_then(Value::as_i64), Some(19));
    assert!(score
        .get("decimal")
        .and_then(Value::as_str)
        .unwrap()
        .starts_with("0.8947"));
    assert_eq!(
        aggregate
            .get("total")
            .unwrap()
            .get("generated")
            .and_then(Value::as_i64),
        Some(20)
    );
}

#[test]
fn mutation_payload_scope_targets_rejects_application_code() {
    let pkg = seed();
    let payload = find_rec(&pkg, "evidence", "evidence_id", "evd_mut_0005")
        .get("mutation")
        .unwrap()
        .clone();
    assert!(validate_mutation_payload(&payload, Some("evd_mut_0005"), None).is_empty());
    let mut bad = payload.clone();
    *bad.get_mut("scope_targets").unwrap() =
        Value::Array(vec![Value::String("application_code".to_string())]);
    let errors = validate_mutation_payload(&bad, Some("evd_mut_0005"), None);
    assert!(errors.iter().any(|e| {
        e.code == "EVP-VR-13"
            && e.message.contains("scope_targets")
            && e.message.contains("application_code")
    }));
}

#[test]
fn duplicate_and_unsorted_claim_ids() {
    let mut duplicate = seed();
    let clone = find_rec(&duplicate, "claims", "claim_id", "clm_type_0002").clone();
    duplicate
        .get_mut("claims")
        .unwrap()
        .as_array_mut()
        .unwrap()
        .push(clone);
    let report = validate_package(&duplicate);
    assert!(has_code(&report, "EVP-VR-09"));

    let mut unsorted = seed();
    {
        let claims = unsorted.get_mut("claims").unwrap().as_array_mut().unwrap();
        claims.swap(0, 1);
    }
    let report = validate_package(&unsorted);
    assert!(has_code(&report, "EVP-VR-09"));
}

#[test]
fn closed_world_unknown_fields() {
    let cases: [(&str, &str, &str, &str); 4] = [
        ("package", "package", "unexpected_member", ""),
        ("claim", "claims", "claim_id", "clm_type_0002"),
        ("evidence", "evidence", "evidence_id", "evd_test_0004"),
        (
            "assumption",
            "assumptions",
            "assumption_id",
            "asm_os_cap_01",
        ),
    ];
    for (label, array, id_key, id) in cases {
        let mut pkg = seed();
        if array == "package" {
            pkg.as_object_mut()
                .unwrap()
                .insert(id_key.to_string(), Value::Bool(true));
        } else {
            find_mut(&mut pkg, array, id_key, id)
                .as_object_mut()
                .unwrap()
                .insert("unexpected_member".to_string(), Value::Bool(true));
        }
        let report = validate_package(&pkg);
        assert!(has_code(&report, "EVP-VR-01"), "case {}", label);
    }
}

#[test]
fn evidence_payload_schema_negatives_and_digest_shapes() {
    let payload_cases = [
        ("proof", "evd_proof_0001"),
        ("test", "evd_test_0004"),
        ("runtime_check", "evd_rc_0003"),
        ("mutation", "evd_mut_0005"),
        ("tcb", "evd_tcb_0012"),
        ("transformation", "evd_trans_0010"),
        ("operational", "evd_oper_0011"),
    ];
    for (payload_key, eid) in payload_cases {
        let mut pkg = seed();
        find_mut(&mut pkg, "evidence", "evidence_id", eid)
            .as_object_mut()
            .unwrap()
            .remove(payload_key);
        let report = validate_package(&pkg);
        assert!(
            has_code(&report, "EVP-VR-01"),
            "missing payload {}",
            payload_key
        );
    }

    let mut wrong_type = seed();
    *find_mut(&mut wrong_type, "evidence", "evidence_id", "evd_proof_0001")
        .get_mut("evidence_type")
        .unwrap() = Value::String("translation_validation_result".to_string());
    let report = validate_package(&wrong_type);
    assert!(has_code(&report, "EVP-VR-01"));

    let mut bare_digest = seed();
    *bare_digest.get_mut("tir_hash").unwrap() = Value::String("0".repeat(64));
    let report = validate_package(&bare_digest);
    assert!(has_code(&report, "EVP-VR-19"));

    let mut bad_hex = seed();
    *bad_hex
        .get_mut("package_hash")
        .unwrap()
        .get_mut("digest")
        .unwrap() = Value::String("z".repeat(64));
    let report = validate_package(&bad_hex);
    assert!(has_code(&report, "EVP-VR-19"));
}

#[test]
fn referential_integrity_and_digest_binding() {
    let mut dangling_evidence = seed();
    {
        let digest = find_rec(
            &dangling_evidence,
            "evidence",
            "evidence_id",
            "evd_static_0002",
        )
        .get("output_digest")
        .unwrap()
        .clone();
        let claim = find_mut(
            &mut dangling_evidence,
            "claims",
            "claim_id",
            "clm_type_0002",
        );
        claim
            .get_mut("evidence_ids")
            .unwrap()
            .as_array_mut()
            .unwrap()
            .push(Value::String("evd_missing".to_string()));
        let mut ref_obj = BTreeMap::new();
        ref_obj.insert(
            "evidence_id".to_string(),
            Value::String("evd_missing".to_string()),
        );
        ref_obj.insert("output_digest".to_string(), digest);
        claim
            .get_mut("evidence_refs")
            .unwrap()
            .as_array_mut()
            .unwrap()
            .push(Value::Object(ref_obj));
    }
    assert!(has_code(&validate_package(&dangling_evidence), "EVP-VR-06"));

    let mut dangling_assumption = seed();
    find_mut(
        &mut dangling_assumption,
        "claims",
        "claim_id",
        "clm_cap_0006",
    )
    .get_mut("assumption_ids")
    .unwrap()
    .as_array_mut()
    .unwrap()
    .push(Value::String("asm_missing".to_string()));
    assert!(has_code(
        &validate_package(&dangling_assumption),
        "EVP-VR-06"
    ));

    let mut dangling_runtime = seed();
    {
        let claim = find_mut(
            &mut dangling_runtime,
            "claims",
            "claim_id",
            "clm_runtime_0003",
        );
        claim
            .get_mut("runtime_check_ids")
            .unwrap()
            .as_array_mut()
            .unwrap()
            .push(Value::String("rc_missing".to_string()));
        claim
            .get_mut("status_basis")
            .unwrap()
            .get_mut("runtime_check_ids")
            .unwrap()
            .as_array_mut()
            .unwrap()
            .push(Value::String("rc_missing".to_string()));
    }
    assert!(has_code(&validate_package(&dangling_runtime), "EVP-VR-06"));

    let mut dangling_test = seed();
    {
        let claim = find_mut(&mut dangling_test, "claims", "claim_id", "clm_test_0004");
        claim
            .get_mut("test_run_ids")
            .unwrap()
            .as_array_mut()
            .unwrap()
            .push(Value::String("evd_missing".to_string()));
        claim
            .get_mut("status_basis")
            .unwrap()
            .get_mut("test_run_ids")
            .unwrap()
            .as_array_mut()
            .unwrap()
            .push(Value::String("evd_missing".to_string()));
    }
    let report = validate_package(&dangling_test);
    assert!(report
        .errors
        .iter()
        .any(|e| e.code == "EVP-VR-06" && e.message.contains("test_run_id")));

    let mut dangling_derived = seed();
    find_mut(&mut dangling_derived, "claims", "claim_id", "clm_type_0002")
        .get_mut("derived_from")
        .unwrap()
        .as_array_mut()
        .unwrap()
        .push(Value::Object(BTreeMap::from([
            ("kind".to_string(), Value::String("claim".to_string())),
            ("id".to_string(), Value::String("clm_missing".to_string())),
        ])));
    assert!(has_code(&validate_package(&dangling_derived), "EVP-VR-06"));

    let mut dangling_dep = seed();
    find_mut(
        &mut dangling_dep,
        "evidence",
        "evidence_id",
        "evd_test_0004",
    )
    .get_mut("dependencies")
    .unwrap()
    .as_array_mut()
    .unwrap()
    .push(Value::Object(BTreeMap::from([
        ("kind".to_string(), Value::String("evidence".to_string())),
        ("id".to_string(), Value::String("evd_missing".to_string())),
    ])));
    assert!(has_code(&validate_package(&dangling_dep), "EVP-VR-06"));

    let mut digest_mismatch = seed();
    *find_mut(&mut digest_mismatch, "claims", "claim_id", "clm_type_0002")
        .get_mut("evidence_refs")
        .unwrap()
        .as_array_mut()
        .unwrap()[0]
        .get_mut("output_digest")
        .unwrap()
        .get_mut("digest")
        .unwrap() = Value::String("0".repeat(64));
    assert!(has_code(&validate_package(&digest_mismatch), "EVP-VR-07"));

    let mut substituted_output = seed();
    *find_mut(
        &mut substituted_output,
        "evidence",
        "evidence_id",
        "evd_test_0004",
    )
    .get_mut("output")
    .unwrap()
    .get_mut("cases_executed")
    .unwrap() = Value::Int(10001);
    assert!(has_code(
        &validate_package(&substituted_output),
        "EVP-VR-07"
    ));
}

#[test]
fn status_basis_reference_agreement() {
    let mut pkg = seed();
    *find_mut(&mut pkg, "claims", "claim_id", "clm_test_0004")
        .get_mut("status_basis")
        .unwrap()
        .get_mut("test_run_ids")
        .unwrap()
        .as_array_mut()
        .unwrap() = vec![Value::String("evd_test_0005".to_string())];
    let report = validate_package(&pkg);
    assert!(!report.valid);
    assert!(has_code(&report, "EVP-VR-06"));
}

#[test]
fn tcb_binding_mismatch() {
    let mut pkg = seed();
    *find_mut(&mut pkg, "evidence", "evidence_id", "evd_tcb_0012")
        .get_mut("tcb")
        .unwrap()
        .get_mut("manifest_hash")
        .unwrap()
        .get_mut("digest")
        .unwrap() = Value::String("0".repeat(64));
    rehash(&mut pkg);
    let report = validate_package(&pkg);
    assert!(!report.valid);
    assert!(has_code(&report, "EVP-VR-18"));
}

#[test]
fn assumption_record_rules() {
    let mut no_trigger = seed();
    *find_mut(
        &mut no_trigger,
        "assumptions",
        "assumption_id",
        "asm_llvm_pin_01",
    )
    .get_mut("expiry")
    .unwrap() = Value::Null;
    let report = validate_package(&no_trigger);
    assert!(!report.valid);
    assert!(has_code(&report, "EVP-VR-17"));

    let mut missing_prov = seed();
    find_mut(
        &mut missing_prov,
        "assumptions",
        "assumption_id",
        "asm_llvm_pin_01",
    )
    .as_object_mut()
    .unwrap()
    .remove("provenance");
    let report = validate_package(&missing_prov);
    assert!(has_code(&report, "EVP-VR-01") || has_code(&report, "EVP-VR-17"));
}

#[test]
fn version_members_must_match() {
    let mut pkg = seed();
    *pkg.get_mut("schema_version").unwrap() = Value::String("2.0".to_string());
    let report = validate_package(&pkg);
    assert!(!report.valid);
    assert!(has_code(&report, "EVP-VR-02"));

    let mut assumption_version = seed();
    *find_mut(
        &mut assumption_version,
        "assumptions",
        "assumption_id",
        "asm_os_cap_01",
    )
    .get_mut("canonicalization_version")
    .unwrap() = Value::String("other".to_string());
    let report = validate_package(&assumption_version);
    assert!(has_code(&report, "EVP-VR-02"));
}

#[test]
fn conditional_references() {
    let mut tested = seed();
    *find_mut(&mut tested, "claims", "claim_id", "clm_test_0004")
        .get_mut("test_run_ids")
        .unwrap() = Value::Array(Vec::new());
    assert!(has_code(&validate_package(&tested), "EVP-VR-05"));

    let mut rejected = seed();
    *find_mut(&mut rejected, "claims", "claim_id", "clm_life_0008")
        .get_mut("failed_obligation_ids")
        .unwrap() = Value::Array(Vec::new());
    assert!(has_code(&validate_package(&rejected), "EVP-VR-05"));

    let mut runtime = seed();
    *find_mut(&mut runtime, "claims", "claim_id", "clm_runtime_0003")
        .get_mut("runtime_check_ids")
        .unwrap() = Value::Array(Vec::new());
    assert!(has_code(&validate_package(&runtime), "EVP-VR-05"));
}

#[test]
fn rejected_dominance_and_required_status_propagation() {
    let mut dominated = seed();
    *find_mut(&mut dominated, "evidence", "evidence_id", "evd_static_0008")
        .get_mut("status")
        .unwrap() = Value::String("invalidated".to_string());
    let statuses = effective_statuses(&dominated);
    assert_eq!(statuses.get("clm_life_0008").unwrap().effective, "rejected");

    let mut below_required = seed();
    *find_mut(&mut below_required, "claims", "claim_id", "clm_test_0004")
        .get_mut("required_status")
        .unwrap() = Value::String("proven_static".to_string());
    let statuses = effective_statuses(&below_required);
    let mut_eff = statuses.get("clm_mut_0005").unwrap();
    assert_eq!(mut_eff.effective, "unknown");
    assert_eq!(
        mut_eff.reason_code.as_deref(),
        Some("dependency_not_established")
    );

    let mut stronger_dependent = seed();
    find_mut(
        &mut stronger_dependent,
        "claims",
        "claim_id",
        "clm_own_0001",
    )
    .get_mut("derived_from")
    .unwrap()
    .as_array_mut()
    .unwrap()
    .push(Value::Object(BTreeMap::from([
        ("kind".to_string(), Value::String("claim".to_string())),
        ("id".to_string(), Value::String("clm_type_0002".to_string())),
    ])));
    let statuses = effective_statuses(&stronger_dependent);
    let eff = statuses.get("clm_own_0001").unwrap();
    assert_eq!(eff.effective, "unknown");
    assert_eq!(
        eff.reason_code.as_deref(),
        Some("dependency_not_established")
    );
}

#[test]
fn graph_topological_order_and_edges() {
    let pkg = seed();
    let edges = graph_edges(&pkg);
    assert!(edges
        .get("clm_mut_0005")
        .unwrap()
        .contains(&"clm_test_0004".to_string()));
    assert!(edges
        .get("clm_own_0001")
        .unwrap()
        .contains(&"evd_proof_0001".to_string()));
    let order = topological_order(&pkg).unwrap();
    let position = |id: &str| order.iter().position(|x| x == id).unwrap();
    assert!(position("clm_test_0004") < position("clm_mut_0005"));
    assert!(position("evd_test_0005") < position("clm_mut_0005"));
    assert_eq!(order.len(), edges.len());

    let mut cyclic = seed();
    find_mut(&mut cyclic, "claims", "claim_id", "clm_test_0004")
        .get_mut("derived_from")
        .unwrap()
        .as_array_mut()
        .unwrap()
        .push(Value::Object(BTreeMap::from([
            ("kind".to_string(), Value::String("claim".to_string())),
            ("id".to_string(), Value::String("clm_mut_0005".to_string())),
        ])));
    let err = topological_order(&cyclic).unwrap_err();
    assert_eq!(err.code, "ASR-E-DEP-CYCLE");
    assert!(err.message.contains("->"));
}

#[test]
fn output_null_artifact_and_visibility_rules() {
    let mut pkg = seed();
    {
        let rec = find_mut(&mut pkg, "evidence", "evidence_id", "evd_test_0004");
        *rec.get_mut("output").unwrap() = Value::Null;
        *rec.get_mut("artifact_retrievable").unwrap() = Value::Bool(true);
    }
    rehash(&mut pkg);
    let report = validate_package(&pkg);
    assert!(report.valid, "errors: {:?}", report.errors);

    let mut not_retrievable = seed();
    {
        let rec = find_mut(
            &mut not_retrievable,
            "evidence",
            "evidence_id",
            "evd_test_0004",
        );
        *rec.get_mut("output").unwrap() = Value::Null;
        *rec.get_mut("artifact_retrievable").unwrap() = Value::Bool(false);
    }
    let report = validate_package(&not_retrievable);
    assert!(has_code(&report, "EVP-VR-07"));

    let mut both = seed();
    *find_mut(&mut both, "evidence", "evidence_id", "evd_test_0004")
        .get_mut("inline_payload")
        .unwrap() = Value::Object(BTreeMap::new());
    let report = validate_package(&both);
    assert!(has_code(&report, "EVP-VR-12"));
}

#[test]
fn cli_verify_package_valid_stale_and_cycle() {
    let seed_file = seed_path();
    let output = Command::new(env!("CARGO_BIN_EXE_themis-assurance"))
        .args(["verify-package", &seed_file])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed = parse_json_strict(&output.stdout).unwrap();
    assert_eq!(parsed.get("valid").and_then(Value::as_bool), Some(true));
    assert_eq!(
        parsed.get("package_hash").and_then(Value::as_str),
        Some("5afed8dbc5a91d821c11aafc44a222450bbdfc2f40651ac24994b835d014b07c")
    );

    let output = Command::new(env!("CARGO_BIN_EXE_themis-assurance"))
        .args([
            "validate-package",
            &seed_file,
            "--source-revision",
            "rev-other",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let codes = error_codes_from_stdout(&output.stdout);
    assert!(codes.iter().any(|c| c == "ASR-E-STALE"));

    let mut cyclic = seed();
    find_mut(&mut cyclic, "claims", "claim_id", "clm_test_0004")
        .get_mut("derived_from")
        .unwrap()
        .as_array_mut()
        .unwrap()
        .push(Value::Object(BTreeMap::from([
            ("kind".to_string(), Value::String("claim".to_string())),
            ("id".to_string(), Value::String("clm_mut_0005".to_string())),
        ])));
    let path = temp_file("cycle", &canonical_json(&cyclic));
    let output = Command::new(env!("CARGO_BIN_EXE_themis-assurance"))
        .args(["verify-package", &path])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let codes = error_codes_from_stdout(&output.stdout);
    assert!(codes.iter().any(|c| c == "ASR-E-DEP-CYCLE"));
    let _ = fs::remove_file(&path);

    let output = Command::new(env!("CARGO_BIN_EXE_themis-assurance"))
        .args(["not-a-subcommand"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(!output.stderr.is_empty());
}

#[test]
fn cli_mutation_report_aggregates_records() {
    let pkg = seed();
    let evidence = find_rec(&pkg, "evidence", "evidence_id", "evd_mut_0005").clone();
    let path = temp_file("mutation", &canonical_json(&evidence));
    let output = Command::new(env!("CARGO_BIN_EXE_themis-assurance"))
        .args(["mutation-report", &path])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr: {} stdout: {}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let parsed = parse_json_strict(&output.stdout).unwrap();
    assert_eq!(parsed.get("valid").and_then(Value::as_bool), Some(true));
    assert_eq!(
        parsed
            .get("score")
            .unwrap()
            .get("numerator")
            .and_then(Value::as_i64),
        Some(17)
    );
    assert_eq!(
        parsed
            .get("score")
            .unwrap()
            .get("denominator")
            .and_then(Value::as_i64),
        Some(19)
    );
    let _ = fs::remove_file(&path);

    let mut tampered = evidence.get("mutation").unwrap().clone();
    *tampered.get_mut("mutants_generated").unwrap() = Value::Int(21);
    let bad_path = temp_file("mutation_bad", &canonical_json(&tampered));
    let output = Command::new(env!("CARGO_BIN_EXE_themis-assurance"))
        .args(["mutation-report", &bad_path])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let codes = error_codes_from_stdout(&output.stdout);
    assert!(codes.iter().any(|c| c == "EVP-VR-13"));
    let _ = fs::remove_file(&bad_path);

    let mut bad_scope = evidence.clone();
    *bad_scope
        .get_mut("mutation")
        .unwrap()
        .get_mut("scope_targets")
        .unwrap() = Value::Array(vec![Value::String("application_code".to_string())]);
    let scope_path = temp_file("mutation_scope_bad", &canonical_json(&bad_scope));
    let output = Command::new(env!("CARGO_BIN_EXE_themis-assurance"))
        .args(["mutation-report", &scope_path])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let codes = error_codes_from_stdout(&output.stdout);
    assert!(codes.iter().any(|c| c == "EVP-VR-13"));
    let _ = fs::remove_file(&scope_path);
}

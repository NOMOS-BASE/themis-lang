use std::collections::{BTreeMap, BTreeSet};

use crate::graph;
use crate::jcs::canonical_json;
use crate::json::Value;
use crate::mutation;
use crate::record::{self, is_registry_version, is_rule_id, RuleError};
use crate::sha256::sha256_hex;

const HASH_EXCLUDED_TOP: [&str; 7] = [
    "package_hash",
    "provenance",
    "created_at",
    "supersedes",
    "freshness_state",
    "last_validated_at",
    "invalidated_by_event_id",
];

pub const OUTPUT_DIGEST_PREFIX: &[u8] = b"themis-evidence-output-v1:";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimStatusEntry {
    pub claim_id: String,
    pub declared_status: String,
    pub effective_status: String,
    pub reason_code: Option<String>,
    pub reason_chain: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct VerificationReport {
    pub valid: bool,
    pub errors: Vec<RuleError>,
    pub claims_status: Vec<ClaimStatusEntry>,
    pub stale: Vec<String>,
    pub package_hash: Option<String>,
}

impl VerificationReport {
    pub fn to_value(&self) -> Value {
        let mut errors = Vec::new();
        for error in &self.errors {
            let mut map = BTreeMap::new();
            map.insert("code".to_string(), Value::String(error.code.clone()));
            map.insert("message".to_string(), Value::String(error.message.clone()));
            if let Some(rid) = &error.record_id {
                map.insert("record_id".to_string(), Value::String(rid.clone()));
            }
            errors.push(Value::Object(map));
        }
        let mut claims_status = Vec::new();
        for entry in &self.claims_status {
            let mut map = BTreeMap::new();
            map.insert(
                "claim_id".to_string(),
                Value::String(entry.claim_id.clone()),
            );
            map.insert(
                "declared_status".to_string(),
                Value::String(entry.declared_status.clone()),
            );
            map.insert(
                "effective_status".to_string(),
                Value::String(entry.effective_status.clone()),
            );
            map.insert(
                "reason_code".to_string(),
                match &entry.reason_code {
                    Some(code) => Value::String(code.clone()),
                    None => Value::Null,
                },
            );
            map.insert(
                "reason_chain".to_string(),
                Value::Array(
                    entry
                        .reason_chain
                        .iter()
                        .map(|s| Value::String(s.clone()))
                        .collect(),
                ),
            );
            claims_status.push(Value::Object(map));
        }
        let mut out = BTreeMap::new();
        out.insert("valid".to_string(), Value::Bool(self.valid));
        out.insert("errors".to_string(), Value::Array(errors));
        out.insert("claims_status".to_string(), Value::Array(claims_status));
        out.insert(
            "stale".to_string(),
            Value::Array(
                self.stale
                    .iter()
                    .map(|s| Value::String(s.clone()))
                    .collect(),
            ),
        );
        out.insert(
            "package_hash".to_string(),
            match &self.package_hash {
                Some(hash) => Value::String(hash.clone()),
                None => Value::Null,
            },
        );
        Value::Object(out)
    }

    pub fn to_json_bytes(&self) -> Vec<u8> {
        canonical_json(&self.to_value())
    }
}

fn get_str<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn index_records<'a>(
    package: &'a Value,
    array_key: &str,
    id_key: &str,
) -> BTreeMap<String, &'a Value> {
    let mut map = BTreeMap::new();
    if let Some(items) = package.get(array_key).and_then(Value::as_array) {
        for item in items {
            if let Some(id) = item.get(id_key).and_then(Value::as_str) {
                map.entry(id.to_string()).or_insert(item);
            }
        }
    }
    map
}

pub fn package_hash_digest(package: &Value) -> Result<String, RuleError> {
    let Some(map) = package.as_object() else {
        return Err(RuleError::new(
            "EVP-VR-11",
            "package must be an object to compute package_hash",
            None,
        ));
    };
    let mut body = map.clone();
    for key in HASH_EXCLUDED_TOP {
        body.remove(key);
    }
    for (key, id_key) in [
        ("claims", "claim_id"),
        ("evidence", "evidence_id"),
        ("assumptions", "assumption_id"),
    ] {
        if let Some(value) = body.get_mut(key) {
            let Value::Array(items) = value else {
                return Err(RuleError::new(
                    "EVP-VR-11",
                    format!("package.{} must be an array to compute package_hash", key),
                    None,
                ));
            };
            let mut keyed: Vec<(String, Value)> = Vec::with_capacity(items.len());
            for item in items.drain(..) {
                let Some(id) = item.get(id_key).and_then(Value::as_str) else {
                    return Err(RuleError::new(
                        "EVP-VR-11",
                        format!("package.{} entry missing string '{}'", key, id_key),
                        None,
                    ));
                };
                keyed.push((id.to_string(), item));
            }
            keyed.sort_by(|a, b| a.0.cmp(&b.0));
            *items = keyed.into_iter().map(|(_, v)| v).collect();
        }
    }
    if let Some(Value::Array(evidence)) = body.get_mut("evidence") {
        for record in evidence {
            if record.get("evidence_kind").and_then(Value::as_str) == Some("operational") {
                if let Value::Object(rec_map) = record {
                    if let Some(operational) = rec_map.get_mut("operational") {
                        if let Value::Object(op_map) = operational {
                            op_map.remove("operational_log");
                        }
                    }
                }
            }
        }
    }
    let bytes = canonical_json(&Value::Object(body));
    Ok(sha256_hex(&bytes))
}

fn has_duplicates(values: &[String]) -> bool {
    let mut seen = BTreeSet::new();
    for value in values {
        if !seen.insert(value) {
            return true;
        }
    }
    false
}

fn push_error(
    errors: &mut Vec<RuleError>,
    code: &str,
    message: impl Into<String>,
    record_id: Option<&str>,
) {
    errors.push(RuleError::new(code, message, record_id));
}

pub fn verify_package(
    package: &Value,
    source_revision: Option<&str>,
    tir_hash: Option<&str>,
) -> VerificationReport {
    let mut errors = record::validate_package_schema(package);
    let pkg_id = package
        .get("package_id")
        .and_then(Value::as_str)
        .unwrap_or("package")
        .to_string();
    let pkg_src = get_str(package, "source_revision");
    let pkg_tir = package.get("tir_hash");
    let pkg_tsv = get_str(package, "tir_schema_version");

    let empty: Vec<Value> = Vec::new();
    let claims_slice: &[Value] = package
        .get("claims")
        .and_then(Value::as_array)
        .map(|v| v.as_slice())
        .unwrap_or(&empty);
    let evidence_slice: &[Value] = package
        .get("evidence")
        .and_then(Value::as_array)
        .map(|v| v.as_slice())
        .unwrap_or(&empty);
    let assumptions_slice: &[Value] = package
        .get("assumptions")
        .and_then(Value::as_array)
        .map(|v| v.as_slice())
        .unwrap_or(&empty);

    // Ordering, unique identifiers.
    for (key, id_key, items) in [
        ("claims", "claim_id", claims_slice),
        ("evidence", "evidence_id", evidence_slice),
        ("assumptions", "assumption_id", assumptions_slice),
    ] {
        let ids: Vec<String> = items
            .iter()
            .filter_map(|item| item.get(id_key).and_then(Value::as_str).map(String::from))
            .collect();
        let mut seen = BTreeSet::new();
        for id in &ids {
            if !seen.insert(id.clone()) {
                push_error(
                    &mut errors,
                    "EVP-VR-09",
                    format!("duplicate {} '{}' in package.{}", id_key, id, key),
                    Some(id.as_str()),
                );
            }
        }
        let mut sorted = ids.clone();
        sorted.sort();
        if ids != sorted {
            push_error(
                &mut errors,
                "EVP-VR-09",
                format!("package.{} is not sorted by {}", key, id_key),
                Some(pkg_id.as_str()),
            );
        }
    }

    let claims_map = index_records(package, "claims", "claim_id");
    let evidence_map = index_records(package, "evidence", "evidence_id");
    let assumptions_map = index_records(package, "assumptions", "assumption_id");

    let mut runtime_checks: BTreeMap<String, String> = BTreeMap::new();
    for (eid, rec) in &evidence_map {
        if let Some(rc) = rec.get("runtime_check").and_then(Value::as_object) {
            if let Some(entries) = rc.get("runtime_checks").and_then(Value::as_array) {
                for entry in entries {
                    if let Some(check_id) = entry.get("check_id").and_then(Value::as_str) {
                        runtime_checks
                            .entry(check_id.to_string())
                            .or_insert_with(|| eid.clone());
                    }
                }
            }
        }
    }

    // Revision binding (EVP-VR-10).
    if let (Some(tir), Some(tsv)) = (pkg_tir, pkg_tsv) {
        if let Some(cv) = tir.get("canonicalization_version").and_then(Value::as_str) {
            if cv != tsv {
                push_error(
                    &mut errors,
                    "EVP-VR-10",
                    format!(
                        "package tir_hash.canonicalization_version '{}' differs from tir_schema_version '{}'",
                        cv, tsv
                    ),
                    Some(pkg_id.as_str()),
                );
            }
        }
    }
    for (cid, claim) in &claims_map {
        if let (Some(csr), Some(ps)) = (get_str(claim, "source_revision"), pkg_src) {
            if csr != ps {
                push_error(
                    &mut errors,
                    "EVP-VR-10",
                    format!("claim {} source_revision differs from package", cid),
                    Some(cid.as_str()),
                );
            }
        }
        if let (Some(ctir), Some(ptir)) = (claim.get("tir_hash"), pkg_tir) {
            if ctir != ptir {
                push_error(
                    &mut errors,
                    "EVP-VR-10",
                    format!("claim {} tir_hash differs from package", cid),
                    Some(cid.as_str()),
                );
            }
        }
        if let (Some(ctir), Some(ctsv)) =
            (claim.get("tir_hash"), get_str(claim, "tir_schema_version"))
        {
            if let Some(cv) = ctir.get("canonicalization_version").and_then(Value::as_str) {
                if cv != ctsv {
                    push_error(
                        &mut errors,
                        "EVP-VR-10",
                        format!(
                            "claim {} tir_hash.canonicalization_version differs from tir_schema_version",
                            cid
                        ),
                        Some(cid.as_str()),
                    );
                }
            }
        }
        if let (Some(ctsv), Some(psv)) = (get_str(claim, "tir_schema_version"), pkg_tsv) {
            if ctsv != psv {
                push_error(
                    &mut errors,
                    "EVP-VR-10",
                    format!("claim {} tir_schema_version differs from package", cid),
                    Some(cid.as_str()),
                );
            }
        }
        if let (Some(cap), Some(pap)) = (
            get_str(claim, "assurance_profile"),
            get_str(package, "assurance_profile"),
        ) {
            if cap != pap {
                push_error(
                    &mut errors,
                    "EVP-VR-10",
                    format!("claim {} assurance_profile differs from package", cid),
                    Some(cid.as_str()),
                );
            }
        }
        if let (Some(ctp), Some(ptp)) = (
            get_str(claim, "target_profile"),
            get_str(package, "target_profile"),
        ) {
            if ctp != ptp {
                push_error(
                    &mut errors,
                    "EVP-VR-10",
                    format!("claim {} target_profile differs from package", cid),
                    Some(cid.as_str()),
                );
            }
        }
    }
    for (eid, rec) in &evidence_map {
        if let Some(ih) = rec.get("input_hashes").and_then(Value::as_object) {
            if let (Some(esr), Some(ps)) =
                (ih.get("source_revision").and_then(Value::as_str), pkg_src)
            {
                if esr != ps {
                    push_error(
                        &mut errors,
                        "EVP-VR-10",
                        format!(
                            "evidence {} input_hashes.source_revision differs from package",
                            eid
                        ),
                        Some(eid.as_str()),
                    );
                }
            }
            if let (Some(etir), Some(ptir)) = (ih.get("tir_hash"), pkg_tir) {
                if etir != ptir {
                    push_error(
                        &mut errors,
                        "EVP-VR-10",
                        format!(
                            "evidence {} input_hashes.tir_hash differs from package",
                            eid
                        ),
                        Some(eid.as_str()),
                    );
                }
            }
        }
    }

    // Package hash (EVP-VR-11).
    let recomputed = match package_hash_digest(package) {
        Ok(digest) => Some(digest),
        Err(error) => {
            errors.push(error);
            None
        }
    };
    let mut recorded_package_digest: Option<String> = None;
    if let Some(hash_val) = package.get("package_hash") {
        if let Some(hash_obj) = hash_val.as_object() {
            if let Some(algo) = hash_obj.get("hash_algorithm").and_then(Value::as_str) {
                if algo != "sha-256" {
                    push_error(
                        &mut errors,
                        "EVP-VR-11",
                        format!("package_hash hash_algorithm '{}' is not supported", algo),
                        Some(pkg_id.as_str()),
                    );
                }
            }
            if let Some(cv) = hash_obj
                .get("canonicalization_version")
                .and_then(Value::as_str)
            {
                if cv != "jcs-rfc8785-1" {
                    push_error(
                        &mut errors,
                        "EVP-VR-11",
                        format!(
                            "package_hash canonicalization_version '{}' must be jcs-rfc8785-1",
                            cv
                        ),
                        Some(pkg_id.as_str()),
                    );
                }
            }
            match hash_obj.get("digest").and_then(Value::as_str) {
                Some(recorded) => {
                    recorded_package_digest = Some(recorded.to_string());
                    if let Some(got) = &recomputed {
                        if recorded != got {
                            push_error(
                                &mut errors,
                                "EVP-VR-11",
                                format!(
                                    "package_hash mismatch: recorded {} recomputed {}",
                                    recorded, got
                                ),
                                Some(pkg_id.as_str()),
                            );
                        }
                    }
                }
                None => push_error(
                    &mut errors,
                    "EVP-VR-11",
                    "package_hash digest is missing",
                    Some(pkg_id.as_str()),
                ),
            }
        } else {
            push_error(
                &mut errors,
                "EVP-VR-11",
                "package_hash is not a digest record",
                Some(pkg_id.as_str()),
            );
        }
    } else {
        push_error(
            &mut errors,
            "EVP-VR-11",
            "package_hash is missing",
            Some(pkg_id.as_str()),
        );
    }

    // Evidence output digest binding and null-output rule (EVP-VR-07).
    for (eid, rec) in &evidence_map {
        if let Some(output) = rec.get("output") {
            match output {
                Value::Null => {
                    let uri_present =
                        matches!(rec.get("artifact_uri"), Some(v) if !matches!(v, Value::Null));
                    let inline_present =
                        matches!(rec.get("inline_payload"), Some(v) if !matches!(v, Value::Null));
                    let retrievable =
                        rec.get("artifact_retrievable").and_then(Value::as_bool) == Some(true);
                    if (!uri_present && !inline_present) || !retrievable {
                        push_error(
                            &mut errors,
                            "EVP-VR-07",
                            format!(
                                "evidence {} has null output without a retrievable artifact",
                                eid
                            ),
                            Some(eid.as_str()),
                        );
                    }
                }
                Value::Object(_) => {
                    let payload = canonical_json(output);
                    let mut preimage =
                        Vec::with_capacity(OUTPUT_DIGEST_PREFIX.len() + payload.len());
                    preimage.extend_from_slice(OUTPUT_DIGEST_PREFIX);
                    preimage.extend_from_slice(&payload);
                    let expected = sha256_hex(&preimage);
                    if let Some(digest_obj) = rec.get("output_digest").and_then(Value::as_object) {
                        if let Some(cv) = digest_obj
                            .get("canonicalization_version")
                            .and_then(Value::as_str)
                        {
                            if cv != "jcs-rfc8785-1" {
                                push_error(
                                    &mut errors,
                                    "EVP-VR-07",
                                    format!(
                                        "evidence {} output_digest canonicalization_version must be jcs-rfc8785-1",
                                        eid
                                    ),
                                    Some(eid.as_str()),
                                );
                            }
                        }
                        if let Some(algo) = digest_obj.get("hash_algorithm").and_then(Value::as_str)
                        {
                            if algo != "sha-256" {
                                push_error(
                                    &mut errors,
                                    "EVP-VR-07",
                                    format!(
                                        "evidence {} output_digest hash_algorithm must be sha-256",
                                        eid
                                    ),
                                    Some(eid.as_str()),
                                );
                            }
                        }
                        if let Some(actual) = digest_obj.get("digest").and_then(Value::as_str) {
                            if actual != expected {
                                push_error(
                                    &mut errors,
                                    "EVP-VR-07",
                                    format!(
                                        "evidence {} output_digest mismatch: recorded {} recomputed {}",
                                        eid, actual, expected
                                    ),
                                    Some(eid.as_str()),
                                );
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // TCB binding (EVP-VR-18) and mutation D-15 semantics (EVP-VR-13).
    let pkg_tcb_ref = package.get("tcb_manifest_ref").and_then(Value::as_object);
    for (eid, rec) in &evidence_map {
        let kind = get_str(rec, "evidence_kind");
        if kind == Some("tcb") {
            if let (Some(pkg_ref), Some(tcb)) =
                (pkg_tcb_ref, rec.get("tcb").and_then(Value::as_object))
            {
                if pkg_ref.get("manifest_id") != tcb.get("manifest_id") {
                    push_error(
                        &mut errors,
                        "EVP-VR-18",
                        format!(
                            "tcb evidence {} manifest_id differs from package tcb_manifest_ref",
                            eid
                        ),
                        Some(eid.as_str()),
                    );
                }
                if pkg_ref.get("manifest_hash") != tcb.get("manifest_hash") {
                    push_error(
                        &mut errors,
                        "EVP-VR-18",
                        format!(
                            "tcb evidence {} manifest_hash differs from package tcb_manifest_ref",
                            eid
                        ),
                        Some(eid.as_str()),
                    );
                }
            }
        }
        if kind == Some("mutation") {
            if let Some(payload) = rec.get("mutation") {
                let mut mutation_errors = mutation::validate_mutation_payload(
                    payload,
                    Some(eid.as_str()),
                    Some(&evidence_map),
                );
                errors.append(&mut mutation_errors);
            }
        }
    }

    // Claim cross-record rules.
    let mut mutation_evidence: BTreeSet<String> = BTreeSet::new();
    let mut tv_evidence: BTreeSet<String> = BTreeSet::new();
    let mut diff_exec_evidence: BTreeSet<String> = BTreeSet::new();
    let mut runtime_evidence: BTreeSet<String> = BTreeSet::new();
    for (eid, rec) in &evidence_map {
        match (get_str(rec, "evidence_kind"), get_str(rec, "evidence_type")) {
            (Some("mutation"), _) => {
                mutation_evidence.insert(eid.clone());
            }
            (Some("runtime_check"), _) => {
                runtime_evidence.insert(eid.clone());
            }
            (Some("transformation"), Some("translation_validation_result")) => {
                tv_evidence.insert(eid.clone());
            }
            (Some("test"), Some("differential_execution_report")) => {
                diff_exec_evidence.insert(eid.clone());
            }
            _ => {}
        }
    }

    for (cid, claim) in &claims_map {
        let evidence_ids: Vec<String> = claim
            .get("evidence_ids")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        let mut ref_ids: Vec<String> = Vec::new();
        if let Some(refs) = claim.get("evidence_refs").and_then(Value::as_array) {
            for entry in refs {
                if let Some(id) = entry.get("evidence_id").and_then(Value::as_str) {
                    ref_ids.push(id.to_string());
                }
            }
        }
        if has_duplicates(&evidence_ids) {
            push_error(
                &mut errors,
                "EVP-VR-07",
                format!("claim {} evidence_ids contains duplicates", cid),
                Some(cid.as_str()),
            );
        }
        if has_duplicates(&ref_ids) {
            push_error(
                &mut errors,
                "EVP-VR-07",
                format!("claim {} evidence_refs contains duplicates", cid),
                Some(cid.as_str()),
            );
        }
        let mut a = evidence_ids.clone();
        let mut b = ref_ids.clone();
        a.sort();
        b.sort();
        if a != b {
            push_error(
                &mut errors,
                "EVP-VR-07",
                format!("claim {} evidence_refs ids differ from evidence_ids", cid),
                Some(cid.as_str()),
            );
        }
        for eid in &evidence_ids {
            if !evidence_map.contains_key(eid) {
                push_error(
                    &mut errors,
                    "EVP-VR-06",
                    format!("claim {} dangling evidence_id '{}'", cid, eid),
                    Some(cid.as_str()),
                );
            }
        }
        if let Some(refs) = claim.get("evidence_refs").and_then(Value::as_array) {
            for entry in refs {
                let Some(refid) = entry.get("evidence_id").and_then(Value::as_str) else {
                    continue;
                };
                match evidence_map.get(refid) {
                    None => push_error(
                        &mut errors,
                        "EVP-VR-06",
                        format!(
                            "claim {} dangling evidence_refs evidence_id '{}'",
                            cid, refid
                        ),
                        Some(cid.as_str()),
                    ),
                    Some(rec) => {
                        if entry.get("output_digest") != rec.get("output_digest") {
                            push_error(
                                &mut errors,
                                "EVP-VR-07",
                                format!(
                                    "claim {} evidence_refs output_digest mismatch for '{}'",
                                    cid, refid
                                ),
                                Some(cid.as_str()),
                            );
                        }
                    }
                }
            }
        }
        if let Some(items) = claim.get("assumption_ids").and_then(Value::as_array) {
            for item in items {
                if let Some(aid) = item.as_str() {
                    if !assumptions_map.contains_key(aid) {
                        push_error(
                            &mut errors,
                            "EVP-VR-06",
                            format!("claim {} dangling assumption_id '{}'", cid, aid),
                            Some(cid.as_str()),
                        );
                    }
                }
            }
        }
        if let Some(items) = claim.get("runtime_check_ids").and_then(Value::as_array) {
            for item in items {
                if let Some(rcid) = item.as_str() {
                    if !runtime_checks.contains_key(rcid) {
                        push_error(
                            &mut errors,
                            "EVP-VR-06",
                            format!("claim {} dangling runtime_check_id '{}'", cid, rcid),
                            Some(cid.as_str()),
                        );
                    }
                }
            }
        }
        if let Some(items) = claim.get("test_run_ids").and_then(Value::as_array) {
            for item in items {
                if let Some(tid) = item.as_str() {
                    let ok = evidence_map
                        .get(tid)
                        .map(|rec| get_str(rec, "evidence_kind") == Some("test"))
                        .unwrap_or(false);
                    if !ok {
                        push_error(
                            &mut errors,
                            "EVP-VR-06",
                            format!(
                                "claim {} test_run_id '{}' does not resolve to a test evidence record",
                                cid, tid
                            ),
                            Some(cid.as_str()),
                        );
                    }
                }
            }
        }
        if let Some(entries) = claim.get("derived_from").and_then(Value::as_array) {
            for entry in entries {
                let kind = entry.get("kind").and_then(Value::as_str);
                let id = entry.get("id").and_then(Value::as_str);
                if let (Some(kind), Some(id)) = (kind, id) {
                    let exists = match kind {
                        "claim" => claims_map.contains_key(id),
                        "evidence" => evidence_map.contains_key(id),
                        "assumption" => assumptions_map.contains_key(id),
                        _ => true,
                    };
                    if !exists {
                        push_error(
                            &mut errors,
                            "EVP-VR-06",
                            format!("claim {} dangling derived_from {}:'{}'", cid, kind, id),
                            Some(cid.as_str()),
                        );
                    }
                }
            }
        }
        if let Some(basis) = claim.get("status_basis").and_then(Value::as_object) {
            for field in [
                "runtime_check_ids",
                "test_run_ids",
                "assumption_ids",
                "failed_obligation_ids",
            ] {
                let claim_arr = claim
                    .get(field)
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let basis_arr = basis
                    .get(field)
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                if claim_arr != basis_arr {
                    push_error(
                        &mut errors,
                        "EVP-VR-06",
                        format!(
                            "claim {} status_basis.{} does not match claim {}",
                            cid, field, field
                        ),
                        Some(cid.as_str()),
                    );
                }
            }
            for field in ["rule_id", "registry_version"] {
                let claim_val = claim.get(field).cloned().unwrap_or(Value::Null);
                let basis_val = basis.get(field).cloned().unwrap_or(Value::Null);
                if claim_val != basis_val {
                    push_error(
                        &mut errors,
                        "EVP-VR-06",
                        format!(
                            "claim {} status_basis.{} does not match claim {}",
                            cid, field, field
                        ),
                        Some(cid.as_str()),
                    );
                }
            }
        }
        let status = get_str(claim, "status");
        if status == Some("not_applicable") {
            let rule_ok = claim
                .get("rule_id")
                .and_then(Value::as_str)
                .map(is_rule_id)
                .unwrap_or(false);
            let registry_ok = claim
                .get("registry_version")
                .and_then(Value::as_str)
                .map(is_registry_version)
                .unwrap_or(false);
            if !rule_ok {
                push_error(
                    &mut errors,
                    "EVP-VR-15",
                    format!("claim {} not_applicable requires a valid rule_id", cid),
                    Some(cid.as_str()),
                );
            }
            if !registry_ok {
                push_error(
                    &mut errors,
                    "EVP-VR-15",
                    format!(
                        "claim {} not_applicable requires a valid registry_version",
                        cid
                    ),
                    Some(cid.as_str()),
                );
            }
        }

        let mut referenced: BTreeSet<String> = evidence_ids.iter().cloned().collect();
        for id in &ref_ids {
            referenced.insert(id.clone());
        }
        if let Some(entries) = claim.get("derived_from").and_then(Value::as_array) {
            for entry in entries {
                if entry.get("kind").and_then(Value::as_str) == Some("evidence") {
                    if let Some(id) = entry.get("id").and_then(Value::as_str) {
                        referenced.insert(id.to_string());
                    }
                }
            }
        }
        let status = status.unwrap_or("");
        if referenced.iter().any(|r| mutation_evidence.contains(r)) && status != "tested" {
            push_error(
                &mut errors,
                "EVP-VR-13",
                format!(
                    "claim {} references mutation evidence but status '{}' is not tested (D-15)",
                    cid, status
                ),
                Some(cid.as_str()),
            );
        }
        if referenced.iter().any(|r| tv_evidence.contains(r)) && status == "proven_static" {
            push_error(
                &mut errors,
                "EVP-VR-14",
                format!(
                    "claim {} translation-validation evidence cannot back proven_static",
                    cid
                ),
                Some(cid.as_str()),
            );
        }
        if referenced.iter().any(|r| diff_exec_evidence.contains(r))
            && matches!(
                status,
                "proven_static" | "checked_static" | "checked_runtime"
            )
        {
            push_error(
                &mut errors,
                "EVP-VR-14",
                format!(
                    "claim {} differential-execution evidence backs at most tested, not {}",
                    cid, status
                ),
                Some(cid.as_str()),
            );
        }
        if referenced.iter().any(|r| runtime_evidence.contains(r))
            && matches!(status, "proven_static" | "checked_static" | "tested")
        {
            push_error(
                &mut errors,
                "EVP-VR-14",
                format!(
                    "claim {} runtime_check evidence backs only checked_runtime, not {}",
                    cid, status
                ),
                Some(cid.as_str()),
            );
        }
    }
    for (eid, rec) in &evidence_map {
        if let Some(entries) = rec.get("dependencies").and_then(Value::as_array) {
            for entry in entries {
                let kind = entry.get("kind").and_then(Value::as_str);
                let id = entry.get("id").and_then(Value::as_str);
                if let (Some(kind), Some(id)) = (kind, id) {
                    let exists = match kind {
                        "claim" => claims_map.contains_key(id),
                        "evidence" => evidence_map.contains_key(id),
                        "assumption" => assumptions_map.contains_key(id),
                        _ => true,
                    };
                    if !exists {
                        push_error(
                            &mut errors,
                            "EVP-VR-06",
                            format!("evidence {} dangling dependency {}:'{}'", eid, kind, id),
                            Some(eid.as_str()),
                        );
                    }
                }
            }
        }
    }

    // Cycle rejection (EVP-VR-08 / ASR-E-DEP-CYCLE).
    if let Some(cycle) = graph::find_cycle(package) {
        push_error(
            &mut errors,
            "ASR-E-DEP-CYCLE",
            format!("dependency graph cycle: {}", cycle.join(" -> ")),
            None,
        );
    }

    // Staleness against a provided revision / TIR hash.
    let mut stale_set: BTreeSet<String> = BTreeSet::new();
    if let Some(expected_src) = source_revision {
        if pkg_src != Some(expected_src) {
            stale_set.insert(pkg_id.clone());
        }
        for (cid, claim) in &claims_map {
            if get_str(claim, "source_revision") != Some(expected_src) {
                stale_set.insert(cid.clone());
            }
        }
        for (eid, rec) in &evidence_map {
            let esr = rec
                .get("input_hashes")
                .and_then(|ih| ih.get("source_revision"))
                .and_then(Value::as_str);
            if esr != Some(expected_src) {
                stale_set.insert(eid.clone());
            }
        }
        if !stale_set.is_empty() {
            let ids: Vec<String> = stale_set.iter().cloned().collect();
            push_error(
                &mut errors,
                "ASR-E-STALE",
                format!(
                    "source revision mismatch: expected {}, stale records: {}",
                    expected_src,
                    ids.join(", ")
                ),
                Some(pkg_id.as_str()),
            );
        }
    }
    if let Some(expected_tir) = tir_hash {
        let mut tir_stale: BTreeSet<String> = BTreeSet::new();
        let pkg_digest = pkg_tir
            .and_then(|t| t.get("digest"))
            .and_then(Value::as_str);
        if pkg_digest != Some(expected_tir) {
            tir_stale.insert(pkg_id.clone());
        }
        for (cid, claim) in &claims_map {
            let d = claim
                .get("tir_hash")
                .and_then(|t| t.get("digest"))
                .and_then(Value::as_str);
            if d != Some(expected_tir) {
                tir_stale.insert(cid.clone());
            }
        }
        for (eid, rec) in &evidence_map {
            let d = rec
                .get("input_hashes")
                .and_then(|ih| ih.get("tir_hash"))
                .and_then(|t| t.get("digest"))
                .and_then(Value::as_str);
            if d != Some(expected_tir) {
                tir_stale.insert(eid.clone());
            }
        }
        if !tir_stale.is_empty() {
            let ids: Vec<String> = tir_stale.iter().cloned().collect();
            for id in &ids {
                stale_set.insert(id.clone());
            }
            push_error(
                &mut errors,
                "ASR-E-TIR-HASH-MISMATCH",
                format!(
                    "tir hash mismatch: expected {}, stale records: {}",
                    expected_tir,
                    ids.join(", ")
                ),
                Some(pkg_id.as_str()),
            );
        }
    }

    errors.sort_by(|a, b| {
        (
            a.code.as_str(),
            a.record_id.as_deref().unwrap_or(""),
            a.message.as_str(),
        )
            .cmp(&(
                b.code.as_str(),
                b.record_id.as_deref().unwrap_or(""),
                b.message.as_str(),
            ))
    });
    errors.dedup();

    let statuses = graph::effective_statuses(package);
    let claims_status: Vec<ClaimStatusEntry> = statuses
        .into_iter()
        .map(|(claim_id, eff)| ClaimStatusEntry {
            claim_id,
            declared_status: eff.declared,
            effective_status: eff.effective,
            reason_code: eff.reason_code,
            reason_chain: eff.reason_chain,
        })
        .collect();
    let stale: Vec<String> = stale_set.into_iter().collect();
    let valid = errors.is_empty();
    let package_hash = recomputed.or(recorded_package_digest);
    VerificationReport {
        valid,
        errors,
        claims_status,
        stale,
        package_hash,
    }
}

pub fn validate_package(package: &Value) -> VerificationReport {
    verify_package(package, None, None)
}

pub fn verify_package_bytes(
    data: &[u8],
    source_revision: Option<&str>,
    tir_hash: Option<&str>,
) -> VerificationReport {
    match crate::json::parse_json_strict(data) {
        Ok(value) => verify_package(&value, source_revision, tir_hash),
        Err(error) => {
            let mut errors = vec![RuleError::new(
                "EVP-VR-01",
                format!("package JSON parse error: {}", error),
                None,
            )];
            errors.sort_by(|a, b| a.message.cmp(&b.message));
            VerificationReport {
                valid: false,
                errors,
                claims_status: Vec::new(),
                stale: Vec::new(),
                package_hash: None,
            }
        }
    }
}

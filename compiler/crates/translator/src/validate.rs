use std::collections::{BTreeMap, BTreeSet};

use themis_tir::json::Value;

use crate::generate::report_content_hash;
use crate::util::{
    contains_substring_ci, finding, get_str, get_strings, is_digest_record, is_timestamp_record,
    string,
};
use crate::{Profile, PROFILES, STATUSES, VALIDATOR_VERSION};

const TOP_LEVEL_REQUIRED: [&str; 29] = [
    "record_kind",
    "schema_version",
    "canonicalization_version",
    "report_id",
    "profile",
    "scope",
    "source_revision",
    "tir_hash",
    "assurance_package_id",
    "assurance_package_hash",
    "assumptions",
    "sections",
    "queue_items",
    "coverage_summary",
    "summary",
    "total_claim_count",
    "omitted_claim_count",
    "page_size",
    "cursor",
    "ordering",
    "large_report_threshold",
    "semantic_diff",
    "review",
    "tctl_validation",
    "validation",
    "provenance",
    "generation_status",
    "generation_timestamp",
    "report_content_hash",
];

const TOP_LEVEL_ALLOWED: [&str; 30] = [
    "record_kind",
    "schema_version",
    "canonicalization_version",
    "report_id",
    "profile",
    "scope",
    "source_revision",
    "tir_hash",
    "assurance_package_id",
    "assurance_package_hash",
    "assumptions",
    "sections",
    "queue_items",
    "coverage_summary",
    "summary",
    "total_claim_count",
    "omitted_claim_count",
    "page_size",
    "cursor",
    "ordering",
    "large_report_threshold",
    "semantic_diff",
    "review",
    "tctl_validation",
    "validation",
    "provenance",
    "generation_status",
    "generation_timestamp",
    "report_content_hash",
    "rendering_metadata",
];

const QUEUE_ITEM_REQUIRED: [&str; 21] = [
    "assurance_claim_ids",
    "assurance_status",
    "assumption_ids",
    "claim_id",
    "claim_kind",
    "coverage",
    "evidence_ids",
    "evidence_refs",
    "limitations",
    "profile",
    "rendered",
    "rendering_class",
    "report_id",
    "schema_version",
    "semantic_fact_ids",
    "source_ref",
    "source_revision",
    "statement",
    "status_basis",
    "subject_id",
    "tir_hash",
];

const QUEUE_ITEM_ALLOWED: [&str; 28] = [
    "assurance_claim_ids",
    "assurance_status",
    "assumption_ids",
    "claim_id",
    "claim_kind",
    "claim_title",
    "coverage",
    "evidence_ids",
    "evidence_refs",
    "limitations",
    "profile",
    "referenced_record_id",
    "render_unit_ids",
    "rendered",
    "rendering_class",
    "report_id",
    "schema_version",
    "semantic_fact_ids",
    "severity",
    "source_ref",
    "source_revision",
    "source_span",
    "statement",
    "status_basis",
    "subject_display",
    "subject_id",
    "tir_hash",
    "translation_confidence",
];

const COVERAGE_REQUIRED: [&str; 12] = [
    "covered_items",
    "omitted_items",
    "coverage_status",
    "coverage_basis",
    "scope_hash",
    "included_modules",
    "excluded_modules",
    "unresolved_dependencies",
    "analysis_boundaries",
    "unavailable_metadata",
    "uncovered_paths",
    "missing_or_stale_evidence",
];

const OMISSION_REASONS: [&str; 6] = [
    "out_of_scope",
    "not_material",
    "semantic_query_incomplete",
    "evidence_not_available",
    "profile_excluded",
    "unavailable_metadata",
];

const TCTL_RULES: [&str; 20] = [
    "TCTL-UNKNOWN-TERM",
    "TCTL-DEPRECATED-TERM",
    "TCTL-BANNED-TERM",
    "TCTL-STATUS-WORDING",
    "TCTL-STATUS-TERM-MISMATCH",
    "TCTL-MISSING-REF",
    "TCTL-MISSING-COVERAGE",
    "TCTL-MISSING-ASSUMPTION",
    "TCTL-MISSING-LIMITATION",
    "TCTL-COMPLETENESS-UNSUPPORTED",
    "TCTL-INCONSISTENT-NAME",
    "TCTL-REVISION-MISMATCH",
    "TCTL-AMBIGUOUS-WORDING",
    "TCTL-REG-JSON",
    "TCTL-REG-FIELD",
    "TCTL-REG-DEFINITION",
    "TCTL-REG-DUPLICATE-ID",
    "TCTL-REG-STATUS",
    "TCTL-REG-DEPRECATED-SINCE",
    "TCTL-REG-CHANGELOG",
];

const SEMANTIC_KINDS: [&str; 6] = [
    "observable_semantic_change",
    "contract_change",
    "capability_effect_change",
    "resource_behavior_change",
    "assurance_status_change",
    "test_evidence_change",
];

const TEXTUAL_KINDS: [&str; 3] = [
    "textual_source_change",
    "tir_structural_change",
    "wording_only_change",
];

const FACT_CLASSES: [&str; 7] = [
    "kind",
    "signature",
    "types",
    "effects",
    "capabilities",
    "ownership",
    "lifetime",
];

const DATA_DOMAINS: [&str; 14] = [
    "struct", "type", "mem", "life", "res", "eff", "cap", "conc", "errpath", "abi", "trans",
    "target", "dep", "runtime",
];

const RETRIEVAL_ERRORS: [&str; 5] = [
    "storage_unavailable",
    "timeout",
    "access_denied",
    "transport_error",
    "integrity_mismatch",
];

const EVIDENCE_REQUIRED_STATUSES: [&str; 5] = [
    "proven_static",
    "checked_static",
    "checked_runtime",
    "tested",
    "rejected",
];

struct EvidenceIndex {
    claims: BTreeMap<String, Value>,
    evidence: BTreeSet<String>,
    assumptions: BTreeSet<String>,
}

fn build_evidence_index(evidence: Option<&Value>) -> Option<EvidenceIndex> {
    let evidence = evidence?;
    let claims = evidence
        .get("claims")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let id = item.get("claim_id").and_then(Value::as_str)?;
                    Some((id.to_string(), item.clone()))
                })
                .collect()
        })
        .unwrap_or_default();
    let evidence_ids = evidence
        .get("evidence")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get("evidence_id").and_then(Value::as_str))
                .map(|id| id.to_string())
                .collect()
        })
        .unwrap_or_default();
    let assumptions = evidence
        .get("assumptions")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.get("assumption_id").and_then(Value::as_str))
                .map(|id| id.to_string())
                .collect()
        })
        .unwrap_or_default();
    Some(EvidenceIndex {
        claims,
        evidence: evidence_ids,
        assumptions,
    })
}

fn is_object_array(value: Option<&Value>) -> bool {
    value.and_then(Value::as_array).is_some()
}

pub(crate) fn validate_report_with_flags(
    report: &Value,
    evidence: Option<&Value>,
    registry: &Value,
    include_embedded_validation: bool,
    skip_hash: bool,
) -> Value {
    let mut findings: Vec<Value> = Vec::new();
    let Some(report_map) = report.as_object() else {
        findings.push(finding(
            "TRP-VR-01",
            "report",
            "The report must be a JSON object.",
        ));
        return finish_validation(findings);
    };
    let _ = registry;

    for key in TOP_LEVEL_REQUIRED {
        if !report_map.contains_key(key) {
            findings.push(finding(
                "TRP-VR-01",
                "report",
                &format!("The report is missing required field {}.", key),
            ));
        }
    }
    let mut unknown_top: Vec<&String> = report_map
        .keys()
        .filter(|key| !TOP_LEVEL_ALLOWED.contains(&key.as_str()))
        .collect();
    unknown_top.sort();
    for key in unknown_top {
        findings.push(finding(
            "TRP-VR-01",
            "report",
            &format!("The report has an unknown field {}.", key),
        ));
    }
    if get_str(report, "record_kind") != Some("themis.translation_report.v1") {
        findings.push(finding(
            "TRP-VR-01",
            "record_kind",
            "The report record_kind must be themis.translation_report.v1.",
        ));
    }
    if get_str(report, "schema_version") != Some("1.0") {
        findings.push(finding(
            "TRP-VR-01",
            "schema_version",
            "The report schema_version must be 1.0.",
        ));
    }
    if get_str(report, "canonicalization_version") != Some("jcs-rfc8785-1") {
        findings.push(finding(
            "TRP-VR-01",
            "canonicalization_version",
            "The report canonicalization_version must be jcs-rfc8785-1.",
        ));
    }
    let profile_text = get_str(report, "profile").unwrap_or("");
    if !PROFILES.contains(&profile_text) {
        findings.push(finding(
            "TRP-VR-01",
            "profile",
            "The report profile is outside the closed enum.",
        ));
    }
    if let Some(generation_status) = report.get("generation_status").and_then(Value::as_str) {
        if !["generated", "partial", "failed", "invalid"].contains(&generation_status) {
            findings.push(finding(
                "TRP-VR-01",
                "generation_status",
                "The report generation_status is outside the closed enum.",
            ));
        }
    }

    let queue_items: Vec<Value> = report
        .get("queue_items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if !is_object_array(report.get("queue_items")) {
        findings.push(finding(
            "TRP-VR-01",
            "queue_items",
            "The report queue_items must be an array.",
        ));
    }
    for (index, item) in queue_items.iter().enumerate() {
        let claim_id = item.get("claim_id").and_then(Value::as_str).unwrap_or("");
        let subject = if claim_id.is_empty() {
            format!("queue_items[{}]", index)
        } else {
            claim_id.to_string()
        };
        let Some(map) = item.as_object() else {
            findings.push(finding(
                "TRP-VR-01",
                &subject,
                "A queue item must be a JSON object.",
            ));
            continue;
        };
        for key in QUEUE_ITEM_REQUIRED {
            if !map.contains_key(key) {
                findings.push(finding(
                    "TRP-VR-01",
                    &subject,
                    &format!("The queue item is missing required field {}.", key),
                ));
            }
        }
        let mut unknown_item: Vec<&String> = map
            .keys()
            .filter(|key| !QUEUE_ITEM_ALLOWED.contains(&key.as_str()))
            .collect();
        unknown_item.sort();
        for key in unknown_item {
            findings.push(finding(
                "TRP-VR-01",
                &subject,
                &format!("The queue item has an unknown field {}.", key),
            ));
        }
        if item.get("schema_version").and_then(Value::as_str) != Some("1.0") {
            findings.push(finding(
                "TRP-VR-01",
                &subject,
                "The queue item schema_version must be 1.0.",
            ));
        }
    }

    let claim_statement_ids: BTreeSet<String> = queue_items
        .iter()
        .filter(|item| {
            item.get("rendering_class").and_then(Value::as_str) == Some("claim_statement")
        })
        .filter_map(|item| item.get("claim_id").and_then(Value::as_str))
        .map(|id| id.to_string())
        .collect();
    let claim_ids_set: BTreeSet<String> = queue_items
        .iter()
        .filter_map(|item| item.get("claim_id").and_then(Value::as_str))
        .map(|id| id.to_string())
        .collect();

    let coverage = report.get("coverage_summary");
    match coverage.and_then(Value::as_object) {
        None => {
            findings.push(finding(
                "TRP-VR-02",
                "coverage_summary",
                "The report coverage_summary is missing or not an object.",
            ));
        }
        Some(coverage_map) => {
            for key in COVERAGE_REQUIRED {
                if !coverage_map.contains_key(key) {
                    findings.push(finding(
                        "TRP-VR-02",
                        "coverage_summary",
                        &format!("The coverage_summary is missing required member {}.", key),
                    ));
                }
            }
            if let Some(basis) = coverage_map
                .get("coverage_basis")
                .and_then(Value::as_object)
            {
                for key in [
                    "semantic_query_coverage",
                    "assurance_package_coverage",
                    "assurance_package_scope_hash",
                ] {
                    if !basis.contains_key(key) {
                        findings.push(finding(
                            "TRP-VR-02",
                            "coverage_summary",
                            &format!("The coverage_basis is missing required member {}.", key),
                        ));
                    }
                }
            } else if coverage_map.contains_key("coverage_basis") {
                findings.push(finding(
                    "TRP-VR-02",
                    "coverage_summary",
                    "The coverage_summary coverage_basis must be an object.",
                ));
            }
            match coverage_map.get("omitted_items").and_then(Value::as_array) {
                Some(omitted) => {
                    for (index, omission) in omitted.iter().enumerate() {
                        let reason_ok = omission
                            .get("reason")
                            .and_then(Value::as_str)
                            .map(|r| OMISSION_REASONS.contains(&r))
                            .unwrap_or(false);
                        let detail_ok = omission
                            .get("detail")
                            .and_then(Value::as_str)
                            .map(|d| !d.is_empty())
                            .unwrap_or(false);
                        if !reason_ok || !detail_ok {
                            findings.push(finding(
                                "TRP-VR-02",
                                "coverage_summary",
                                "A coverage omission must have a closed reason and a non-empty detail.",
                            ));
                            let _ = index;
                        }
                    }
                }
                None => {
                    if coverage_map.contains_key("omitted_items") {
                        findings.push(finding(
                            "TRP-VR-02",
                            "coverage_summary",
                            "The coverage_summary omitted_items must be an array.",
                        ));
                    }
                }
            }
            match coverage_map.get("covered_items").and_then(Value::as_array) {
                Some(covered) => {
                    let covered_set: BTreeSet<String> = covered
                        .iter()
                        .filter_map(|item| item.as_str().map(|s| s.to_string()))
                        .collect();
                    let all_strings = covered.iter().all(|item| item.as_str().is_some());
                    if !all_strings || covered_set != claim_statement_ids {
                        findings.push(finding(
                            "TRP-VR-02",
                            "coverage_summary",
                            "The covered_items must equal the claim_statement queue item ids.",
                        ));
                    }
                }
                None => {}
            }
        }
    }

    if let Some(profile) = Profile::parse(profile_text).ok() {
        let required = profile.required_sections();
        let sections = report.get("sections").and_then(Value::as_array);
        let mut section_ids_seen: BTreeSet<String> = BTreeSet::new();
        let mut section_claim_ids: Vec<(String, Vec<String>)> = Vec::new();
        if let Some(sections) = sections {
            for (index, section) in sections.iter().enumerate() {
                let Some(section_id) = section.get("section_id").and_then(Value::as_str) else {
                    findings.push(finding(
                        "TRP-VR-03",
                        "sections",
                        &format!("Section at index {} has no section_id.", index),
                    ));
                    continue;
                };
                if !required.contains(&section_id) {
                    findings.push(finding(
                        "TRP-VR-03",
                        section_id,
                        &format!(
                            "The section id {} is not a required section of the profile.",
                            section_id
                        ),
                    ));
                }
                if !section_ids_seen.insert(section_id.to_string()) {
                    findings.push(finding(
                        "TRP-VR-03",
                        section_id,
                        &format!("The section id {} appears more than once.", section_id),
                    ));
                }
                let ids = get_strings(section, "claim_ids");
                section_claim_ids.push((section_id.to_string(), ids));
            }
            for required_id in required {
                if !section_ids_seen.contains(*required_id) {
                    findings.push(finding(
                        "TRP-VR-03",
                        "sections",
                        &format!("The required section {} is missing.", required_id),
                    ));
                }
            }
        } else {
            findings.push(finding(
                "TRP-VR-03",
                "sections",
                "The report sections member must be an array.",
            ));
        }
        for (section_id, ids) in section_claim_ids {
            for id in ids {
                if !claim_ids_set.contains(&id) {
                    findings.push(finding(
                        "TRP-VR-04",
                        &section_id,
                        &format!(
                            "The section claim id {} does not resolve to a queue item.",
                            id
                        ),
                    ));
                }
            }
        }
    }

    let mut claim_id_counts: BTreeMap<String, usize> = BTreeMap::new();
    for item in &queue_items {
        if let Some(id) = item.get("claim_id").and_then(Value::as_str) {
            *claim_id_counts.entry(id.to_string()).or_insert(0) += 1;
        }
    }
    for (claim_id, count) in claim_id_counts {
        if count > 1 {
            findings.push(finding(
                "TRP-VR-04",
                &claim_id,
                &format!(
                    "The claim id {} appears more than once in queue_items.",
                    claim_id
                ),
            ));
        }
    }

    let evidence_index = build_evidence_index(evidence);
    let report_source_revision = get_str(report, "source_revision").unwrap_or("");
    let report_tir_hash = report.get("tir_hash").cloned().unwrap_or(Value::Null);

    for item in &queue_items {
        let claim_id = item
            .get("claim_id")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        if let Some(index) = &evidence_index {
            for id in get_strings(item, "assurance_claim_ids") {
                if !index.claims.contains_key(&id) {
                    findings.push(finding(
                        "TRP-VR-04",
                        claim_id,
                        &format!(
                            "The assurance claim id {} does not resolve in the evidence package.",
                            id
                        ),
                    ));
                }
            }
        } else {
            let ids = get_strings(item, "assurance_claim_ids");
            if !ids.is_empty() {
                findings.push(finding(
                    "TRP-VR-04",
                    claim_id,
                    "The item carries assurance_claim_ids but no evidence package was provided.",
                ));
            }
        }

        let rendering_class = item
            .get("rendering_class")
            .and_then(Value::as_str)
            .unwrap_or("");
        let status = item
            .get("assurance_status")
            .and_then(Value::as_str)
            .unwrap_or("");
        let evidence_refs = item
            .get("evidence_refs")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let evidence_ids = get_strings(item, "evidence_ids");
        match &evidence_index {
            Some(index) => {
                let mut ref_ids: Vec<String> = Vec::new();
                for reference in &evidence_refs {
                    let id = reference
                        .get("evidence_id")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if !index.evidence.contains(id) {
                        findings.push(finding(
                            "TRP-VR-05",
                            claim_id,
                            &format!(
                                "The evidence id {} does not resolve in the evidence package.",
                                id
                            ),
                        ));
                    }
                    ref_ids.push(id.to_string());
                }
                for id in &evidence_ids {
                    if !index.evidence.contains(id) {
                        findings.push(finding(
                            "TRP-VR-05",
                            claim_id,
                            &format!(
                                "The evidence id {} does not resolve in the evidence package.",
                                id
                            ),
                        ));
                    }
                }
                if evidence_ids != ref_ids {
                    findings.push(finding(
                        "TRP-VR-05",
                        claim_id,
                        "The item evidence_ids do not match the evidence_refs evidence_id list.",
                    ));
                }
            }
            None => {
                if !evidence_refs.is_empty() || !evidence_ids.is_empty() {
                    findings.push(finding(
                        "TRP-VR-05",
                        claim_id,
                        "The item carries evidence references but no evidence package was provided.",
                    ));
                }
            }
        }
        if rendering_class == "claim_statement"
            && EVIDENCE_REQUIRED_STATUSES.contains(&status)
            && evidence_refs.is_empty()
        {
            findings.push(finding(
                "TRP-VR-05",
                claim_id,
                "A claim_statement with a validated or rejected status must carry at least one evidence projection.",
            ));
        }

        let item_status = item.get("assurance_status").and_then(Value::as_str);
        match item_status {
            Some(status) if STATUSES.contains(&status) => {}
            _ => findings.push(finding(
                "TRP-VR-06",
                claim_id,
                "The item assurance_status is outside the eight-status enum.",
            )),
        }
        let item_kind = item.get("claim_kind").and_then(Value::as_str);
        let kind_valid = match item_kind {
            Some(kind) => STATUSES.contains(&kind) || kind == "policy_decision",
            None => false,
        };
        if !kind_valid {
            findings.push(finding(
                "TRP-VR-06",
                claim_id,
                "The item claim_kind is outside the claim class enum.",
            ));
        }
        if let Some(index) = &evidence_index {
            for assurance_id in get_strings(item, "assurance_claim_ids") {
                if let Some(claim) = index.claims.get(&assurance_id) {
                    let claim_status = claim.get("status").and_then(Value::as_str).unwrap_or("");
                    let claim_kind = claim
                        .get("claim_kind")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if item_status != Some(claim_status) {
                        findings.push(finding(
                            "TRP-VR-06",
                            claim_id,
                            &format!(
                                "The item assurance_status {} does not equal the evidence claim status {}.",
                                item_status.unwrap_or(""),
                                claim_status
                            ),
                        ));
                    }
                    if item_kind != Some("policy_decision") && item_kind != Some(claim_kind) {
                        findings.push(finding(
                            "TRP-VR-06",
                            claim_id,
                            &format!(
                                "The item claim_kind {} does not equal the evidence claim claim_kind {}.",
                                item_kind.unwrap_or(""),
                                claim_kind
                            ),
                        ));
                    }
                }
            }
        }
    }

    match report.get("tctl_validation") {
        None => findings.push(finding(
            "TRP-VR-07",
            "tctl_validation",
            "The report tctl_validation is missing.",
        )),
        Some(tctl) => {
            if tctl.as_object().is_none() {
                findings.push(finding(
                    "TRP-VR-07",
                    "tctl_validation",
                    "The report tctl_validation must be an object.",
                ));
            } else {
                let status = tctl.get("status").and_then(Value::as_str);
                if !matches!(status, Some("valid") | Some("invalid")) {
                    findings.push(finding(
                        "TRP-VR-07",
                        "tctl_validation",
                        "The tctl_validation status must be valid or invalid.",
                    ));
                }
                let tctl_findings = tctl
                    .get("findings")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let mut has_error = false;
                for tctl_finding in &tctl_findings {
                    let rule_id = tctl_finding
                        .get("rule_id")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if !TCTL_RULES.contains(&rule_id) {
                        findings.push(finding(
                            "TRP-VR-07",
                            "tctl_validation",
                            &format!(
                                "The TCTL finding rule_id {} is outside the closed enum.",
                                rule_id
                            ),
                        ));
                    }
                    let severity = tctl_finding
                        .get("severity")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let expected = if rule_id == "TCTL-AMBIGUOUS-WORDING" {
                        "warning"
                    } else {
                        "error"
                    };
                    if severity != expected {
                        findings.push(finding(
                            "TRP-VR-07",
                            "tctl_validation",
                            &format!("The TCTL finding {} has the wrong severity.", rule_id),
                        ));
                    }
                    if severity == "error" {
                        has_error = true;
                    }
                }
                let expected_status = if has_error { "invalid" } else { "valid" };
                if status != Some(expected_status) {
                    findings.push(finding(
                        "TRP-VR-07",
                        "tctl_validation",
                        "The tctl_validation status is inconsistent with its findings.",
                    ));
                }
                if status != Some("valid") {
                    findings.push(finding(
                        "TRP-VR-07",
                        "tctl_validation",
                        "The report tctl_validation status is not valid.",
                    ));
                }
            }
        }
    }

    if let Some(coverage_map) = coverage.and_then(Value::as_object) {
        let coverage_status = coverage_map
            .get("coverage_status")
            .and_then(Value::as_str)
            .unwrap_or("");
        let scope_hash = coverage_map.get("scope_hash");
        if let Some(value) = scope_hash {
            if !matches!(value, Value::Null) && !is_digest_record(value) {
                findings.push(finding(
                    "TRP-VR-09",
                    "coverage_summary",
                    "The coverage scope_hash is not a digest record.",
                ));
            }
        }
        let basis = coverage_map.get("coverage_basis");
        if let Some(scope) = basis.and_then(|b| b.get("assurance_package_scope_hash")) {
            if !matches!(scope, Value::Null) && !is_digest_record(scope) {
                findings.push(finding(
                    "TRP-VR-09",
                    "coverage_summary",
                    "The coverage_basis assurance_package_scope_hash is not a digest record.",
                ));
            }
        }
        if coverage_status == "complete" {
            let sem_complete = basis
                .and_then(|b| b.get("semantic_query_coverage"))
                .and_then(Value::as_str)
                == Some("complete");
            let assurance_complete = basis
                .and_then(|b| b.get("assurance_package_coverage"))
                .and_then(Value::as_str)
                == Some("complete");
            let basis_scope = basis.and_then(|b| b.get("assurance_package_scope_hash"));
            let scope_ok =
                scope_hash.map(is_digest_record).unwrap_or(false) && scope_hash == basis_scope;
            if !(sem_complete && assurance_complete && scope_ok) {
                findings.push(finding(
                    "TRP-VR-09",
                    "coverage_summary",
                    "The report states complete coverage without both coverage inputs complete and a matching scope_hash.",
                ));
            }
        }
    }
    for item in &queue_items {
        let claim_id = item
            .get("claim_id")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        if let Some(value) = item.get("coverage").and_then(|c| c.get("scope_hash")) {
            if !matches!(value, Value::Null) && !is_digest_record(value) {
                findings.push(finding(
                    "TRP-VR-09",
                    claim_id,
                    "The item coverage scope_hash is not a digest record.",
                ));
            }
        }
    }

    match report.get("provenance") {
        None => findings.push(finding(
            "TRP-VR-10",
            "provenance",
            "The report provenance is missing.",
        )),
        Some(provenance) => {
            if provenance.as_object().is_none() {
                findings.push(finding(
                    "TRP-VR-10",
                    "provenance",
                    "The report provenance must be an object.",
                ));
            } else {
                if get_str(provenance, "source_revision") != Some(report_source_revision) {
                    findings.push(finding(
                        "TRP-VR-10",
                        "provenance",
                        "The provenance source_revision differs from the report source_revision.",
                    ));
                }
                if provenance.get("tir_hash") != Some(&report_tir_hash) {
                    findings.push(finding(
                        "TRP-VR-10",
                        "provenance",
                        "The provenance tir_hash differs from the report tir_hash.",
                    ));
                }
                if provenance.get("evidence_package_hash") != report.get("assurance_package_hash") {
                    findings.push(finding(
                        "TRP-VR-10",
                        "provenance",
                        "The provenance evidence_package_hash differs from assurance_package_hash.",
                    ));
                }
                let provenance_tir_version =
                    get_str(provenance, "tir_schema_version").unwrap_or("");
                if !crate::generate::TIR_VERSIONS.contains(&provenance_tir_version) {
                    findings.push(finding(
                        "TRP-VR-10",
                        "provenance",
                        "The provenance tir_schema_version must be a supported TIR schema version (0.0.7, 0.0.8 or 0.0.9).",
                    ));
                }
                let tctl = report.get("tctl_validation");
                let prov_registry_version = provenance
                    .get("tctl_registry")
                    .and_then(|r| r.get("registry_version"))
                    .and_then(Value::as_str);
                let tctl_registry_version = tctl
                    .and_then(|t| t.get("registry_version"))
                    .and_then(Value::as_str);
                if prov_registry_version != tctl_registry_version {
                    findings.push(finding(
                        "TRP-VR-10",
                        "provenance",
                        "The provenance tctl_registry.registry_version differs from tctl_validation.registry_version.",
                    ));
                }
                if provenance.get("validator_version").and_then(Value::as_str)
                    != tctl
                        .and_then(|t| t.get("validator_version"))
                        .and_then(Value::as_str)
                {
                    findings.push(finding(
                        "TRP-VR-10",
                        "provenance",
                        "The provenance validator_version differs from tctl_validation.validator_version.",
                    ));
                }
                match provenance.get("generated_from").and_then(Value::as_array) {
                    Some(items) => {
                        let values: Vec<String> = items
                            .iter()
                            .filter_map(|item| item.as_str().map(|s| s.to_string()))
                            .collect();
                        let allowed =
                            ["tir", "evidence_package", "semantic_query", "tctl_registry"];
                        let unique: BTreeSet<String> = values.iter().cloned().collect();
                        let all_allowed = values.iter().all(|v| allowed.contains(&v.as_str()));
                        if values.is_empty()
                            || unique.len() != values.len()
                            || values.len() != items.len()
                            || !all_allowed
                            || !unique.contains("tir")
                        {
                            findings.push(finding(
                                "TRP-VR-10",
                                "provenance",
                                "The provenance generated_from must be a non-empty unique subset that contains tir.",
                            ));
                        }
                    }
                    None => findings.push(finding(
                        "TRP-VR-10",
                        "provenance",
                        "The provenance generated_from must be an array.",
                    )),
                }
                let template_id = get_str(provenance, "template_id").unwrap_or("");
                let template_version = get_str(provenance, "template_version").unwrap_or("");
                if template_id.is_empty() || template_version.is_empty() {
                    findings.push(finding(
                        "TRP-VR-10",
                        "provenance",
                        "The provenance template_id and template_version must be present.",
                    ));
                }
                if provenance.get("report_content_hash").is_none()
                    || !provenance
                        .get("report_content_hash")
                        .map(is_digest_record)
                        .unwrap_or(false)
                {
                    findings.push(finding(
                        "TRP-VR-10",
                        "provenance",
                        "The provenance report_content_hash is missing or not a digest record.",
                    ));
                }
                for item in &queue_items {
                    let claim_id = item
                        .get("claim_id")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown");
                    let rendering_class = item
                        .get("rendering_class")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let item_template_id = item
                        .get("rendered")
                        .and_then(|r| r.get("template_id"))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let item_template_version = item
                        .get("rendered")
                        .and_then(|r| r.get("template_version"))
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if !template_compatible(
                        template_id,
                        template_version,
                        item_template_id,
                        item_template_version,
                        rendering_class,
                    ) {
                        findings.push(finding(
                            "TRP-VR-10",
                            claim_id,
                            "The queue item rendered template does not match the report provenance template.",
                        ));
                    }
                }
            }
        }
    }
    if !is_digest_record(&report_tir_hash) {
        findings.push(finding(
            "TRP-VR-10",
            "tir_hash",
            "The report tir_hash is not a digest record.",
        ));
    }
    match report.get("assurance_package_hash") {
        Some(value) if is_digest_record(value) => {}
        _ => findings.push(finding(
            "TRP-VR-10",
            "assurance_package_hash",
            "The report assurance_package_hash is not a digest record.",
        )),
    }

    if !skip_hash {
        match report_content_hash(report) {
            Ok(expected) => {
                if report.get("report_content_hash") != Some(&expected) {
                    findings.push(finding(
                        "TRP-VR-11",
                        "report_content_hash",
                        "The recomputed report_content_hash differs from the recorded top-level value.",
                    ));
                }
                if report
                    .get("provenance")
                    .and_then(|p| p.get("report_content_hash"))
                    != Some(&expected)
                {
                    findings.push(finding(
                        "TRP-VR-11",
                        "provenance",
                        "The provenance report_content_hash differs from the recomputed top-level hash.",
                    ));
                }
            }
            Err(error) => findings.push(finding(
                "TRP-VR-11",
                "report_content_hash",
                &format!("The report_content_hash could not be recomputed: {}", error),
            )),
        }
    }

    match report.get("semantic_diff") {
        None => findings.push(finding(
            "TRP-VR-12",
            "semantic_diff",
            "The report semantic_diff is missing.",
        )),
        Some(diff) => {
            if diff.as_object().is_none() {
                findings.push(finding(
                    "TRP-VR-12",
                    "semantic_diff",
                    "The report semantic_diff must be an object.",
                ));
            } else {
                let semantic_changes = diff
                    .get("semantic_changes")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let textual_changes = diff
                    .get("textual_changes")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let mut entry_ids: BTreeSet<String> = BTreeSet::new();
                for entry in &semantic_changes {
                    let entry_id = entry.get("entry_id").and_then(Value::as_str).unwrap_or("");
                    if !entry_ids.insert(entry_id.to_string()) {
                        findings.push(finding(
                            "TRP-VR-12",
                            "semantic_diff",
                            &format!(
                                "The diff entry_id {} repeats across change arrays.",
                                entry_id
                            ),
                        ));
                    }
                    let change_kind = entry
                        .get("change_kind")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if !SEMANTIC_KINDS.contains(&change_kind) {
                        findings.push(finding(
                            "TRP-VR-12",
                            "semantic_diff",
                            &format!(
                                "The semantic change_kind {} is outside the semantic enum.",
                                change_kind
                            ),
                        ));
                    }
                    match entry.get("fact_classes").and_then(Value::as_array) {
                        Some(items) if !items.is_empty() => {
                            let mut seen: BTreeSet<String> = BTreeSet::new();
                            let mut all_ok = true;
                            for item in items {
                                match item.as_str() {
                                    Some(class) => {
                                        if !FACT_CLASSES.contains(&class)
                                            || !seen.insert(class.to_string())
                                        {
                                            all_ok = false;
                                        }
                                    }
                                    None => all_ok = false,
                                }
                            }
                            if !all_ok {
                                findings.push(finding(
                                    "TRP-VR-12",
                                    "semantic_diff",
                                    "The semantic entry fact_classes must be a unique subset of the seven fact classes.",
                                ));
                            }
                        }
                        _ => findings.push(finding(
                            "TRP-VR-12",
                            "semantic_diff",
                            "The semantic entry fact_classes must be a non-empty array.",
                        )),
                    }
                    let symbol_change = entry
                        .get("symbol_change")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    let before = entry.get("before").unwrap_or(&Value::Null);
                    let after = entry.get("after").unwrap_or(&Value::Null);
                    let before_claim = entry.get("before_claim_id").unwrap_or(&Value::Null);
                    let after_claim = entry.get("after_claim_id").unwrap_or(&Value::Null);
                    match symbol_change {
                        "added" => {
                            if !matches!(before, Value::Null)
                                || !matches!(before_claim, Value::Null)
                            {
                                findings.push(finding(
                                    "TRP-VR-12",
                                    entry_id,
                                    "An added symbol entry requires before null and before_claim_id null.",
                                ));
                            }
                        }
                        "removed" => {
                            if !matches!(after, Value::Null) || !matches!(after_claim, Value::Null)
                            {
                                findings.push(finding(
                                    "TRP-VR-12",
                                    entry_id,
                                    "A removed symbol entry requires after null and after_claim_id null.",
                                ));
                            }
                        }
                        "changed" => {
                            if matches!(before, Value::Null) || matches!(after, Value::Null) {
                                findings.push(finding(
                                    "TRP-VR-12",
                                    entry_id,
                                    "A changed symbol entry requires both before and after snapshots.",
                                ));
                            }
                        }
                        _ => findings.push(finding(
                            "TRP-VR-12",
                            entry_id,
                            "The semantic entry symbol_change is outside the closed enum.",
                        )),
                    }
                }
                for entry in &textual_changes {
                    let entry_id = entry.get("entry_id").and_then(Value::as_str).unwrap_or("");
                    if !entry_ids.insert(entry_id.to_string()) {
                        findings.push(finding(
                            "TRP-VR-12",
                            "semantic_diff",
                            &format!(
                                "The diff entry_id {} repeats across change arrays.",
                                entry_id
                            ),
                        ));
                    }
                    let change_kind = entry
                        .get("change_kind")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    if !TEXTUAL_KINDS.contains(&change_kind) {
                        findings.push(finding(
                            "TRP-VR-12",
                            "semantic_diff",
                            &format!(
                                "The textual change_kind {} is outside the textual enum.",
                                change_kind
                            ),
                        ));
                    }
                    if change_kind == "wording_only_change"
                        && entry.get("semantic_equivalent") != Some(&Value::Bool(true))
                    {
                        findings.push(finding(
                            "TRP-VR-12",
                            entry_id,
                            "A wording_only_change entry must set semantic_equivalent true.",
                        ));
                    }
                }
                let baseline = diff.get("baseline").and_then(Value::as_str).unwrap_or("");
                if baseline == "none" {
                    if !matches!(diff.get("before"), Some(Value::Null))
                        || !semantic_changes.is_empty()
                        || !textual_changes.is_empty()
                        || diff.get("semantic_equivalent") != Some(&Value::Bool(true))
                    {
                        findings.push(finding(
                            "TRP-VR-12",
                            "semantic_diff",
                            "A baseline none diff must have before null, empty arrays and semantic_equivalent true.",
                        ));
                    }
                } else if baseline != "prior_reviewed_revision" {
                    findings.push(finding(
                        "TRP-VR-12",
                        "semantic_diff",
                        "The semantic_diff baseline must be none or prior_reviewed_revision.",
                    ));
                }
            }
        }
    }

    for item in &queue_items {
        let claim_id = item
            .get("claim_id")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        if let Some(refs) = item.get("evidence_refs").and_then(Value::as_array) {
            for reference in refs {
                let retrieval_status = reference
                    .get("retrieval_status")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let output_digest = reference.get("output_digest").unwrap_or(&Value::Null);
                let attempt = reference.get("retrieval_attempt").unwrap_or(&Value::Null);
                match retrieval_status {
                    "present" => {
                        if !is_digest_record(output_digest)
                            || attempt.as_object().is_none()
                            || attempt.get("error_class").and_then(Value::as_str) != Some("none")
                        {
                            findings.push(finding(
                                "TRP-VR-13",
                                claim_id,
                                "A present evidence projection requires an output_digest and a retrieval_attempt with error_class none.",
                            ));
                        }
                    }
                    "unretrievable" => {
                        let error_ok = attempt
                            .get("error_class")
                            .and_then(Value::as_str)
                            .map(|c| RETRIEVAL_ERRORS.contains(&c))
                            .unwrap_or(false);
                        if !is_digest_record(output_digest)
                            || attempt.as_object().is_none()
                            || !error_ok
                        {
                            findings.push(finding(
                                "TRP-VR-13",
                                claim_id,
                                "An unretrievable evidence projection requires an output_digest and a retrieval error class.",
                            ));
                        }
                    }
                    "absent" => {
                        if !matches!(output_digest, Value::Null)
                            || !matches!(attempt, Value::Null)
                        {
                            findings.push(finding(
                                "TRP-VR-13",
                                claim_id,
                                "An absent evidence projection requires null output_digest and null retrieval_attempt.",
                            ));
                        }
                    }
                    _ => findings.push(finding(
                        "TRP-VR-13",
                        claim_id,
                        "The evidence projection retrieval_status is outside the three-state vocabulary.",
                    )),
                }
                if let Some(attempt_obj) = attempt.as_object() {
                    if let Some(attempted_at) = attempt_obj.get("attempted_at") {
                        if !is_timestamp_record(attempted_at) {
                            findings.push(finding(
                                "TRP-VR-13",
                                claim_id,
                                "The retrieval_attempt attempted_at is not a timestamp record.",
                            ));
                        }
                    }
                }
            }
        }
    }

    match report.get("review") {
        None => findings.push(finding(
            "TRP-VR-14",
            "review",
            "The report review block is missing.",
        )),
        Some(review) => {
            let state = review.get("state").and_then(Value::as_str).unwrap_or("");
            if !["draft", "needs_review", "reviewed", "rejected"].contains(&state) {
                findings.push(finding(
                    "TRP-VR-14",
                    "review",
                    "The review state is outside the closed enum.",
                ));
            }
            let required_reviews = review
                .get("required_reviews")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut all_satisfied = true;
            for requirement in &required_reviews {
                let requirement_id = requirement
                    .get("requirement_id")
                    .and_then(Value::as_str)
                    .unwrap_or("review");
                if requirement.get("reviewer_kind").and_then(Value::as_str) != Some("human") {
                    findings.push(finding(
                        "TRP-VR-14",
                        requirement_id,
                        "A required review reviewer_kind must be human.",
                    ));
                }
                let scope = requirement
                    .get("scope")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let claim_ids = requirement
                    .get("claim_ids")
                    .and_then(Value::as_array)
                    .map(|a| a.len())
                    .unwrap_or(0);
                match scope {
                    "whole_report" if claim_ids == 0 => {}
                    "claim_subset" if claim_ids > 0 => {}
                    _ => findings.push(finding(
                        "TRP-VR-14",
                        requirement_id,
                        "The required review scope and claim_ids combination is invalid.",
                    )),
                }
                let satisfied = requirement
                    .get("satisfied_by")
                    .and_then(Value::as_array)
                    .map(|a| !a.is_empty())
                    .unwrap_or(false);
                if !satisfied {
                    all_satisfied = false;
                }
            }
            if state == "reviewed" {
                let decisions = review
                    .get("decision_ids")
                    .and_then(Value::as_array)
                    .map(|a| !a.is_empty())
                    .unwrap_or(false);
                if !all_satisfied {
                    findings.push(finding(
                        "TRP-VR-14",
                        "review",
                        "The review state reviewed requires every required review to be satisfied.",
                    ));
                }
                if !decisions {
                    findings.push(finding(
                        "TRP-VR-14",
                        "review",
                        "The review state reviewed requires per-claim decision_ids; the translator cannot approve a report.",
                    ));
                }
            }
        }
    }

    for item in &queue_items {
        let claim_id = item
            .get("claim_id")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        if let Some(confidence) = item.get("translation_confidence") {
            let level = confidence
                .get("level")
                .and_then(Value::as_str)
                .unwrap_or("");
            if confidence.as_object().is_none() || !["low", "medium", "high"].contains(&level) {
                findings.push(finding(
                    "TRP-VR-15",
                    claim_id,
                    "The translation_confidence level must be low, medium or high.",
                ));
            }
        }
        let status = item
            .get("assurance_status")
            .and_then(Value::as_str)
            .unwrap_or("");
        let statement = item.get("statement").and_then(Value::as_str).unwrap_or("");
        if (status == "unknown" || status == "assumed")
            && (contains_substring_ci(statement, "is established that")
                || contains_substring_ci(statement, "the verifier established"))
        {
            findings.push(finding(
                "TRP-VR-15",
                claim_id,
                "A statement with unknown or assumed status must not be worded as established.",
            ));
        }
    }

    let prov_template_id = report
        .get("provenance")
        .and_then(|p| p.get("template_id"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let prov_template_version = report
        .get("provenance")
        .and_then(|p| p.get("template_version"))
        .and_then(Value::as_str)
        .unwrap_or("");
    for item in &queue_items {
        let claim_id = item
            .get("claim_id")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        let rendering_class = item
            .get("rendering_class")
            .and_then(Value::as_str)
            .unwrap_or("");
        match item.get("rendered").and_then(Value::as_object) {
            None => findings.push(finding(
                "TRP-VR-16",
                claim_id,
                "The queue item rendered provenance is missing or not an object.",
            )),
            Some(rendered) => {
                let template_id = rendered.get("template_id").and_then(Value::as_str);
                let template_version = rendered.get("template_version").and_then(Value::as_str);
                let claim_ids = rendered
                    .get("claim_ids")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let contains_self = claim_ids
                    .iter()
                    .any(|id| id.as_str() == item.get("claim_id").and_then(Value::as_str));
                if template_id.map(|s| s.is_empty()).unwrap_or(true)
                    || template_version.map(|s| s.is_empty()).unwrap_or(true)
                    || claim_ids.is_empty()
                    || !contains_self
                {
                    findings.push(finding(
                        "TRP-VR-16",
                        claim_id,
                        "The queue item rendered provenance must carry template_id, template_version and claim_ids containing the item claim_id.",
                    ));
                }
                if let (Some(template_id), Some(template_version)) = (template_id, template_version)
                {
                    if !template_compatible(
                        prov_template_id,
                        prov_template_version,
                        template_id,
                        template_version,
                        rendering_class,
                    ) {
                        findings.push(finding(
                            "TRP-VR-16",
                            claim_id,
                            "The queue item rendered template does not match the report provenance template.",
                        ));
                    }
                }
            }
        }
    }

    let mut union_assumptions: BTreeSet<String> = BTreeSet::new();
    for item in &queue_items {
        let claim_id = item
            .get("claim_id")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        for id in get_strings(item, "assumption_ids") {
            union_assumptions.insert(id.clone());
            if let Some(index) = &evidence_index {
                if !index.assumptions.contains(&id) {
                    findings.push(finding(
                        "TRP-VR-17",
                        claim_id,
                        &format!(
                            "The assumption id {} does not resolve in the evidence package.",
                            id
                        ),
                    ));
                }
            } else {
                findings.push(finding(
                    "TRP-VR-17",
                    claim_id,
                    "The item carries assumption_ids but no evidence package was provided.",
                ));
            }
        }
    }
    match report.get("assumptions").and_then(Value::as_array) {
        Some(items) => {
            let report_assumptions: Vec<String> = items
                .iter()
                .filter_map(|item| item.as_str().map(|s| s.to_string()))
                .collect();
            let sorted_unique: BTreeSet<String> = report_assumptions.iter().cloned().collect();
            let mut sorted_vec = report_assumptions.clone();
            sorted_vec.sort();
            let is_sorted_unique = sorted_vec == report_assumptions
                && sorted_unique.len() == report_assumptions.len()
                && report_assumptions.len() == items.len();
            if !is_sorted_unique || sorted_unique != union_assumptions {
                findings.push(finding(
                    "TRP-VR-17",
                    "assumptions",
                    "The report assumptions must be the sorted unique union of queue item assumption_ids.",
                ));
            }
        }
        None => findings.push(finding(
            "TRP-VR-17",
            "assumptions",
            "The report assumptions member must be an array.",
        )),
    }

    match report.get("summary").and_then(Value::as_object) {
        None => findings.push(finding(
            "TRP-VR-18",
            "summary",
            "The report summary is missing or not an object.",
        )),
        Some(summary) => {
            let total_i64 = report
                .get("total_claim_count")
                .and_then(Value::as_i64)
                .unwrap_or(-1);
            let queue_len = queue_items.len() as i64;
            let summary_total = summary
                .get("total_claim_count")
                .and_then(Value::as_i64)
                .unwrap_or(-1);
            if total_i64 != queue_len || summary_total != queue_len {
                findings.push(finding(
                    "TRP-VR-18",
                    "summary",
                    "The total_claim_count must equal summary.total_claim_count and queue_items.len().",
                ));
            }
            if (total_i64 >= 0 && total_i64 != queue_len)
                || (summary_total >= 0 && summary_total != queue_len)
            {
                findings.push(finding(
                    "TRP-VR-19",
                    "queue_items",
                    "A rendered page view must not remove a material claim from queue_items: total_claim_count must equal queue_items.len().",
                ));
            }
            let mut expected_status: BTreeMap<&str, i64> =
                STATUSES.iter().map(|status| (*status, 0)).collect();
            for item in &queue_items {
                if let Some(status) = item.get("assurance_status").and_then(Value::as_str) {
                    if let Some(count) = expected_status.get_mut(status) {
                        *count += 1;
                    }
                }
            }
            match summary.get("counts_by_status").and_then(Value::as_object) {
                None => findings.push(finding(
                    "TRP-VR-18",
                    "summary",
                    "The summary counts_by_status must be an object.",
                )),
                Some(counts) => {
                    let mut sum = 0i64;
                    for status in STATUSES {
                        match counts.get(status).and_then(Value::as_i64) {
                            Some(count) if count >= 0 => {
                                sum += count;
                                if count != expected_status[status] {
                                    findings.push(finding(
                                        "TRP-VR-18",
                                        "summary",
                                        &format!("The summary count for status {} does not match queue_items.", status),
                                    ));
                                }
                            }
                            _ => findings.push(finding(
                                "TRP-VR-18",
                                "summary",
                                &format!("The summary counts_by_status is missing or has an invalid count for {}.", status),
                            )),
                        }
                    }
                    if sum != queue_len {
                        findings.push(finding(
                            "TRP-VR-18",
                            "summary",
                            "The summary counts_by_status sum does not equal total_claim_count.",
                        ));
                    }
                }
            }
            let mut expected_coverage: BTreeMap<&str, i64> =
                ["complete", "partial", "unknown", "not_applicable"]
                    .iter()
                    .map(|state| (*state, 0))
                    .collect();
            for item in &queue_items {
                if let Some(status) = item
                    .get("coverage")
                    .and_then(|c| c.get("status"))
                    .and_then(Value::as_str)
                {
                    if let Some(count) = expected_coverage.get_mut(status) {
                        *count += 1;
                    }
                }
            }
            match summary.get("counts_by_coverage").and_then(Value::as_object) {
                None => findings.push(finding(
                    "TRP-VR-18",
                    "summary",
                    "The summary counts_by_coverage must be an object.",
                )),
                Some(counts) => {
                    for state in ["complete", "partial", "unknown", "not_applicable"] {
                        match counts.get(state).and_then(Value::as_i64) {
                            Some(count) if count >= 0 && count == expected_coverage[state] => {}
                            _ => findings.push(finding(
                                "TRP-VR-18",
                                "summary",
                                &format!(
                                    "The summary count for coverage {} does not match queue_items.",
                                    state
                                ),
                            )),
                        }
                    }
                }
            }
            match summary.get("counts_by_domain").and_then(Value::as_array) {
                None => findings.push(finding(
                    "TRP-VR-18",
                    "summary",
                    "The summary counts_by_domain must be an array.",
                )),
                Some(items) => {
                    let mut sum = 0i64;
                    for entry in items {
                        let domain = entry.get("domain").and_then(Value::as_str).unwrap_or("");
                        let count = entry.get("count").and_then(Value::as_i64);
                        if !DATA_DOMAINS.contains(&domain) || count.map(|c| c < 0).unwrap_or(true) {
                            findings.push(finding(
                                "TRP-VR-18",
                                "summary",
                                "The summary counts_by_domain entry has an invalid domain or count.",
                            ));
                        } else {
                            sum += count.unwrap_or(0);
                        }
                    }
                    if sum != queue_len {
                        findings.push(finding(
                            "TRP-VR-18",
                            "summary",
                            "The summary counts_by_domain sum does not equal total_claim_count.",
                        ));
                    }
                }
            }
            let mut expected_severity: BTreeMap<String, i64> = BTreeMap::new();
            for item in &queue_items {
                let label = item
                    .get("severity")
                    .and_then(Value::as_str)
                    .unwrap_or("unspecified")
                    .to_string();
                *expected_severity.entry(label).or_insert(0) += 1;
            }
            match summary.get("counts_by_severity").and_then(Value::as_array) {
                None => findings.push(finding(
                    "TRP-VR-18",
                    "summary",
                    "The summary counts_by_severity must be an array.",
                )),
                Some(items) => {
                    let mut actual: BTreeMap<String, i64> = BTreeMap::new();
                    let mut ok = true;
                    for entry in items {
                        let label = entry.get("label").and_then(Value::as_str).unwrap_or("");
                        let count = entry.get("count").and_then(Value::as_i64);
                        if label.is_empty() || count.map(|c| c < 0).unwrap_or(true) {
                            ok = false;
                        } else {
                            let label = label.to_string();
                            let count = count.unwrap_or(0);
                            *actual.entry(label).or_insert(0) += count;
                        }
                    }
                    if !ok || actual != expected_severity {
                        findings.push(finding(
                            "TRP-VR-18",
                            "summary",
                            "The summary counts_by_severity does not match queue_items.",
                        ));
                    }
                }
            }
            let report_omitted = report
                .get("omitted_claim_count")
                .and_then(Value::as_i64)
                .unwrap_or(-1);
            let summary_omitted = summary
                .get("omitted_claim_count")
                .and_then(Value::as_i64)
                .unwrap_or(-1);
            if report_omitted != summary_omitted || report_omitted < 0 {
                findings.push(finding(
                    "TRP-VR-18",
                    "summary",
                    "The report omitted_claim_count must equal summary.omitted_claim_count.",
                ));
            }
        }
    }

    match report.get("page_size").and_then(Value::as_i64) {
        Some(size) if size >= 1 => {}
        _ => findings.push(finding(
            "TRP-VR-19",
            "page_size",
            "The report page_size must be an integer greater than or equal to 1.",
        )),
    }
    match report.get("ordering").and_then(Value::as_str) {
        Some("claim_id_ascending") | Some("section_order") => {}
        _ => findings.push(finding(
            "TRP-VR-19",
            "ordering",
            "The report ordering must be claim_id_ascending or section_order.",
        )),
    }
    match report.get("large_report_threshold").and_then(Value::as_i64) {
        Some(threshold) if threshold >= 1 => {}
        _ => findings.push(finding(
            "TRP-VR-19",
            "large_report_threshold",
            "The report large_report_threshold must be an integer greater than or equal to 1.",
        )),
    }
    match report.get("cursor") {
        Some(Value::Null) => {}
        Some(Value::String(text)) if !text.is_empty() => {}
        _ => findings.push(finding(
            "TRP-VR-19",
            "cursor",
            "The report cursor must be null or a non-empty string.",
        )),
    }

    if include_embedded_validation {
        match report.get("validation") {
            None => findings.push(finding(
                "TRP-VR-08",
                "validation",
                "The report validation is missing.",
            )),
            Some(validation) => {
                if validation.as_object().is_none() {
                    findings.push(finding(
                        "TRP-VR-08",
                        "validation",
                        "The report validation must be an object.",
                    ));
                } else {
                    let status = validation.get("status").and_then(Value::as_str);
                    let invalid_reason = validation.get("invalid_reason");
                    let embedded_findings = validation
                        .get("findings")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    let embedded_has_error = embedded_findings
                        .iter()
                        .any(|f| f.get("severity").and_then(Value::as_str) == Some("error"));
                    let fresh_has_error = findings
                        .iter()
                        .any(|f| f.get("severity").and_then(Value::as_str) == Some("error"));
                    match status {
                        Some("valid") => {
                            let reason_null = matches!(invalid_reason, Some(Value::Null));
                            if embedded_has_error || !reason_null || fresh_has_error {
                                findings.push(finding(
                                    "TRP-VR-08",
                                    "validation",
                                    "The embedded validation says valid but error findings exist or invalid_reason is not null.",
                                ));
                            }
                        }
                        Some("invalid") => {
                            let reason_ok = invalid_reason
                                .and_then(Value::as_str)
                                .map(|s| !s.is_empty())
                                .unwrap_or(false);
                            if !reason_ok {
                                findings.push(finding(
                                    "TRP-VR-08",
                                    "validation",
                                    "The embedded validation says invalid without a non-empty invalid_reason.",
                                ));
                            }
                        }
                        _ => findings.push(finding(
                            "TRP-VR-08",
                            "validation",
                            "The embedded validation status must be valid or invalid.",
                        )),
                    }
                }
            }
        }
    }

    finish_validation(findings)
}

fn template_compatible(
    prov_id: &str,
    prov_version: &str,
    item_id: &str,
    item_version: &str,
    rendering_class: &str,
) -> bool {
    if prov_id.is_empty() || prov_version.is_empty() {
        return false;
    }
    if item_version != prov_version {
        return false;
    }
    if item_id == prov_id {
        return true;
    }
    match rendering_class {
        "claim_statement" => {
            prov_id == "tpl.claim_status_statement.v1"
                && (item_id == "tpl.claim_status_statement.v1"
                    || item_id == "tpl.tir_symbol_fact.v1")
        }
        "evidence_digest" => {
            prov_id == "tpl.claim_status_statement.v1" && item_id == "tpl.evidence_digest.v1"
        }
        _ => false,
    }
}

fn finish_validation(mut findings: Vec<Value>) -> Value {
    findings.sort_by(|a, b| {
        let ka = (
            a.get("rule_id").and_then(Value::as_str).unwrap_or(""),
            a.get("subject").and_then(Value::as_str).unwrap_or(""),
            a.get("message").and_then(Value::as_str).unwrap_or(""),
        );
        let kb = (
            b.get("rule_id").and_then(Value::as_str).unwrap_or(""),
            b.get("subject").and_then(Value::as_str).unwrap_or(""),
            b.get("message").and_then(Value::as_str).unwrap_or(""),
        );
        ka.cmp(&kb)
    });
    let has_error = findings
        .iter()
        .any(|finding| finding.get("severity").and_then(Value::as_str) == Some("error"));
    let invalid_reason = if has_error {
        findings
            .first()
            .and_then(|finding| finding.get("message").and_then(Value::as_str))
            .map(|s| Value::String(s.to_string()))
            .unwrap_or(Value::Null)
    } else {
        Value::Null
    };
    let mut map = BTreeMap::new();
    map.insert("validator_version".to_string(), string(VALIDATOR_VERSION));
    map.insert(
        "status".to_string(),
        string(if has_error { "invalid" } else { "valid" }),
    );
    map.insert("invalid_reason".to_string(), invalid_reason);
    map.insert("findings".to_string(), Value::Array(findings));
    Value::Object(map)
}

pub fn validate_report(report: &Value, evidence: Option<&Value>, registry: &Value) -> Value {
    validate_report_with_flags(report, evidence, registry, true, false)
}

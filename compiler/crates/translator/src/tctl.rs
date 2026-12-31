use std::collections::{BTreeMap, BTreeSet};

use themis_tir::json::Value;

use crate::util::{contains_substring_ci, is_digest_record, obj, string, whole_word_contains};
use crate::{STATUSES, VALIDATOR_VERSION};

pub const REGISTRY_ID: &str = "themis-tctl-terminology";
pub const REGISTRY_PATH: &str = "spec/tctl/terminology-registry.json";

const COVERAGE_KEYS: [&str; 12] = [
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

const UNKNOWN_TERMS: [&str; 6] = [
    "safe",
    "secure",
    "fast",
    "certified",
    "bulletproof",
    "trustworthy",
];

const STATUS_WORDING: [&str; 8] = [
    "fully verified",
    "guaranteed",
    "proven to be safe",
    "safe because",
    "no issue found",
    "passed by default",
    "trivially satisfied",
    "error observed",
];

fn tctl_finding(
    rule_id: &str,
    subject: &str,
    message: &str,
    location: &str,
    term_id: Option<&str>,
    registry_version: Option<&str>,
) -> Value {
    let slug = rule_id.strip_prefix("TCTL-").unwrap_or(rule_id);
    let severity = if rule_id == "TCTL-AMBIGUOUS-WORDING" {
        "warning"
    } else {
        "error"
    };
    let mut entries = vec![
        ("rule_id", string(rule_id)),
        ("severity", string(severity)),
        ("subject", string(subject)),
        ("message_id", Value::String(format!("TCTL.MSG.{}", slug))),
        ("message", string(message)),
        ("location", string(location)),
    ];
    if let Some(term_id) = term_id {
        entries.push(("term_id", string(term_id)));
    }
    if let Some(version) = registry_version {
        entries.push(("registry_version", string(version)));
    }
    obj(entries)
}

fn sort_findings(findings: &mut [Value]) {
    findings.sort_by(|a, b| {
        let ka = (
            a.get("rule_id").and_then(Value::as_str).unwrap_or(""),
            a.get("subject").and_then(Value::as_str).unwrap_or(""),
            a.get("location").and_then(Value::as_str).unwrap_or(""),
        );
        let kb = (
            b.get("rule_id").and_then(Value::as_str).unwrap_or(""),
            b.get("subject").and_then(Value::as_str).unwrap_or(""),
            b.get("location").and_then(Value::as_str).unwrap_or(""),
        );
        ka.cmp(&kb)
    });
}

fn valid_term_id(value: &str) -> bool {
    let Some(rest) = value.strip_prefix("TCTL-TERM-") else {
        return false;
    };
    rest.len() == 3 && rest.bytes().all(|b| b.is_ascii_digit())
}

pub fn validate_tctl_registry(registry: &Value) -> Vec<Value> {
    let mut findings = Vec::new();
    let subject = registry
        .get("path")
        .and_then(Value::as_str)
        .filter(|p| !p.is_empty())
        .unwrap_or(REGISTRY_PATH)
        .to_string();
    let Some(map) = registry.as_object() else {
        findings.push(tctl_finding(
            "TCTL-REG-JSON",
            &subject,
            "The terminology registry is not a JSON object.",
            "registry",
            None,
            None,
        ));
        sort_findings(&mut findings);
        return findings;
    };
    let version = map
        .get("schema_version")
        .and_then(Value::as_str)
        .unwrap_or("0.0.0")
        .to_string();
    let required_top = [
        "path",
        "owner",
        "registry_id",
        "schema_version",
        "updated",
        "changelog",
        "terms",
    ];
    for field in required_top {
        if !map.contains_key(field) {
            findings.push(tctl_finding(
                "TCTL-REG-FIELD",
                &subject,
                &format!(
                    "The terminology registry is missing required field {}.",
                    field
                ),
                &format!("registry.{}", field),
                None,
                Some(&version),
            ));
        }
    }
    let terms = match map.get("terms") {
        Some(Value::Array(items)) => items.clone(),
        Some(_) => {
            findings.push(tctl_finding(
                "TCTL-REG-FIELD",
                &subject,
                "The terminology registry terms member is not an array.",
                "registry.terms",
                None,
                Some(&version),
            ));
            Vec::new()
        }
        None => Vec::new(),
    };
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    for (index, term) in terms.iter().enumerate() {
        let term_id = term.get("term_id").and_then(Value::as_str);
        let term_subject = term_id
            .filter(|id| valid_term_id(id))
            .map(|id| id.to_string())
            .unwrap_or_else(|| subject.clone());
        let term_location = format!("terms[{}]", index);
        let Some(term_map) = term.as_object() else {
            findings.push(tctl_finding(
                "TCTL-REG-FIELD",
                &term_subject,
                "A terminology registry term is not an object.",
                &term_location,
                None,
                Some(&version),
            ));
            continue;
        };
        let required_fields = [
            "term_id",
            "canonical_term",
            "allowed_variants",
            "prohibited_terms",
            "related_terms",
            "example",
            "status",
            "since",
        ];
        for field in required_fields {
            if !term_map.contains_key(field) {
                findings.push(tctl_finding(
                    "TCTL-REG-FIELD",
                    &term_subject,
                    &format!(
                        "The terminology registry term is missing required field {}.",
                        field
                    ),
                    &format!("{}.{}", term_location, field),
                    None,
                    Some(&version),
                ));
            }
        }
        let definition_ok = term_map
            .get("definition")
            .and_then(Value::as_str)
            .map(|d| !d.is_empty())
            .unwrap_or(false);
        if !definition_ok {
            findings.push(tctl_finding(
                "TCTL-REG-DEFINITION",
                &term_subject,
                "The terminology registry term has no definition.",
                &format!("{}.definition", term_location),
                None,
                Some(&version),
            ));
        }
        if let Some(id) = term_id {
            if !seen_ids.insert(id.to_string()) {
                findings.push(tctl_finding(
                    "TCTL-REG-DUPLICATE-ID",
                    &term_subject,
                    &format!("The term_id {} is not unique.", id),
                    &format!("{}.term_id", term_location),
                    None,
                    Some(&version),
                ));
            }
        }
        let status = term_map.get("status").and_then(Value::as_str);
        match status {
            Some("active") | Some("deprecated") => {}
            _ => {
                findings.push(tctl_finding(
                    "TCTL-REG-STATUS",
                    &term_subject,
                    "The terminology registry term status is not active or deprecated.",
                    &format!("{}.status", term_location),
                    None,
                    Some(&version),
                ));
            }
        }
        if status == Some("deprecated") {
            let has_since = term_map
                .get("deprecated_since")
                .and_then(Value::as_str)
                .map(|s| !s.is_empty())
                .unwrap_or(false);
            if !has_since {
                findings.push(tctl_finding(
                    "TCTL-REG-DEPRECATED-SINCE",
                    &term_subject,
                    "A deprecated term has no deprecated_since value.",
                    &format!("{}.deprecated_since", term_location),
                    None,
                    Some(&version),
                ));
            }
        }
    }
    let changelog_has_version = match map.get("changelog") {
        Some(Value::Array(entries)) => entries.iter().any(|entry| {
            entry.get("schema_version").and_then(Value::as_str) == Some(version.as_str())
        }),
        _ => false,
    };
    if !changelog_has_version {
        findings.push(tctl_finding(
            "TCTL-REG-CHANGELOG",
            &subject,
            &format!(
                "The terminology registry schema_version {} has no matching changelog entry.",
                version
            ),
            "registry.changelog",
            None,
            Some(&version),
        ));
    }
    sort_findings(&mut findings);
    findings
}

fn registry_version(registry: &Value) -> String {
    registry
        .get("schema_version")
        .and_then(Value::as_str)
        .unwrap_or("0.0.0")
        .to_string()
}

fn registry_terms(registry: &Value) -> Vec<Value> {
    registry
        .get("terms")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn registry_lookup_term(registry: &Value, canonical: &str) -> String {
    for term in registry_terms(registry) {
        if term.get("canonical_term").and_then(Value::as_str) == Some(canonical) {
            if let Some(id) = term.get("term_id").and_then(Value::as_str) {
                if valid_term_id(id) {
                    return id.to_string();
                }
            }
        }
    }
    "TCTL-TERM-038".to_string()
}

fn registered_terms(registry: &Value) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    for term in registry_terms(registry) {
        if let Some(canonical) = term.get("canonical_term").and_then(Value::as_str) {
            set.insert(canonical.to_ascii_lowercase());
        }
        if let Some(variants) = term.get("allowed_variants").and_then(Value::as_array) {
            for variant in variants {
                if let Some(text) = variant.as_str() {
                    set.insert(text.to_ascii_lowercase());
                }
            }
        }
    }
    set
}

fn tctl_output(registry_version: &str, mut findings: Vec<Value>) -> Value {
    sort_findings(&mut findings);
    let has_error = findings
        .iter()
        .any(|finding| finding.get("severity").and_then(Value::as_str) == Some("error"));
    obj(vec![
        ("registry_id", string(REGISTRY_ID)),
        ("registry_path", string(REGISTRY_PATH)),
        ("registry_version", string(registry_version)),
        ("validator_version", string(VALIDATOR_VERSION)),
        ("findings", Value::Array(findings)),
        (
            "status",
            string(if has_error { "invalid" } else { "valid" }),
        ),
    ])
}

pub fn tctl_validate_report(report: &Value, registry: &Value) -> Result<Value, String> {
    let registry_findings = validate_tctl_registry(registry);
    let version = registry_version(registry);
    if !registry_findings.is_empty() {
        return Ok(tctl_output(&version, registry_findings));
    }
    let mut findings = Vec::new();
    let report_id = report
        .get("report_id")
        .and_then(Value::as_str)
        .unwrap_or("report")
        .to_string();
    let profile = report
        .get("profile")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let report_source_revision = report
        .get("source_revision")
        .and_then(Value::as_str)
        .unwrap_or("");
    let report_tir_hash = report.get("tir_hash").cloned().unwrap_or(Value::Null);
    let queue_items: Vec<Value> = report
        .get("queue_items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let registered = registered_terms(registry);
    let terms = registry_terms(registry);

    let mut claim_ids_seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut claim_ids_set: BTreeSet<String> = BTreeSet::new();
    for item in &queue_items {
        if let Some(id) = item.get("claim_id").and_then(Value::as_str) {
            *claim_ids_seen.entry(id.to_string()).or_insert(0) += 1;
            claim_ids_set.insert(id.to_string());
        }
    }
    for (claim_id, count) in &claim_ids_seen {
        if *count > 1 {
            findings.push(tctl_finding(
                "TCTL-INCONSISTENT-NAME",
                claim_id,
                &format!(
                    "The claim_id {} appears more than once in the report.",
                    claim_id
                ),
                "queue_items",
                None,
                None,
            ));
        }
    }

    for item in &queue_items {
        let claim_id = item
            .get("claim_id")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        let statement = item.get("statement").and_then(Value::as_str).unwrap_or("");
        let assurance_status = item
            .get("assurance_status")
            .and_then(Value::as_str)
            .unwrap_or("");
        let claim_kind = item.get("claim_kind").and_then(Value::as_str).unwrap_or("");
        let rendering_class = item
            .get("rendering_class")
            .and_then(Value::as_str)
            .unwrap_or("");

        for term in &terms {
            let term_id = term.get("term_id").and_then(Value::as_str);
            if let Some(prohibited) = term.get("prohibited_terms").and_then(Value::as_array) {
                for phrase in prohibited {
                    let Some(phrase) = phrase.as_str() else {
                        continue;
                    };
                    if contains_substring_ci(statement, phrase) {
                        findings.push(tctl_finding(
                            "TCTL-BANNED-TERM",
                            claim_id,
                            &format!("The statement uses the banned term '{}'.", phrase),
                            "statement",
                            term_id,
                            Some(&version),
                        ));
                    }
                }
            }
        }

        for word in UNKNOWN_TERMS {
            if whole_word_contains(statement, word)
                && !registered.contains(&word.to_ascii_lowercase())
            {
                let term_id = registry_lookup_term(registry, word);
                findings.push(tctl_finding(
                    "TCTL-UNKNOWN-TERM",
                    claim_id,
                    &format!("The statement uses the unregistered term '{}'.", word),
                    "statement",
                    Some(&term_id),
                    Some(&version),
                ));
            }
        }

        for term in &terms {
            if term.get("status").and_then(Value::as_str) != Some("deprecated") {
                continue;
            }
            let term_id = term.get("term_id").and_then(Value::as_str);
            let mut candidates: Vec<String> = Vec::new();
            if let Some(canonical) = term.get("canonical_term").and_then(Value::as_str) {
                candidates.push(canonical.to_string());
            }
            if let Some(variants) = term.get("allowed_variants").and_then(Value::as_array) {
                for variant in variants {
                    if let Some(text) = variant.as_str() {
                        candidates.push(text.to_string());
                    }
                }
            }
            for candidate in candidates {
                if whole_word_contains(statement, &candidate) {
                    findings.push(tctl_finding(
                        "TCTL-DEPRECATED-TERM",
                        claim_id,
                        &format!("The statement uses the deprecated term '{}'.", candidate),
                        "statement",
                        term_id,
                        Some(&version),
                    ));
                }
            }
        }

        for phrase in STATUS_WORDING {
            if contains_substring_ci(statement, phrase) {
                findings.push(tctl_finding(
                    "TCTL-STATUS-WORDING",
                    claim_id,
                    &format!(
                        "The statement uses unsupported assurance wording '{}'.",
                        phrase
                    ),
                    "statement",
                    None,
                    None,
                ));
            }
        }

        for status in STATUSES {
            if whole_word_contains(statement, status) {
                let status_matches_assurance = status == assurance_status;
                let status_matches_kind = claim_kind == "policy_decision" || status == claim_kind;
                if !status_matches_assurance || !status_matches_kind {
                    let term_id = registry_lookup_term(registry, assurance_status);
                    findings.push(tctl_finding(
                        "TCTL-STATUS-TERM-MISMATCH",
                        claim_id,
                        &format!(
                            "The statement status term '{}' does not match assurance_status '{}' and claim_kind '{}'.",
                            status, assurance_status, claim_kind
                        ),
                        "statement",
                        Some(&term_id),
                        Some(&version),
                    ));
                }
            }
        }

        if rendering_class == "claim_statement" {
            let facts_empty = item
                .get("semantic_fact_ids")
                .and_then(Value::as_array)
                .map(|a| a.is_empty())
                .unwrap_or(true);
            let claims_empty = item
                .get("assurance_claim_ids")
                .and_then(Value::as_array)
                .map(|a| a.is_empty())
                .unwrap_or(true);
            if facts_empty && claims_empty {
                findings.push(tctl_finding(
                    "TCTL-MISSING-REF",
                    claim_id,
                    "The claim statement has no semantic fact reference and no assurance claim reference.",
                    "semantic_fact_ids",
                    None,
                    None,
                ));
            }
        }
        if rendering_class == "evidence_digest" {
            let refs_empty = item
                .get("evidence_refs")
                .and_then(Value::as_array)
                .map(|a| a.is_empty())
                .unwrap_or(true);
            if refs_empty {
                findings.push(tctl_finding(
                    "TCTL-MISSING-REF",
                    claim_id,
                    "The evidence digest item has no evidence reference.",
                    "evidence_refs",
                    None,
                    None,
                ));
            }
        }

        let coverage_status = item
            .get("coverage")
            .and_then(|c| c.get("status"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let limitations_empty = item
            .get("limitations")
            .and_then(Value::as_array)
            .map(|a| a.is_empty())
            .unwrap_or(true);
        if (assurance_status == "unknown"
            || coverage_status == "partial"
            || coverage_status == "unknown")
            && limitations_empty
        {
            findings.push(tctl_finding(
                "TCTL-MISSING-LIMITATION",
                claim_id,
                "A limitation is required for an unknown assurance status or partial or unknown coverage.",
                "limitations",
                None,
                None,
            ));
        }

        if item.get("report_id").and_then(Value::as_str) != Some(report_id.as_str()) {
            findings.push(tctl_finding(
                "TCTL-INCONSISTENT-NAME",
                claim_id,
                "The item report_id does not match the report report_id.",
                "report_id",
                None,
                None,
            ));
        }
        if item.get("profile").and_then(Value::as_str) != Some(profile.as_str()) {
            findings.push(tctl_finding(
                "TCTL-INCONSISTENT-NAME",
                claim_id,
                "The item profile does not match the report profile.",
                "profile",
                None,
                None,
            ));
        }
        if item.get("source_revision").and_then(Value::as_str) != Some(report_source_revision)
            || item.get("tir_hash") != Some(&report_tir_hash)
        {
            findings.push(tctl_finding(
                "TCTL-REVISION-MISMATCH",
                claim_id,
                "The item source_revision or tir_hash does not match the report.",
                "source_revision",
                None,
                None,
            ));
        }
        if whole_word_contains(statement, "probably")
            || whole_word_contains(statement, "maybe")
            || whole_word_contains(statement, "etc")
        {
            findings.push(tctl_finding(
                "TCTL-AMBIGUOUS-WORDING",
                claim_id,
                "The statement contains ambiguous wording that cannot be decided mechanically.",
                "statement",
                None,
                None,
            ));
        }
    }

    let assumptions_set: BTreeSet<String> = report
        .get("assumptions")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    for item in &queue_items {
        let claim_id = item
            .get("claim_id")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        if let Some(ids) = item.get("assumption_ids").and_then(Value::as_array) {
            for id in ids {
                if let Some(id) = id.as_str() {
                    if !assumptions_set.contains(id) {
                        findings.push(tctl_finding(
                            "TCTL-MISSING-ASSUMPTION",
                            claim_id,
                            &format!(
                                "The report assumptions omit the referenced assumption {}.",
                                id
                            ),
                            "assumption_ids",
                            None,
                            None,
                        ));
                    }
                }
            }
        }
    }

    match report.get("coverage_summary").and_then(Value::as_object) {
        None => {
            findings.push(tctl_finding(
                "TCTL-MISSING-COVERAGE",
                "coverage_summary",
                "The report has no coverage_summary declaration.",
                "coverage_summary",
                None,
                None,
            ));
        }
        Some(coverage) => {
            for key in COVERAGE_KEYS {
                if !coverage.contains_key(key) {
                    findings.push(tctl_finding(
                        "TCTL-MISSING-COVERAGE",
                        "coverage_summary",
                        &format!("The coverage_summary is missing required member {}.", key),
                        &format!("coverage_summary.{}", key),
                        None,
                        None,
                    ));
                }
            }
            if let Some(omitted) = coverage.get("omitted_items").and_then(Value::as_array) {
                for (index, omission) in omitted.iter().enumerate() {
                    let reason_ok = omission
                        .get("reason")
                        .and_then(Value::as_str)
                        .map(|s| !s.is_empty())
                        .unwrap_or(false);
                    let detail_ok = omission
                        .get("detail")
                        .and_then(Value::as_str)
                        .map(|s| !s.is_empty())
                        .unwrap_or(false);
                    if !reason_ok || !detail_ok {
                        findings.push(tctl_finding(
                            "TCTL-MISSING-COVERAGE",
                            "coverage_summary",
                            "A coverage omission is missing its reason or detail.",
                            &format!("coverage_summary.omitted_items[{}]", index),
                            None,
                            None,
                        ));
                    }
                }
            }
            let coverage_status = coverage
                .get("coverage_status")
                .and_then(Value::as_str)
                .unwrap_or("");
            if coverage_status == "complete" {
                let basis = coverage.get("coverage_basis");
                let sem_complete = basis
                    .and_then(|b| b.get("semantic_query_coverage"))
                    .and_then(Value::as_str)
                    == Some("complete");
                let assurance_complete = basis
                    .and_then(|b| b.get("assurance_package_coverage"))
                    .and_then(Value::as_str)
                    == Some("complete");
                let scope_hash = coverage.get("scope_hash");
                let basis_scope = basis.and_then(|b| b.get("assurance_package_scope_hash"));
                let matching = scope_hash.is_some()
                    && scope_hash == basis_scope
                    && scope_hash.map(is_digest_record).unwrap_or(false);
                if !(sem_complete && assurance_complete && matching) {
                    findings.push(tctl_finding(
                        "TCTL-COMPLETENESS-UNSUPPORTED",
                        "coverage_summary",
                        "The report states complete coverage without both coverage inputs complete and a matching scope_hash.",
                        "coverage_summary.coverage_status",
                        None,
                        None,
                    ));
                }
            }
            let scope_hash = coverage.get("scope_hash");
            if let Some(value) = scope_hash {
                if !matches!(value, Value::Null) && !is_digest_record(value) {
                    findings.push(tctl_finding(
                        "TCTL-COMPLETENESS-UNSUPPORTED",
                        "coverage_summary",
                        "The coverage scope_hash is not a digest record.",
                        "coverage_summary.scope_hash",
                        None,
                        None,
                    ));
                }
            }
        }
    }

    if let Some(sections) = report.get("sections").and_then(Value::as_array) {
        for (index, section) in sections.iter().enumerate() {
            let section_id = section
                .get("section_id")
                .and_then(Value::as_str)
                .unwrap_or("section");
            if let Some(claim_ids) = section.get("claim_ids").and_then(Value::as_array) {
                for id in claim_ids {
                    if let Some(id) = id.as_str() {
                        if !claim_ids_set.contains(id) {
                            findings.push(tctl_finding(
                                "TCTL-INCONSISTENT-NAME",
                                section_id,
                                &format!(
                                    "The section claim id {} does not resolve to a queue item.",
                                    id
                                ),
                                &format!("sections[{}].claim_ids", index),
                                None,
                                None,
                            ));
                        }
                    }
                }
            }
        }
    }

    if let Some(provenance) = report.get("provenance") {
        let rev_ok = provenance.get("source_revision").and_then(Value::as_str)
            == Some(report_source_revision);
        let hash_ok = provenance.get("tir_hash") == Some(&report_tir_hash);
        if !rev_ok || !hash_ok {
            findings.push(tctl_finding(
                "TCTL-REVISION-MISMATCH",
                "provenance",
                "The provenance source_revision or tir_hash does not match the report.",
                "provenance",
                None,
                None,
            ));
        }
    }

    Ok(tctl_output(&version, findings))
}

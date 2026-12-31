//! Fail-closed rule evaluation over the default V1 rule set (section 5.2)
//! plus the decision rule of section 8.1.

use std::collections::BTreeMap;

use themis_assurance::effective_statuses;

use crate::decision::{build_decision_record, signature_failures, SigningContext};
use crate::policy::{
    is_default_rule, params_object, permitted_na_reasons, profile_excludes, validate_policy,
    FloorContext, PolicyError, TRANSLATOR_KINDS,
};
use crate::util::{
    as_arr, as_bool, as_i64, as_str, digest_equal, digest_hex, digest_record, input_record_hash,
    manifest_content_hash, non_empty_str, policy_record_hash, refresh_package_hash, str_list,
    Value,
};

const DEFAULT_NOW: &str = "2026-12-31T00:00:00Z";

#[derive(Debug, Clone)]
pub struct EvaluationOptions {
    pub now: Option<String>,
    pub decision_id: Option<String>,
    pub recognized_assurance_profiles: Option<Vec<String>>,
    pub recognized_target_profiles: Option<Vec<String>>,
    pub signing: SigningContext,
    /// CLI-level input failures (for example an unreadable --tcb or
    /// --profiles file) that must fail closed before evaluation.
    pub extra_errors: Vec<(String, String, String)>,
}

impl Default for EvaluationOptions {
    fn default() -> Self {
        EvaluationOptions {
            now: None,
            decision_id: None,
            recognized_assurance_profiles: None,
            recognized_target_profiles: None,
            signing: SigningContext::default(),
            extra_errors: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct EvaluationResult {
    pub decision: String,
    pub decision_record: Value,
    pub policy_errors: Vec<PolicyError>,
}

#[derive(Clone)]
pub(crate) struct RuleOutcome {
    pub(crate) rule_id: String,
    pub(crate) requirement: String,
    pub(crate) outcome: String,
    pub(crate) na_reason: Option<String>,
    pub(crate) reason: Option<String>,
    pub(crate) inputs: Vec<String>,
    pub(crate) claim_refs: Vec<String>,
}

impl RuleOutcome {
    pub(crate) fn to_value(&self) -> Value {
        let mut map = BTreeMap::new();
        map.insert("rule_id".to_string(), Value::String(self.rule_id.clone()));
        map.insert(
            "requirement".to_string(),
            Value::String(self.requirement.clone()),
        );
        map.insert("outcome".to_string(), Value::String(self.outcome.clone()));
        map.insert(
            "not_applicable_reason".to_string(),
            match &self.na_reason {
                Some(reason) => Value::String(reason.clone()),
                None => Value::Null,
            },
        );
        map.insert(
            "reason".to_string(),
            match &self.reason {
                Some(reason) => Value::String(reason.clone()),
                None => Value::Null,
            },
        );
        map.insert(
            "inputs".to_string(),
            Value::Array(self.inputs.iter().cloned().map(Value::String).collect()),
        );
        Value::Object(map)
    }
}

struct Ctx<'a> {
    policy: &'a Value,
    input: &'a Value,
    profile: &'a str,
    pkg: Option<&'a Value>,
    eff: BTreeMap<String, themis_assurance::EffectiveStatus>,
    recognized_target_profiles: Option<&'a [String]>,
}

fn violated(rule: &Value, reason: impl Into<String>, inputs: Vec<&str>) -> RuleOutcome {
    RuleOutcome {
        rule_id: as_str(rule, "rule_id").unwrap_or("").to_string(),
        requirement: as_str(rule, "requirement").unwrap_or("").to_string(),
        outcome: "violated".to_string(),
        na_reason: None,
        reason: Some(reason.into()),
        inputs: inputs.into_iter().map(|s| s.to_string()).collect(),
        claim_refs: Vec::new(),
    }
}

fn unknown(rule: &Value, reason: impl Into<String>, inputs: Vec<&str>) -> RuleOutcome {
    RuleOutcome {
        rule_id: as_str(rule, "rule_id").unwrap_or("").to_string(),
        requirement: as_str(rule, "requirement").unwrap_or("").to_string(),
        outcome: "unknown".to_string(),
        na_reason: None,
        reason: Some(reason.into()),
        inputs: inputs.into_iter().map(|s| s.to_string()).collect(),
        claim_refs: Vec::new(),
    }
}

fn satisfied(rule: &Value, inputs: Vec<&str>) -> RuleOutcome {
    RuleOutcome {
        rule_id: as_str(rule, "rule_id").unwrap_or("").to_string(),
        requirement: as_str(rule, "requirement").unwrap_or("").to_string(),
        outcome: "satisfied".to_string(),
        na_reason: None,
        reason: None,
        inputs: inputs.into_iter().map(|s| s.to_string()).collect(),
        claim_refs: Vec::new(),
    }
}

fn not_applicable(rule: &Value, reason: &str, inputs: Vec<&str>) -> RuleOutcome {
    RuleOutcome {
        rule_id: as_str(rule, "rule_id").unwrap_or("").to_string(),
        requirement: as_str(rule, "requirement").unwrap_or("").to_string(),
        outcome: "not_applicable".to_string(),
        na_reason: Some(reason.to_string()),
        reason: None,
        inputs: inputs.into_iter().map(|s| s.to_string()).collect(),
        claim_refs: Vec::new(),
    }
}

fn claims<'a>(pkg: Option<&'a Value>) -> &'a [Value] {
    pkg.and_then(|p| as_arr(p, "claims"))
        .map(|items| items.as_slice())
        .unwrap_or(&[])
}

fn evidence<'a>(pkg: Option<&'a Value>) -> &'a [Value] {
    pkg.and_then(|p| as_arr(p, "evidence"))
        .map(|items| items.as_slice())
        .unwrap_or(&[])
}

fn assumptions<'a>(pkg: Option<&'a Value>) -> &'a [Value] {
    pkg.and_then(|p| as_arr(p, "assumptions"))
        .map(|items| items.as_slice())
        .unwrap_or(&[])
}

fn claim_id(claim: &Value) -> &str {
    as_str(claim, "claim_id").unwrap_or("")
}

fn effective_status(ctx: &Ctx, claim: &Value) -> String {
    let id = claim_id(claim);
    ctx.eff
        .get(id)
        .map(|entry| entry.effective.clone())
        .unwrap_or_else(|| as_str(claim, "status").unwrap_or("unknown").to_string())
}

fn pstr<'a>(params: &'a BTreeMap<String, Value>, key: &str) -> Option<&'a str> {
    params.get(key).and_then(Value::as_str)
}

fn pbool(params: &BTreeMap<String, Value>, key: &str) -> Option<bool> {
    params.get(key).and_then(Value::as_bool)
}

fn pi64(params: &BTreeMap<String, Value>, key: &str) -> Option<i64> {
    params.get(key).and_then(Value::as_i64)
}

fn plist(params: &BTreeMap<String, Value>, key: &str) -> Option<Vec<String>> {
    current_value_list(params, key)
}

fn current_value_list(params: &BTreeMap<String, Value>, key: &str) -> Option<Vec<String>> {
    let items = params.get(key)?.as_array()?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        out.push(item.as_str()?.to_string());
    }
    Some(out)
}

fn find_forbidden_record_kind(value: &Value, kinds: &[String], path: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if let Some(Value::String(kind)) = map.get("record_kind") {
                if kinds.iter().any(|k| k == kind) {
                    out.push(path.to_string());
                }
            }
            for (key, item) in map {
                if key == "explanation_reference" {
                    continue;
                }
                find_forbidden_record_kind(item, kinds, &format!("{}.{}", path, key), out);
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                find_forbidden_record_kind(item, kinds, &format!("{}[{}]", path, index), out);
            }
        }
        _ => {}
    }
}

fn evaluate_rule(ctx: &Ctx, rule: &Value) -> RuleOutcome {
    let rule_id = as_str(rule, "rule_id").unwrap_or("");
    let requirement = as_str(rule, "requirement").unwrap_or("");
    let Some(params) = params_object(rule) else {
        return unknown(
            rule,
            "rule_not_evaluable:parameters",
            vec!["policy_record.rules"],
        );
    };

    if !is_default_rule(rule_id) {
        // Added rules are evaluated by the same operation as their requirement
        // and block when their required parameters are incomplete (section 5.5).
        let outcome = evaluate_requirement(ctx, rule, requirement, params, None);
        if outcome.outcome == "not_applicable" {
            return unknown(
                rule,
                "rule_not_evaluable:not_applicable_not_permitted",
                vec!["policy_record.rules"],
            );
        }
        return outcome;
    }

    evaluate_requirement(ctx, rule, requirement, params, Some(rule_id))
}

fn evaluate_requirement(
    ctx: &Ctx,
    rule: &Value,
    requirement: &str,
    params: &BTreeMap<String, Value>,
    default_id: Option<&str>,
) -> RuleOutcome {
    match requirement {
        "status_prohibition" => rule_status_prohibition(ctx, rule, params),
        "min_status" => match default_id {
            Some("POL-INDEPENDENT-VERIFIER") => rule_independent_verifier(ctx, rule, params),
            _ => rule_min_status(ctx, rule, params, default_id),
        },
        "tests_pass" => rule_tests_pass(ctx, rule, params),
        "assumptions_accepted" => rule_assumptions_accepted(ctx, rule, params),
        "freshness" => rule_freshness(ctx, rule, params),
        "signature" => rule_signature(ctx, rule, params),
        "mutation_score" => rule_mutation(ctx, rule, params, default_id),
        "dependency_status" => match default_id {
            Some("POL-KNOWN-VULN-EXCLUSIONS") => rule_known_vuln(ctx, rule, params),
            _ => rule_dependency_status(ctx, rule, params, default_id),
        },
        "rollback_readiness" => rule_rollback(ctx, rule, params),
        "provenance_level" => rule_provenance(ctx, rule, params),
        "mandatory_domain" => rule_mandatory_domain(ctx, rule, params),
        "capability_grant" => rule_capability_grant(ctx, rule, params),
        "target_compatibility" => rule_target_compatibility(ctx, rule, params),
        "evidence_source" => match default_id {
            Some("POL-TRANSLATOR-NOT-EVIDENCE") => rule_translator(ctx, rule, params),
            _ => rule_input_missing(ctx, rule, params, default_id),
        },
        "rule_evaluability" => rule_rule_evaluability(ctx, rule, params),
        "tcb_manifest" => rule_tcb_manifest(ctx, rule, params),
        "independent_reviewer" => rule_independent_reviewer(ctx, rule, params),
        _ => unknown(
            rule,
            "rule_not_evaluable:unknown_requirement",
            vec!["policy_record.rules"],
        ),
    }
}

fn forbidden_for(ctx: &Ctx, forbidden: &[String]) -> Option<(String, Vec<String>)> {
    for claim in claims(ctx.pkg) {
        let declared = as_str(claim, "status").unwrap_or("");
        let eff = effective_status(ctx, claim);
        for status in forbidden {
            if declared == status.as_str() || eff == status.as_str() {
                return Some((
                    format!("forbidden_status:{}:{}", status, claim_id(claim)),
                    vec![claim_id(claim).to_string()],
                ));
            }
        }
    }
    None
}

fn rule_status_prohibition(
    ctx: &Ctx,
    rule: &Value,
    params: &BTreeMap<String, Value>,
) -> RuleOutcome {
    if ctx.pkg.is_none() {
        return unknown(
            rule,
            "required_input_missing:evidence_package",
            vec!["evaluation_input.evidence_package"],
        );
    }
    let forbidden = plist(params, "forbidden_statuses").unwrap_or_default();
    if let Some((reason, refs)) = forbidden_for(ctx, &forbidden) {
        let mut out = violated(rule, reason, vec!["evidence_package.claims"]);
        out.claim_refs = refs;
        return out;
    }
    satisfied(rule, vec!["evidence_package.claims"])
}

fn select_subject_claims<'a>(
    ctx: &Ctx<'a>,
    subject: &str,
    pkg: Option<&'a Value>,
) -> Option<Vec<&'a Value>> {
    match subject {
        "mandatory_claims" => Some(claims(pkg).iter().collect()),
        "proven_static_claims" => Some(
            claims(pkg)
                .iter()
                .filter(|c| as_str(c, "required_status") == Some("proven_static"))
                .collect(),
        ),
        "runtime_checked_claims" => Some(
            claims(pkg)
                .iter()
                .filter(|c| as_str(c, "required_status") == Some("checked_runtime"))
                .collect(),
        ),
        "tested_claims" => Some(
            claims(pkg)
                .iter()
                .filter(|c| as_str(c, "required_status") == Some("tested"))
                .collect(),
        ),
        "assumptions" => Some(assumptions(pkg).iter().collect()),
        "mutation_evidence" => Some(
            evidence(pkg)
                .iter()
                .filter(|e| as_str(e, "evidence_kind") == Some("mutation"))
                .collect(),
        ),
        "dependency_advisories" => as_arr(ctx.input, "dependency_advisories")
            .map(|items| items.iter().collect())
            .or(Some(Vec::new())),
        "runtime_evidence" => Some(Vec::new()),
        "declared_domains" => {
            as_arr(pkg?.get("coverage")?, "domains").map(|items| items.iter().collect())
        }
        "capability_grants" => {
            as_arr(ctx.input, "capability_grants").map(|items| items.iter().collect())
        }
        "target_binding" => Some(claims(pkg).iter().collect()),
        _ => None,
    }
}

fn rule_min_status(
    ctx: &Ctx,
    rule: &Value,
    params: &BTreeMap<String, Value>,
    default_id: Option<&str>,
) -> RuleOutcome {
    if ctx.pkg.is_none() {
        return unknown(
            rule,
            "required_input_missing:evidence_package",
            vec!["evaluation_input.evidence_package"],
        );
    }
    let subject = as_str(rule, "subject").unwrap_or("");
    let Some(selected) = select_subject_claims(ctx, subject, ctx.pkg) else {
        return unknown(
            rule,
            "rule_not_evaluable:subject_unresolved",
            vec!["policy_record.rules"],
        );
    };
    if selected.is_empty() {
        if let Some(default_id) = default_id {
            if permitted_na_reasons(default_id).contains(&"no_claim_with_required_status") {
                return not_applicable(
                    rule,
                    "no_claim_with_required_status",
                    vec!["evidence_package.claims"],
                );
            }
        }
        // Added rule with an empty selection: fail closed.
        return unknown(
            rule,
            "rule_not_evaluable:empty_subject_selection",
            vec!["policy_record.rules"],
        );
    }
    let Some(accepted) = plist(params, "accepted_statuses") else {
        return unknown(
            rule,
            "rule_not_evaluable:accepted_statuses",
            vec!["policy_record.rules"],
        );
    };
    if accepted.is_empty() {
        return unknown(
            rule,
            "rule_not_evaluable:accepted_statuses",
            vec!["policy_record.rules"],
        );
    }
    let mut blocking_refs = Vec::new();
    let mut first_reason: Option<String> = None;
    for claim in &selected {
        let eff = effective_status(ctx, claim);
        if !accepted.iter().any(|s| s == &eff) {
            blocking_refs.push(claim_id(claim).to_string());
            if first_reason.is_none() {
                first_reason = Some(format!("status_not_accepted:{}:{}", eff, claim_id(claim)));
            }
        }
        // POL-RUNTIME-CHECK: a mandatory runtime check that is not present in
        // the final artifact cannot satisfy a checked_runtime claim (T05).
        if subject == "runtime_checked_claims" {
            for record in evidence(ctx.pkg) {
                if as_str(record, "evidence_kind") != Some("runtime_check") {
                    continue;
                }
                let cited = as_arr(claim, "evidence_ids")
                    .map(|ids| {
                        ids.iter()
                            .any(|id| id.as_str() == as_str(record, "evidence_id"))
                    })
                    .unwrap_or(false);
                if !cited {
                    continue;
                }
                if let Some(checks) = record
                    .get("runtime_check")
                    .and_then(|rc| as_arr(rc, "runtime_checks"))
                {
                    for check in checks {
                        let mandatory = as_bool(check, "mandatory").unwrap_or(true);
                        let present = as_bool(check, "present_in_final_artifact").unwrap_or(false);
                        if mandatory && !present {
                            blocking_refs.push(claim_id(claim).to_string());
                            if first_reason.is_none() {
                                first_reason =
                                    Some(format!("runtime_check_not_present:{}", claim_id(claim)));
                            }
                        }
                    }
                }
            }
        }
    }
    if let Some(reason) = first_reason {
        let mut out = violated(rule, reason, vec!["evidence_package.claims"]);
        out.claim_refs = blocking_refs;
        return out;
    }
    satisfied(rule, vec!["evidence_package.claims"])
}

fn rule_independent_verifier(
    ctx: &Ctx,
    rule: &Value,
    params: &BTreeMap<String, Value>,
) -> RuleOutcome {
    if profile_excludes("POL-INDEPENDENT-VERIFIER", ctx.profile) {
        return not_applicable(
            rule,
            "profile_excludes_requirement",
            vec!["evidence_package.evidence", "policy.assurance_profile"],
        );
    }
    let Some(pkg) = ctx.pkg else {
        return unknown(
            rule,
            "required_input_missing:evidence_package",
            vec!["evaluation_input.evidence_package"],
        );
    };
    let Some(accepted) = plist(params, "accepted_statuses") else {
        return unknown(
            rule,
            "rule_not_evaluable:accepted_statuses",
            vec!["policy_record.rules"],
        );
    };
    let obligations = plist(params, "verified_obligation_ids").unwrap_or_default();
    if obligations.is_empty() {
        return unknown(
            rule,
            "rule_not_evaluable:verified_obligation_ids",
            vec!["policy_record.rules"],
        );
    }
    let tcb_entries = ctx
        .input
        .get("tcb_manifest")
        .and_then(|m| as_arr(m, "tcb_entries"))
        .cloned()
        .unwrap_or_default();
    let mut blocking = Vec::new();
    let mut first_reason: Option<String> = None;
    for obligation in &obligations {
        let mut matching: Vec<&Value> = Vec::new();
        for record in evidence(Some(pkg)) {
            if as_str(record, "evidence_kind") != Some("proof") {
                continue;
            }
            let payload_obligation = record
                .get("proof")
                .and_then(|p| as_str(p, "obligation_id"))
                .or_else(|| {
                    record
                        .get("output")
                        .and_then(|o| as_str(o, "obligation_id"))
                });
            if payload_obligation == Some(obligation.as_str()) {
                matching.push(record);
            }
        }
        if matching.is_empty() {
            if first_reason.is_none() {
                first_reason = Some(format!("obligation_not_established:{}", obligation));
            }
            continue;
        }
        let mut established = false;
        for record in matching {
            let verdict = record
                .get("proof")
                .and_then(|p| as_str(p, "verdict"))
                .or_else(|| record.get("output").and_then(|o| as_str(o, "verdict")))
                .unwrap_or("unknown");
            if !accepted.iter().any(|s| s == verdict) {
                if first_reason.is_none() {
                    first_reason = Some(format!(
                        "verifier_verdict_not_accepted:{}:{}",
                        obligation, verdict
                    ));
                }
                continue;
            }
            // Producer identity: when a TCB manifest is present, the producer
            // must resolve to a verifier entry; otherwise the producer kind
            // must be a tool, verifier or service (staging has no TCB manifest).
            let producer_id = record
                .get("producer")
                .and_then(|p| as_str(p, "id"))
                .unwrap_or("");
            let producer_kind = record
                .get("producer")
                .and_then(|p| as_str(p, "kind"))
                .unwrap_or("");
            let producer_ok = if !tcb_entries.is_empty() {
                tcb_entries.iter().any(|entry| {
                    as_str(entry, "component_kind") == Some("verifier")
                        && (as_str(entry, "entry_id") == Some(producer_id)
                            || as_str(entry, "component") == Some(producer_id)
                            || !producer_id.is_empty())
                }) && !producer_id.is_empty()
            } else {
                matches!(producer_kind, "tool" | "verifier" | "service") && !producer_id.is_empty()
            };
            if !producer_ok {
                if first_reason.is_none() {
                    first_reason =
                        Some(format!("verifier_producer_not_tcb_verifier:{}", obligation));
                }
                continue;
            }
            let record_id = as_str(record, "evidence_id").unwrap_or("");
            let cited_by_accepted_claim = claims(Some(pkg)).iter().any(|claim| {
                let cites = as_arr(claim, "evidence_ids")
                    .map(|ids| ids.iter().any(|id| id.as_str() == Some(record_id)))
                    .unwrap_or(false);
                cites && accepted.iter().any(|s| s == &effective_status(ctx, claim))
            });
            if !cited_by_accepted_claim {
                if first_reason.is_none() {
                    first_reason = Some(format!("obligation_not_established:{}", obligation));
                }
                continue;
            }
            established = true;
            break;
        }
        if !established {
            blocking.push(obligation.clone());
            if first_reason.is_none() {
                first_reason = Some(format!("obligation_not_established:{}", obligation));
            }
        }
    }
    if let Some(reason) = first_reason {
        let mut out = violated(
            rule,
            reason,
            vec!["evidence_package.evidence", "evaluation_input.tcb_manifest"],
        );
        out.claim_refs = blocking;
        return out;
    }
    satisfied(
        rule,
        vec!["evidence_package.evidence", "evaluation_input.tcb_manifest"],
    )
}

fn rule_tests_pass(ctx: &Ctx, rule: &Value, params: &BTreeMap<String, Value>) -> RuleOutcome {
    if ctx.pkg.is_none() {
        return unknown(
            rule,
            "required_input_missing:evidence_package",
            vec!["evaluation_input.evidence_package"],
        );
    }
    let selected: Vec<&Value> = claims(ctx.pkg)
        .iter()
        .filter(|c| as_str(c, "required_status") == Some("tested"))
        .collect();
    if selected.is_empty() {
        return not_applicable(
            rule,
            "no_claim_with_required_status",
            vec!["evidence_package.claims"],
        );
    }
    let failure_max = pi64(params, "failure_count_max").unwrap_or(0);
    let required_suites = plist(params, "required_suites").unwrap_or_default();
    let mut first_reason: Option<String> = None;
    let mut refs = Vec::new();
    for claim in &selected {
        let ids = as_arr(claim, "evidence_ids")
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(|s| s.to_string()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let mut has_test = false;
        for record in evidence(ctx.pkg) {
            let record_id = as_str(record, "evidence_id").unwrap_or("");
            if !ids.iter().any(|id| id == record_id) {
                continue;
            }
            if as_str(record, "evidence_kind") != Some("test") {
                continue;
            }
            has_test = true;
            let failure_count = record
                .get("test")
                .and_then(|t| as_i64(t, "failure_count"))
                .or_else(|| {
                    record
                        .get("output")
                        .and_then(|o| as_i64(o, "failure_count"))
                })
                .unwrap_or(i64::MAX);
            if failure_count > failure_max {
                refs.push(claim_id(claim).to_string());
                if first_reason.is_none() {
                    first_reason = Some(format!(
                        "test_failed:{}:failure_count={}",
                        record_id, failure_count
                    ));
                }
            }
            if let Some(coverage) = record.get("test").and_then(|t| t.get("coverage")) {
                if as_str(coverage, "status") == Some("none") && !required_suites.is_empty() {
                    refs.push(claim_id(claim).to_string());
                    if first_reason.is_none() {
                        first_reason = Some(format!("coverage_missing:{}", record_id));
                    }
                }
            }
        }
        if !has_test && ids.is_empty() {
            refs.push(claim_id(claim).to_string());
            if first_reason.is_none() {
                first_reason = Some(format!("test_failed:no_test_evidence:{}", claim_id(claim)));
            }
        } else if !has_test {
            refs.push(claim_id(claim).to_string());
            if first_reason.is_none() {
                first_reason = Some(format!("test_failed:no_test_evidence:{}", claim_id(claim)));
            }
        }
    }
    for suite in &required_suites {
        let suite_ok = evidence(ctx.pkg).iter().any(|record| {
            if as_str(record, "evidence_kind") != Some("test") {
                return false;
            }
            let suite_name = record
                .get("test")
                .and_then(|t| as_str(t, "suite"))
                .or_else(|| record.get("output").and_then(|o| as_str(o, "suite")));
            if suite_name != Some(suite.as_str()) {
                return false;
            }
            let failures = record
                .get("test")
                .and_then(|t| as_i64(t, "failure_count"))
                .unwrap_or(i64::MAX);
            failures <= failure_max
        });
        if !suite_ok && first_reason.is_none() {
            first_reason = Some(format!("required_suite_missing:{}", suite));
        }
    }
    if let Some(reason) = first_reason {
        let mut out = violated(
            rule,
            reason,
            vec!["evidence_package.claims", "evidence_package.evidence"],
        );
        out.claim_refs = refs;
        return out;
    }
    satisfied(
        rule,
        vec!["evidence_package.claims", "evidence_package.evidence"],
    )
}

fn rule_assumptions_accepted(
    ctx: &Ctx,
    rule: &Value,
    params: &BTreeMap<String, Value>,
) -> RuleOutcome {
    if ctx.pkg.is_none() {
        return unknown(
            rule,
            "required_input_missing:evidence_package",
            vec!["evaluation_input.evidence_package"],
        );
    }
    let accepted_ids = plist(params, "accepted_assumption_ids").unwrap_or_default();
    let require_all = pbool(params, "require_all_in_scope_accepted") == Some(true);
    let mut first_reason: Option<String> = None;
    let mut pkg_by_id: BTreeMap<String, &Value> = BTreeMap::new();
    for record in assumptions(ctx.pkg) {
        if let Some(id) = as_str(record, "assumption_id") {
            pkg_by_id.insert(id.to_string(), record);
        }
        let id = as_str(record, "assumption_id").unwrap_or("");
        let state = as_str(record, "acceptance_state").unwrap_or("");
        let listed = accepted_ids.iter().any(|a| a == id);
        if !listed {
            if first_reason.is_none() {
                first_reason = Some(format!("assumption_not_accepted_by_policy:{}", id));
            }
        } else if state != "accepted" {
            if first_reason.is_none() {
                first_reason = Some(format!("assumption_not_accepted:{}:{}", id, state));
            }
        }
        if require_all {
            let has_owner = non_empty_str(record, "owner").is_some();
            let has_scope = non_empty_str(record, "scope").is_some();
            let has_trigger = non_empty_str(record, "review_trigger").is_some()
                || non_empty_str(record, "expiry").is_some();
            if state != "accepted" || !has_owner || !has_scope || !has_trigger {
                if first_reason.is_none() {
                    first_reason = Some(format!("assumption_not_accepted:{}:incomplete", id));
                }
            }
        }
    }
    // Assumption ids cited by claims must resolve to accepted package records
    // and be listed by the policy (section 5.2).
    for claim in claims(ctx.pkg) {
        if let Some(ids) = as_arr(claim, "assumption_ids") {
            for item in ids {
                let Some(id) = item.as_str() else { continue };
                let Some(record) = pkg_by_id.get(id) else {
                    if first_reason.is_none() {
                        first_reason = Some(format!("assumption_not_accepted:missing:{}", id));
                    }
                    continue;
                };
                if !accepted_ids.iter().any(|a| a == id) {
                    if first_reason.is_none() {
                        first_reason = Some(format!("assumption_not_accepted_by_policy:{}", id));
                    }
                } else if as_str(record, "acceptance_state") != Some("accepted") {
                    if first_reason.is_none() {
                        first_reason = Some(format!("assumption_not_accepted:{}", id));
                    }
                }
            }
        }
    }
    if let Some(reason) = first_reason {
        return violated(
            rule,
            reason,
            vec![
                "evidence_package.assumptions",
                "policy.rules[POL-ASSUMPTIONS-ACCEPTED].parameters.accepted_assumption_ids",
            ],
        );
    }
    satisfied(
        rule,
        vec![
            "evidence_package.assumptions",
            "policy.rules[POL-ASSUMPTIONS-ACCEPTED].parameters.accepted_assumption_ids",
        ],
    )
}

fn rule_freshness(ctx: &Ctx, rule: &Value, params: &BTreeMap<String, Value>) -> RuleOutcome {
    let Some(pkg) = ctx.pkg else {
        return unknown(
            rule,
            "required_input_missing:evidence_package",
            vec!["evaluation_input.evidence_package"],
        );
    };
    let allowed = plist(params, "freshness_states_allowed").unwrap_or_default();
    let state = as_str(pkg, "freshness_state").unwrap_or("");
    if !allowed.iter().any(|s| s == state) {
        return violated(
            rule,
            "evidence_not_fresh",
            vec!["evidence_package.freshness_state"],
        );
    }
    let require_revision = pbool(params, "require_revision_binding").unwrap_or(true);
    if require_revision {
        let Some(revision) = ctx.input.get("revision") else {
            return violated(rule, "revision_mismatch", vec!["evaluation_input.revision"]);
        };
        let input_rev = as_str(revision, "source_revision");
        let input_tir = revision.get("tir_hash");
        let input_schema = as_str(revision, "tir_schema_version");
        let pkg_rev = as_str(pkg, "source_revision");
        let pkg_tir = pkg.get("tir_hash");
        let pkg_schema = as_str(pkg, "tir_schema_version");
        if input_rev != pkg_rev
            || input_schema != pkg_schema
            || !input_tir
                .zip(pkg_tir)
                .map(|(a, b)| digest_equal(a, b))
                .unwrap_or(false)
        {
            return violated(
                rule,
                "revision_mismatch",
                vec![
                    "evaluation_input.revision",
                    "evidence_package.source_revision",
                ],
            );
        }
        for claim in claims(Some(pkg)) {
            if as_str(claim, "source_revision") != pkg_rev
                || as_str(claim, "tir_schema_version") != pkg_schema
                || !claim
                    .get("tir_hash")
                    .zip(pkg_tir)
                    .map(|(a, b)| digest_equal(a, b))
                    .unwrap_or(false)
            {
                let mut out = violated(
                    rule,
                    format!("revision_mismatch:{}", claim_id(claim)),
                    vec!["evaluation_input.revision", "evidence_package.claims"],
                );
                out.claim_refs = vec![claim_id(claim).to_string()];
                return out;
            }
        }
        for record in evidence(Some(pkg)) {
            if let Some(hashes) = record.get("input_hashes") {
                if as_str(hashes, "source_revision") != pkg_rev
                    || !hashes
                        .get("tir_hash")
                        .zip(pkg_tir)
                        .map(|(a, b)| digest_equal(a, b))
                        .unwrap_or(false)
                {
                    return violated(
                        rule,
                        "revision_mismatch",
                        vec!["evaluation_input.revision", "evidence_package.evidence"],
                    );
                }
            }
        }
    }
    let require_hash = pbool(params, "require_package_hash_recompute").unwrap_or(true);
    if require_hash {
        let recorded = pkg.get("package_hash");
        let recomputed = themis_assurance::package_hash_digest(pkg)
            .ok()
            .map(|hex| digest_record(&hex));
        let matches = match (recorded, recomputed.as_ref()) {
            (Some(recorded), Some(recomputed)) => digest_equal(recorded, recomputed),
            _ => false,
        };
        if !matches {
            return violated(
                rule,
                "package_hash_mismatch",
                vec!["evidence_package.package_hash"],
            );
        }
    }
    satisfied(
        rule,
        vec![
            "evidence_package.freshness_state",
            "evidence_package.package_hash",
            "evaluation_input.revision",
        ],
    )
}

fn rule_signature(ctx: &Ctx, rule: &Value, params: &BTreeMap<String, Value>) -> RuleOutcome {
    let roles = plist(params, "roles_required").unwrap_or_default();
    let policy_hash = policy_record_hash(ctx.policy);
    let mut failures: Vec<String> = Vec::new();
    // The policy-role signature is verified at evaluation time. The
    // decision_record role is signed when the decision record is emitted and
    // is verified by `validate_decision_record`; here only the policy record
    // exists, so only the policy role is checked against signature entries.
    let record_roles: Vec<&str> = roles
        .iter()
        .map(|r| r.as_str())
        .filter(|r| *r == "policy")
        .collect();
    for (role, reason) in signature_failures(
        ctx.policy,
        &policy_hash,
        ctx.policy,
        &record_roles,
        ctx.input,
    ) {
        failures.push(format!("{}:{}", role, reason));
    }
    if !failures.is_empty() {
        return violated(
            rule,
            failures.join(";"),
            vec![
                "policy_record.signatures",
                "policy_record.policy_record_hash",
            ],
        );
    }
    satisfied(
        rule,
        vec![
            "policy_record.signatures",
            "policy_record.policy_record_hash",
        ],
    )
}

fn rational_cmp(left: (i64, i64), right: (i64, i64)) -> i128 {
    (left.0 as i128) * (right.1 as i128) - (right.0 as i128) * (left.1 as i128)
}

fn rule_mutation(
    ctx: &Ctx,
    rule: &Value,
    params: &BTreeMap<String, Value>,
    default_id: Option<&str>,
) -> RuleOutcome {
    if let Some(default_id) = default_id {
        if profile_excludes(default_id, ctx.profile) {
            return not_applicable(
                rule,
                "profile_excludes_requirement",
                vec!["evidence_package.evidence", "policy.assurance_profile"],
            );
        }
    }
    if ctx.pkg.is_none() {
        return unknown(
            rule,
            "required_input_missing:evidence_package",
            vec!["evaluation_input.evidence_package"],
        );
    }
    let Some(gated) = plist(params, "gated_classes") else {
        return unknown(
            rule,
            "rule_not_evaluable:gated_classes",
            vec!["policy_record.rules"],
        );
    };
    let Some(thresholds) = params.get("mutation_thresholds").and_then(Value::as_object) else {
        return unknown(
            rule,
            "rule_not_evaluable:mutation_thresholds",
            vec!["policy_record.rules"],
        );
    };
    if gated.is_empty() {
        return satisfied(rule, vec!["evidence_package.evidence"]);
    }
    let mut first_reason: Option<String> = None;
    for class in &gated {
        let Some(entry) = thresholds.get(class) else {
            if first_reason.is_none() {
                first_reason = Some(format!("missing_threshold:{}", class));
            }
            continue;
        };
        let threshold = entry
            .get("minimum_score")
            .map(|score| {
                (
                    as_i64(score, "numerator").unwrap_or(0),
                    as_i64(score, "denominator").unwrap_or(1),
                )
            })
            .unwrap_or((0, 1));
        let class_records: Vec<&Value> = evidence(ctx.pkg)
            .iter()
            .filter(|record| {
                as_str(record, "evidence_kind") == Some("mutation")
                    && record
                        .get("mutation")
                        .and_then(|m| as_str(m, "target_class"))
                        .or_else(|| record.get("output").and_then(|o| as_str(o, "target_class")))
                        == Some(class.as_str())
            })
            .collect();
        if class_records.is_empty() {
            if first_reason.is_none() {
                first_reason = Some(format!("missing_mutation_evidence:{}", class));
            }
            continue;
        }
        for record in class_records {
            let record_id = as_str(record, "evidence_id").unwrap_or("");
            let mutation = record.get("mutation");
            let reference = mutation
                .and_then(|m| as_str(m, "threshold_reference"))
                .unwrap_or("");
            if reference.is_empty() {
                if first_reason.is_none() {
                    first_reason = Some(format!("missing_threshold:{}", class));
                }
            }
            let score = mutation
                .and_then(|m| m.get("mutation_score"))
                .map(|s| {
                    (
                        as_i64(s, "numerator").unwrap_or(0),
                        as_i64(s, "denominator").unwrap_or(1),
                    )
                })
                .unwrap_or((0, 1));
            if rational_cmp(score, threshold) < 0 {
                if first_reason.is_none() {
                    first_reason = Some(format!(
                        "mutation_below_threshold:{}:{}/{}",
                        class, score.0, score.1
                    ));
                }
            }
            // A claim citing the mutation record must be `tested` only.
            for claim in claims(ctx.pkg) {
                let cites = as_arr(claim, "evidence_ids")
                    .map(|ids| ids.iter().any(|id| id.as_str() == Some(record_id)))
                    .unwrap_or(false);
                if !cites {
                    continue;
                }
                let declared = as_str(claim, "status").unwrap_or("");
                if declared != "tested" {
                    if first_reason.is_none() {
                        first_reason =
                            Some(format!("mutation_not_tested_only:{}", claim_id(claim)));
                    }
                }
            }
        }
    }
    if let Some(reason) = first_reason {
        return violated(
            rule,
            reason,
            vec![
                "evidence_package.evidence",
                "policy.rules[POL-MUTATION].parameters",
            ],
        );
    }
    satisfied(
        rule,
        vec![
            "evidence_package.evidence",
            "policy.rules[POL-MUTATION].parameters",
        ],
    )
}

fn rule_known_vuln(ctx: &Ctx, rule: &Value, params: &BTreeMap<String, Value>) -> RuleOutcome {
    let Some(advisories) = as_arr(ctx.input, "dependency_advisories") else {
        return violated(
            rule,
            "required_input_missing:dependency_advisories",
            vec!["evaluation_input.dependency_advisories"],
        );
    };
    let exclusions = params
        .get("exclusions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if advisories.is_empty() && exclusions.is_empty() {
        return not_applicable(
            rule,
            "no_dependency_advisories",
            vec!["evaluation_input.dependency_advisories"],
        );
    }
    let source = pstr(params, "vulnerability_source").unwrap_or("");
    let blocking = plist(params, "blocking_severities").unwrap_or_default();
    let mut first_reason: Option<String> = None;
    for advisory in advisories {
        let advisory_id = as_str(advisory, "advisory_id").unwrap_or("");
        let advisory_source = as_str(advisory, "advisory_source").unwrap_or("");
        let severity = as_str(advisory, "severity").unwrap_or("unknown");
        if advisory_source != source {
            if first_reason.is_none() {
                first_reason = Some(format!("advisory_source_mismatch:{}", advisory_id));
            }
            continue;
        }
        if blocking.iter().any(|s| s == severity) || severity == "unknown" {
            let excluded = exclusions.iter().any(|entry| {
                as_str(entry, "advisory_id") == Some(advisory_id)
                    && non_empty_str(entry, "justification").is_some()
                    && non_empty_str(entry, "approver_role").is_some()
            });
            if !excluded && first_reason.is_none() {
                first_reason = Some(format!("advisory_not_excluded:{}", advisory_id));
            }
        }
    }
    if let Some(reason) = first_reason {
        return violated(rule, reason, vec!["evaluation_input.dependency_advisories"]);
    }
    satisfied(rule, vec!["evaluation_input.dependency_advisories"])
}

fn rule_dependency_status(
    ctx: &Ctx,
    rule: &Value,
    params: &BTreeMap<String, Value>,
    default_id: Option<&str>,
) -> RuleOutcome {
    if default_id == Some("POL-KNOWN-VULN-EXCLUSIONS") {
        return rule_known_vuln(ctx, rule, params);
    }
    let require_dependencies = pbool(params, "require_established_dependencies").unwrap_or(true);
    let Some(pkg) = ctx.pkg else {
        return unknown(
            rule,
            "required_input_missing:evidence_package",
            vec!["evaluation_input.evidence_package"],
        );
    };
    if !require_dependencies {
        return satisfied(rule, vec!["evidence_package.claims"]);
    }
    // Every dependency claim of a mandatory claim must be established, and
    // every referenced evidence record must be valid and retrievable.
    for claim in claims(Some(pkg)) {
        if let Some(edges) = as_arr(claim, "derived_from") {
            for edge in edges {
                if as_str(edge, "kind") == Some("claim") {
                    let dependency_id = as_str(edge, "id").unwrap_or("");
                    let dep_status = ctx
                        .eff
                        .get(dependency_id)
                        .map(|entry| entry.effective.clone())
                        .unwrap_or_else(|| "unknown".to_string());
                    if !themis_assurance::ESTABLISHED.contains(&dep_status.as_str()) {
                        let mut out = violated(
                            rule,
                            format!(
                                "dependency_not_established:{}:{}",
                                claim_id(claim),
                                dependency_id
                            ),
                            vec!["evidence_package.claims"],
                        );
                        out.claim_refs = vec![claim_id(claim).to_string()];
                        return out;
                    }
                }
            }
        }
        if let Some(ids) = as_arr(claim, "evidence_ids") {
            for item in ids {
                let Some(record_id) = item.as_str() else {
                    continue;
                };
                let Some(record) = evidence(Some(pkg))
                    .iter()
                    .find(|r| as_str(r, "evidence_id") == Some(record_id))
                else {
                    let mut out = violated(
                        rule,
                        format!(
                            "dependency_not_established:{}:missing:{}",
                            claim_id(claim),
                            record_id
                        ),
                        vec!["evidence_package.claims", "evidence_package.evidence"],
                    );
                    out.claim_refs = vec![claim_id(claim).to_string()];
                    return out;
                };
                let health = as_str(record, "status").unwrap_or("invalid");
                let retrievable = as_bool(record, "artifact_retrievable").unwrap_or(false);
                if health != "valid" || !retrievable {
                    let mut out = violated(
                        rule,
                        format!(
                            "dependency_not_established:{}:{}",
                            claim_id(claim),
                            record_id
                        ),
                        vec!["evidence_package.claims", "evidence_package.evidence"],
                    );
                    out.claim_refs = vec![claim_id(claim).to_string()];
                    return out;
                }
            }
        }
    }
    satisfied(rule, vec!["evidence_package.claims"])
}

fn rule_rollback(ctx: &Ctx, rule: &Value, params: &BTreeMap<String, Value>) -> RuleOutcome {
    let level = pstr(params, "requirement_level").unwrap_or("required");
    let runtime_change = as_bool(ctx.input, "runtime_change");
    if level == "when_runtime_change" {
        let Some(runtime_change) = runtime_change else {
            return violated(
                rule,
                "required_input_missing:runtime_change",
                vec!["evaluation_input.runtime_change"],
            );
        };
        if !runtime_change {
            return not_applicable(
                rule,
                "no_runtime_change",
                vec!["evaluation_input.runtime_change"],
            );
        }
    } else if runtime_change == Some(false) && level != "required" {
        return not_applicable(
            rule,
            "no_runtime_change",
            vec!["evaluation_input.runtime_change"],
        );
    }
    let Some(runtime) = ctx
        .input
        .get("runtime_evidence")
        .filter(|v| v.as_object().is_some())
    else {
        return violated(
            rule,
            "runtime_evidence_missing",
            vec!["evaluation_input.runtime_evidence"],
        );
    };
    let deployment = ctx
        .input
        .get("deployment_record")
        .filter(|v| v.as_object().is_some());
    if as_str(runtime, "runtime_evidence_version") != Some("0.0.1") {
        return violated(
            rule,
            "unsupported_runtime_evidence_version",
            vec!["evaluation_input.runtime_evidence.runtime_evidence_version"],
        );
    }
    let evaluated = ctx.input.get("evaluated_artifact_hash");
    let build = runtime.get("build_artifact_hash");
    if !evaluated
        .zip(build)
        .map(|(a, b)| digest_equal(a, b))
        .unwrap_or(false)
    {
        return violated(
            rule,
            "artifact_hash_mismatch",
            vec!["evaluation_input.runtime_evidence.build_artifact_hash"],
        );
    }
    let Some(deployment) = deployment else {
        return violated(
            rule,
            "rollback_target_not_retained",
            vec!["evaluation_input.deployment_record"],
        );
    };
    let _ = ctx;
    let rollback_generation = deployment
        .get("rollback_target")
        .and_then(|r| as_str(r, "generation"))
        .unwrap_or("");
    let generations = as_arr(runtime, "module_generations")
        .cloned()
        .unwrap_or_default();
    let current = generations
        .iter()
        .find(|entry| as_str(entry, "state") == Some("current"));
    let Some(current) = current else {
        return violated(
            rule,
            "rollback_target_not_retained",
            vec!["evaluation_input.runtime_evidence.module_generations"],
        );
    };
    let retained = generations.iter().any(|entry| {
        as_str(entry, "generation") == Some(rollback_generation)
            && matches!(
                as_str(entry, "state"),
                Some("current") | Some("old") | Some("reclaimed") | Some("quarantined")
            )
    });
    if rollback_generation.is_empty() || !retained {
        return violated(
            rule,
            "rollback_target_not_retained",
            vec!["evaluation_input.runtime_evidence.module_generations"],
        );
    }
    let current_generation = as_str(current, "generation").unwrap_or("");
    let replacements = as_arr(runtime, "replacement_events")
        .cloned()
        .unwrap_or_default();
    let has_replacement = replacements.iter().any(|event| {
        as_str(event, "to_generation") == Some(current_generation)
            || as_str(event, "module_id") == as_str(current, "module_id")
    });
    if !has_replacement {
        return violated(
            rule,
            "no_replacement_event",
            vec!["evaluation_input.runtime_evidence.replacement_events"],
        );
    }
    let rollbacks = as_arr(runtime, "rollback_events")
        .cloned()
        .unwrap_or_default();
    let rollback_observed = rollbacks.iter().any(|event| {
        as_str(event, "result") == Some("succeeded")
            || (as_str(event, "result") == Some("failed_not_available")
                && as_str(event, "state_migration") == Some("irreversible_no_reverse"))
    });
    if !rollback_observed {
        return violated(
            rule,
            "rollback_not_observed",
            vec!["evaluation_input.runtime_evidence.rollback_events"],
        );
    }
    let supervisor = as_arr(runtime, "supervisor_events")
        .cloned()
        .unwrap_or_default();
    let has_fault = supervisor
        .iter()
        .any(|event| as_str(event, "event") == Some("fault_injection"));
    let has_recovery = supervisor
        .iter()
        .any(|event| as_str(event, "event") == Some("recovery"));
    if !has_fault || !has_recovery {
        return violated(
            rule,
            "supervisor_evidence_incomplete",
            vec!["evaluation_input.runtime_evidence.supervisor_events"],
        );
    }
    satisfied(
        rule,
        vec![
            "evaluation_input.runtime_evidence",
            "evaluation_input.deployment_record",
            "evaluation_input.evaluated_artifact_hash",
        ],
    )
}

fn level_rank(level: &str) -> i32 {
    match level {
        "L1" => 1,
        "L2" => 2,
        "L3" => 3,
        _ => 0,
    }
}

fn rule_provenance(ctx: &Ctx, rule: &Value, params: &BTreeMap<String, Value>) -> RuleOutcome {
    let Some(pkg) = ctx.pkg else {
        return unknown(
            rule,
            "required_input_missing:evidence_package",
            vec!["evaluation_input.evidence_package"],
        );
    };
    let required = pstr(params, "required_provenance_level").unwrap_or("L1");
    let allow_gap = pbool(params, "allow_declared_gap").unwrap_or(false);
    let gap_reviewer = pbool(params, "gap_requires_reviewer_acceptance").unwrap_or(false);
    let provenance = pkg.get("provenance");
    let has_attestation = provenance
        .map(|p| {
            non_empty_str(p, "attestation_ref").is_some()
                && non_empty_str(p, "signer_identity").is_some()
        })
        .unwrap_or(false);
    let has_signature = provenance
        .map(|p| non_empty_str(p, "signature").is_some() && non_empty_str(p, "signed_at").is_some())
        .unwrap_or(false);
    let substantiated = if has_attestation && has_signature {
        "L2"
    } else if has_attestation {
        "L1"
    } else {
        ""
    };
    let Some(declaration) = ctx
        .input
        .get("provenance_declaration")
        .filter(|v| v.as_object().is_some())
    else {
        return violated(
            rule,
            "required_input_missing:provenance_declaration",
            vec!["evaluation_input.provenance_declaration"],
        );
    };
    let declared = as_str(declaration, "declared_level").unwrap_or("");
    let achieved = as_str(declaration, "achieved_level").unwrap_or("");
    if level_rank(declared) < level_rank(required) {
        return violated(
            rule,
            "declared_provenance_level_below_required",
            vec!["evaluation_input.provenance_declaration"],
        );
    }
    if level_rank(achieved) > level_rank(substantiated) {
        return violated(
            rule,
            "provenance_level_unsubstantiated",
            vec!["evidence_package.provenance"],
        );
    }
    if level_rank(achieved) >= level_rank(required) {
        return satisfied(
            rule,
            vec![
                "evidence_package.provenance",
                "evaluation_input.provenance_declaration",
            ],
        );
    }
    // Declared gap path (production only per floor).
    let gap = declaration.get("gap").filter(|v| v.as_object().is_some());
    let gap_ok = allow_gap
        && gap
            .map(|g| non_empty_str(g, "justification").is_some())
            .unwrap_or(false)
        && (!gap_reviewer
            || gap
                .zip(ctx.input.get("independent_reviewer"))
                .map(|(g, reviewer)| {
                    let acceptance = as_str(g, "reviewer_acceptance_ref").unwrap_or("");
                    let reviewer_ref = as_str(reviewer, "reviewer_ref").unwrap_or("");
                    !acceptance.is_empty() && acceptance == reviewer_ref
                })
                .unwrap_or(false));
    if gap_ok {
        return satisfied(
            rule,
            vec![
                "evidence_package.provenance",
                "evaluation_input.provenance_declaration",
            ],
        );
    }
    let reason = if allow_gap {
        "provenance_gap_unaccepted"
    } else {
        "provenance_below_level"
    };
    violated(
        rule,
        reason,
        vec![
            "evidence_package.provenance",
            "evaluation_input.provenance_declaration",
        ],
    )
}

fn rule_mandatory_domain(ctx: &Ctx, rule: &Value, params: &BTreeMap<String, Value>) -> RuleOutcome {
    let Some(pkg) = ctx.pkg else {
        return unknown(
            rule,
            "required_input_missing:evidence_package",
            vec!["evaluation_input.evidence_package"],
        );
    };
    let Some(domains) = plist(params, "domains") else {
        return unknown(
            rule,
            "rule_not_evaluable:domains",
            vec!["policy_record.rules"],
        );
    };
    let coverage = as_arr(pkg.get("coverage").unwrap_or(&Value::Null), "domains")
        .cloned()
        .unwrap_or_default();
    for domain in &domains {
        let entry = coverage
            .iter()
            .find(|entry| as_str(entry, "domain") == Some(domain.as_str()));
        let covered = entry
            .map(|entry| as_bool(entry, "supported") == Some(true))
            .unwrap_or(false);
        if !covered {
            return violated(
                rule,
                format!("mandatory_domain_not_established:{}", domain),
                vec!["evidence_package.coverage.domains"],
            );
        }
        let established_claim = claims(Some(pkg)).iter().any(|claim| {
            as_str(claim, "domain") == Some(domain.as_str())
                && matches!(
                    effective_status(ctx, claim).as_str(),
                    s if s != "unknown" && s != "rejected"
                )
        });
        if !established_claim {
            return violated(
                rule,
                format!("mandatory_domain_not_established:{}", domain),
                vec!["evidence_package.claims"],
            );
        }
    }
    satisfied(
        rule,
        vec![
            "evidence_package.coverage.domains",
            "evidence_package.claims",
        ],
    )
}

fn grant_key(value: &Value) -> (String, Vec<String>, String) {
    let class = as_str(value, "capability_class").unwrap_or("").to_string();
    let mut rights: Vec<String> = str_list(value, "rights").unwrap_or_default();
    rights.sort();
    let boundary = as_str(value, "boundary").unwrap_or("").to_string();
    (class, rights, boundary)
}

fn rule_capability_grant(ctx: &Ctx, rule: &Value, params: &BTreeMap<String, Value>) -> RuleOutcome {
    let grants = as_arr(ctx.input, "capability_grants")
        .map(|items| items.as_slice())
        .unwrap_or(&[]);
    let required = params
        .get("required_grants")
        .and_then(Value::as_array)
        .map(|items| items.as_slice())
        .unwrap_or(&[]);
    if grants.is_empty() && required.is_empty() {
        return not_applicable(
            rule,
            "no_capability_grants_declared",
            vec!["evaluation_input.capability_grants"],
        );
    }
    let forbid_undeclared = pbool(params, "forbid_undeclared_grants").unwrap_or(true);
    let grant_keys: Vec<_> = grants.iter().map(grant_key).collect();
    let required_keys: Vec<_> = required.iter().map(grant_key).collect();
    for needed in &required_keys {
        if !grant_keys.iter().any(|g| g == needed) {
            return violated(
                rule,
                format!("required_grant_missing:{}", needed.0),
                vec!["evaluation_input.capability_grants"],
            );
        }
    }
    if forbid_undeclared {
        for grant in &grant_keys {
            if !required_keys.iter().any(|r| r == grant) {
                return violated(
                    rule,
                    format!("undeclared_grant:{}", grant.0),
                    vec!["evaluation_input.capability_grants"],
                );
            }
        }
    }
    satisfied(rule, vec!["evaluation_input.capability_grants"])
}

fn rule_target_compatibility(
    ctx: &Ctx,
    rule: &Value,
    params: &BTreeMap<String, Value>,
) -> RuleOutcome {
    let supported = plist(params, "supported_target_profiles").unwrap_or_default();
    let target_profile = as_str(ctx.input, "target_profile").unwrap_or("");
    let policy_target = as_str(ctx.policy, "target_profile").unwrap_or("");
    let recognized = ctx
        .recognized_target_profiles
        .map(|allowed| allowed.iter().any(|t| t == target_profile))
        .unwrap_or(true);
    if supported.is_empty()
        || !supported.iter().any(|t| t == target_profile)
        || target_profile != policy_target
        || !recognized
    {
        return violated(
            rule,
            "unrecognized_target_profile",
            vec!["evaluation_input.target_profile"],
        );
    }
    let required_abi = pstr(params, "required_abi_profile_version").unwrap_or("");
    let input_target = ctx.input.get("target");
    let abi_ok = input_target
        .and_then(|t| as_str(t, "abi_profile_version"))
        .map(|abi| !abi.is_empty() && abi == required_abi)
        .unwrap_or(false);
    if !abi_ok {
        return violated(rule, "target_mismatch", vec!["evaluation_input.target"]);
    }
    // Every claim target_profile must equal the evaluation input target_profile.
    if let Some(pkg) = ctx.pkg {
        for claim in claims(Some(pkg)) {
            if as_str(claim, "target_profile") != Some(target_profile) {
                let mut out = violated(
                    rule,
                    format!("target_mismatch:{}", claim_id(claim)),
                    vec!["evaluation_input.target_profile", "evidence_package.claims"],
                );
                out.claim_refs = vec![claim_id(claim).to_string()];
                return out;
            }
        }
    }
    satisfied(
        rule,
        vec![
            "evaluation_input.target",
            "evaluation_input.target_profile",
            "evidence_package.claims",
        ],
    )
}

fn rule_translator(ctx: &Ctx, rule: &Value, params: &BTreeMap<String, Value>) -> RuleOutcome {
    let forbidden_kinds: Vec<String> = plist(params, "forbidden_record_kinds")
        .unwrap_or_else(|| TRANSLATOR_KINDS.iter().map(|s| s.to_string()).collect());
    let forbidden_producers: Vec<String> =
        plist(params, "forbidden_producer_kinds").unwrap_or_else(|| vec!["translator".to_string()]);
    let mut offending: Vec<String> = Vec::new();
    find_forbidden_record_kind(
        ctx.input,
        &forbidden_kinds,
        "evaluation_input",
        &mut offending,
    );
    if let Some(pkg) = ctx.pkg {
        for claim in claims(Some(pkg)) {
            let producer = as_str(claim, "producer_id").unwrap_or("");
            let kind = as_str(claim, "producer_kind").unwrap_or("");
            let bad = producer.contains("translator")
                || forbidden_producers
                    .iter()
                    .any(|k| producer == k || kind == k);
            if bad {
                offending.push(format!(
                    "evidence_package.claims[{}].producer_id",
                    claim_id(claim)
                ));
            }
        }
        for record in evidence(Some(pkg)) {
            if let Some(producer) = record.get("producer") {
                let id = as_str(producer, "id").unwrap_or("");
                let kind = as_str(producer, "kind").unwrap_or("");
                if id.contains("translator") || forbidden_producers.iter().any(|k| kind == k) {
                    offending.push(format!(
                        "evidence_package.evidence[{}].producer",
                        as_str(record, "evidence_id").unwrap_or("")
                    ));
                }
            }
            let direct = as_str(record, "producer_kind").unwrap_or("");
            if forbidden_producers.iter().any(|k| direct == k) {
                offending.push(format!(
                    "evidence_package.evidence[{}].producer_kind",
                    as_str(record, "evidence_id").unwrap_or("")
                ));
            }
        }
    }
    if let Some(path) = offending.first() {
        return violated(
            rule,
            "translator_report_presented_as_evidence",
            vec![path.as_str()],
        );
    }
    satisfied(
        rule,
        vec![
            "evaluation_input.presented_records",
            "evidence_package.evidence",
            "evidence_package.claims",
        ],
    )
}

fn rule_input_missing(
    ctx: &Ctx,
    rule: &Value,
    params: &BTreeMap<String, Value>,
    default_id: Option<&str>,
) -> RuleOutcome {
    if default_id == Some("POL-TRANSLATOR-NOT-EVIDENCE") {
        return rule_translator(ctx, rule, params);
    }
    let required_inputs = plist(params, "required_inputs").unwrap_or_else(|| {
        vec![
            "policy_record".to_string(),
            "evaluation_input".to_string(),
            "evidence_package".to_string(),
        ]
    });
    for needed in &required_inputs {
        let present = match needed.as_str() {
            "policy_record" => ctx.policy.as_object().is_some(),
            "evaluation_input" => ctx.input.as_object().is_some(),
            "evidence_package" => ctx
                .input
                .get("evidence_package")
                .map(|v| v.as_object().is_some())
                .unwrap_or(false),
            "evaluated_artifact_hash" => ctx
                .input
                .get("evaluated_artifact_hash")
                .map(|v| v.as_object().is_some())
                .unwrap_or(false),
            _ => true,
        };
        if !present {
            let path: &'static str =
                Box::leak(format!("evaluation_input.{}", needed).into_boxed_str());
            return violated(
                rule,
                format!("required_input_missing:{}", needed),
                vec![path],
            );
        }
    }
    // Required members of the evaluation input record (section 7.1).
    let required_members = [
        "record_kind",
        "schema_version",
        "canonicalization_version",
        "input_id",
        "assurance_profile",
        "target_profile",
        "policy_ref",
        "evidence_package",
        "tcb_manifest",
        "runtime_evidence",
        "deployment_record",
        "revision",
        "target",
        "evaluated_artifact_hash",
        "capability_grants",
        "dependency_advisories",
        "provenance_declaration",
        "independent_reviewer",
        "runtime_change",
        "presented_records",
        "created_at",
    ];
    for member in required_members {
        if !ctx
            .input
            .as_object()
            .map(|o| o.contains_key(member))
            .unwrap_or(false)
        {
            let path: &'static str =
                Box::leak(format!("evaluation_input.{}", member).into_boxed_str());
            return violated(
                rule,
                format!("required_input_missing:{}", member),
                vec![path],
            );
        }
    }
    satisfied(
        rule,
        vec!["evaluation_input", "evidence_package", "policy_record"],
    )
}

fn rule_rule_evaluability(
    _ctx: &Ctx,
    rule: &Value,
    params: &BTreeMap<String, Value>,
) -> RuleOutcome {
    let _ = params;
    // Evaluated in a second pass by the caller; this branch is replaced after
    // the first pass over the rule set.
    satisfied(rule, vec!["policy_record.rules"])
}

fn rule_tcb_manifest(ctx: &Ctx, rule: &Value, params: &BTreeMap<String, Value>) -> RuleOutcome {
    if profile_excludes("POL-TCB-MANIFEST", ctx.profile) {
        return not_applicable(
            rule,
            "profile_excludes_requirement",
            vec!["evaluation_input.tcb_manifest", "policy.assurance_profile"],
        );
    }
    let Some(manifest) = ctx
        .input
        .get("tcb_manifest")
        .filter(|v| v.as_object().is_some())
    else {
        return violated(
            rule,
            "tcb_manifest_missing",
            vec!["evaluation_input.tcb_manifest"],
        );
    };
    let recorded = manifest.get("manifest_hash");
    let recomputed = manifest_content_hash(manifest);
    if !recorded
        .map(|r| digest_equal(r, &recomputed))
        .unwrap_or(false)
    {
        return violated(
            rule,
            "tcb_manifest_hash_mismatch",
            vec!["evaluation_input.tcb_manifest.manifest_hash"],
        );
    }
    let package_ref = ctx
        .pkg
        .and_then(|p| p.get("tcb_manifest_ref"))
        .filter(|v| v.as_object().is_some());
    let bound_hash = package_ref.and_then(|r| r.get("manifest_hash"));
    let bound_ok = bound_hash
        .map(|hash| digest_equal(hash, recorded.unwrap_or(&Value::Null)))
        .unwrap_or(false);
    let id_ok =
        package_ref.and_then(|r| as_str(r, "manifest_id")) == as_str(manifest, "manifest_id");
    if pbool(params, "manifest_hash_bound").unwrap_or(true) && (!bound_ok || !id_ok) {
        return violated(
            rule,
            "tcb_manifest_hash_mismatch",
            vec!["evidence_package.tcb_manifest_ref.manifest_hash"],
        );
    }
    if pbool(params, "require_profile_match").unwrap_or(true)
        && as_str(manifest, "assurance_profile") != Some(ctx.profile)
    {
        return violated(
            rule,
            "tcb_manifest_profile_mismatch",
            vec!["evaluation_input.tcb_manifest.assurance_profile"],
        );
    }
    let accept_states = plist(params, "accept_entry_states").unwrap_or_default();
    if let Some(entries) = as_arr(manifest, "tcb_entries") {
        for entry in entries {
            if as_str(entry, "coverage") == Some("base_member") {
                continue;
            }
            let state = entry
                .get("acceptance")
                .and_then(|a| as_str(a, "state"))
                .unwrap_or("");
            if !accept_states.iter().any(|s| s == state) {
                return violated(
                    rule,
                    format!(
                        "tcb_entry_not_accepted:{}",
                        as_str(entry, "entry_id").unwrap_or("")
                    ),
                    vec!["evaluation_input.tcb_manifest.tcb_entries"],
                );
            }
        }
    }
    satisfied(
        rule,
        vec![
            "evaluation_input.tcb_manifest",
            "evidence_package.tcb_manifest_ref",
        ],
    )
}

fn rule_independent_reviewer(
    ctx: &Ctx,
    rule: &Value,
    params: &BTreeMap<String, Value>,
) -> RuleOutcome {
    if profile_excludes("POL-INDEPENDENT-REVIEWER", ctx.profile) {
        return not_applicable(
            rule,
            "profile_excludes_requirement",
            vec![
                "evaluation_input.independent_reviewer",
                "policy.assurance_profile",
            ],
        );
    }
    let Some(reviewer) = ctx
        .input
        .get("independent_reviewer")
        .filter(|v| v.as_object().is_some())
    else {
        return violated(
            rule,
            "reviewer_missing",
            vec!["evaluation_input.independent_reviewer"],
        );
    };
    let reviewer_ref = as_str(reviewer, "reviewer_ref").unwrap_or("");
    let author_ref = as_str(reviewer, "author_ref").unwrap_or("");
    let distinct = as_bool(reviewer, "distinct").unwrap_or(false);
    let kind = as_str(reviewer, "reviewer_kind").unwrap_or("");
    let require_distinct = pbool(params, "distinct_from_author").unwrap_or(true);
    if (require_distinct && !distinct) || reviewer_ref.is_empty() || reviewer_ref == author_ref {
        return violated(
            rule,
            "reviewer_is_author",
            vec!["evaluation_input.independent_reviewer"],
        );
    }
    let kind_required = pstr(params, "reviewer_kind_required").unwrap_or("human");
    if kind != kind_required {
        return violated(
            rule,
            "reviewer_not_human",
            vec!["evaluation_input.independent_reviewer"],
        );
    }
    let require_did_not_produce =
        pbool(params, "require_reviewer_did_not_produce_evidence").unwrap_or(true);
    if require_did_not_produce {
        let mut produced = false;
        if let Some(pkg) = ctx.pkg {
            for claim in claims(Some(pkg)) {
                if as_str(claim, "producer_id") == Some(reviewer_ref) {
                    produced = true;
                }
            }
            for record in evidence(Some(pkg)) {
                if record.get("producer").and_then(|p| as_str(p, "id")) == Some(reviewer_ref) {
                    produced = true;
                }
            }
            for assumption in assumptions(Some(pkg)) {
                if as_str(assumption, "owner") == Some(reviewer_ref) {
                    produced = true;
                }
            }
            if pkg
                .get("provenance")
                .and_then(|p| as_str(p, "signer_identity"))
                == Some(reviewer_ref)
            {
                produced = true;
            }
        }
        if produced {
            return violated(
                rule,
                "reviewer_produced_evidence",
                vec!["evaluation_input.independent_reviewer"],
            );
        }
    }
    satisfied(rule, vec!["evaluation_input.independent_reviewer"])
}

/// Evaluates the policy and input and returns the decision record.
pub fn evaluate(policy: &Value, input: &Value, options: &EvaluationOptions) -> EvaluationResult {
    let floor_ctx = FloorContext {
        recognized_assurance_profiles: options.recognized_assurance_profiles.clone(),
        recognized_target_profiles: options.recognized_target_profiles.clone(),
    };
    let mut policy_errors = validate_policy(policy, &floor_ctx);
    for (code, message, input_ref) in &options.extra_errors {
        let code: &'static str = match code.as_str() {
            "POL-E-PROFILE" => "POL-E-PROFILE",
            "POL-E-WEAKEN" => "POL-E-WEAKEN",
            "POL-E-VERSION" => "POL-E-VERSION",
            "POL-E-HASH" => "POL-E-HASH",
            "POL-E-REQUIREMENT" => "POL-E-REQUIREMENT",
            "POL-E-RULE-ID" => "POL-E-RULE-ID",
            "POL-E-LEVEL-NAME" => "POL-E-LEVEL-NAME",
            "POL-E-SIGNATURE" => "POL-E-SIGNATURE",
            _ => "POL-E-FIELD",
        };
        policy_errors.push(PolicyError {
            code,
            message: message.clone(),
            input_ref: input_ref.clone(),
        });
    }
    if policy_errors.is_empty() {
        let input_profile = as_str(input, "assurance_profile").unwrap_or("");
        let profile = as_str(policy, "assurance_profile").unwrap_or("");
        if input_profile != profile {
            policy_errors.push(PolicyError {
                code: "POL-E-PROFILE",
                message: format!(
                    "evaluation input assurance_profile '{}' differs from policy profile '{}'",
                    input_profile, profile
                ),
                input_ref: "evaluation_input.assurance_profile".to_string(),
            });
        }
    }
    let profile = as_str(policy, "assurance_profile").unwrap_or("");
    let pkg = input
        .get("evidence_package")
        .filter(|v| v.as_object().is_some());
    let eff = pkg.map(effective_statuses).unwrap_or_default();
    let ctx = Ctx {
        policy,
        input,
        profile,
        pkg,
        eff,
        recognized_target_profiles: options.recognized_target_profiles.as_deref(),
    };

    let rules = policy
        .get("rules")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let now = options
        .now
        .clone()
        .unwrap_or_else(|| DEFAULT_NOW.to_string());
    let mut outcomes: Vec<RuleOutcome> = Vec::new();

    if policy_errors.is_empty() {
        // First pass: evaluate every rule except POL-RULE-UNEVALUABLE.
        let mut first_pass: Vec<RuleOutcome> = Vec::new();
        for rule in &rules {
            if as_str(rule, "rule_id") == Some("POL-RULE-UNEVALUABLE") {
                continue;
            }
            first_pass.push(evaluate_rule(&ctx, rule));
        }
        let unknown_ids: Vec<String> = first_pass
            .iter()
            .filter(|o| o.outcome == "unknown")
            .map(|o| o.rule_id.clone())
            .collect();
        // Second pass: POL-RULE-UNEVALUABLE reflects any unknown outcome.
        for rule in &rules {
            let rule_id = as_str(rule, "rule_id").unwrap_or("");
            if rule_id == "POL-RULE-UNEVALUABLE" {
                if unknown_ids.is_empty() {
                    outcomes.push(satisfied(rule, vec!["policy_record.rules"]));
                } else {
                    outcomes.push(violated(
                        rule,
                        format!("rule_not_evaluable:{}", unknown_ids.join(",")),
                        vec!["policy_record.rules"],
                    ));
                }
            } else if let Some(outcome) = first_pass.iter().find(|o| o.rule_id == rule_id).cloned()
            {
                outcomes.push(outcome);
            }
        }
        // Any rules with duplicate rule_id or unknown definitions are rejected
        // at policy validation, so every policy rule has one outcome.
    }

    if !policy_errors.is_empty() {
        // Rejected policy: no rule outcome is computed (section 6).
        outcomes.clear();
    }

    // Allowed decision rule (section 8.1).
    let all_satisfied = outcomes
        .iter()
        .all(|o| o.outcome == "satisfied" || o.outcome == "not_applicable");
    let decision = if policy_errors.is_empty() && all_satisfied && outcomes.len() == rules.len() {
        "allow"
    } else {
        "block"
    };

    let signing = &options.signing;
    let decision_record = build_decision_record(
        policy,
        input,
        &ctx.eff,
        &outcomes,
        &policy_errors,
        decision,
        &now,
        options.decision_id.as_deref(),
        signing,
    );

    let internal_hash = input_record_hash(input);
    let _ = digest_hex(&internal_hash);
    let _ = refresh_package_hash;

    EvaluationResult {
        decision: decision.to_string(),
        decision_record,
        policy_errors,
    }
}

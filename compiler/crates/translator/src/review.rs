use std::collections::{BTreeMap, BTreeSet};

use themis_tir::json::Value;

use crate::util::{finding, get_str, get_strings, id_valid, is_digest_record, is_timestamp_record};

const COMMENT_REQUIRED: [&str; 14] = [
    "author_id",
    "author_role",
    "body",
    "canonicalization_version",
    "comment_class",
    "comment_id",
    "created_at",
    "record_kind",
    "report_content_hash",
    "report_id",
    "schema_version",
    "source_revision",
    "status",
    "target",
];

const COMMENT_ALLOWED: [&str; 16] = [
    "author_id",
    "author_role",
    "body",
    "canonicalization_version",
    "comment_class",
    "comment_id",
    "created_at",
    "due_date",
    "record_kind",
    "report_content_hash",
    "report_id",
    "schema_version",
    "sla_hours",
    "source_revision",
    "status",
    "target",
];

const COMMENT_CLASSES: [&str; 7] = [
    "question",
    "evidence_request",
    "correction_request",
    "coverage_gap",
    "tctl_wording",
    "policy_concern",
    "note",
];

const COMMENT_STATUSES: [&str; 4] = ["open", "addressed", "withdrawn", "closed"];

const DECISION_REQUIRED: [&str; 20] = [
    "canonicalization_version",
    "claim_ids",
    "decided_at",
    "decision",
    "prior_review_id",
    "producer_id",
    "producer_version",
    "rationale",
    "record_kind",
    "report_content_hash",
    "review_id",
    "review_schema_version",
    "reviewed_report_hash",
    "reviewer_id",
    "reviewer_kind",
    "reviews_considered",
    "schema_version",
    "source_revision",
    "target",
    "transition",
];

const DECISION_ALLOWED: [&str; 22] = [
    "canonicalization_version",
    "claim_ids",
    "decided_at",
    "decision",
    "due_date",
    "prior_review_id",
    "producer_id",
    "producer_version",
    "rationale",
    "record_kind",
    "report_content_hash",
    "review_id",
    "review_schema_version",
    "reviewed_report_hash",
    "reviewer_id",
    "reviewer_kind",
    "reviews_considered",
    "schema_version",
    "sla_hours",
    "source_revision",
    "target",
    "transition",
];

const DECISIONS: [&str; 4] = [
    "approved",
    "changes_requested",
    "rejected",
    "deeper_evidence_requested",
];

fn check_closed_world(
    value: &Value,
    subject: &str,
    required: &[&str],
    allowed: &[&str],
    findings: &mut Vec<Value>,
) -> bool {
    let Some(map) = value.as_object() else {
        findings.push(finding(
            "TRP-VR-01",
            subject,
            "The record must be a JSON object.",
        ));
        return false;
    };
    for key in required {
        if !map.contains_key(*key) {
            findings.push(finding(
                "TRP-VR-01",
                subject,
                &format!("The record is missing required field {}.", key),
            ));
        }
    }
    let mut unknown: Vec<&String> = map
        .keys()
        .filter(|key| !allowed.contains(&key.as_str()))
        .collect();
    unknown.sort();
    for key in unknown {
        findings.push(finding(
            "TRP-VR-01",
            subject,
            &format!("The record has an unknown field {}.", key),
        ));
    }
    true
}

fn check_target(
    value: &Value,
    subject: &str,
    findings: &mut Vec<Value>,
    rule: &str,
) -> Option<String> {
    let Some(target) = value.get("target").and_then(Value::as_object) else {
        findings.push(finding(
            "TRP-VR-01",
            subject,
            "The record target must be an object.",
        ));
        return None;
    };
    if let Some(key) = target.keys().find(|k| *k != "report_id" && *k != "item_id") {
        findings.push(finding(
            "TRP-VR-01",
            subject,
            &format!("The target has an unknown field {}.", key),
        ));
    }
    let report_id = target.get("report_id").and_then(Value::as_str);
    match report_id {
        Some(id) if id_valid(id) => {}
        _ => findings.push(finding(
            "TRP-VR-01",
            subject,
            "The target report_id is not a valid identifier.",
        )),
    }
    if !target.contains_key("item_id") {
        findings.push(finding(
            "TRP-VR-01",
            subject,
            "The target is missing required field item_id.",
        ));
    } else {
        match target.get("item_id") {
            Some(Value::Null) => {}
            Some(Value::String(id)) if id_valid(id) => {}
            _ => findings.push(finding(
                rule,
                subject,
                "The target item_id is neither null nor a valid identifier.",
            )),
        }
    }
    report_id.map(|s| s.to_string())
}

fn check_optional_date_and_sla(value: &Value, subject: &str, findings: &mut Vec<Value>) {
    if let Some(due) = value.get("due_date") {
        let ok = match due {
            Value::Null => true,
            Value::String(s) => {
                let b = s.as_bytes();
                b.len() == 10
                    && b[4] == b'-'
                    && b[7] == b'-'
                    && b.iter()
                        .enumerate()
                        .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
            }
            _ => false,
        };
        if !ok {
            findings.push(finding(
                "TRP-VR-01",
                subject,
                "The due_date is not YYYY-MM-DD or null.",
            ));
        }
    }
    if let Some(sla) = value.get("sla_hours") {
        let ok = matches!(sla, Value::Null) || matches!(sla, Value::Int(n) if *n >= 0);
        if !ok {
            findings.push(finding(
                "TRP-VR-01",
                subject,
                "The sla_hours is not a non-negative integer or null.",
            ));
        }
    }
}

pub fn validate_review_comment(comment: &Value) -> Vec<Value> {
    let mut findings = Vec::new();
    let subject = get_str(comment, "comment_id")
        .filter(|s| id_valid(s))
        .unwrap_or("review_comment")
        .to_string();
    if !check_closed_world(
        comment,
        &subject,
        &COMMENT_REQUIRED,
        &COMMENT_ALLOWED,
        &mut findings,
    ) {
        return findings;
    }
    let non_empty = |field: &str| {
        comment
            .get(field)
            .and_then(Value::as_str)
            .map(|s| !s.is_empty())
            .unwrap_or(false)
    };
    if !non_empty("author_id") {
        findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The comment author_id must be a non-empty string.",
        ));
    }
    match comment.get("author_role").and_then(Value::as_str) {
        Some("human") | Some("agent") => {}
        _ => findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The comment author_role must be human or agent.",
        )),
    }
    if !non_empty("body") {
        findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The comment body must be a non-empty string.",
        ));
    }
    if comment
        .get("canonicalization_version")
        .and_then(Value::as_str)
        != Some("jcs-rfc8785-1")
    {
        findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The comment canonicalization_version must be jcs-rfc8785-1.",
        ));
    }
    match comment.get("comment_class").and_then(Value::as_str) {
        Some(class) if COMMENT_CLASSES.contains(&class) => {}
        _ => findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The comment comment_class is outside the closed enum.",
        )),
    }
    match comment.get("comment_id").and_then(Value::as_str) {
        Some(id) if id_valid(id) => {}
        _ => findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The comment comment_id is not a valid identifier.",
        )),
    }
    match comment.get("created_at") {
        Some(value) if is_timestamp_record(value) => {}
        _ => findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The comment created_at is not a timestamp record.",
        )),
    }
    if comment.get("record_kind").and_then(Value::as_str) != Some("themis.review_comment.v1") {
        findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The comment record_kind must be themis.review_comment.v1.",
        ));
    }
    match comment.get("report_content_hash") {
        Some(value) if is_digest_record(value) => {}
        _ => findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The comment report_content_hash is not a digest record.",
        )),
    }
    match comment.get("report_id").and_then(Value::as_str) {
        Some(id) if id_valid(id) => {}
        _ => findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The comment report_id is not a valid identifier.",
        )),
    }
    if comment.get("schema_version").and_then(Value::as_str) != Some("1.0") {
        findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The comment schema_version must be 1.0.",
        ));
    }
    if !non_empty("source_revision") {
        findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The comment source_revision must be a non-empty string.",
        ));
    }
    match comment.get("status").and_then(Value::as_str) {
        Some(status) if COMMENT_STATUSES.contains(&status) => {}
        _ => findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The comment status is outside the closed enum.",
        )),
    }
    if let Some(target_report_id) = check_target(comment, &subject, &mut findings, "TRP-VR-01") {
        if comment.get("report_id").and_then(Value::as_str) != Some(target_report_id.as_str()) {
            findings.push(finding(
                "TRP-VR-20",
                &subject,
                "The comment target.report_id differs from report_id.",
            ));
        }
    }
    check_optional_date_and_sla(comment, &subject, &mut findings);
    findings
}

pub fn validate_review_transition(
    from_state: &str,
    transition: &str,
) -> Result<&'static str, String> {
    match (from_state, transition) {
        ("draft", "submit_for_review") => Ok("needs_review"),
        ("needs_review", "comment_added") => Ok("needs_review"),
        ("needs_review", "approve") => Ok("reviewed"),
        ("needs_review", "request_changes") => Ok("draft"),
        ("needs_review", "reject") => Ok("rejected"),
        ("needs_review", "deepen_evidence") => Ok("needs_review"),
        ("reviewed", "reopen_revision") => Ok("draft"),
        ("rejected", "reopen_revision") => Ok("draft"),
        _ => Err(format!(
            "invalid review transition {} from state {}",
            transition, from_state
        )),
    }
}

fn expected_transition(decision: &str) -> Option<&'static str> {
    match decision {
        "approved" => Some("approve"),
        "changes_requested" => Some("request_changes"),
        "rejected" => Some("reject"),
        "deeper_evidence_requested" => Some("deepen_evidence"),
        _ => None,
    }
}

pub fn validate_review_decision(
    decision: &Value,
    comments: &[Value],
    report: Option<&Value>,
) -> Vec<Value> {
    let mut findings = Vec::new();
    let subject = get_str(decision, "review_id")
        .filter(|s| id_valid(s))
        .unwrap_or("review_decision")
        .to_string();
    if !check_closed_world(
        decision,
        &subject,
        &DECISION_REQUIRED,
        &DECISION_ALLOWED,
        &mut findings,
    ) {
        return findings;
    }
    let non_empty = |field: &str| {
        decision
            .get(field)
            .and_then(Value::as_str)
            .map(|s| !s.is_empty())
            .unwrap_or(false)
    };
    if decision.get("record_kind").and_then(Value::as_str) != Some("themis.review_decision.v1") {
        findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The decision record_kind must be themis.review_decision.v1.",
        ));
    }
    if decision.get("schema_version").and_then(Value::as_str) != Some("1.0") {
        findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The decision schema_version must be 1.0.",
        ));
    }
    if decision
        .get("review_schema_version")
        .and_then(Value::as_str)
        != Some("1.0")
    {
        findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The decision review_schema_version must be 1.0.",
        ));
    }
    if decision
        .get("canonicalization_version")
        .and_then(Value::as_str)
        != Some("jcs-rfc8785-1")
    {
        findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The decision canonicalization_version must be jcs-rfc8785-1.",
        ));
    }
    match decision.get("review_id").and_then(Value::as_str) {
        Some(id) if id_valid(id) => {}
        _ => findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The decision review_id is not a valid identifier.",
        )),
    }
    for field in [
        "reviewer_id",
        "producer_id",
        "producer_version",
        "rationale",
        "source_revision",
    ] {
        if !non_empty(field) {
            findings.push(finding(
                "TRP-VR-01",
                &subject,
                &format!("The decision {} must be a non-empty string.", field),
            ));
        }
    }
    if decision.get("reviewer_kind").and_then(Value::as_str) != Some("human") {
        findings.push(finding("TRP-VR-20", &subject, "reviewer_kind is not human"));
    }
    let decision_value = decision.get("decision").and_then(Value::as_str);
    match decision_value {
        Some(value) if DECISIONS.contains(&value) => {}
        _ => findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The decision value is outside the closed enum.",
        )),
    }
    let transition = decision.get("transition").and_then(Value::as_str);
    match (decision_value, transition) {
        (Some(value), Some(transition)) => {
            match expected_transition(value) {
                Some(expected) if expected == transition => {}
                _ => findings.push(finding(
                    "TRP-VR-20",
                    &subject,
                    "The transition does not match the decision.",
                )),
            }
            if validate_review_transition("needs_review", transition).is_err() {
                findings.push(finding(
                    "TRP-VR-20",
                    &subject,
                    "The transition is outside the closed workflow table.",
                ));
            }
        }
        _ => findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The decision must carry decision and transition strings.",
        )),
    }
    match decision.get("claim_ids").and_then(Value::as_array) {
        Some(items) if !items.is_empty() => {
            let mut seen = BTreeSet::new();
            for item in items {
                match item.as_str() {
                    Some(id) if id_valid(id) => {
                        if !seen.insert(id.to_string()) {
                            findings.push(finding(
                                "TRP-VR-01",
                                &subject,
                                "The decision claim_ids contain a duplicate id.",
                            ));
                        }
                    }
                    _ => findings.push(finding(
                        "TRP-VR-01",
                        &subject,
                        "The decision claim_ids contains an invalid identifier.",
                    )),
                }
            }
        }
        _ => findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The decision claim_ids must be a non-empty array.",
        )),
    }
    let report_hash = decision.get("report_content_hash");
    let reviewed_hash = decision.get("reviewed_report_hash");
    for (field, value) in [
        ("report_content_hash", report_hash),
        ("reviewed_report_hash", reviewed_hash),
    ] {
        match value {
            Some(value) if is_digest_record(value) => {}
            _ => findings.push(finding(
                "TRP-VR-01",
                &subject,
                &format!("The decision {} is not a digest record.", field),
            )),
        }
    }
    if report_hash != reviewed_hash {
        findings.push(finding(
            "TRP-VR-20",
            &subject,
            "reviewed_report_hash differs from report_content_hash.",
        ));
    }
    match decision.get("decided_at") {
        Some(value) if is_timestamp_record(value) => {}
        _ => findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The decision decided_at is not a timestamp record.",
        )),
    }
    match decision.get("prior_review_id") {
        Some(Value::Null) => {}
        Some(Value::String(id)) if id_valid(id) => {}
        _ => findings.push(finding(
            "TRP-VR-01",
            &subject,
            "The decision prior_review_id is neither null nor a valid identifier.",
        )),
    }
    check_optional_date_and_sla(decision, &subject, &mut findings);
    let target_report_id = check_target(decision, &subject, &mut findings, "TRP-VR-01");

    let comments_by_id: BTreeMap<String, String> = comments
        .iter()
        .filter_map(|comment| {
            let id = comment.get("comment_id").and_then(Value::as_str)?;
            let role = comment
                .get("author_role")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            Some((id.to_string(), role))
        })
        .collect();
    let review_id = decision.get("review_id").and_then(Value::as_str);
    if let Some(review_id) = review_id {
        if comments_by_id.contains_key(review_id) {
            findings.push(finding(
                "TRP-VR-20",
                &subject,
                "The decision review_id matches a comment id; a comment cannot be stored as a decision.",
            ));
        }
    }
    let considered = get_strings(decision, "reviews_considered");
    let considered_array_empty = decision
        .get("reviews_considered")
        .and_then(Value::as_array)
        .map(|a| a.is_empty())
        .unwrap_or(true);
    if considered_array_empty || considered.is_empty() {
        findings.push(finding(
            "TRP-VR-20",
            &subject,
            "The decision must cite at least one comment in reviews_considered.",
        ));
    }
    let mut resolved_roles: Vec<String> = Vec::new();
    for comment_id in &considered {
        match comments_by_id.get(comment_id) {
            Some(role) => resolved_roles.push(role.clone()),
            None => findings.push(finding(
                "TRP-VR-20",
                &subject,
                &format!("The decision cites unknown comment id {}.", comment_id),
            )),
        }
    }
    if !resolved_roles.is_empty() && !resolved_roles.iter().any(|role| role == "human") {
        findings.push(finding(
            "TRP-VR-20",
            &subject,
            "decision cites only agent-authored comments; an agent-authored comment is not a review decision",
        ));
    }

    if let Some(report) = report {
        let report_hash_matches = report
            .get("report_content_hash")
            .map(|value| Some(value) == report_hash)
            .unwrap_or(false);
        if !report_hash_matches {
            findings.push(finding(
                "TRP-VR-20",
                &subject,
                "The decision report_content_hash does not match the report report_content_hash.",
            ));
        }
        if decision.get("source_revision").and_then(Value::as_str)
            != report.get("source_revision").and_then(Value::as_str)
        {
            findings.push(finding(
                "TRP-VR-20",
                &subject,
                "The decision source_revision does not match the report source_revision.",
            ));
        }
        if let Some(target_id) = &target_report_id {
            if report.get("report_id").and_then(Value::as_str) != Some(target_id.as_str()) {
                findings.push(finding(
                    "TRP-VR-20",
                    &subject,
                    "The decision target.report_id differs from the report report_id.",
                ));
            }
        }
        let report_claim_ids: BTreeSet<String> = report
            .get("queue_items")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.get("claim_id").and_then(Value::as_str))
                    .map(|id| id.to_string())
                    .collect()
            })
            .unwrap_or_default();
        for claim_id in get_strings(decision, "claim_ids") {
            if !report_claim_ids.contains(&claim_id) {
                findings.push(finding(
                    "TRP-VR-20",
                    &subject,
                    &format!(
                        "The decision claim id {} does not resolve to a report queue item.",
                        claim_id
                    ),
                ));
            }
        }
    }
    findings
}

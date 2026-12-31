use std::collections::{BTreeMap, BTreeSet};

use crate::json::Value;
use crate::record::{RuleError, ACTIVE_REGISTRY_VERSION, ACTIVE_RULES};

pub const ESTABLISHED: [&str; 5] = [
    "proven_static",
    "checked_static",
    "checked_runtime",
    "tested",
    "assumed",
];

pub fn status_rank(status: &str) -> i32 {
    match status {
        "proven_static" => 6,
        "checked_static" => 5,
        "checked_runtime" => 4,
        "tested" => 3,
        "assumed" => 2,
        "unknown" => 1,
        "rejected" => 0,
        "not_applicable" => -1,
        _ => 1,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveStatus {
    pub declared: String,
    pub effective: String,
    pub reason_code: Option<String>,
    pub reason_chain: Vec<String>,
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

pub fn graph_edges(package: &Value) -> BTreeMap<String, Vec<String>> {
    let claims = index_records(package, "claims", "claim_id");
    let evidence = index_records(package, "evidence", "evidence_id");
    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for id in claims.keys() {
        edges.entry(id.clone()).or_default();
    }
    for id in evidence.keys() {
        edges.entry(id.clone()).or_default();
    }

    for (cid, claim) in &claims {
        let set = edges.entry(cid.clone()).or_default();
        if let Some(entries) = claim.get("derived_from").and_then(Value::as_array) {
            for entry in entries {
                let kind = entry.get("kind").and_then(Value::as_str);
                let id = entry.get("id").and_then(Value::as_str);
                if let (Some(kind), Some(id)) = (kind, id) {
                    match kind {
                        "claim" if claims.contains_key(id) => {
                            set.insert(id.to_string());
                        }
                        "evidence" if evidence.contains_key(id) => {
                            set.insert(id.to_string());
                        }
                        _ => {}
                    }
                }
            }
        }
        if let Some(refs) = claim.get("evidence_refs").and_then(Value::as_array) {
            for entry in refs {
                if let Some(id) = entry.get("evidence_id").and_then(Value::as_str) {
                    if evidence.contains_key(id) {
                        set.insert(id.to_string());
                    }
                }
            }
        }
    }

    for (eid, record) in &evidence {
        let set = edges.entry(eid.clone()).or_default();
        if let Some(entries) = record.get("dependencies").and_then(Value::as_array) {
            for entry in entries {
                let kind = entry.get("kind").and_then(Value::as_str);
                let id = entry.get("id").and_then(Value::as_str);
                if let (Some(kind), Some(id)) = (kind, id) {
                    match kind {
                        "claim" if claims.contains_key(id) => {
                            set.insert(id.to_string());
                        }
                        "evidence" if evidence.contains_key(id) => {
                            set.insert(id.to_string());
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    edges
        .into_iter()
        .map(|(node, deps)| (node, deps.into_iter().collect()))
        .collect()
}

pub fn find_cycle_in_edges(edges: &BTreeMap<String, Vec<String>>) -> Option<Vec<String>> {
    let mut state: BTreeMap<String, u8> = BTreeMap::new();
    let mut stack: Vec<String> = Vec::new();
    for node in edges.keys() {
        if state.get(node).copied().unwrap_or(0) == 0 {
            if let Some(cycle) = dfs_cycle(node, edges, &mut state, &mut stack) {
                return Some(cycle);
            }
        }
    }
    None
}

fn dfs_cycle(
    node: &str,
    edges: &BTreeMap<String, Vec<String>>,
    state: &mut BTreeMap<String, u8>,
    stack: &mut Vec<String>,
) -> Option<Vec<String>> {
    state.insert(node.to_string(), 1);
    stack.push(node.to_string());
    if let Some(deps) = edges.get(node) {
        for nxt in deps {
            match state.get(nxt).copied().unwrap_or(0) {
                1 => {
                    if let Some(pos) = stack.iter().position(|n| n == nxt) {
                        let mut cycle = stack[pos..].to_vec();
                        cycle.push(nxt.clone());
                        return Some(cycle);
                    }
                }
                0 => {
                    if let Some(cycle) = dfs_cycle(nxt, edges, state, stack) {
                        return Some(cycle);
                    }
                }
                _ => {}
            }
        }
    }
    stack.pop();
    state.insert(node.to_string(), 2);
    None
}

pub fn find_cycle(package: &Value) -> Option<Vec<String>> {
    find_cycle_in_edges(&graph_edges(package))
}

pub fn topological_order(package: &Value) -> Result<Vec<String>, RuleError> {
    let edges = graph_edges(package);
    if let Some(cycle) = find_cycle_in_edges(&edges) {
        return Err(RuleError::new(
            "ASR-E-DEP-CYCLE",
            format!("dependency graph cycle: {}", cycle.join(" -> ")),
            None,
        ));
    }
    let mut state: BTreeMap<String, u8> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();
    for node in edges.keys() {
        if state.get(node).copied().unwrap_or(0) == 0 {
            dfs_topo(node, &edges, &mut state, &mut order);
        }
    }
    Ok(order)
}

fn dfs_topo(
    node: &str,
    edges: &BTreeMap<String, Vec<String>>,
    state: &mut BTreeMap<String, u8>,
    order: &mut Vec<String>,
) {
    state.insert(node.to_string(), 1);
    if let Some(deps) = edges.get(node) {
        for nxt in deps {
            if state.get(nxt).copied().unwrap_or(0) == 0 {
                dfs_topo(nxt, edges, state, order);
            }
        }
    }
    state.insert(node.to_string(), 2);
    order.push(node.to_string());
}

pub fn effective_statuses(package: &Value) -> BTreeMap<String, EffectiveStatus> {
    let claims = index_records(package, "claims", "claim_id");
    let evidence = index_records(package, "evidence", "evidence_id");
    let assumptions = index_records(package, "assumptions", "assumption_id");
    let mut evaluator = Evaluator {
        claims,
        evidence,
        assumptions,
        memo: BTreeMap::new(),
        visiting_claims: BTreeSet::new(),
        visiting_evidence: BTreeSet::new(),
    };
    let claim_ids: Vec<String> = evaluator.claims.keys().cloned().collect();
    for cid in claim_ids {
        let _ = evaluator.eval_claim(&cid);
    }
    evaluator.memo
}

struct Evaluator<'a> {
    claims: BTreeMap<String, &'a Value>,
    evidence: BTreeMap<String, &'a Value>,
    assumptions: BTreeMap<String, &'a Value>,
    memo: BTreeMap<String, EffectiveStatus>,
    visiting_claims: BTreeSet<String>,
    visiting_evidence: BTreeSet<String>,
}

impl<'a> Evaluator<'a> {
    fn assumption_state(&self, aid: &str) -> Option<&'a str> {
        let rec = self.assumptions.get(aid).copied()?;
        rec.get("acceptance_state").and_then(Value::as_str)
    }

    fn claim_required_status(&self, cid: &str) -> String {
        self.claims
            .get(cid)
            .copied()
            .and_then(|c| c.get("required_status"))
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string()
    }

    fn check_evidence(&mut self, eid: &str) -> Result<(), String> {
        if !self.visiting_evidence.insert(eid.to_string()) {
            return Err(format!("{} (dependency cycle)", eid));
        }
        let result = self.check_evidence_inner(eid);
        self.visiting_evidence.remove(eid);
        result
    }

    fn check_evidence_inner(&mut self, eid: &str) -> Result<(), String> {
        let Some(rec) = self.evidence.get(eid).copied() else {
            return Err(format!("{} (missing evidence)", eid));
        };
        let status = rec
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("missing");
        let retrievable = rec
            .get("artifact_retrievable")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if status != "valid" || !retrievable {
            return Err(format!(
                "{} (status={}, artifact_retrievable={})",
                eid, status, retrievable
            ));
        }
        if let Some(deps) = rec.get("dependencies").and_then(Value::as_array) {
            for entry in deps {
                let kind = entry.get("kind").and_then(Value::as_str);
                let id = entry.get("id").and_then(Value::as_str);
                match (kind, id) {
                    (Some("evidence"), Some(dep_id)) => {
                        if let Err(detail) = self.check_evidence(dep_id) {
                            return Err(format!("{} -> {}", eid, detail));
                        }
                    }
                    (Some("claim"), Some(dep_id)) => {
                        if !self.claims.contains_key(dep_id) {
                            return Err(format!("{} -> claim {} (missing)", eid, dep_id));
                        }
                        let dep_eff = self.eval_claim(dep_id);
                        if !ESTABLISHED.contains(&dep_eff.effective.as_str()) {
                            return Err(format!("{} -> {} ({})", eid, dep_id, dep_eff.effective));
                        }
                        let req = self.claim_required_status(dep_id);
                        if status_rank(&dep_eff.effective) < status_rank(&req) {
                            return Err(format!(
                                "{} -> {} ({}, below required_status {})",
                                eid, dep_id, dep_eff.effective, req
                            ));
                        }
                    }
                    (Some("assumption"), Some(dep_id)) => {
                        if self.assumption_state(dep_id) != Some("accepted") {
                            let state = self.assumption_state(dep_id).unwrap_or("missing");
                            return Err(format!("{} -> assumption {} ({})", eid, dep_id, state));
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn eval_claim(&mut self, cid: &str) -> EffectiveStatus {
        if let Some(existing) = self.memo.get(cid) {
            return existing.clone();
        }
        let Some(claim) = self.claims.get(cid).copied() else {
            return EffectiveStatus {
                declared: "unknown".to_string(),
                effective: "unknown".to_string(),
                reason_code: Some("dependency_not_established".to_string()),
                reason_chain: vec![format!("{} (missing claim)", cid)],
            };
        };
        if !self.visiting_claims.insert(cid.to_string()) {
            return EffectiveStatus {
                declared: claim
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_string(),
                effective: "unknown".to_string(),
                reason_code: Some("dependency_not_established".to_string()),
                reason_chain: vec![format!("{} (dependency cycle)", cid)],
            };
        }

        let declared = claim
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("unknown")
            .to_string();
        let basis = claim.get("status_basis").and_then(Value::as_object);

        let result = if declared == "rejected" {
            EffectiveStatus {
                declared: declared.clone(),
                effective: "rejected".to_string(),
                reason_code: None,
                reason_chain: Vec::new(),
            }
        } else {
            let mut early: Option<EffectiveStatus> = None;
            if declared == "not_applicable" {
                let rule = claim.get("rule_id").and_then(Value::as_str);
                let registry = claim.get("registry_version").and_then(Value::as_str);
                let basis_rule = basis.and_then(|b| b.get("rule_id")).and_then(Value::as_str);
                let basis_registry = basis
                    .and_then(|b| b.get("registry_version"))
                    .and_then(Value::as_str);
                let basis_kind = basis
                    .and_then(|b| b.get("basis_kind"))
                    .and_then(Value::as_str);
                let resolved = rule.map(|r| ACTIVE_RULES.contains(&r)).unwrap_or(false)
                    && registry == Some(ACTIVE_REGISTRY_VERSION)
                    && basis_rule == rule
                    && basis_registry == registry
                    && basis_kind == Some("tool");
                if !resolved {
                    early = Some(EffectiveStatus {
                        declared: declared.clone(),
                        effective: "unknown".to_string(),
                        reason_code: Some("unresolved_applicability_rule".to_string()),
                        reason_chain: Vec::new(),
                    });
                }
            } else if declared == "assumed" {
                let mut chain = Vec::new();
                let mut all_accepted = true;
                if let Some(ids) = claim.get("assumption_ids").and_then(Value::as_array) {
                    for id_val in ids {
                        if let Some(aid) = id_val.as_str() {
                            if self.assumption_state(aid) != Some("accepted") {
                                all_accepted = false;
                                let state = self.assumption_state(aid).unwrap_or("missing");
                                chain.push(format!("{} <- {} ({})", cid, aid, state));
                            }
                        }
                    }
                }
                if !all_accepted {
                    early = Some(EffectiveStatus {
                        declared: declared.clone(),
                        effective: "unknown".to_string(),
                        reason_code: Some("unaccepted_assumption".to_string()),
                        reason_chain: chain,
                    });
                }
            }

            if let Some(early_result) = early {
                early_result
            } else {
                let mut chain: Vec<String> = Vec::new();
                let mut failed = false;

                let mut evidence_deps: BTreeSet<String> = BTreeSet::new();
                if let Some(items) = claim.get("evidence_ids").and_then(Value::as_array) {
                    for item in items {
                        if let Some(id) = item.as_str() {
                            evidence_deps.insert(id.to_string());
                        }
                    }
                }
                if let Some(items) = claim.get("evidence_refs").and_then(Value::as_array) {
                    for item in items {
                        if let Some(id) = item.get("evidence_id").and_then(Value::as_str) {
                            evidence_deps.insert(id.to_string());
                        }
                    }
                }
                let mut assumption_deps: BTreeSet<String> = BTreeSet::new();
                if let Some(items) = claim.get("assumption_ids").and_then(Value::as_array) {
                    for item in items {
                        if let Some(id) = item.as_str() {
                            assumption_deps.insert(id.to_string());
                        }
                    }
                }
                let mut claim_deps: BTreeSet<String> = BTreeSet::new();
                if let Some(items) = claim.get("derived_from").and_then(Value::as_array) {
                    for entry in items {
                        let kind = entry.get("kind").and_then(Value::as_str);
                        let id = entry.get("id").and_then(Value::as_str);
                        match (kind, id) {
                            (Some("evidence"), Some(id)) => {
                                evidence_deps.insert(id.to_string());
                            }
                            (Some("assumption"), Some(id)) => {
                                assumption_deps.insert(id.to_string());
                            }
                            (Some("claim"), Some(id)) => {
                                claim_deps.insert(id.to_string());
                            }
                            _ => {}
                        }
                    }
                }

                for eid in &evidence_deps {
                    if let Err(detail) = self.check_evidence(eid) {
                        failed = true;
                        chain.push(format!("{} <- {}", cid, detail));
                    }
                }
                for aid in &assumption_deps {
                    if self.assumption_state(aid) != Some("accepted") {
                        failed = true;
                        let state = self.assumption_state(aid).unwrap_or("missing");
                        chain.push(format!("{} <- {} ({})", cid, aid, state));
                    }
                }
                for dep_id in &claim_deps {
                    if !self.claims.contains_key(dep_id) {
                        failed = true;
                        chain.push(format!("{} <- {} (missing)", cid, dep_id));
                        continue;
                    }
                    let dep_eff = self.eval_claim(dep_id);
                    let dep_req = self.claim_required_status(dep_id);
                    let failure: Option<String> =
                        if !ESTABLISHED.contains(&dep_eff.effective.as_str()) {
                            Some(dep_eff.effective.clone())
                        } else if status_rank(&dep_eff.effective) < status_rank(&dep_req) {
                            Some(format!(
                                "{}, below required_status {}",
                                dep_eff.effective, dep_req
                            ))
                        } else if status_rank(&dep_eff.effective) < status_rank(&declared) {
                            Some(format!(
                                "{}, below declared status {}",
                                dep_eff.effective, declared
                            ))
                        } else {
                            None
                        };
                    if let Some(detail) = failure {
                        failed = true;
                        chain.push(format!("{} <- {} ({})", cid, dep_id, detail));
                        chain.extend(dep_eff.reason_chain.iter().cloned());
                    }
                }

                let base = match declared.as_str() {
                    "unknown" => EffectiveStatus {
                        declared: declared.clone(),
                        effective: "unknown".to_string(),
                        reason_code: basis
                            .and_then(|b| b.get("reason_code"))
                            .and_then(Value::as_str)
                            .map(|s| s.to_string()),
                        reason_chain: Vec::new(),
                    },
                    "not_applicable" => EffectiveStatus {
                        declared: declared.clone(),
                        effective: "not_applicable".to_string(),
                        reason_code: None,
                        reason_chain: Vec::new(),
                    },
                    "assumed" => EffectiveStatus {
                        declared: declared.clone(),
                        effective: "assumed".to_string(),
                        reason_code: None,
                        reason_chain: Vec::new(),
                    },
                    other if ESTABLISHED.contains(&other) => EffectiveStatus {
                        declared: declared.clone(),
                        effective: other.to_string(),
                        reason_code: None,
                        reason_chain: Vec::new(),
                    },
                    _ => EffectiveStatus {
                        declared: declared.clone(),
                        effective: "unknown".to_string(),
                        reason_code: None,
                        reason_chain: Vec::new(),
                    },
                };
                if failed {
                    EffectiveStatus {
                        declared: declared.clone(),
                        effective: "unknown".to_string(),
                        reason_code: Some("dependency_not_established".to_string()),
                        reason_chain: chain,
                    }
                } else {
                    base
                }
            }
        };

        self.visiting_claims.remove(cid);
        self.memo.insert(cid.to_string(), result.clone());
        result
    }
}

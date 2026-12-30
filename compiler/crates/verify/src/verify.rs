//! Independent TIR verifier for the declared V1 fragment.
//!
//! Uses the bounded decoder (`decoder`), the canonical TIR helpers and its own
//! copy of the v0.0.6 closed-world structural rules (`schema`); it never calls
//! the compiler validator `themis_tir::validate_document`. Semantic obligations
//! are evaluated by the closed rule set in `obligations`.

use std::collections::BTreeMap;

use themis_diag::{registry_entry, Diagnostic, DiagnosticCode};
use themis_tir::{canonical_json, tir_hash_record, whole_file_range, Value};

use crate::decoder::{
    check_document_bounds, decode_bounded, MAX_BYTES, MAX_DEPTH, MAX_INSTRUCTIONS, MAX_NODES,
    MAX_TYPE_NESTING,
};
use crate::obligations::{evaluate, finalize, obligation_status, Claim, Evidence, Location};
use crate::proof::{build_proof, check_proof};
use crate::schema::first_structural_error;

pub use crate::obligations::OBLIGATION_IDS;

const TIR18: &str = "TIR-18";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Fail { code: String },
    Unknown,
    Unsupported,
}

impl Verdict {
    pub fn as_string(&self) -> String {
        match self {
            Verdict::Pass => "pass".to_string(),
            Verdict::Fail { code } => format!("fail({})", code),
            Verdict::Unknown => "unknown".to_string(),
            Verdict::Unsupported => "unsupported".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Obligation {
    pub id: &'static str,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationReport {
    pub verdict: Verdict,
    pub obligations: Vec<Obligation>,
    /// Schema 1.2 diagnostics: empty on pass or obligation fail, one diagnostic
    /// on structural/canonical fail.
    pub diagnostics: Vec<Diagnostic>,
    pub claims: Vec<Claim>,
    pub evidence: Vec<Evidence>,
}

impl VerificationReport {
    pub fn obligation_status(&self, id: &str) -> Option<&str> {
        self.obligations
            .iter()
            .find(|obligation| obligation.id == id)
            .map(|obligation| obligation.status.as_str())
    }
}

fn fail_diagnostic(code: &'static str, bytes: &[u8]) -> Diagnostic {
    let parsed = DiagnosticCode::parse(code).expect("verifier fail code is a registered code");
    let entry = registry_entry(parsed);
    Diagnostic::new(parsed, whole_file_range("", bytes)).with_actual(entry.explanation)
}

fn reject_report(code: &'static str, bytes: &[u8], with_diagnostic: bool) -> VerificationReport {
    let struct_status = format!("fail({})", code);
    let obligations = OBLIGATION_IDS
        .iter()
        .map(|id| Obligation {
            id,
            status: if *id == "VR-STRUCT" {
                struct_status.clone()
            } else {
                "unknown".to_string()
            },
        })
        .collect();
    let diagnostics = if with_diagnostic {
        vec![fail_diagnostic(code, bytes)]
    } else {
        Vec::new()
    };
    let claim = Claim {
        claim_id: "clm_000001".to_string(),
        obligation_id: "VR-STRUCT",
        domain: "structural",
        rule_id: code,
        verdict: "failed",
        proposition:
            "The document is canonical TIR schema 0.0.6 and passes all independent structural rules"
                .to_string(),
        location: Location::default(),
        reason: Some(format!("document rejected with {}", code)),
        evidence_id: "evd_000001".to_string(),
        proof: None,
    };
    let evidence = vec![Evidence {
        evidence_id: "evd_000001".to_string(),
        kind: "tir_span",
        tir_hash: None,
        tir_path: "$".to_string(),
        location: Location::default(),
    }];
    VerificationReport {
        verdict: Verdict::Fail {
            code: code.to_string(),
        },
        obligations,
        diagnostics,
        claims: vec![claim],
        evidence,
    }
}

fn structural_claim() -> Claim {
    let proposition =
        "The document is canonical TIR schema 0.0.6 and passes all independent structural rules"
            .to_string();
    let premises = vec![(
        "$".to_string(),
        "canonical TIR schema 0.0.6 bytes validated".to_string(),
    )];
    let proof = build_proof(&proposition, "STRUCT-CANONICAL", &premises);
    let (verdict, reason, proof) = match check_proof(&proof, &proposition) {
        Ok(()) => ("proven_static", None, Some(proof)),
        Err(code) => ("unknown", Some(format!("proof_rejected:{}", code)), None),
    };
    Claim {
        claim_id: String::new(),
        obligation_id: "VR-STRUCT",
        domain: "structural",
        rule_id: "STRUCT-CANONICAL",
        verdict,
        proposition,
        location: Location::default(),
        reason,
        evidence_id: String::new(),
        proof,
    }
}

/// Verify canonical TIR bytes independently. Out-of-fragment obligations are
/// `unsupported` or `unknown` (partial coverage), never `absent`.
pub fn verify_bytes(bytes: &[u8]) -> VerificationReport {
    let document = match decode_bounded(bytes) {
        Ok(document) => document,
        Err(error) => {
            if error.code == "VR-DECODE-JSON" && crate::decoder::is_valid_json_with_floats(bytes) {
                return reject_report(TIR18, bytes, true);
            }
            return reject_report(error.code, bytes, false);
        }
    };
    if let Err(error) = check_document_bounds(&document) {
        return reject_report(error.code, bytes, false);
    }
    let canonical = match canonical_json(&document) {
        Ok(canonical) => canonical,
        Err(_) => return reject_report(TIR18, bytes, true),
    };
    if canonical != bytes {
        return reject_report(TIR18, bytes, true);
    }
    if let Some(code) = first_structural_error(&document) {
        return reject_report(code, bytes, true);
    }
    let tir_hash = tir_hash_record(&document)
        .ok()
        .map(|record| format!("sha256:{}", record.digest));
    let evaluated = evaluate(&document, tir_hash.as_deref());
    let mut claims = evaluated.claims;
    claims.push(structural_claim());
    let assembled = finalize(claims, tir_hash.as_deref());

    let obligations = OBLIGATION_IDS
        .iter()
        .map(|id| Obligation {
            id,
            status: obligation_status(&assembled.claims, id),
        })
        .collect();
    let verdict = assembled
        .claims
        .iter()
        .find(|claim| claim.verdict == "failed")
        .map(|claim| Verdict::Fail {
            code: claim.rule_id.to_string(),
        })
        .unwrap_or(Verdict::Pass);
    VerificationReport {
        verdict,
        obligations,
        diagnostics: Vec::new(),
        claims: assembled.claims,
        evidence: assembled.evidence,
    }
}

fn location_json(location: &Location) -> Value {
    let mut map = BTreeMap::new();
    map.insert(
        "function".to_string(),
        Value::String(location.function.clone()),
    );
    map.insert(
        "block".to_string(),
        match &location.block {
            Some(block) => Value::String(block.clone()),
            None => Value::Null,
        },
    );
    map.insert(
        "instruction".to_string(),
        match &location.instruction {
            Some(instruction) => Value::String(instruction.clone()),
            None => Value::Null,
        },
    );
    Value::Object(map)
}

fn claim_json(claim: &Claim) -> Value {
    let mut map = BTreeMap::new();
    map.insert(
        "claim_id".to_string(),
        Value::String(claim.claim_id.clone()),
    );
    map.insert(
        "domain".to_string(),
        Value::String(claim.domain.to_string()),
    );
    map.insert(
        "evidence_id".to_string(),
        Value::String(claim.evidence_id.clone()),
    );
    map.insert("location".to_string(), location_json(&claim.location));
    map.insert(
        "obligation_id".to_string(),
        Value::String(claim.obligation_id.to_string()),
    );
    map.insert(
        "proof".to_string(),
        claim.proof.clone().unwrap_or(Value::Null),
    );
    map.insert(
        "proposition".to_string(),
        Value::String(claim.proposition.clone()),
    );
    map.insert(
        "reason".to_string(),
        match &claim.reason {
            Some(reason) => Value::String(reason.clone()),
            None => Value::Null,
        },
    );
    map.insert(
        "rule_id".to_string(),
        Value::String(claim.rule_id.to_string()),
    );
    map.insert(
        "verdict".to_string(),
        Value::String(claim.verdict.to_string()),
    );
    Value::Object(map)
}

fn evidence_json(evidence: &Evidence) -> Value {
    let mut map = BTreeMap::new();
    map.insert(
        "evidence_id".to_string(),
        Value::String(evidence.evidence_id.clone()),
    );
    map.insert("kind".to_string(), Value::String(evidence.kind.to_string()));
    map.insert("location".to_string(), location_json(&evidence.location));
    map.insert(
        "tir_hash".to_string(),
        match &evidence.tir_hash {
            Some(hash) => Value::String(hash.clone()),
            None => Value::Null,
        },
    );
    map.insert(
        "tir_path".to_string(),
        Value::String(evidence.tir_path.clone()),
    );
    Value::Object(map)
}

/// Canonical one-line report JSON for a verification result.
pub fn report_to_json(report: &VerificationReport, bytes: &[u8]) -> String {
    let tir_hash = decode_bounded(bytes)
        .ok()
        .and_then(|document| tir_hash_record(&document).ok())
        .map(|record| format!("sha256:{}", record.digest))
        .unwrap_or_else(|| "sha256:".to_string());
    let claims: Vec<Value> = report.claims.iter().map(claim_json).collect();
    let evidence: Vec<Value> = report.evidence.iter().map(evidence_json).collect();
    let mut bounds = BTreeMap::new();
    bounds.insert("max_bytes".to_string(), Value::Int(MAX_BYTES as i64));
    bounds.insert("max_depth".to_string(), Value::Int(MAX_DEPTH as i64));
    bounds.insert(
        "max_instructions".to_string(),
        Value::Int(MAX_INSTRUCTIONS as i64),
    );
    bounds.insert("max_nodes".to_string(), Value::Int(MAX_NODES as i64));
    bounds.insert(
        "max_type_nesting".to_string(),
        Value::Int(MAX_TYPE_NESTING as i64),
    );
    let mut map = BTreeMap::new();
    map.insert(
        "canonical_form_version".to_string(),
        Value::String("0.0.6".to_string()),
    );
    map.insert("claims".to_string(), Value::Array(claims));
    map.insert("decoder_bounds".to_string(), Value::Object(bounds));
    map.insert("evidence".to_string(), Value::Array(evidence));
    map.insert(
        "ruleset".to_string(),
        Value::String("themis-verify.obligations.v2".to_string()),
    );
    map.insert(
        "ruleset_version".to_string(),
        Value::String("0.1.0".to_string()),
    );
    map.insert("tir_hash".to_string(), Value::String(tir_hash));
    map.insert(
        "tir_schema_version".to_string(),
        Value::String("0.0.6".to_string()),
    );
    map.insert(
        "verdict".to_string(),
        Value::String(report.verdict.as_string()),
    );
    map.insert(
        "verifier".to_string(),
        Value::String("themis-verify".to_string()),
    );
    map.insert(
        "verifier_version".to_string(),
        Value::String("0.1.0".to_string()),
    );
    let bytes = canonical_json(&Value::Object(map)).expect("report is canonical JSON");
    String::from_utf8(bytes).expect("report is UTF-8")
}

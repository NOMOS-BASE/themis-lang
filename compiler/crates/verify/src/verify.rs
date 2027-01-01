//! Independent TIR verifier for the declared V1 fragment.
//!
//! Uses the bounded decoder (`decoder`), the canonical TIR helpers and its own
//! copy of the v0.0.8 closed-world structural rules (`schema`); it never calls
//! the compiler validator `themis_tir::validate_document`. Semantic obligations
//! are evaluated by the closed rule set in `obligations`.

use std::collections::BTreeMap;

use themis_diag::{registry_entry, Diagnostic, DiagnosticCode};
use themis_tir::{canonical_json, parse_json_strict, tir_hash_record, whole_file_range, Value};

use crate::decoder::{
    check_document_bounds, decode_bounded, MAX_BYTES, MAX_DEPTH, MAX_INSTRUCTIONS, MAX_NODES,
    MAX_TYPE_NESTING,
};
use crate::obligations::{evaluate, finalize, obligation_status, Claim, Evidence, Location};
use crate::proof::{build_proof, check_proof};
use crate::schema::{first_structural_error, CANONICAL_FORM_VERSION, TIR_SCHEMA_VERSION};

pub use crate::obligations::OBLIGATION_IDS;

const TIR18: &str = "TIR-18";
pub const RULESET: &str = "themis-verify.obligations.v3";
pub const RULESET_VERSION: &str = "0.2.0";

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
        proposition: format!(
            "The document is canonical TIR schema {} and passes all independent structural rules",
            TIR_SCHEMA_VERSION
        ),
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
    let proposition = format!(
        "The document is canonical TIR schema {} and passes all independent structural rules",
        TIR_SCHEMA_VERSION
    );
    let premises = vec![(
        "$".to_string(),
        format!(
            "canonical TIR schema {} bytes validated",
            TIR_SCHEMA_VERSION
        ),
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
        Value::String(CANONICAL_FORM_VERSION.to_string()),
    );
    map.insert("claims".to_string(), Value::Array(claims));
    map.insert("decoder_bounds".to_string(), Value::Object(bounds));
    map.insert("evidence".to_string(), Value::Array(evidence));
    map.insert("ruleset".to_string(), Value::String(RULESET.to_string()));
    map.insert(
        "ruleset_version".to_string(),
        Value::String(RULESET_VERSION.to_string()),
    );
    map.insert("tir_hash".to_string(), Value::String(tir_hash));
    map.insert(
        "tir_schema_version".to_string(),
        Value::String(TIR_SCHEMA_VERSION.to_string()),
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

pub const CHANGE_CLASS_CODE: &str = "TIR-CHANGE-CLASS-01";
pub const CHANGE_CLASS_RULESET: &str = "themis-verify.change-class.v1";
pub const CHANGE_CLASS_RULESET_VERSION: &str = "0.1.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeClass {
    Export,
    Signature,
    Layout,
}

impl ChangeClass {
    pub fn as_str(self) -> &'static str {
        match self {
            ChangeClass::Export => "export",
            ChangeClass::Signature => "signature",
            ChangeClass::Layout => "layout",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeClassReport {
    pub verdict: String,
    pub code: Option<String>,
    pub change_class: Option<ChangeClass>,
    pub changed_classes: Vec<ChangeClass>,
    pub reason: Option<String>,
    pub rejected_document: Option<String>,
    pub module_id: Option<String>,
    pub details: Vec<String>,
    pub documents: Vec<(String, Option<String>)>,
    pub diagnostics: Vec<Diagnostic>,
}

fn doc_hash(bytes: &[u8]) -> Option<String> {
    decode_bounded(bytes)
        .ok()
        .and_then(|document| tir_hash_record(&document).ok())
        .map(|record| format!("sha256:{}", record.digest))
}

fn field_or_null(value: Option<&Value>) -> Value {
    value.cloned().unwrap_or(Value::Null)
}

fn export_projection(document: &Value) -> Value {
    let export_table = document.get("module").and_then(|m| m.get("export_table"));
    let schema_version = field_or_null(export_table.and_then(|t| t.get("schema_version")));
    let mut exports = Vec::new();
    if let Some(items) = export_table
        .and_then(|t| t.get("exports"))
        .and_then(Value::as_array)
    {
        for entry in items {
            let mut map = BTreeMap::new();
            map.insert(
                "export_name".to_string(),
                field_or_null(entry.get("export_name")),
            );
            map.insert("kind".to_string(), field_or_null(entry.get("kind")));
            map.insert(
                "symbol_id".to_string(),
                field_or_null(entry.get("symbol_id")),
            );
            map.insert("version".to_string(), field_or_null(entry.get("version")));
            exports.push(Value::Object(map));
        }
    }
    let mut map = BTreeMap::new();
    map.insert("schema_version".to_string(), schema_version);
    map.insert("exports".to_string(), Value::Array(exports));
    Value::Object(map)
}

fn signature_projection(document: &Value) -> Value {
    let mut functions_map = BTreeMap::new();
    if let Some(functions) = document
        .get("module")
        .and_then(|m| m.get("functions"))
        .and_then(Value::as_array)
    {
        for (index, function) in functions.iter().enumerate() {
            let id = function
                .get("id")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("<index:{}>", index));
            let mut map = BTreeMap::new();
            map.insert(
                "display_name".to_string(),
                field_or_null(function.get("display_name")),
            );
            map.insert(
                "visibility".to_string(),
                field_or_null(function.get("visibility")),
            );
            map.insert(
                "symbol_id".to_string(),
                field_or_null(function.get("symbol_id")),
            );
            map.insert(
                "signature".to_string(),
                field_or_null(function.get("signature")),
            );
            map.insert(
                "generic_params".to_string(),
                field_or_null(function.get("generic_params")),
            );
            map.insert(
                "effects".to_string(),
                field_or_null(function.get("effects")),
            );
            functions_map.insert(id, Value::Object(map));
        }
    }
    Value::Object(functions_map)
}

fn layout_projection(document: &Value) -> Value {
    let module = document.get("module");
    let mut map = BTreeMap::new();
    for key in [
        "module_name",
        "aliasing",
        "termination",
        "low_level",
        "runtime_checks",
        "conversion_relations",
        "declarations",
    ] {
        map.insert(
            key.to_string(),
            field_or_null(module.and_then(|m| m.get(key))),
        );
    }
    map.insert(
        "specializations".to_string(),
        field_or_null(
            module
                .and_then(|m| m.get("metadata"))
                .and_then(|md| md.get("specializations")),
        ),
    );
    let mut function_low_level = BTreeMap::new();
    if let Some(functions) = module
        .and_then(|m| m.get("functions"))
        .and_then(Value::as_array)
    {
        for (index, function) in functions.iter().enumerate() {
            let id = function
                .get("id")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| format!("<index:{}>", index));
            let low_level = function
                .get("low_level")
                .cloned()
                .unwrap_or(Value::Bool(false));
            function_low_level.insert(id, low_level);
        }
    }
    map.insert(
        "function_low_level".to_string(),
        Value::Object(function_low_level),
    );
    Value::Object(map)
}

fn push_diff_path(out: &mut Vec<String>, path: String) {
    if out.len() < 32 {
        out.push(path);
    }
}

fn collect_diff_paths(a: &Value, b: &Value, path: &str, out: &mut Vec<String>) {
    if out.len() >= 32 {
        return;
    }
    match (a, b) {
        (Value::Object(ma), Value::Object(mb)) => {
            let keys: std::collections::BTreeSet<&String> = ma.keys().chain(mb.keys()).collect();
            for key in keys {
                if out.len() >= 32 {
                    return;
                }
                let child = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{}.{}", path, key)
                };
                match (ma.get(key), mb.get(key)) {
                    (Some(av), Some(bv)) => collect_diff_paths(av, bv, &child, out),
                    (Some(_), None) => push_diff_path(out, format!("{}: only in a", child)),
                    (None, Some(_)) => push_diff_path(out, format!("{}: only in b", child)),
                    (None, None) => {}
                }
            }
        }
        (Value::Array(va), Value::Array(vb)) => {
            if va.len() != vb.len() {
                push_diff_path(
                    out,
                    format!("{}: length {} vs {}", path, va.len(), vb.len()),
                );
            }
            let common = va.len().min(vb.len());
            for index in 0..common {
                if out.len() >= 32 {
                    return;
                }
                let child = format!("{}[{}]", path, index);
                collect_diff_paths(&va[index], &vb[index], &child, out);
            }
        }
        (av, bv) => {
            if av != bv {
                push_diff_path(out, format!("{}: differs", path));
            }
        }
    }
}

pub fn classify_change_pair(a: &[u8], a_label: &str, b: &[u8], b_label: &str) -> ChangeClassReport {
    let hash_a = doc_hash(a);
    let hash_b = doc_hash(b);
    let documents = vec![(a_label.to_string(), hash_a), (b_label.to_string(), hash_b)];
    let ra = verify_bytes(a);
    let rb = verify_bytes(b);
    let rejected = |code: String,
                    rejected_label: &str,
                    module_id: Option<String>,
                    diagnostics: Vec<Diagnostic>| {
        ChangeClassReport {
            verdict: "rejected".to_string(),
            code: Some(code),
            change_class: None,
            changed_classes: Vec::new(),
            reason: Some("document_rejected".to_string()),
            rejected_document: Some(rejected_label.to_string()),
            module_id,
            details: Vec::new(),
            documents: documents.clone(),
            diagnostics,
        }
    };
    let code_for = |verdict: &Verdict| match verdict {
        Verdict::Fail { code } => code.clone(),
        _ => "TIR-21".to_string(),
    };
    if !matches!(ra.verdict, Verdict::Pass) {
        return rejected(code_for(&ra.verdict), "a", None, ra.diagnostics);
    }
    if !matches!(rb.verdict, Verdict::Pass) {
        return rejected(code_for(&rb.verdict), "b", None, rb.diagnostics);
    }
    let doc_a = match decode_bounded(a) {
        Ok(document) => document,
        Err(error) => return rejected(error.code.to_string(), "a", None, Vec::new()),
    };
    let doc_b = match decode_bounded(b) {
        Ok(document) => document,
        Err(error) => return rejected(error.code.to_string(), "b", None, Vec::new()),
    };
    let module_id_a = doc_a
        .get("module")
        .and_then(|m| m.get("module_id"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let module_id_b = doc_b
        .get("module")
        .and_then(|m| m.get("module_id"))
        .and_then(Value::as_str)
        .map(str::to_string);
    if module_id_a.is_none() || module_id_a != module_id_b {
        let detail = format!(
            "module_id differs: a={} b={}",
            module_id_a.as_deref().unwrap_or("<missing>"),
            module_id_b.as_deref().unwrap_or("<missing>")
        );
        return ChangeClassReport {
            verdict: "rejected".to_string(),
            code: Some(CHANGE_CLASS_CODE.to_string()),
            change_class: None,
            changed_classes: Vec::new(),
            reason: Some("module_id_mismatch".to_string()),
            rejected_document: None,
            module_id: module_id_a,
            details: vec![detail],
            documents,
            diagnostics: Vec::new(),
        };
    }
    let pa = [
        (
            ChangeClass::Export,
            export_projection(&doc_a),
            export_projection(&doc_b),
        ),
        (
            ChangeClass::Signature,
            signature_projection(&doc_a),
            signature_projection(&doc_b),
        ),
        (
            ChangeClass::Layout,
            layout_projection(&doc_a),
            layout_projection(&doc_b),
        ),
    ];
    let mut changed_classes = Vec::new();
    let mut details = Vec::new();
    for (class, left, right) in &pa {
        let left_bytes = canonical_json(left).unwrap_or_default();
        let right_bytes = canonical_json(right).unwrap_or_default();
        if left_bytes != right_bytes {
            if changed_classes.is_empty() {
                collect_diff_paths(left, right, "", &mut details);
                details.truncate(32);
            }
            changed_classes.push(*class);
        }
    }
    if changed_classes.is_empty() {
        return ChangeClassReport {
            verdict: "allowed".to_string(),
            code: None,
            change_class: None,
            changed_classes: Vec::new(),
            reason: None,
            rejected_document: None,
            module_id: module_id_a,
            details: Vec::new(),
            documents,
            diagnostics: Vec::new(),
        };
    }
    let first = changed_classes[0];
    let parsed = DiagnosticCode::parse(CHANGE_CLASS_CODE).expect("registered");
    let entry = registry_entry(parsed);
    let diagnostic =
        Diagnostic::new(parsed, whole_file_range(b_label, b)).with_actual(entry.explanation);
    ChangeClassReport {
        verdict: "rejected".to_string(),
        code: Some(CHANGE_CLASS_CODE.to_string()),
        change_class: Some(first),
        changed_classes,
        reason: Some("change_class".to_string()),
        rejected_document: None,
        module_id: module_id_a,
        details,
        documents,
        diagnostics: vec![diagnostic],
    }
}

pub fn change_class_report_to_json(report: &ChangeClassReport) -> String {
    let mut map = BTreeMap::new();
    map.insert(
        "canonical_form_version".to_string(),
        Value::String(CANONICAL_FORM_VERSION.to_string()),
    );
    map.insert(
        "change_class".to_string(),
        match report.change_class {
            Some(class) => Value::String(class.as_str().to_string()),
            None => Value::Null,
        },
    );
    map.insert(
        "changed_classes".to_string(),
        Value::Array(
            report
                .changed_classes
                .iter()
                .map(|class| Value::String(class.as_str().to_string()))
                .collect(),
        ),
    );
    map.insert(
        "code".to_string(),
        match &report.code {
            Some(code) => Value::String(code.clone()),
            None => Value::Null,
        },
    );
    map.insert(
        "details".to_string(),
        Value::Array(
            report
                .details
                .iter()
                .map(|detail| Value::String(detail.clone()))
                .collect(),
        ),
    );
    let diagnostics: Vec<Value> = report
        .diagnostics
        .iter()
        .map(|diagnostic| {
            parse_json_strict(diagnostic.to_json().as_bytes()).expect("diagnostic JSON parses")
        })
        .collect();
    map.insert("diagnostics".to_string(), Value::Array(diagnostics));
    let documents: Vec<Value> = report
        .documents
        .iter()
        .map(|(path, hash)| {
            let mut doc = BTreeMap::new();
            doc.insert("path".to_string(), Value::String(path.clone()));
            doc.insert(
                "tir_hash".to_string(),
                match hash {
                    Some(hash) => Value::String(hash.clone()),
                    None => Value::Null,
                },
            );
            Value::Object(doc)
        })
        .collect();
    map.insert("documents".to_string(), Value::Array(documents));
    map.insert(
        "module_id".to_string(),
        match &report.module_id {
            Some(id) => Value::String(id.clone()),
            None => Value::Null,
        },
    );
    map.insert(
        "reason".to_string(),
        match &report.reason {
            Some(reason) => Value::String(reason.clone()),
            None => Value::Null,
        },
    );
    map.insert(
        "rejected_document".to_string(),
        match &report.rejected_document {
            Some(doc) => Value::String(doc.clone()),
            None => Value::Null,
        },
    );
    map.insert(
        "ruleset".to_string(),
        Value::String(CHANGE_CLASS_RULESET.to_string()),
    );
    map.insert(
        "ruleset_version".to_string(),
        Value::String(CHANGE_CLASS_RULESET_VERSION.to_string()),
    );
    map.insert(
        "tir_schema_version".to_string(),
        Value::String(TIR_SCHEMA_VERSION.to_string()),
    );
    map.insert("verdict".to_string(), Value::String(report.verdict.clone()));
    map.insert(
        "verifier".to_string(),
        Value::String("themis-verify".to_string()),
    );
    map.insert(
        "verifier_version".to_string(),
        Value::String("0.1.0".to_string()),
    );
    let bytes = canonical_json(&Value::Object(map)).expect("change-class report is canonical JSON");
    String::from_utf8(bytes).expect("change-class report is UTF-8")
}

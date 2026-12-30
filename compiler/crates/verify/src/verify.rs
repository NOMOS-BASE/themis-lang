//! Independent TIR verifier for the declared V1 fragment.
//!
//! Uses the canonical TIR decoder/TCB functions (`parse_json_strict`,
//! `canonical_json`, `Value`) and its own copy of the v0.0.5 closed-world
//! structural rules (`schema`); it never calls the compiler validator
//! `themis_tir::validate_document`.

use themis_diag::{registry_entry, Diagnostic, DiagnosticCode};
use themis_tir::{canonical_json, parse_json_strict, whole_file_range, Value};

use crate::schema::first_structural_error;

const TIR18: &str = "TIR-18";

pub const OBLIGATION_IDS: [&str; 7] = [
    "VR-STRUCT",
    "VR-OWN",
    "VR-LIFE",
    "VR-EFF",
    "VR-CAP",
    "VR-EXH",
    "VR-ABI",
];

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
    /// Schema 1.1 diagnostics: empty on pass, one diagnostic on fail.
    pub diagnostics: Vec<Diagnostic>,
}

impl VerificationReport {
    pub fn obligation_status(&self, id: &str) -> Option<&str> {
        self.obligations
            .iter()
            .find(|obligation| obligation.id == id)
            .map(|obligation| obligation.status.as_str())
    }
}

fn report(verdict: Verdict, statuses: [(&'static str, &str); 7]) -> VerificationReport {
    VerificationReport {
        verdict,
        diagnostics: Vec::new(),
        obligations: OBLIGATION_IDS
            .iter()
            .map(|id| Obligation {
                id,
                status: statuses
                    .iter()
                    .find(|(key, _)| key == id)
                    .expect("status for every obligation id")
                    .1
                    .to_string(),
            })
            .collect(),
    }
}

fn fail_diagnostic(code: &str, bytes: &[u8]) -> Diagnostic {
    let parsed = DiagnosticCode::parse(code).expect("verifier fail code is a registered code");
    let entry = registry_entry(parsed);
    Diagnostic::new(parsed, whole_file_range("", bytes)).with_actual(entry.explanation)
}

fn fail_report(code: &str, bytes: &[u8]) -> VerificationReport {
    let struct_status = format!("fail({})", code);
    VerificationReport {
        verdict: Verdict::Fail {
            code: code.to_string(),
        },
        diagnostics: vec![fail_diagnostic(code, bytes)],
        obligations: vec![
            Obligation {
                id: "VR-STRUCT",
                status: struct_status,
            },
            Obligation {
                id: "VR-OWN",
                status: "unknown".to_string(),
            },
            Obligation {
                id: "VR-LIFE",
                status: "unknown".to_string(),
            },
            Obligation {
                id: "VR-EFF",
                status: "unknown".to_string(),
            },
            Obligation {
                id: "VR-CAP",
                status: "unknown".to_string(),
            },
            Obligation {
                id: "VR-EXH",
                status: "unknown".to_string(),
            },
            Obligation {
                id: "VR-ABI",
                status: "unknown".to_string(),
            },
        ],
    }
}

#[derive(Debug, Default)]
struct Coverage {
    effects_incomplete: bool,
    capabilities_incomplete: bool,
}

fn scan_coverage(value: &Value, coverage: &mut Coverage) {
    match value {
        Value::Object(map) => {
            if map.len() == 2 && map.contains_key("effects") && map.contains_key("capabilities") {
                if map.get("effects").and_then(Value::as_str) == Some("incomplete") {
                    coverage.effects_incomplete = true;
                }
                if map.get("capabilities").and_then(Value::as_str) == Some("incomplete") {
                    coverage.capabilities_incomplete = true;
                }
            }
            for item in map.values() {
                scan_coverage(item, coverage);
            }
        }
        Value::Array(items) => {
            for item in items {
                scan_coverage(item, coverage);
            }
        }
        _ => {}
    }
}

/// Verify canonical TIR bytes independently. Out-of-fragment obligations are
/// `unsupported` or `unknown` (partial coverage), never `absent`.
pub fn verify_bytes(bytes: &[u8]) -> VerificationReport {
    let document = match parse_json_strict(bytes) {
        Ok(document) => document,
        Err(_) => return fail_report(TIR18, bytes),
    };
    let canonical = match canonical_json(&document) {
        Ok(canonical) => canonical,
        Err(_) => return fail_report(TIR18, bytes),
    };
    if canonical != bytes {
        return fail_report(TIR18, bytes);
    }
    if let Some(code) = first_structural_error(&document) {
        return fail_report(code, bytes);
    }
    let mut coverage = Coverage::default();
    scan_coverage(&document, &mut coverage);
    report(
        Verdict::Pass,
        [
            ("VR-STRUCT", "pass"),
            ("VR-OWN", "unsupported"),
            ("VR-LIFE", "unsupported"),
            (
                "VR-EFF",
                if coverage.effects_incomplete {
                    "unknown"
                } else {
                    "unsupported"
                },
            ),
            (
                "VR-CAP",
                if coverage.capabilities_incomplete {
                    "unknown"
                } else {
                    "unsupported"
                },
            ),
            ("VR-EXH", "unsupported"),
            ("VR-ABI", "unsupported"),
        ],
    )
}

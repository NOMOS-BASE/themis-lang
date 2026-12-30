//! Differential comparison between the compiler validation pipeline and the
//! independent verifier. `themis_tir::check_bytes` is called only here.
//!
//! The verifier result is authoritative: a compiler/verifier disagreement is
//! recorded as a failure and is never resolved in the compiler's favour.

use std::collections::BTreeMap;

use themis_tir::{canonical_json, check_bytes, Value};

use crate::verify::{verify_bytes, Obligation};

pub const RULESET: &str = "themis-verify.obligations.v1";
pub const RULESET_VERSION: &str = "0.0.1";
pub const SCHEMA_VERSION: &str = "0.0.5";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DifferentialRecord {
    pub fixture: String,
    pub compiler: String,
    pub verifier: String,
    pub agree: bool,
    pub obligations: BTreeMap<String, String>,
}

impl DifferentialRecord {
    pub fn to_json_line(&self) -> String {
        let mut obligations = BTreeMap::new();
        for (id, status) in &self.obligations {
            obligations.insert(id.clone(), Value::String(status.clone()));
        }
        let mut object = BTreeMap::new();
        object.insert("agree".to_string(), Value::Bool(self.agree));
        object.insert("compiler".to_string(), Value::String(self.compiler.clone()));
        object.insert("fixture".to_string(), Value::String(self.fixture.clone()));
        object.insert("obligations".to_string(), Value::Object(obligations));
        object.insert("ruleset".to_string(), Value::String(RULESET.to_string()));
        object.insert(
            "ruleset_version".to_string(),
            Value::String(RULESET_VERSION.to_string()),
        );
        object.insert(
            "schema_version".to_string(),
            Value::String(SCHEMA_VERSION.to_string()),
        );
        object.insert("verifier".to_string(), Value::String(self.verifier.clone()));
        let value = Value::Object(object);
        let bytes = canonical_json(&value).expect("record is canonical JSON");
        String::from_utf8(bytes).expect("record is UTF-8")
    }
}

fn verdicts_agree(compiler: &str, verifier: &str) -> bool {
    if compiler == "pass" && verifier == "pass" {
        return true;
    }
    compiler.starts_with("fail(") && verifier.starts_with("fail(") && compiler == verifier
}

pub fn compare_bytes(fixture_name: &str, bytes: &[u8]) -> DifferentialRecord {
    let compiler = match check_bytes(fixture_name, bytes) {
        Ok(_) => "pass".to_string(),
        Err(diagnostic) => format!("fail({})", diagnostic.code.as_str()),
    };
    let report = verify_bytes(bytes);
    let verifier = report.verdict.as_string();
    let obligations: BTreeMap<String, String> = report
        .obligations
        .iter()
        .map(|Obligation { id, status }| (id.to_string(), status.clone()))
        .collect();
    DifferentialRecord {
        fixture: fixture_name.to_string(),
        agree: verdicts_agree(&compiler, &verifier),
        compiler,
        verifier,
        obligations,
    }
}

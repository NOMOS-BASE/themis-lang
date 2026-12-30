//! WP-10 proof object format `themis-proof.v1` and its small in-crate checker.

use std::collections::{BTreeMap, BTreeSet};

use themis_tir::Value;

const CHECKER_ID: &str = "themis-verify.proof-checker";
const CHECKER_VERSION: &str = "0.0.1";
const CONCLUSION: &str = "proven_static";
const FORMAT: &str = "themis-proof.v1";
const LOGIC: &str = "themis-obligation-logic";
const LOGIC_VERSION: &str = "0.0.1";

const PROOF_KEYS: [&str; 9] = [
    "checker_id",
    "checker_version",
    "conclusion",
    "format",
    "logic",
    "logic_version",
    "premises",
    "proposition",
    "rule_id",
];

/// Build a canonical proof object. Premises are `(ref, fact)` pairs.
pub fn build_proof(proposition: &str, rule_id: &str, premises: &[(String, String)]) -> Value {
    let mut map: BTreeMap<String, Value> = BTreeMap::new();
    map.insert(
        "checker_id".to_string(),
        Value::String(CHECKER_ID.to_string()),
    );
    map.insert(
        "checker_version".to_string(),
        Value::String(CHECKER_VERSION.to_string()),
    );
    map.insert(
        "conclusion".to_string(),
        Value::String(CONCLUSION.to_string()),
    );
    map.insert("format".to_string(), Value::String(FORMAT.to_string()));
    map.insert("logic".to_string(), Value::String(LOGIC.to_string()));
    map.insert(
        "logic_version".to_string(),
        Value::String(LOGIC_VERSION.to_string()),
    );
    let premise_values: Vec<Value> = premises
        .iter()
        .map(|(reference, fact)| {
            let mut entry = BTreeMap::new();
            entry.insert("fact".to_string(), Value::String(fact.clone()));
            entry.insert("ref".to_string(), Value::String(reference.clone()));
            Value::Object(entry)
        })
        .collect();
    map.insert("premises".to_string(), Value::Array(premise_values));
    map.insert(
        "proposition".to_string(),
        Value::String(proposition.to_string()),
    );
    map.insert("rule_id".to_string(), Value::String(rule_id.to_string()));
    Value::Object(map)
}

/// Check a proof object against the closed proof format and a proposition.
pub fn check_proof(proof: &Value, proposition: &str) -> Result<(), &'static str> {
    let Some(map) = proof.as_object() else {
        return Err("PROOF-MALFORMED");
    };
    for key in map.keys() {
        if !PROOF_KEYS.contains(&key.as_str()) {
            return Err("PROOF-MALFORMED");
        }
    }
    for key in PROOF_KEYS {
        if key != "premises" && !map.contains_key(key) {
            return Err("PROOF-MALFORMED");
        }
    }
    let mut text: BTreeMap<&str, &str> = BTreeMap::new();
    for key in [
        "checker_id",
        "checker_version",
        "conclusion",
        "format",
        "logic",
        "logic_version",
        "proposition",
        "rule_id",
    ] {
        let Some(value) = map.get(key).and_then(Value::as_str) else {
            return Err("PROOF-MALFORMED");
        };
        text.insert(key, value);
    }
    if text["format"] != FORMAT {
        return Err("PROOF-WRONG-FORMAT");
    }
    if text["logic"] != LOGIC
        || text["logic_version"] != LOGIC_VERSION
        || text["checker_id"] != CHECKER_ID
        || text["checker_version"] != CHECKER_VERSION
    {
        return Err("PROOF-WRONG-LOGIC");
    }
    if text["conclusion"] != CONCLUSION {
        return Err("PROOF-MALFORMED");
    }
    if text["proposition"] != proposition {
        return Err("PROOF-WRONG-PROPOSITION");
    }
    let Some(premises) = map.get("premises") else {
        return Err("PROOF-EMPTY");
    };
    let Some(premises) = premises.as_array() else {
        return Err("PROOF-MALFORMED");
    };
    if premises.is_empty() {
        return Err("PROOF-EMPTY");
    }
    let mut refs: BTreeSet<&str> = BTreeSet::new();
    for premise in premises {
        let Some(entry) = premise.as_object() else {
            return Err("PROOF-MALFORMED");
        };
        if entry.len() != 2 || !entry.contains_key("fact") || !entry.contains_key("ref") {
            return Err("PROOF-MALFORMED");
        }
        let Some(fact) = entry.get("fact").and_then(Value::as_str) else {
            return Err("PROOF-MALFORMED");
        };
        let Some(reference) = entry.get("ref").and_then(Value::as_str) else {
            return Err("PROOF-MALFORMED");
        };
        if fact.is_empty() || reference.is_empty() {
            return Err("PROOF-EMPTY");
        }
        if !refs.insert(reference) {
            return Err("PROOF-EMPTY");
        }
    }
    Ok(())
}

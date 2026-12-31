use std::collections::BTreeMap;

use crate::json::Value;
use crate::record::RuleError;

pub fn validate_mutation_payload(
    payload: &Value,
    rid: Option<&str>,
    package_evidence: Option<&BTreeMap<String, &Value>>,
) -> Vec<RuleError> {
    let mut errors = Vec::new();
    let mut push = |code: &str, message: String| {
        errors.push(RuleError::new(code, message, rid));
    };
    let Some(obj) = payload.as_object() else {
        push(
            "EVP-VR-13",
            "mutation payload must be an object".to_string(),
        );
        return errors;
    };

    if let Some(items) = obj.get("scope_targets").and_then(Value::as_array) {
        for entry in items {
            if let Some(entry) = entry.as_str() {
                if entry.to_ascii_lowercase().contains("application_code") {
                    push(
                        "EVP-VR-13",
                        format!(
                            "mutation scope_targets entry '{}' names application_code; V1 gates reject application_code scope",
                            entry
                        ),
                    );
                }
            }
        }
    }

    let generated = obj.get("mutants_generated").and_then(Value::as_i64);
    let killed = obj.get("mutants_killed").and_then(Value::as_i64);
    let survived = obj.get("mutants_survived").and_then(Value::as_i64);
    let equivalent = obj.get("mutants_equivalent").and_then(Value::as_i64);

    if let (Some(g), Some(k), Some(s), Some(e)) = (generated, killed, survived, equivalent) {
        if k + s + e != g {
            push(
                "EVP-VR-13",
                format!(
                    "mutation counts do not add up: killed {} + survived {} + equivalent {} != generated {}",
                    k, s, e, g
                ),
            );
        }
        match obj.get("mutation_score").and_then(Value::as_object) {
            Some(score) => {
                let num = score.get("numerator").and_then(Value::as_i64);
                let den = score.get("denominator").and_then(Value::as_i64);
                if num != Some(k) {
                    push(
                        "EVP-VR-13",
                        format!(
                            "mutation_score numerator must equal mutants_killed ({}), got {:?}",
                            k, num
                        ),
                    );
                }
                let expected_den = g - e;
                if expected_den < 1 {
                    push(
                        "EVP-VR-13",
                        "mutation_score denominator generated - equivalent must be at least 1"
                            .to_string(),
                    );
                }
                if den != Some(expected_den) {
                    push(
                        "EVP-VR-13",
                        format!(
                            "mutation_score denominator must equal generated - equivalent ({}), got {:?}",
                            expected_den, den
                        ),
                    );
                }
            }
            None => push(
                "EVP-VR-13",
                "mutation_score is missing or not an object".to_string(),
            ),
        }
    }

    if let Some(count) = survived {
        match obj.get("survived_mutant_ids").and_then(Value::as_array) {
            Some(items) if items.len() as i64 == count => {}
            Some(items) => push(
                "EVP-VR-13",
                format!(
                    "survived_mutant_ids length {} differs from mutants_survived {}",
                    items.len(),
                    count
                ),
            ),
            None => push(
                "EVP-VR-13",
                "survived_mutant_ids is missing or not an array".to_string(),
            ),
        }
    }
    if let Some(count) = equivalent {
        match obj
            .get("excluded_equivalent_mutant_ids")
            .and_then(Value::as_array)
        {
            Some(items) if items.len() as i64 == count => {}
            Some(items) => push(
                "EVP-VR-13",
                format!(
                    "excluded_equivalent_mutant_ids length {} differs from mutants_equivalent {}",
                    items.len(),
                    count
                ),
            ),
            None => push(
                "EVP-VR-13",
                "excluded_equivalent_mutant_ids is missing or not an array".to_string(),
            ),
        }
    }

    match obj.get("mutation_operator_set").and_then(Value::as_object) {
        Some(oset) => match oset.get("operators").and_then(Value::as_array) {
            Some(operators) if !operators.is_empty() => {
                for (index, op) in operators.iter().enumerate() {
                    let Some(op_obj) = op.as_object() else {
                        continue;
                    };
                    let is_default = op_obj
                        .get("default")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    if !is_default {
                        let rationale = op_obj.get("rationale").and_then(Value::as_str);
                        let ok = rationale.map(|s| !s.trim().is_empty()).unwrap_or(false);
                        if !ok {
                            let name = op_obj.get("name").and_then(Value::as_str).unwrap_or("?");
                            push(
                                "EVP-VR-13",
                                format!(
                                    "non-default mutation operator '{}' (index {}) requires a non-empty rationale",
                                    name, index
                                ),
                            );
                        }
                    }
                }
            }
            _ => push(
                "EVP-VR-13",
                "mutation_operator_set.operators must be a non-empty array".to_string(),
            ),
        },
        None => push(
            "EVP-VR-13",
            "mutation evidence requires a declared mutation_operator_set".to_string(),
        ),
    }

    match obj
        .get("equivalent_mutant_policy")
        .and_then(Value::as_object)
    {
        Some(policy) => match policy.get("exclusions").and_then(Value::as_array) {
            Some(exclusions) => {
                if let Some(count) = equivalent {
                    if exclusions.len() as i64 != count {
                        push(
                            "EVP-VR-13",
                            format!(
                                "equivalent_mutant_policy.exclusions length {} differs from mutants_equivalent {}",
                                exclusions.len(),
                                count
                            ),
                        );
                    }
                }
                for (index, exclusion) in exclusions.iter().enumerate() {
                    let justification = exclusion
                        .get("justification")
                        .and_then(Value::as_str)
                        .map(|s| !s.trim().is_empty())
                        .unwrap_or(false);
                    if !justification {
                        let mid = exclusion
                            .get("mutant_id")
                            .and_then(Value::as_str)
                            .unwrap_or("?");
                        push(
                            "EVP-VR-13",
                            format!(
                                "equivalent mutant exclusion '{}' (index {}) requires a non-empty justification",
                                mid, index
                            ),
                        );
                    }
                }
            }
            None => push(
                "EVP-VR-13",
                "equivalent_mutant_policy.exclusions must be an array".to_string(),
            ),
        },
        None => push(
            "EVP-VR-13",
            "mutation evidence requires a declared equivalent_mutant_policy".to_string(),
        ),
    }

    match obj.get("test_run_ids").and_then(Value::as_array) {
        Some(ids) if !ids.is_empty() => {
            if let Some(evidence) = package_evidence {
                for id_val in ids {
                    let Some(id) = id_val.as_str() else {
                        push(
                            "EVP-VR-13",
                            "mutation test_run_ids entries must be strings".to_string(),
                        );
                        continue;
                    };
                    match evidence.get(id) {
                        Some(rec)
                            if rec.get("evidence_kind").and_then(Value::as_str) == Some("test") => {}
                        Some(_) => push(
                            "EVP-VR-13",
                            format!(
                                "mutation test_run_id '{}' does not resolve to a test evidence record",
                                id
                            ),
                        ),
                        None => push(
                            "EVP-VR-13",
                            format!(
                                "mutation test_run_id '{}' does not resolve inside the package",
                                id
                            ),
                        ),
                    }
                }
            }
        }
        _ => push(
            "EVP-VR-13",
            "mutation test_run_ids must be a non-empty array".to_string(),
        ),
    }

    errors
}

pub fn rational_decimal(numerator: i64, denominator: i64) -> String {
    if denominator <= 0 {
        return "0".to_string();
    }
    let negative = numerator < 0;
    let num = numerator.unsigned_abs() as u128;
    let den = denominator.unsigned_abs() as u128;
    let integer = num / den;
    let mut rem = num % den;
    let mut digits: Vec<u8> = Vec::with_capacity(16);
    for _ in 0..16 {
        rem *= 10;
        digits.push((rem / den) as u8);
        rem %= den;
    }
    if rem * 10 >= den * 5 {
        let mut carry = 1u8;
        for digit in digits.iter_mut().rev() {
            let sum = *digit + carry;
            if sum >= 10 {
                *digit = sum - 10;
                carry = 1;
            } else {
                *digit = sum;
                carry = 0;
                break;
            }
        }
        if carry > 0 {
            let int_str = (integer + 1).to_string();
            return format!("{}{}", if negative { "-" } else { "" }, int_str);
        }
    }
    while digits.last() == Some(&0) {
        digits.pop();
    }
    let sign = if negative { "-" } else { "" };
    if digits.is_empty() {
        format!("{}{}", sign, integer)
    } else {
        let frac: String = digits.iter().map(|d| char::from(b'0' + *d)).collect();
        format!("{}{}.{}", sign, integer, frac)
    }
}

pub fn score_json(numerator: i64, denominator: i64) -> Value {
    let mut map = BTreeMap::new();
    map.insert("numerator".to_string(), Value::Int(numerator));
    map.insert("denominator".to_string(), Value::Int(denominator));
    map.insert(
        "decimal".to_string(),
        Value::String(rational_decimal(numerator, denominator)),
    );
    Value::Object(map)
}

pub fn aggregate_mutation_reports(entries: &[(String, Value)]) -> Value {
    let mut records = Vec::new();
    let mut total_generated = 0i64;
    let mut total_killed = 0i64;
    let mut total_survived = 0i64;
    let mut total_equivalent = 0i64;

    for (label, payload) in entries {
        let generated = payload
            .get("mutants_generated")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let killed = payload
            .get("mutants_killed")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let survived = payload
            .get("mutants_survived")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let equivalent = payload
            .get("mutants_equivalent")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        total_generated += generated;
        total_killed += killed;
        total_survived += survived;
        total_equivalent += equivalent;
        let denominator = generated - equivalent;
        let mut record = BTreeMap::new();
        record.insert("source".to_string(), Value::String(label.clone()));
        record.insert("generated".to_string(), Value::Int(generated));
        record.insert("killed".to_string(), Value::Int(killed));
        record.insert("survived".to_string(), Value::Int(survived));
        record.insert("equivalent".to_string(), Value::Int(equivalent));
        record.insert("score".to_string(), score_json(killed, denominator));
        record.insert(
            "mutation_score".to_string(),
            score_json(killed, denominator),
        );
        records.push(Value::Object(record));
    }

    let mut total = BTreeMap::new();
    total.insert("generated".to_string(), Value::Int(total_generated));
    total.insert("killed".to_string(), Value::Int(total_killed));
    total.insert("survived".to_string(), Value::Int(total_survived));
    total.insert("equivalent".to_string(), Value::Int(total_equivalent));

    let overall_score = score_json(total_killed, total_generated - total_equivalent);
    let mut out = BTreeMap::new();
    out.insert("total".to_string(), Value::Object(total));
    out.insert("score".to_string(), overall_score.clone());
    out.insert("mutation_score".to_string(), overall_score);
    out.insert("records".to_string(), Value::Array(records));
    Value::Object(out)
}

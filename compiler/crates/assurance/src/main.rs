use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::Write;
use std::process::ExitCode;

use themis_assurance::{
    aggregate_mutation_reports, canonical_json, parse_json_strict, validate_mutation_payload,
    validate_mutation_shape, verify_package_bytes, RuleError, Value,
};

fn usage() -> ! {
    eprintln!(
        "usage:\n  themis-assurance verify-package <PACKAGE> [--source-revision R] [--tir-hash H]\n  themis-assurance validate-package <PACKAGE> [--source-revision R] [--tir-hash H]\n  themis-assurance mutation-report <FILE>..."
    );
    std::process::exit(2);
}

fn errors_to_value(errors: &[RuleError]) -> Value {
    let mut out = Vec::new();
    for error in errors {
        let mut map = BTreeMap::new();
        map.insert("code".to_string(), Value::String(error.code.clone()));
        map.insert("message".to_string(), Value::String(error.message.clone()));
        if let Some(rid) = &error.record_id {
            map.insert("record_id".to_string(), Value::String(rid.clone()));
        }
        out.push(Value::Object(map));
    }
    Value::Array(out)
}

fn print_json(value: &Value) {
    let bytes = canonical_json(value);
    let stdout = std::io::stdout();
    let mut handle = stdout.lock();
    let _ = handle.write_all(&bytes);
    let _ = handle.write_all(b"\n");
    let _ = handle.flush();
}

fn run_verify(args: &[String]) -> ExitCode {
    let mut path: Option<String> = None;
    let mut source_revision: Option<String> = None;
    let mut tir_hash: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--source-revision" {
            i += 1;
            if i >= args.len() {
                usage();
            }
            source_revision = Some(args[i].clone());
        } else if let Some(value) = arg.strip_prefix("--source-revision=") {
            source_revision = Some(value.to_string());
        } else if arg == "--tir-hash" {
            i += 1;
            if i >= args.len() {
                usage();
            }
            tir_hash = Some(args[i].clone());
        } else if let Some(value) = arg.strip_prefix("--tir-hash=") {
            tir_hash = Some(value.to_string());
        } else if arg.starts_with("--") {
            usage();
        } else if path.is_none() {
            path = Some(arg.to_string());
        } else {
            usage();
        }
        i += 1;
    }
    let Some(path) = path else {
        usage();
    };
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            let mut errors = vec![RuleError::new(
                "EVP-VR-01",
                format!("cannot read package '{}': {}", path, error),
                None,
            )];
            errors.sort_by(|a, b| a.message.cmp(&b.message));
            let mut report = themis_assurance::VerificationReport {
                valid: false,
                errors,
                claims_status: Vec::new(),
                stale: Vec::new(),
                package_hash: None,
            };
            report.valid = false;
            print_json(&report.to_value());
            return ExitCode::from(1);
        }
    };
    let report = verify_package_bytes(&bytes, source_revision.as_deref(), tir_hash.as_deref());
    print_json(&report.to_value());
    if report.valid {
        ExitCode::from(0)
    } else {
        ExitCode::from(1)
    }
}

fn extract_mutation_payload(value: &Value, label: &str) -> Result<(String, Value), RuleError> {
    let Some(obj) = value.as_object() else {
        return Err(RuleError::new(
            "EVP-VR-01",
            "mutation-report input must be a JSON object",
            Some(label),
        ));
    };
    if obj.contains_key("evidence_kind") || obj.contains_key("record_kind") {
        let kind = obj.get("evidence_kind").and_then(Value::as_str);
        if kind != Some("mutation") {
            return Err(RuleError::new(
                "EVP-VR-01",
                format!("evidence record '{}' is not evidence_kind mutation", label),
                Some(label),
            ));
        }
        let Some(payload) = obj.get("mutation") else {
            return Err(RuleError::new(
                "EVP-VR-01",
                format!(
                    "mutation evidence record '{}' is missing mutation payload",
                    label
                ),
                Some(label),
            ));
        };
        let rid = obj
            .get("evidence_id")
            .and_then(Value::as_str)
            .unwrap_or(label)
            .to_string();
        Ok((rid, payload.clone()))
    } else {
        Ok((label.to_string(), value.clone()))
    }
}

fn run_mutation_report(args: &[String]) -> ExitCode {
    if args.is_empty() {
        usage();
    }
    let mut files: Vec<String> = Vec::new();
    for arg in args {
        if arg.starts_with("--") {
            usage();
        }
        files.push(arg.clone());
    }
    let mut errors: Vec<RuleError> = Vec::new();
    let mut entries: Vec<(String, Value)> = Vec::new();
    for file in &files {
        let bytes = match fs::read(file) {
            Ok(bytes) => bytes,
            Err(error) => {
                errors.push(RuleError::new(
                    "EVP-VR-01",
                    format!("cannot read '{}': {}", file, error),
                    Some(file.as_str()),
                ));
                continue;
            }
        };
        let value = match parse_json_strict(&bytes) {
            Ok(value) => value,
            Err(error) => {
                errors.push(RuleError::new(
                    "EVP-VR-01",
                    format!("JSON parse error in '{}': {}", file, error),
                    Some(file.as_str()),
                ));
                continue;
            }
        };
        let payload = match extract_mutation_payload(&value, file) {
            Ok(pair) => pair,
            Err(error) => {
                errors.push(error);
                continue;
            }
        };
        let mut payload_errors = validate_mutation_shape(&payload.1, Some(payload.0.as_str()));
        payload_errors.extend(validate_mutation_payload(
            &payload.1,
            Some(payload.0.as_str()),
            None,
        ));
        errors.extend(payload_errors);
        entries.push(payload);
    }

    errors.sort_by(|a, b| {
        (
            a.code.as_str(),
            a.record_id.as_deref().unwrap_or(""),
            a.message.as_str(),
        )
            .cmp(&(
                b.code.as_str(),
                b.record_id.as_deref().unwrap_or(""),
                b.message.as_str(),
            ))
    });
    errors.dedup();

    let aggregate = aggregate_mutation_reports(&entries);
    let mut out = match aggregate {
        Value::Object(map) => map,
        _ => BTreeMap::new(),
    };
    out.insert("valid".to_string(), Value::Bool(errors.is_empty()));
    out.insert("errors".to_string(), errors_to_value(&errors));
    print_json(&Value::Object(out));
    if errors.is_empty() {
        ExitCode::from(0)
    } else {
        ExitCode::from(1)
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        usage();
    }
    match args[1].as_str() {
        "verify-package" | "validate-package" => run_verify(&args[2..]),
        "mutation-report" => run_mutation_report(&args[2..]),
        _ => usage(),
    }
}

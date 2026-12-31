use std::collections::BTreeMap;
use std::fs;

use themis_tir::jcs::canonical_json;
use themis_tir::json::{parse_json_strict, Value};

use crate::util::{obj, string};
use crate::{
    evidence, generate_report, tctl_validate_report, validate_report, validate_review_comment,
    validate_review_decision, validate_tctl_registry, write_guard, GenerateOptions, Profile,
    VALIDATOR_VERSION,
};

const DEFAULT_REGISTRY: &str = "spec/tctl/terminology-registry.json";

const FORBIDDEN_FLAG_FRAGMENTS: [&str; 5] = [
    "evidence-out",
    "write-evidence",
    "policy",
    "ans",
    "review-decision-out",
];

fn parse_flags(args: &[String], allowed: &[&str]) -> Result<BTreeMap<String, Vec<String>>, String> {
    let mut parsed: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut index = 0usize;
    while index < args.len() {
        let raw = &args[index];
        if !raw.starts_with("--") {
            return Err(format!("unexpected argument: {}", raw));
        }
        let (flag, inline_value) = match raw.find('=') {
            Some(pos) => (&raw[..pos], Some(raw[pos + 1..].to_string())),
            None => (raw.as_str(), None),
        };
        let lowered = flag.to_ascii_lowercase();
        if FORBIDDEN_FLAG_FRAGMENTS
            .iter()
            .any(|fragment| lowered.contains(fragment))
        {
            return Err(format!("write restriction: flag {} is not permitted", flag));
        }
        if !allowed.contains(&flag) {
            return Err(format!("unknown flag: {}", flag));
        }
        let value = match inline_value {
            Some(value) => value,
            None => {
                index += 1;
                if index >= args.len() || args[index].starts_with("--") {
                    return Err(format!("flag {} requires a value", flag));
                }
                args[index].clone()
            }
        };
        parsed.entry(flag.to_string()).or_default().push(value);
        index += 1;
    }
    Ok(parsed)
}

fn single(flags: &BTreeMap<String, Vec<String>>, flag: &str) -> Option<String> {
    flags.get(flag).and_then(|values| values.last().cloned())
}

fn read_json(path: &str) -> Result<Value, String> {
    let data = fs::read_to_string(path).map_err(|e| format!("failed to read {}: {}", path, e))?;
    parse_json_strict(data.as_bytes()).map_err(|e| format!("failed to parse {}: {}", path, e))
}

fn print_value(value: &Value) -> Result<(), String> {
    let bytes = canonical_json(value).map_err(|e| format!("canonicalization failed: {}", e))?;
    let text = String::from_utf8(bytes).map_err(|e| format!("invalid UTF-8: {}", e))?;
    print!("{}\n", text);
    Ok(())
}

pub fn run(args: &[String]) -> Result<i32, String> {
    if args.is_empty() {
        return Err(
            "usage: themis-translate <generate|validate|tctl|review-validate> ...".to_string(),
        );
    }
    let command = args[0].as_str();
    let rest = &args[1..];
    match command {
        "generate" => {
            let flags = parse_flags(
                rest,
                &[
                    "--tir",
                    "--profile",
                    "--evidence",
                    "--registry",
                    "--baseline-tir",
                    "--out",
                ],
            )?;
            let tir_path =
                single(&flags, "--tir").ok_or_else(|| "missing required flag --tir".to_string())?;
            let profile_text = single(&flags, "--profile")
                .ok_or_else(|| "missing required flag --profile".to_string())?;
            let profile = Profile::parse(&profile_text)?;
            let out_path = single(&flags, "--out");
            if let Some(path) = &out_path {
                write_guard(path)?;
            }
            let tir = read_json(&tir_path)?;
            let evidence_value = match single(&flags, "--evidence") {
                Some(path) => Some(read_json(&path)?),
                None => None,
            };
            let registry_path =
                single(&flags, "--registry").unwrap_or_else(|| DEFAULT_REGISTRY.to_string());
            let registry = read_json(&registry_path)?;
            let baseline_tir = match single(&flags, "--baseline-tir") {
                Some(path) => Some(read_json(&path)?),
                None => None,
            };
            let options = GenerateOptions {
                profile,
                evidence: evidence_value,
                registry,
                baseline_tir,
            };
            let report = generate_report(&tir, &options)?;
            let report_bytes =
                canonical_json(&report).map_err(|e| format!("canonicalization failed: {}", e))?;
            let mut text =
                String::from_utf8(report_bytes).map_err(|e| format!("invalid UTF-8: {}", e))?;
            text.push('\n');
            match out_path {
                Some(path) => {
                    fs::write(&path, text.as_bytes())
                        .map_err(|e| format!("failed to write {}: {}", path, e))?;
                }
                None => print!("{}", text),
            }
            let status = report
                .get("validation")
                .and_then(|v| v.get("status"))
                .and_then(Value::as_str)
                .unwrap_or("invalid");
            Ok(if status == "valid" { 0 } else { 1 })
        }
        "validate" => {
            let flags = parse_flags(rest, &["--report", "--evidence", "--registry"])?;
            let report_path = single(&flags, "--report")
                .ok_or_else(|| "missing required flag --report".to_string())?;
            let report = read_json(&report_path)?;
            let evidence_value = match single(&flags, "--evidence") {
                Some(path) => Some(read_json(&path)?),
                None => None,
            };
            let registry_path =
                single(&flags, "--registry").unwrap_or_else(|| DEFAULT_REGISTRY.to_string());
            let registry = read_json(&registry_path)?;
            let validation = validate_report(&report, evidence_value.as_ref(), &registry);
            let tctl = tctl_validate_report(&report, &registry)?;
            let output = obj(vec![
                (
                    "report_id",
                    report.get("report_id").cloned().unwrap_or(Value::Null),
                ),
                (
                    "status",
                    validation.get("status").cloned().unwrap_or(Value::Null),
                ),
                (
                    "invalid_reason",
                    validation
                        .get("invalid_reason")
                        .cloned()
                        .unwrap_or(Value::Null),
                ),
                ("validator_version", string(VALIDATOR_VERSION)),
                (
                    "findings",
                    validation
                        .get("findings")
                        .cloned()
                        .unwrap_or(Value::Array(Vec::new())),
                ),
                ("tctl_validation", tctl),
            ]);
            print_value(&output)?;
            let status = validation
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("invalid");
            Ok(if status == "valid" { 0 } else { 1 })
        }
        "tctl" => {
            let flags = parse_flags(rest, &["--report", "--registry"])?;
            let report_path = single(&flags, "--report")
                .ok_or_else(|| "missing required flag --report".to_string())?;
            let report = read_json(&report_path)?;
            let registry_path =
                single(&flags, "--registry").unwrap_or_else(|| DEFAULT_REGISTRY.to_string());
            let registry = read_json(&registry_path)?;
            let registry_findings = validate_tctl_registry(&registry);
            if !registry_findings.is_empty() {
                return Err(
                    "invalid terminology registry: registry self-validation failed".to_string(),
                );
            }
            let tctl = tctl_validate_report(&report, &registry)?;
            print_value(&tctl)?;
            let status = tctl
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("invalid");
            Ok(if status == "valid" { 0 } else { 1 })
        }
        "review-validate" => {
            let flags = parse_flags(rest, &["--comment", "--decision", "--report"])?;
            let comment_paths = flags.get("--comment").cloned().unwrap_or_default();
            let decision_path = single(&flags, "--decision");
            if comment_paths.is_empty() && decision_path.is_none() {
                return Err("review-validate requires --comment or --decision".to_string());
            }
            let mut comments: Vec<Value> = Vec::new();
            let mut findings: Vec<Value> = Vec::new();
            for path in &comment_paths {
                let comment = read_json(path)?;
                findings.extend(validate_review_comment(&comment));
                comments.push(comment);
            }
            if let Some(path) = decision_path {
                let decision = read_json(&path)?;
                let report = match single(&flags, "--report") {
                    Some(report_path) => Some(read_json(&report_path)?),
                    None => None,
                };
                findings.extend(validate_review_decision(
                    &decision,
                    &comments,
                    report.as_ref(),
                ));
            }
            let status = if findings.is_empty() {
                "valid"
            } else {
                "invalid"
            };
            let output = obj(vec![
                ("status", string(status)),
                ("findings", Value::Array(findings)),
            ]);
            print_value(&output)?;
            Ok(if status == "valid" { 0 } else { 1 })
        }
        _ => Err(format!("unknown subcommand: {}", command)),
    }
}

pub fn run_cli(args: &[String]) -> i32 {
    match run(args) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("{}", message);
            2
        }
    }
}

#[allow(dead_code)]
fn _unused() {
    let _ = evidence::evidence_package_hash;
}

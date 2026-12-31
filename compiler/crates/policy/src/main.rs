//! CLI for `themis-policy`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use themis_policy::{
    audit_path_for, canonical_json, evaluate, parse_json_strict, validate_decision_record,
    validate_policy, write_decision_store, EvaluationOptions, FloorContext, SigningContext,
    StoreError, Value,
};

fn usage() -> ! {
    eprintln!(
        "usage:\n  themis-policy evaluate --policy P --evidence E --tcb T --profiles X --out decision.json [--store-root DIR] [--now TS] [--decision-id ID]\n  themis-policy validate-policy --policy P [--profiles X]\n  themis-policy verify-decision --decision D --policy P --evidence E [--tcb T]"
    );
    std::process::exit(2);
}

fn string_value(map: &mut BTreeMap<String, Value>, key: &str, value: impl Into<String>) {
    map.insert(key.to_string(), Value::String(value.into()));
}

fn print_json(value: &Value) {
    let bytes = canonical_json(value);
    println!("{}", String::from_utf8_lossy(&bytes));
}

fn parse_files(value: Option<&Value>) -> Option<(Vec<String>, Vec<String>)> {
    let value = value?;
    let profiles = value
        .get("assurance_profiles")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(|s| s.to_string()))
                .collect::<Vec<_>>()
        })?;
    let targets = value
        .get("target_profiles")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(|s| s.to_string()))
                .collect::<Vec<_>>()
        })?;
    Some((profiles, targets))
}

fn read_optional_json(path: &Option<String>) -> Result<Option<Value>, String> {
    match path {
        None => Ok(None),
        Some(path) => {
            let bytes = fs::read(path).map_err(|error| format!("{}: {}", path, error))?;
            parse_json_strict(&bytes)
                .map(Some)
                .map_err(|error| format!("{}: {}", path, error.0))
        }
    }
}

fn current_utc_timestamp() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = seconds.div_euclid(86_400);
    let rem = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        year, month, day, hour, minute, second
    )
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn wrap_evidence_package(package: &Value, policy: &Value, tcb: Option<&Value>) -> Value {
    let mut map = BTreeMap::new();
    string_value(&mut map, "record_kind", "themis.policy_evaluation_input.v1");
    string_value(&mut map, "schema_version", "1.0");
    string_value(&mut map, "canonicalization_version", "jcs-rfc8785-1");
    string_value(
        &mut map,
        "input_id",
        package
            .get("package_id")
            .and_then(Value::as_str)
            .unwrap_or("inp_wrapped_0001"),
    );
    if let Some(profile) = package.get("assurance_profile") {
        map.insert("assurance_profile".to_string(), profile.clone());
    }
    if let Some(target) = package.get("target_profile") {
        map.insert("target_profile".to_string(), target.clone());
    }
    let mut policy_ref = BTreeMap::new();
    for key in ["policy_id", "policy_version", "policy_record_hash"] {
        policy_ref.insert(
            key.to_string(),
            policy.get(key).cloned().unwrap_or(Value::Null),
        );
    }
    map.insert("policy_ref".to_string(), Value::Object(policy_ref));
    map.insert("evidence_package".to_string(), package.clone());
    map.insert(
        "tcb_manifest".to_string(),
        tcb.cloned().unwrap_or(Value::Null),
    );
    map.insert("runtime_evidence".to_string(), Value::Null);
    map.insert("deployment_record".to_string(), Value::Null);
    let mut revision = BTreeMap::new();
    for key in ["source_revision", "tir_hash", "tir_schema_version"] {
        revision.insert(
            key.to_string(),
            package.get(key).cloned().unwrap_or(Value::Null),
        );
    }
    map.insert("revision".to_string(), Value::Object(revision));
    let mut target = BTreeMap::new();
    string_value(&mut target, "triple", "");
    string_value(&mut target, "abi_profile_version", "");
    map.insert("target".to_string(), Value::Object(target));
    map.insert("evaluated_artifact_hash".to_string(), Value::Null);
    map.insert("capability_grants".to_string(), Value::Array(Vec::new()));
    map.insert(
        "dependency_advisories".to_string(),
        Value::Array(Vec::new()),
    );
    let mut declaration = BTreeMap::new();
    string_value(&mut declaration, "declared_level", "L1");
    string_value(&mut declaration, "achieved_level", "L1");
    declaration.insert("gap".to_string(), Value::Null);
    map.insert(
        "provenance_declaration".to_string(),
        Value::Object(declaration),
    );
    map.insert("independent_reviewer".to_string(), Value::Null);
    map.insert("runtime_change".to_string(), Value::Bool(false));
    map.insert("presented_records".to_string(), Value::Array(Vec::new()));
    string_value(
        &mut map,
        "created_at",
        package
            .get("created_at")
            .and_then(Value::as_str)
            .unwrap_or("2026-12-31T00:00:00Z"),
    );
    Value::Object(map)
}

fn parse_flag(args: &[String], index: &mut usize, name: &str) -> Option<String> {
    let arg = args.get(*index)?;
    if arg == name {
        *index += 1;
        return args.get(*index).cloned();
    }
    arg.strip_prefix(&format!("{}=", name))
        .map(|s| s.to_string())
}

fn run_evaluate(args: &[String]) -> ExitCode {
    let mut policy_path: Option<String> = None;
    let mut evidence_path: Option<String> = None;
    let mut tcb_path: Option<String> = None;
    let mut profiles_path: Option<String> = None;
    let mut out_path: Option<String> = None;
    let mut store_root: Option<String> = None;
    let mut now: Option<String> = None;
    let mut decision_id: Option<String> = None;
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg == "--policy" || arg.starts_with("--policy=") {
            policy_path = parse_flag(args, &mut index, "--policy");
        } else if arg == "--evidence" || arg.starts_with("--evidence=") {
            evidence_path = parse_flag(args, &mut index, "--evidence");
        } else if arg == "--tcb" || arg.starts_with("--tcb=") {
            tcb_path = parse_flag(args, &mut index, "--tcb");
        } else if arg == "--profiles" || arg.starts_with("--profiles=") {
            profiles_path = parse_flag(args, &mut index, "--profiles");
        } else if arg == "--out" || arg.starts_with("--out=") {
            out_path = parse_flag(args, &mut index, "--out");
        } else if arg == "--store-root" || arg.starts_with("--store-root=") {
            store_root = parse_flag(args, &mut index, "--store-root");
        } else if arg == "--now" || arg.starts_with("--now=") {
            now = parse_flag(args, &mut index, "--now");
        } else if arg == "--decision-id" || arg.starts_with("--decision-id=") {
            decision_id = parse_flag(args, &mut index, "--decision-id");
        } else {
            usage();
        }
        index += 1;
    }
    let Some(out_path) = out_path else {
        usage();
    };

    let mut extra_errors: Vec<(String, String, String)> = Vec::new();
    let policy = match policy_path {
        Some(path) => match fs::read(&path)
            .map_err(|error| format!("{}", error))
            .and_then(|bytes| parse_json_strict(&bytes).map_err(|error| error.0))
        {
            Ok(value) => value,
            Err(error) => {
                extra_errors.push((
                    "POL-E-FIELD".to_string(),
                    format!("unreadable policy record: {}", error),
                    "policy".to_string(),
                ));
                Value::Object(BTreeMap::new())
            }
        },
        None => {
            extra_errors.push((
                "POL-E-FIELD".to_string(),
                "missing --policy input".to_string(),
                "policy".to_string(),
            ));
            Value::Object(BTreeMap::new())
        }
    };
    let mut input = match evidence_path {
        Some(path) => match fs::read(&path)
            .map_err(|error| format!("{}", error))
            .and_then(|bytes| parse_json_strict(&bytes).map_err(|error| error.0))
        {
            Ok(value) => value,
            Err(error) => {
                extra_errors.push((
                    "POL-E-FIELD".to_string(),
                    format!("unreadable evaluation input: {}", error),
                    "evaluation_input".to_string(),
                ));
                Value::Object(BTreeMap::new())
            }
        },
        None => {
            extra_errors.push((
                "POL-E-FIELD".to_string(),
                "missing --evidence input".to_string(),
                "evaluation_input".to_string(),
            ));
            Value::Object(BTreeMap::new())
        }
    };

    // Optional TCB manifest override / input.
    let mut tcb: Option<Value> = None;
    match &tcb_path {
        Some(path) => match fs::read(path)
            .map_err(|error| format!("{}", error))
            .and_then(|bytes| parse_json_strict(&bytes).map_err(|error| error.0))
        {
            Ok(value) => tcb = Some(value),
            Err(error) => extra_errors.push((
                "POL-E-FIELD".to_string(),
                format!("unreadable TCB manifest: {}", error),
                "evaluation_input.tcb_manifest".to_string(),
            )),
        },
        None => {}
    }

    // If the evidence file is a raw evidence package, wrap it as a minimal
    // evaluation input; missing members fail closed.
    if input.get("record_kind").and_then(Value::as_str) == Some("themis.evidence_package.v1") {
        input = wrap_evidence_package(&input, &policy, tcb.as_ref());
        tcb = None;
    }
    if let (Some(manifest), Some(map)) = (tcb, input.as_object_mut()) {
        map.insert("tcb_manifest".to_string(), manifest);
    }

    // Optional recognized-profile declaration file.
    let mut recognized_assurance: Option<Vec<String>> = None;
    let mut recognized_targets: Option<Vec<String>> = None;
    if let Some(path) = &profiles_path {
        match read_optional_json(&Some(path.clone())) {
            Ok(Some(value)) => match parse_files(Some(&value)) {
                Some((profiles, targets)) => {
                    recognized_assurance = Some(profiles);
                    recognized_targets = Some(targets);
                }
                None => extra_errors.push((
                    "POL-E-FIELD".to_string(),
                    "profiles file must carry assurance_profiles and target_profiles arrays"
                        .to_string(),
                    "profiles".to_string(),
                )),
            },
            Ok(None) => {}
            Err(error) => extra_errors.push((
                "POL-E-FIELD".to_string(),
                format!("unreadable profiles file: {}", error),
                "profiles".to_string(),
            )),
        }
    }

    let options = EvaluationOptions {
        now: Some(now.unwrap_or_else(current_utc_timestamp)),
        decision_id,
        recognized_assurance_profiles: recognized_assurance,
        recognized_target_profiles: recognized_targets,
        signing: SigningContext::default(),
        extra_errors,
    };
    let result = evaluate(&policy, &input, &options);

    // Write --out.
    let out = PathBuf::from(&out_path);
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            if let Err(error) = fs::create_dir_all(parent) {
                eprintln!("cannot create output directory: {}", error);
                return ExitCode::from(2);
            }
        }
    }
    if let Err(error) = fs::write(&out, canonical_json(&result.decision_record)) {
        eprintln!("cannot write {}: {}", out.display(), error);
        return ExitCode::from(2);
    }

    // Audit store write and index append.
    let root: PathBuf = match store_root {
        Some(root) => PathBuf::from(root),
        None => out
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from(".")),
    };
    let audit_path = match audit_path_for(&result.decision_record) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("POL-VR-22: {}", error.message);
            return ExitCode::from(1);
        }
    };
    let store_result: Result<String, StoreError> =
        write_decision_store(&root, &result.decision_record);
    if let Err(error) = &store_result {
        eprintln!("{}: {}", error.code, error.message);
    }

    let mut summary = BTreeMap::new();
    string_value(&mut summary, "decision", result.decision.clone());
    string_value(
        &mut summary,
        "decision_id",
        result
            .decision_record
            .get("decision_id")
            .and_then(Value::as_str)
            .unwrap_or(""),
    );
    string_value(&mut summary, "out", out.display().to_string());
    string_value(&mut summary, "audit_path", audit_path.clone());
    summary.insert(
        "record_content_hash".to_string(),
        result
            .decision_record
            .get("record_content_hash")
            .cloned()
            .unwrap_or(Value::Null),
    );
    let blocking: Vec<Value> = result
        .decision_record
        .get("blocking")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    summary.insert("blocking".to_string(), Value::Array(blocking));
    let policy_errors: Vec<Value> = result
        .policy_errors
        .iter()
        .map(|e| Value::String(e.code.to_string()))
        .collect();
    summary.insert("policy_errors".to_string(), Value::Array(policy_errors));
    if let Err(error) = store_result {
        string_value(
            &mut summary,
            "store_error",
            format!("{}: {}", error.code, error.message),
        );
        print_json(&Value::Object(summary));
        return ExitCode::from(1);
    }
    print_json(&Value::Object(summary));
    ExitCode::SUCCESS
}

fn run_validate_policy(args: &[String]) -> ExitCode {
    let mut policy_path: Option<String> = None;
    let mut profiles_path: Option<String> = None;
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg == "--policy" || arg.starts_with("--policy=") {
            policy_path = parse_flag(args, &mut index, "--policy");
        } else if arg == "--profiles" || arg.starts_with("--profiles=") {
            profiles_path = parse_flag(args, &mut index, "--profiles");
        } else {
            usage();
        }
        index += 1;
    }
    let Some(path) = policy_path else {
        usage();
    };
    let policy = match fs::read(&path)
        .map_err(|error| format!("{}: {}", path, error))
        .and_then(|bytes| parse_json_strict(&bytes).map_err(|error| error.0))
    {
        Ok(value) => value,
        Err(error) => {
            eprintln!("cannot parse policy: {}", error);
            return ExitCode::from(2);
        }
    };
    let mut ctx = FloorContext::default();
    if let Some(path) = &profiles_path {
        match read_optional_json(&Some(path.clone())) {
            Ok(Some(value)) => {
                match parse_files(Some(&value)) {
                    Some((profiles, targets)) => {
                        ctx.recognized_assurance_profiles = Some(profiles);
                        ctx.recognized_target_profiles = Some(targets);
                    }
                    None => {
                        eprintln!("profiles file must carry assurance_profiles and target_profiles arrays");
                        return ExitCode::from(2);
                    }
                }
            }
            Ok(None) => {}
            Err(error) => {
                eprintln!("cannot parse profiles file: {}", error);
                return ExitCode::from(2);
            }
        }
    }
    let errors = validate_policy(&policy, &ctx);
    let mut summary = BTreeMap::new();
    summary.insert("valid".to_string(), Value::Bool(errors.is_empty()));
    let error_values: Vec<Value> = errors
        .iter()
        .map(|error| {
            let mut map = BTreeMap::new();
            string_value(&mut map, "code", error.code);
            string_value(&mut map, "message", error.message.clone());
            string_value(&mut map, "input_ref", error.input_ref.clone());
            Value::Object(map)
        })
        .collect();
    summary.insert("errors".to_string(), Value::Array(error_values));
    print_json(&Value::Object(summary));
    if errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn run_verify_decision(args: &[String]) -> ExitCode {
    let mut decision_path: Option<String> = None;
    let mut policy_path: Option<String> = None;
    let mut evidence_path: Option<String> = None;
    let mut tcb_path: Option<String> = None;
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg == "--decision" || arg.starts_with("--decision=") {
            decision_path = parse_flag(args, &mut index, "--decision");
        } else if arg == "--policy" || arg.starts_with("--policy=") {
            policy_path = parse_flag(args, &mut index, "--policy");
        } else if arg == "--evidence" || arg.starts_with("--evidence=") {
            evidence_path = parse_flag(args, &mut index, "--evidence");
        } else if arg == "--tcb" || arg.starts_with("--tcb=") {
            tcb_path = parse_flag(args, &mut index, "--tcb");
        } else {
            usage();
        }
        index += 1;
    }
    let (Some(decision_path), Some(policy_path), Some(evidence_path)) =
        (decision_path, policy_path, evidence_path)
    else {
        usage();
    };
    let read = |path: &str| -> Result<Value, String> {
        fs::read(path)
            .map_err(|error| format!("{}: {}", path, error))
            .and_then(|bytes| parse_json_strict(&bytes).map_err(|error| error.0))
    };
    let (decision, policy, input) = match (
        read(&decision_path),
        read(&policy_path),
        read(&evidence_path),
    ) {
        (Ok(a), Ok(b), Ok(c)) => (a, b, c),
        (a, b, c) => {
            for error in [a.err(), b.err(), c.err()].into_iter().flatten() {
                eprintln!("{}", error);
            }
            return ExitCode::from(2);
        }
    };
    let mut input = input;
    if let Some(path) = &tcb_path {
        match read(&path.clone()) {
            Ok(manifest) => {
                if let Some(map) = input.as_object_mut() {
                    map.insert("tcb_manifest".to_string(), manifest);
                }
            }
            Err(error) => {
                eprintln!("{}", error);
                return ExitCode::from(2);
            }
        }
    }
    let validation = validate_decision_record(&decision, &policy, &input);
    let mut summary = BTreeMap::new();
    summary.insert("valid".to_string(), Value::Bool(validation.valid));
    summary.insert(
        "errors".to_string(),
        Value::Array(
            validation
                .errors
                .iter()
                .cloned()
                .map(Value::String)
                .collect(),
        ),
    );
    print_json(&Value::Object(summary));
    if validation.valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        usage();
    }
    match args[1].as_str() {
        "evaluate" => run_evaluate(&args[2..]),
        "validate-policy" => run_validate_policy(&args[2..]),
        "verify-decision" => run_verify_decision(&args[2..]),
        _ => usage(),
    }
}

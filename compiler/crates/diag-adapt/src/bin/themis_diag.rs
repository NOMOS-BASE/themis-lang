// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use themis_diag::DIAGNOSTIC_SCHEMA_VERSION;
use themis_diag_adapt::{
    to_lsp, to_sarif, unproject_lsp, unproject_sarif, validate_diagnostic,
    validate_runtime_check_record, Diagnostic, Registry,
};
use themis_tir::{canonical_json, parse_json_strict, Value};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(1) => ExitCode::from(1),
        Ok(_) => ExitCode::from(2),
        Err(error) => {
            eprintln!("{}", error);
            ExitCode::from(2)
        }
    }
}

fn run(args: &[String]) -> Result<u8, String> {
    let command = args.first().ok_or_else(|| {
        "usage: themis-diag <project|unproject|validate|runtime-check> ...".to_string()
    })?;
    let rest = &args[1..];
    match command.as_str() {
        "project" => cmd_project(rest),
        "unproject" => cmd_unproject(rest),
        "validate" => cmd_validate(rest),
        "runtime-check" => cmd_runtime_check(rest),
        other => Err(format!("unknown command \"{}\"", other)),
    }
}

struct Parsed {
    format: Option<String>,
    registry: Option<PathBuf>,
    check: Option<PathBuf>,
    positional: Vec<String>,
}

fn parse_flags(args: &[String]) -> Result<Parsed, String> {
    let mut parsed = Parsed {
        format: None,
        registry: None,
        check: None,
        positional: Vec::new(),
    };
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--format" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| "--format requires a value".to_string())?;
                parsed.format = Some(value.clone());
            }
            "--registry" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| "--registry requires a value".to_string())?;
                parsed.registry = Some(PathBuf::from(value));
            }
            "--check" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| "--check requires a value".to_string())?;
                parsed.check = Some(PathBuf::from(value));
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown option \"{}\"", other));
            }
            other => parsed.positional.push(other.to_string()),
        }
        index += 1;
    }
    Ok(parsed)
}

fn load_registry(explicit: Option<&Path>) -> Result<Registry, String> {
    if let Some(path) = explicit {
        return Registry::from_file(path);
    }
    for candidate in [
        "spec/diagnostics/registry.json",
        "../spec/diagnostics/registry.json",
    ] {
        let path = Path::new(candidate);
        if path.exists() {
            return Registry::from_file(path);
        }
    }
    Err("registry not found: pass --registry FILE".to_string())
}

fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(path)
        .map_err(|error| format!("cannot read {}: {}", path.display(), error))?;
    parse_json_strict(&bytes).map_err(|error| format!("{}: {}", path.display(), error.0))
}

fn print_json(value: &Value) -> Result<(), String> {
    let bytes = canonical_json(value).map_err(|error| error.0)?;
    println!(
        "{}",
        String::from_utf8(bytes).map_err(|error| error.to_string())?
    );
    Ok(())
}

fn cmd_project(args: &[String]) -> Result<u8, String> {
    let parsed = parse_flags(args)?;
    let format = parsed
        .format
        .as_deref()
        .ok_or_else(|| "project requires --format lsp|sarif".to_string())?;
    if format != "lsp" && format != "sarif" {
        return Err(format!("unknown format \"{}\"", format));
    }
    if parsed.positional.len() != 1 {
        return Err("project requires exactly one FILE".to_string());
    }
    let path = Path::new(&parsed.positional[0]);
    let registry = load_registry(parsed.registry.as_deref())?;
    let input = read_json(path)?;

    let mut single = false;
    let mut diagnostics = Vec::new();
    let is_document = input.get("diagnostics").and_then(Value::as_array).is_some();
    if is_document {
        let items = input.get("diagnostics").unwrap().as_array().unwrap();
        for (index, item) in items.iter().enumerate() {
            let diag = Diagnostic::from_json(item).map_err(|error| {
                format!("{}: diagnostics[{}]: {}", path.display(), index, error)
            })?;
            diagnostics.push(diag);
        }
    } else {
        single = true;
        let diag = Diagnostic::from_json(&input)
            .map_err(|error| format!("{}: {}", path.display(), error))?;
        diagnostics.push(diag);
    }

    if format == "lsp" {
        let value = if single {
            to_lsp(&diagnostics[0])
        } else {
            Value::Array(diagnostics.iter().map(to_lsp).collect())
        };
        print_json(&value)?;
    } else {
        let log = to_sarif(&diagnostics, &registry);
        print_json(&log)?;
    }
    Ok(0)
}

fn cmd_unproject(args: &[String]) -> Result<u8, String> {
    let parsed = parse_flags(args)?;
    let format = parsed
        .format
        .as_deref()
        .ok_or_else(|| "unproject requires --format lsp|sarif".to_string())?;
    if format != "lsp" && format != "sarif" {
        return Err(format!("unknown format \"{}\"", format));
    }
    if parsed.positional.len() != 1 {
        return Err("unproject requires exactly one FILE".to_string());
    }
    let path = Path::new(&parsed.positional[0]);
    let input = read_json(path)?;

    let items: Vec<Value> = if format == "lsp" {
        match &input {
            Value::Array(items) => items.clone(),
            _ => vec![input.clone()],
        }
    } else if let Some(runs) = input.get("runs") {
        let runs = runs
            .as_array()
            .ok_or_else(|| "SARIF runs must be an array".to_string())?;
        let run = runs
            .first()
            .ok_or_else(|| "SARIF runs is empty".to_string())?;
        let results = run
            .get("results")
            .and_then(Value::as_array)
            .ok_or_else(|| "SARIF run is missing results array".to_string())?;
        results.clone()
    } else if input.get("ruleId").is_some() || input.get("properties").is_some() {
        vec![input.clone()]
    } else {
        return Err("SARIF input must be a log or a single result".to_string());
    };

    let mut diagnostics = Vec::new();
    let mut errors = Vec::new();
    for item in &items {
        let outcome = if format == "lsp" {
            unproject_lsp(item)
        } else {
            unproject_sarif(item)
        };
        match outcome {
            Ok(diag) => diagnostics.push(diag.to_value()),
            Err(error) => errors.push(error),
        }
    }
    if !errors.is_empty() {
        for error in errors {
            println!("{}", error);
        }
        return Ok(1);
    }
    let mut document = BTreeMap::new();
    document.insert("diagnostics".to_string(), Value::Array(diagnostics));
    document.insert(
        "schema_version".to_string(),
        Value::String(DIAGNOSTIC_SCHEMA_VERSION.to_string()),
    );
    print_json(&Value::Object(document))?;
    Ok(0)
}

fn cmd_validate(args: &[String]) -> Result<u8, String> {
    let parsed = parse_flags(args)?;
    if parsed.positional.len() != 1 {
        return Err("validate requires exactly one FILE".to_string());
    }
    let path = Path::new(&parsed.positional[0]);
    let registry = load_registry(parsed.registry.as_deref())?;
    let input = read_json(path)?;

    let mut errors = Vec::new();
    let is_record = input
        .get("record_kind")
        .and_then(Value::as_str)
        .map(|kind| kind == "runtime_check")
        .unwrap_or(false);
    if is_record {
        errors = validate_runtime_check_record(&input, &registry);
    } else if let Some(items) = input.get("diagnostics").and_then(Value::as_array) {
        match input.get("schema_version").and_then(Value::as_str) {
            Some(version) if version == DIAGNOSTIC_SCHEMA_VERSION => {}
            _ => errors.push(format!(
                "schema_version must be \"{}\"",
                DIAGNOSTIC_SCHEMA_VERSION
            )),
        }
        for (index, item) in items.iter().enumerate() {
            for error in validate_diagnostic(item, &registry) {
                errors.push(format!("diagnostics[{}]: {}", index, error));
            }
        }
    } else {
        errors = validate_diagnostic(&input, &registry);
    }
    if errors.is_empty() {
        Ok(0)
    } else {
        for error in errors {
            println!("{}", error);
        }
        Ok(1)
    }
}

fn cmd_runtime_check(args: &[String]) -> Result<u8, String> {
    let parsed = parse_flags(args)?;
    if !parsed.positional.is_empty() {
        return Err("runtime-check takes no positional arguments; use --check FILE".to_string());
    }
    let check = parsed
        .check
        .as_ref()
        .ok_or_else(|| "runtime-check requires --check FILE".to_string())?;
    let registry = load_registry(parsed.registry.as_deref())?;
    let record = read_json(check)?;
    let errors = validate_runtime_check_record(&record, &registry);
    if errors.is_empty() {
        Ok(0)
    } else {
        for error in errors {
            println!("{}", error);
        }
        Ok(1)
    }
}

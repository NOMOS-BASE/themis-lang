#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::Path;

use themis_runner::compiler_resource;
use themis_tir::{
    canonical_json, check_bytes, is_negative_fixture_name, parse_json_strict,
    verify_expected_record, Value,
};

fn main() {
    std::process::exit(run());
}

fn expected_failure(message: &str) -> i32 {
    println!("FAIL expected-tir-hashes.json: {}", message);
    println!("tir-check: 0 fixtures verified, 0 negative fixtures rejected, 1 failures");
    1
}

fn check_document(path: &str, json_mode: bool) -> i32 {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => {
            if json_mode {
                eprintln!("tir-check: cannot read document: {}", error);
                return 2;
            }
            println!("ERROR {}: cannot read document: {}", path, error);
            return 1;
        }
    };
    match check_bytes(path, &bytes) {
        Ok(checked) => {
            match canonical_json(&checked.digest_record.to_value()) {
                Ok(canonical) => {
                    let digest = String::from_utf8_lossy(&canonical);
                    if json_mode {
                        println!(
                            "{{\"diagnostic_codes\":[],\"diagnostics\":[],\"digest\":{},\"ok\":true,\"schema_version\":\"1.2\"}}",
                            digest
                        );
                    } else {
                        println!("{}", digest);
                    }
                }
                Err(error) => {
                    println!("ERROR {}: cannot render digest record: {}", path, error);
                    return 1;
                }
            }
            0
        }
        Err(diagnostic) => {
            if json_mode {
                println!(
                    "{{\"diagnostic_codes\":[\"{}\"],\"diagnostics\":[{}],\"ok\":false,\"schema_version\":\"1.2\"}}",
                    diagnostic.code.as_str(),
                    diagnostic.to_json()
                );
            } else {
                println!("{} {}", diagnostic.code.as_str(), diagnostic.message());
            }
            1
        }
    }
}

fn run() -> i32 {
    let raw_args: Vec<OsString> = env::args_os().skip(1).collect();
    let cli = match compiler_resource::parse_args(&raw_args) {
        Ok(cli) => cli,
        Err(error) => {
            eprintln!("tir-check: {}", error.rendered());
            eprintln!("usage: tir-check [--jobs N|auto] [-j N|auto] [--memory-limit SIZE|auto] [--resource-report FILE] <fixtures-dir> | tir-check [--jobs N|auto] [--memory-limit SIZE|auto] [--resource-report FILE] --document <file> [--json]");
            return error.exit_code;
        }
    };
    let computed = match compiler_resource::detect_and_resolve(&cli.requested) {
        Ok(computed) => computed,
        Err(error) => {
            eprintln!("tir-check: {}", error.rendered());
            return error.exit_code;
        }
    };
    let effective = &computed.effective;
    if compiler_resource::reporting_requested(&cli.requested, cli.report.as_deref()) {
        for warning in &computed.warnings {
            eprintln!("tir-check: {}: {}", warning.code, warning.message);
        }
        eprintln!(
            "{}",
            compiler_resource::summary_line("tir-check", effective)
        );
    }
    if let Err(error) = compiler_resource::start_memory_watchdog("tir-check", effective) {
        eprintln!("tir-check: {}", error.rendered());
        return error.exit_code;
    }
    let args: Vec<String> = cli
        .rest
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    if args.len() == 2 && args[0] == "--document" {
        let status = check_document(&args[1], false);
        return finish_tir_check(&cli, &computed, &args[1], status);
    }
    if args.len() == 3 && args[0] == "--document" && args[2] == "--json" {
        let status = check_document(&args[1], true);
        return finish_tir_check(&cli, &computed, &args[1], status);
    }
    if args.len() != 1 {
        eprintln!("usage: tir-check [--jobs N|auto] [-j N|auto] [--memory-limit SIZE|auto] [--resource-report FILE] <fixtures-dir> | tir-check [--jobs N|auto] [--memory-limit SIZE|auto] [--resource-report FILE] --document <file> [--json]");
        return 2;
    }
    let dir = Path::new(&args[0]);
    let expected_path = dir.join("expected-tir-hashes.json");
    let expected_bytes = match fs::read(&expected_path) {
        Ok(bytes) => bytes,
        Err(error) => return expected_failure(&format!("cannot read expected hashes: {}", error)),
    };
    let expected = match parse_json_strict(&expected_bytes) {
        Ok(value) => value,
        Err(error) => return expected_failure(&error.to_string()),
    };
    let expected_map = match expected.as_object() {
        Some(map) => map,
        None => return expected_failure("expected document is not an object"),
    };
    // ponytail: accept the 0.0.7/0.0.8 compatibility window while out-of-scope
    // producer crates still emit the 0.0.7 tuple (see themis_tir::validate).
    if !matches!(
        expected_map
            .get("tir_schema_version")
            .and_then(Value::as_str),
        Some("0.0.7" | "0.0.8" | "0.0.9" | "0.0.10")
    ) {
        return expected_failure("unsupported schema version");
    }
    let fixtures = match expected_map.get("fixtures").and_then(Value::as_object) {
        Some(map) => map,
        None => return expected_failure("expected document has no fixtures map"),
    };

    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            return expected_failure(&format!("cannot read fixture directory: {}", error))
        }
    };
    let mut names: Vec<String> = Vec::new();
    for entry in entries {
        match entry {
            Ok(entry) => {
                if let Some(name) = entry.file_name().to_str() {
                    if name.starts_with("TIR-") && name.ends_with(".json") {
                        names.push(name.to_string());
                    }
                }
            }
            Err(error) => {
                return expected_failure(&format!("cannot read fixture directory entry: {}", error))
            }
        }
    }
    names.sort();

    let mut failures: usize = 0;
    let mut verified: usize = 0;
    let mut negative_rejected: usize = 0;
    for name in &names {
        let bytes = match fs::read(dir.join(name)) {
            Ok(bytes) => bytes,
            Err(error) => {
                println!("FAIL {}: cannot read fixture: {}", name, error);
                failures += 1;
                continue;
            }
        };
        if is_negative_fixture_name(name) {
            if fixtures.contains_key(name) {
                println!(
                    "FAIL {}: negative fixture must not have an expected digest",
                    name
                );
                failures += 1;
            }
            match check_bytes(name, &bytes) {
                Err(diagnostic) => {
                    println!("REJECTED {} {}", name, diagnostic.code.as_str());
                    negative_rejected += 1;
                }
                Ok(_) => {
                    println!("FAIL {}: negative fixture was accepted", name);
                    failures += 1;
                }
            }
            continue;
        }
        let expected_record = match fixtures.get(name) {
            Some(record) => record,
            None => {
                println!("FAIL {}: missing from expected-tir-hashes.json", name);
                failures += 1;
                continue;
            }
        };
        match check_bytes(name, &bytes) {
            Err(diagnostic) => {
                println!(
                    "FAIL {}: rejected with {}: {}",
                    name,
                    diagnostic.code.as_str(),
                    diagnostic.message()
                );
                failures += 1;
            }
            Ok(checked) => {
                match verify_expected_record(&checked.digest_record, expected_record, name, &bytes)
                {
                    Ok(()) => {
                        println!(
                            "OK {} {} {}",
                            name,
                            checked.digest_record.hash_algorithm.as_str(),
                            checked.digest_record.digest
                        );
                        verified += 1;
                    }
                    Err(diagnostic) => {
                        println!(
                            "FAIL {}: digest record mismatch: expected {}, actual {}",
                            name,
                            diagnostic.expected.join(" or "),
                            diagnostic.actual
                        );
                        failures += 1;
                    }
                }
            }
        }
    }

    let on_disk: BTreeSet<&str> = names.iter().map(|name| name.as_str()).collect();
    for name in fixtures.keys() {
        if !on_disk.contains(name.as_str()) {
            println!(
                "FAIL {}: listed in expected-tir-hashes.json but not on disk",
                name
            );
            failures += 1;
        }
    }

    println!(
        "tir-check: {} fixtures verified, {} negative fixtures rejected, {} failures",
        verified, negative_rejected, failures
    );
    let status = if failures == 0 { 0 } else { 1 };
    finish_tir_check(&cli, &computed, &args[0], status)
}

fn finish_tir_check(
    cli: &compiler_resource::CompilerCli,
    computed: &compiler_resource::CompilerComputed,
    unit: &str,
    status: i32,
) -> i32 {
    let primary_code = if status == 0 {
        None
    } else {
        Some("TIR-CHECK-FAILED")
    };
    if let Err(error) = compiler_resource::write_report_if_requested(
        cli.report.as_deref(),
        "tir-check",
        env!("CARGO_PKG_VERSION"),
        &cli.requested,
        &computed.effective,
        &computed.warnings,
        unit,
        status,
        primary_code,
    ) {
        eprintln!("tir-check: {}", error.rendered());
        return error.exit_code;
    }
    status
}

// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! `themis-check [--json] [--check] [--profile FILE] FILE...`.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read};
use std::process::exit;

use themis_runner::compiler_resource;
use themis_typeck::{check_sources_with_profile, document_json};

const HELP: &str = "usage: themis-check [--json] [--check] [--profile FILE] [--jobs N|auto] [-j N|auto] [--memory-limit SIZE|auto] [--resource-report FILE] FILE...
       themis-check [--json] [--check] [--profile FILE] [--jobs N|auto] [--memory-limit SIZE|auto] [--resource-report FILE] -";

fn main() {
    let raw_args: Vec<OsString> = env::args_os().skip(1).collect();
    let cli = match compiler_resource::parse_args(&raw_args) {
        Ok(cli) => cli,
        Err(error) => {
            eprintln!("themis-check: {}", error.rendered());
            eprintln!("{}", HELP);
            exit(error.exit_code);
        }
    };
    let computed = match compiler_resource::detect_and_resolve(&cli.requested) {
        Ok(computed) => computed,
        Err(error) => {
            eprintln!("themis-check: {}", error.rendered());
            if error.exit_code == 2 {
                eprintln!("{}", HELP);
            }
            exit(error.exit_code);
        }
    };
    let effective = &computed.effective;
    if compiler_resource::reporting_requested(&cli.requested, cli.report.as_deref()) {
        for warning in &computed.warnings {
            eprintln!("themis-check: {}: {}", warning.code, warning.message);
        }
        eprintln!(
            "{}",
            compiler_resource::summary_line("themis-check", effective)
        );
    }
    if let Err(error) = compiler_resource::start_memory_watchdog("themis-check", effective) {
        eprintln!("themis-check: {}", error.rendered());
        exit(error.exit_code);
    }
    let mut json_mode = false;
    let mut check = false;
    let mut profile_path: Option<String> = None;
    let mut paths: Vec<String> = Vec::new();
    let mut args = cli
        .rest
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned());
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" => json_mode = true,
            "--check" => check = true,
            "--profile" => match args.next() {
                Some(path) => profile_path = Some(path),
                None => {
                    eprintln!("themis-check: --profile requires a file argument");
                    eprintln!("{}", HELP);
                    exit(2);
                }
            },
            "-h" | "--help" => {
                println!("{}", HELP);
                return;
            }
            a if a.starts_with('-') && a != "-" => {
                eprintln!("themis-check: unknown option {}", a);
                eprintln!("{}", HELP);
                exit(2);
            }
            a => paths.push(a.to_string()),
        }
    }

    if paths.is_empty() {
        eprintln!("themis-check: at least one input path is required");
        eprintln!("{}", HELP);
        exit(2);
    }
    if paths.len() > 1 && paths.iter().any(|path| path == "-") {
        eprintln!("themis-check: - may not be combined with other input paths");
        eprintln!("{}", HELP);
        exit(2);
    }

    let mut sources: Vec<(String, String)> = Vec::new();
    for path in paths.iter() {
        match read_input(path) {
            Ok(input) => sources.push(input),
            Err(message) => {
                eprintln!("themis-check: {}", message);
                exit(2);
            }
        }
    }

    let profile: Option<(String, String)> = match profile_path {
        Some(path) => match fs::read_to_string(&path) {
            Ok(text) => Some((path, text)),
            Err(error) => {
                eprintln!("themis-check: cannot read {}: {}", path, error);
                exit(2);
            }
        },
        None => None,
    };
    let result = check_sources_with_profile(
        &sources,
        profile
            .as_ref()
            .map(|(file, text)| (file.as_str(), text.as_str())),
    );

    if json_mode {
        println!("{}", document_json(&result));
    } else {
        for diagnostic in &result.diagnostics {
            eprintln!("{}: {}", diagnostic.span.file, diagnostic.rendered);
        }
        eprintln!("{}", if result.ok { "ok" } else { "error" });
    }

    let exit_status = if check && !result.ok { 1 } else { 0 };
    let report_unit = paths
        .first()
        .cloned()
        .unwrap_or_else(|| "files".to_string());
    if let Err(error) = compiler_resource::write_report_if_requested(
        cli.report.as_deref(),
        "themis-check",
        env!("CARGO_PKG_VERSION"),
        &cli.requested,
        effective,
        &computed.warnings,
        &report_unit,
        exit_status,
        None,
    ) {
        eprintln!("themis-check: {}", error.rendered());
        exit(error.exit_code);
    }
    if exit_status != 0 {
        exit(exit_status);
    }
}

fn read_input(path: &str) -> Result<(String, String), String> {
    let (file_name, bytes) = if path != "-" {
        let bytes = fs::read(path).map_err(|error| format!("cannot read {}: {}", path, error))?;
        (path.to_string(), bytes)
    } else {
        let mut bytes = Vec::new();
        io::stdin()
            .read_to_end(&mut bytes)
            .map_err(|error| format!("cannot read stdin: {}", error))?;
        ("<stdin>".to_string(), bytes)
    };
    let source = String::from_utf8(bytes)
        .map_err(|error| format!("{} is not valid UTF-8: {}", file_name, error))?;
    Ok((file_name, source))
}

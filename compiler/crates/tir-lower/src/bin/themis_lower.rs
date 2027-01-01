// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! `themis-lower [--json] [--hash] [--profile FILE] [--source-revision S] [FILE|-]`.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read};

use themis_runner::compiler_resource;
use themis_tir::canonical_json;
use themis_tir_lower::lower_source_with_profile;

const HELP: &str = "usage: themis-lower [--json] [--hash] [--profile FILE] [--source-revision S] [--jobs N|auto] [-j N|auto] [--memory-limit SIZE|auto] [--resource-report FILE] [FILE|-]";

fn main() {
    std::process::exit(run());
}

fn usage_error(message: &str) -> i32 {
    eprintln!("themis-lower: {}", message);
    eprintln!("{}", HELP);
    2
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

fn run() -> i32 {
    let raw_args: Vec<OsString> = env::args_os().skip(1).collect();
    let cli = match compiler_resource::parse_args(&raw_args) {
        Ok(cli) => cli,
        Err(error) => {
            eprintln!("themis-lower: {}", error.rendered());
            eprintln!("{}", HELP);
            return error.exit_code;
        }
    };
    let computed = match compiler_resource::detect_and_resolve(&cli.requested) {
        Ok(computed) => computed,
        Err(error) => {
            eprintln!("themis-lower: {}", error.rendered());
            if error.exit_code == 2 {
                eprintln!("{}", HELP);
            }
            return error.exit_code;
        }
    };
    let effective = &computed.effective;
    if compiler_resource::reporting_requested(&cli.requested, cli.report.as_deref()) {
        for warning in &computed.warnings {
            eprintln!("themis-lower: {}: {}", warning.code, warning.message);
        }
        eprintln!(
            "{}",
            compiler_resource::summary_line("themis-lower", effective)
        );
    }
    if let Err(error) = compiler_resource::start_memory_watchdog("themis-lower", effective) {
        eprintln!("themis-lower: {}", error.rendered());
        return error.exit_code;
    }
    let mut json_mode = false;
    let mut hash_mode = false;
    let mut profile_path: Option<String> = None;
    let mut source_revision: Option<String> = None;
    let mut paths: Vec<String> = Vec::new();
    let mut args = cli
        .rest
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned());
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" => json_mode = true,
            "--hash" => hash_mode = true,
            "--profile" => match args.next() {
                Some(path) => profile_path = Some(path),
                None => return usage_error("--profile requires a file argument"),
            },
            "--source-revision" => match args.next() {
                Some(value) => source_revision = Some(value),
                None => return usage_error("--source-revision requires a value"),
            },
            "-h" | "--help" => {
                println!("{}", HELP);
                return 0;
            }
            a if a.starts_with('-') && a != "-" => {
                return usage_error(&format!("unknown option {}", a));
            }
            a => paths.push(a.to_string()),
        }
    }

    if json_mode && hash_mode {
        return usage_error("--json and --hash are mutually exclusive");
    }
    if paths.len() != 1 {
        return usage_error("exactly one input path is required");
    }
    if let Some(value) = &source_revision {
        if value.is_empty() {
            return usage_error("--source-revision must be non-empty");
        }
    }

    let (file_name, source) = match read_input(&paths[0]) {
        Ok(input) => input,
        Err(message) => return usage_error(&message),
    };
    let profile = match &profile_path {
        Some(path) => match fs::read_to_string(path) {
            Ok(text) => Some((path.clone(), text)),
            Err(error) => return usage_error(&format!("cannot read {}: {}", path, error)),
        },
        None => None,
    };

    let outcome = lower_source_with_profile(
        &file_name,
        &source,
        source_revision.as_deref(),
        profile
            .as_ref()
            .map(|(file, text)| (file.as_str(), text.as_str())),
    );

    if let Some(message) = &outcome.internal_error {
        for diagnostic in &outcome.diagnostics {
            eprintln!(
                "{}: {}: {}",
                diagnostic.code, diagnostic.span.file, diagnostic.rendered
            );
        }
        eprintln!("themis-lower: {}", message);
        return 2;
    }
    if !outcome.ok {
        for diagnostic in &outcome.diagnostics {
            eprintln!(
                "{}: {}: {}",
                diagnostic.code, diagnostic.span.file, diagnostic.rendered
            );
        }
        return 1;
    }
    let digest = outcome.digest.expect("ok outcome has digest");
    let report_unit = paths[0].clone();
    if let Err(error) = compiler_resource::write_report_if_requested(
        cli.report.as_deref(),
        "themis-lower",
        env!("CARGO_PKG_VERSION"),
        &cli.requested,
        effective,
        &computed.warnings,
        &report_unit,
        0,
        None,
    ) {
        eprintln!("themis-lower: {}", error.rendered());
        return error.exit_code;
    }
    if json_mode {
        print!("{}", outcome.tir_json.expect("ok outcome has tir_json"));
    } else if hash_mode {
        let record = digest.to_value();
        match canonical_json(&record) {
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) => println!("{}", text),
                Err(error) => {
                    eprintln!("themis-lower: digest record is not UTF-8: {}", error);
                    return 2;
                }
            },
            Err(error) => {
                eprintln!("themis-lower: cannot render digest record: {}", error);
                return 2;
            }
        }
    } else {
        println!("ok {}", digest.digest);
    }
    0
}

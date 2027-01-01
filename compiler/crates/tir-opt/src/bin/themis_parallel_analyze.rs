// SPDX-License-Identifier: Apache-2.0

//! Opt-in automatic-parallelization Stage A analyzer.
//!
//! This binary only emits a deterministic analysis report. It never spawns
//! tasks, rewrites TIR or enables automatic parallelization (Stage B).

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;

use themis_tir_opt::parallel::{analyze_bytes, AnalysisOptions, ANALYSIS_PASS_VERSION};

const USAGE: &str = "usage: themis-parallel-analyze <tir.json> [--out <report.json>] [--min-cost <N>]\n       themis-parallel-analyze --version";

fn usage() -> ! {
    eprintln!("{}", USAGE);
    process::exit(2);
}

fn fail(message: &str) -> ! {
    eprintln!("themis-parallel-analyze: {}", message);
    process::exit(1);
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    if args.len() == 1 && args[0] == "--version" {
        println!("themis-parallel-analyze {}", ANALYSIS_PASS_VERSION);
        return;
    }
    let mut input: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut min_cost: u64 = AnalysisOptions::default().min_cost;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--out" => {
                index += 1;
                if index >= args.len() {
                    usage();
                }
                out = Some(PathBuf::from(&args[index]));
            }
            "--min-cost" => {
                index += 1;
                if index >= args.len() {
                    usage();
                }
                match args[index].parse::<u64>() {
                    Ok(value) if value >= 1 => min_cost = value,
                    _ => {
                        eprintln!("themis-parallel-analyze: --min-cost must be an integer >= 1");
                        process::exit(2);
                    }
                }
            }
            value if value.starts_with("--") => usage(),
            value => {
                if input.is_some() {
                    usage();
                }
                input = Some(PathBuf::from(value));
            }
        }
        index += 1;
    }
    let Some(input) = input else {
        usage();
    };
    let bytes = fs::read(&input).unwrap_or_else(|error| {
        fail(&format!("cannot read {}: {}", input.display(), error));
    });
    let options = AnalysisOptions { min_cost };
    let report = analyze_bytes(&bytes, &options).unwrap_or_else(|error| fail(&error));
    let canonical =
        themis_tir::canonical_json(&report).unwrap_or_else(|error| fail(&error.to_string()));
    if let Some(out) = out {
        if let Err(error) = fs::write(&out, &canonical) {
            fail(&format!("cannot write {}: {}", out.display(), error));
        }
    }
    let mut stdout = canonical;
    stdout.push(b'\n');
    if let Err(error) = std::io::Write::write_all(&mut std::io::stdout(), &stdout) {
        fail(&format!("cannot write report to stdout: {}", error));
    }
}

// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! `themis-post-run` — command-line driver for the post-V1 runtime.
//!
//! Usage: `themis-post-run [OPTIONS] FILE|-`.
//!
//! Exit codes: 0 when the run succeeded, 1 when parsing or the runtime failed
//! (a JSON report is still printed), 2 for usage or I/O errors.

use std::env;
use std::fs;
use std::io::{self, Read};
use std::process::exit;

use themis_parser::stringify_json;
use themis_post::{run_source, Limits, Options};

const HELP: &str = "usage: themis-post-run [--json] [--entry NAME] [--max-steps N] [--max-tasks N]\n\
                    \x20                      [--max-call-depth N] [--max-handler-depth N]\n\
                    \x20                      [--max-trace N] [--max-resumes N] [--max-sleep-ms N]\n\
                    \x20                      FILE|-\n\
                    \n\
                    Runs a Themis module on the post-V1 runtime (effect handlers and detached tasks).\n\
                    With --json one JSON run report is printed to stdout.";

fn parse_u64(value: &str, flag: &str) -> u64 {
    match value.parse::<u64>() {
        Ok(parsed) => parsed,
        Err(_) => {
            eprintln!(
                "themis-post-run: {} expects a non-negative integer, found `{}`",
                flag, value
            );
            exit(2);
        }
    }
}

fn parse_usize(value: &str, flag: &str) -> usize {
    match value.parse::<usize>() {
        Ok(parsed) => parsed,
        Err(_) => {
            eprintln!(
                "themis-post-run: {} expects a non-negative integer, found `{}`",
                flag, value
            );
            exit(2);
        }
    }
}

fn main() {
    let mut json_mode = false;
    let mut options = Options::default();
    let mut path: Option<String> = None;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" => json_mode = true,
            "-h" | "--help" => {
                println!("{}", HELP);
                return;
            }
            "--entry" => {
                let Some(value) = args.next() else {
                    eprintln!("themis-post-run: --entry expects a function name");
                    exit(2);
                };
                options.entry = value;
            }
            "--max-steps" => {
                let Some(value) = args.next() else {
                    eprintln!("themis-post-run: --max-steps expects an integer");
                    exit(2);
                };
                options.limits.max_steps = parse_u64(&value, "--max-steps");
            }
            "--max-tasks" => {
                let Some(value) = args.next() else {
                    eprintln!("themis-post-run: --max-tasks expects an integer");
                    exit(2);
                };
                options.limits.max_tasks = parse_u64(&value, "--max-tasks");
            }
            "--max-call-depth" => {
                let Some(value) = args.next() else {
                    eprintln!("themis-post-run: --max-call-depth expects an integer");
                    exit(2);
                };
                options.limits.max_call_depth = parse_usize(&value, "--max-call-depth");
            }
            "--max-handler-depth" => {
                let Some(value) = args.next() else {
                    eprintln!("themis-post-run: --max-handler-depth expects an integer");
                    exit(2);
                };
                options.limits.max_handler_depth = parse_usize(&value, "--max-handler-depth");
            }
            "--max-trace" => {
                let Some(value) = args.next() else {
                    eprintln!("themis-post-run: --max-trace expects an integer");
                    exit(2);
                };
                options.limits.max_trace = parse_usize(&value, "--max-trace");
            }
            "--max-resumes" => {
                let Some(value) = args.next() else {
                    eprintln!("themis-post-run: --max-resumes expects an integer");
                    exit(2);
                };
                options.limits.max_resumes = parse_u64(&value, "--max-resumes");
            }
            "--max-sleep-ms" => {
                let Some(value) = args.next() else {
                    eprintln!("themis-post-run: --max-sleep-ms expects an integer");
                    exit(2);
                };
                options.limits.max_sleep_ms = parse_u64(&value, "--max-sleep-ms");
            }
            other if other.starts_with("--") => {
                eprintln!("themis-post-run: unknown option {}", other);
                eprintln!("{}", HELP);
                exit(2);
            }
            other => {
                if path.is_some() {
                    eprintln!(
                        "themis-post-run: expected one input file, found `{}`",
                        other
                    );
                    exit(2);
                }
                path = Some(other.to_string());
            }
        }
    }
    let Some(path) = path else {
        eprintln!("themis-post-run: missing input file");
        eprintln!("{}", HELP);
        exit(2);
    };
    let source = if path == "-" {
        let mut buffer = String::new();
        if let Err(error) = io::stdin().read_to_string(&mut buffer) {
            eprintln!("themis-post-run: cannot read stdin: {}", error);
            exit(2);
        }
        buffer
    } else {
        match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) => {
                eprintln!("themis-post-run: cannot read {}: {}", path, error);
                exit(2);
            }
        }
    };
    let report = run_source(&source, &options, &path);
    if json_mode {
        println!("{}", stringify_json(&report.to_json()));
    } else {
        println!("{}", report.to_text());
    }
    if report.ok {
        exit(0);
    }
    exit(1);
}

// Keep the limit defaults visible in one place for tests and documentation.
#[allow(dead_code)]
fn declared_default_limits() -> Limits {
    Limits::default()
}

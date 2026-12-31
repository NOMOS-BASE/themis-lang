use std::env;
use std::fs;
use std::path::Path;
use std::process;

use themis_tir::{canonical_json, check_bytes};
use themis_tir_opt::{diff, pass};

fn usage() -> ! {
    eprintln!("usage:");
    eprintln!("  tir-opt <input.json> [--out <out.json>]");
    eprintln!("  tir-opt --diff-corpus <dir> [--out <report.json>] [--inject-mismatch]");
    eprintln!("  tir-opt --fuzz --cases <N> --seed <S> [--out <report.json>] [--inject-mismatch]");
    eprintln!("  tir-opt --version");
    process::exit(2);
}

fn fail(message: &str) -> ! {
    eprintln!("{}", message);
    process::exit(1);
}

fn write_output(path: &str, bytes: &[u8]) {
    if let Err(error) = fs::write(path, bytes) {
        fail(&format!("cannot write {}: {}", path, error));
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    if args.len() == 1 && args[0] == "--version" {
        println!("tir-opt 0.1.0");
        return;
    }
    match args[0].as_str() {
        "--diff-corpus" => {
            let mut dir: Option<String> = None;
            let mut out: Option<String> = None;
            let mut inject = false;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--out" => {
                        index += 1;
                        if index >= args.len() {
                            usage();
                        }
                        out = Some(args[index].clone());
                    }
                    "--inject-mismatch" => inject = true,
                    value if value.starts_with("--") => usage(),
                    value => {
                        if dir.is_some() {
                            usage();
                        }
                        dir = Some(value.to_string());
                    }
                }
                index += 1;
            }
            let Some(dir) = dir else {
                usage();
            };
            let result = diff::run_frozen_corpus(Path::new(&dir), inject)
                .unwrap_or_else(|error| fail(&error));
            if let Some(out) = out {
                let bytes =
                    canonical_json(&result.record).unwrap_or_else(|error| fail(&error.to_string()));
                write_output(&out, &bytes);
            }
            println!(
                "differential: corpus={} defect_count={} duration_ms={}",
                result.cases, result.defect_count, result.duration_ms
            );
            for defect in &result.defects {
                eprintln!("defect {}: {}", defect.case, defect.detail);
            }
            if result.defect_count > 0 {
                process::exit(1);
            }
        }
        "--fuzz" => {
            let mut cases: Option<usize> = None;
            let mut seed: Option<u64> = None;
            let mut out: Option<String> = None;
            let mut inject = false;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--cases" => {
                        index += 1;
                        if index >= args.len() {
                            usage();
                        }
                        cases = Some(args[index].parse().unwrap_or_else(|_| usage()));
                    }
                    "--seed" => {
                        index += 1;
                        if index >= args.len() {
                            usage();
                        }
                        seed = Some(args[index].parse().unwrap_or_else(|_| usage()));
                    }
                    "--out" => {
                        index += 1;
                        if index >= args.len() {
                            usage();
                        }
                        out = Some(args[index].clone());
                    }
                    "--inject-mismatch" => inject = true,
                    _ => usage(),
                }
                index += 1;
            }
            let (Some(cases), Some(seed)) = (cases, seed) else {
                usage();
            };
            if seed > i64::MAX as u64 {
                eprintln!("error: seed exceeds i64::MAX");
                process::exit(2);
            }
            let result = diff::run_fuzz(cases, seed, inject).unwrap_or_else(|error| fail(&error));
            if let Some(out) = out {
                let bytes =
                    canonical_json(&result.record).unwrap_or_else(|error| fail(&error.to_string()));
                write_output(&out, &bytes);
            }
            println!(
                "fuzz: cases={} defect_count={} duration_ms={}",
                result.cases, result.defect_count, result.duration_ms
            );
            for defect in &result.defects {
                eprintln!("defect {}: {}", defect.case, defect.detail);
            }
            if result.defect_count > 0 {
                process::exit(1);
            }
        }
        value if value.starts_with("--") => usage(),
        input => {
            let mut out: Option<String> = None;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--out" => {
                        index += 1;
                        if index >= args.len() {
                            usage();
                        }
                        out = Some(args[index].clone());
                    }
                    _ => usage(),
                }
                index += 1;
            }
            let bytes = fs::read(input)
                .unwrap_or_else(|error| fail(&format!("cannot read {}: {}", input, error)));
            if let Err(diagnostic) = check_bytes(input, &bytes) {
                fail(&diagnostic.rendered);
            }
            let output = pass::optimize_bytes(&bytes).unwrap_or_else(|error| fail(&error));
            let out_bytes =
                canonical_json(&output.document).unwrap_or_else(|error| fail(&error.to_string()));
            if let Err(diagnostic) = check_bytes(&format!("tir-opt-out:{}", input), &out_bytes) {
                fail(&diagnostic.rendered);
            }
            if let Some(out) = out {
                write_output(&out, &out_bytes);
            }
            let metadata_bytes = canonical_json(&output.metadata.to_json())
                .unwrap_or_else(|error| fail(&error.to_string()));
            println!("{}", String::from_utf8_lossy(&metadata_bytes));
        }
    }
}

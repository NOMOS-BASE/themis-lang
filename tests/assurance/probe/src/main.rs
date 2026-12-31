//! QA probe for the assurance library surface the released
//! `themis-assurance` binary does not expose (recomputing the package hash
//! after a fixture mutation). Calls public library API only; all assertions
//! live in `run_assurance_suite.py`.

use std::env;
use std::fs;
use std::process::ExitCode;

use themis_assurance::{canonical_json, package_hash_digest, parse_json_strict, Value};
use themis_mutate::engine::CampaignReport;

fn usage() -> ! {
    eprintln!("usage: assurance-qa-probe refresh <package-in> <package-out>");
    eprintln!("       assurance-qa-probe digest <package-in>");
    eprintln!("       assurance-qa-probe validate-report <report-in>");
    std::process::exit(2);
}

fn read_package(path: &str) -> Value {
    let bytes = fs::read(path).unwrap_or_else(|e| {
        eprintln!("cannot read {}: {}", path, e);
        std::process::exit(2);
    });
    parse_json_strict(&bytes).unwrap_or_else(|e| {
        eprintln!("cannot parse {}: {}", path, e);
        std::process::exit(2);
    })
}

fn digest_value(package: &Value) -> String {
    package_hash_digest(package).unwrap_or_else(|e| {
        eprintln!("cannot compute package hash: {}", e.message);
        std::process::exit(2);
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    match args[0].as_str() {
        "digest" => {
            if args.len() != 2 {
                usage();
            }
            let package = read_package(&args[1]);
            println!("{}", digest_value(&package));
            ExitCode::from(0)
        }
        "refresh" => {
            if args.len() != 3 {
                usage();
            }
            let mut package = read_package(&args[1]);
            let digest = digest_value(&package);
            match package.get_mut("package_hash").and_then(|h| h.get_mut("digest")) {
                Some(slot) => *slot = Value::String(digest),
                None => {
                    eprintln!("package has no package_hash.digest member");
                    return ExitCode::from(2);
                }
            }
            let bytes = canonical_json(&package);
            fs::write(&args[2], bytes).unwrap_or_else(|e| {
                eprintln!("cannot write {}: {}", args[2], e);
                std::process::exit(2);
            });
            ExitCode::from(0)
        }
        "validate-report" => {
            if args.len() != 2 {
                usage();
            }
            let report = read_package(&args[1]);
            let errors = CampaignReport::validate_json_value(&report);
            let valid = errors.is_empty();
            let mut out = std::collections::BTreeMap::new();
            out.insert(
                "errors".to_string(),
                Value::Array(errors.into_iter().map(Value::String).collect()),
            );
            out.insert("valid".to_string(), Value::Bool(valid));
            println!("{}", String::from_utf8_lossy(&canonical_json(&Value::Object(out))));
            ExitCode::from(0)
        }
        _ => usage(),
    }
}

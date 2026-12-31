//! QA probe for the translator library surface the released
//! `themis-translate` binary does not expose: aligning a seed evidence
//! package to a TIR fixture revision and recomputing the package or report
//! content hash after a fixture mutation. Calls public library API only; all
//! assertions live in `run_translator_suite.py`.

use std::env;
use std::fs;
use std::process::ExitCode;

use themis_tir::hash::tir_hash_record;
use themis_tir::jcs::canonical_json;
use themis_tir::json::{parse_json_strict, Value};
use themis_translator::{evidence_package_hash, report_content_hash};

fn usage() -> ! {
    eprintln!("usage: translator-qa-probe align <tir> <package-in> <package-out>");
    eprintln!("       translator-qa-probe refresh <package-in> <package-out>");
    eprintln!("       translator-qa-probe report-hash <report-in>");
    eprintln!("       translator-qa-probe package-hash <package-in>");
    std::process::exit(2);
}

fn read_json(path: &str) -> Value {
    let bytes = fs::read(path).unwrap_or_else(|e| {
        eprintln!("cannot read {}: {}", path, e);
        std::process::exit(2);
    });
    parse_json_strict(&bytes).unwrap_or_else(|e| {
        eprintln!("cannot parse {}: {}", path, e);
        std::process::exit(2);
    })
}

fn write_canonical(path: &str, value: &Value) {
    let bytes = canonical_json(value).unwrap_or_else(|e| {
        eprintln!("cannot canonicalize: {}", e);
        std::process::exit(2);
    });
    fs::write(path, bytes).unwrap_or_else(|e| {
        eprintln!("cannot write {}: {}", path, e);
        std::process::exit(2);
    });
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    match args[0].as_str() {
        "align" => {
            if args.len() != 4 {
                usage();
            }
            let tir = read_json(&args[1]);
            let mut package = read_json(&args[2]);
            let revision = tir.get("source_revision").cloned().unwrap_or(Value::Null);
            let tir_hash = tir_hash_record(&tir)
                .unwrap_or_else(|e| {
                    eprintln!("cannot hash TIR: {}", e);
                    std::process::exit(2);
                })
                .to_value();
            {
                let map = match &mut package {
                    Value::Object(map) => map,
                    _ => {
                        eprintln!("package is not an object");
                        std::process::exit(2);
                    }
                };
                map.insert("source_revision".to_string(), revision.clone());
                map.insert("tir_hash".to_string(), tir_hash.clone());
                let claims = map
                    .get("claims")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let mut updated = Vec::new();
                for mut claim in claims {
                    if let Value::Object(obj) = &mut claim {
                        obj.insert("source_revision".to_string(), revision.clone());
                        obj.insert("tir_hash".to_string(), tir_hash.clone());
                    }
                    updated.push(claim);
                }
                map.insert("claims".to_string(), Value::Array(updated));
            }
            let hash = evidence_package_hash(&package).unwrap_or_else(|e| {
                eprintln!("cannot hash package: {}", e);
                std::process::exit(2);
            });
            match &mut package {
                Value::Object(map) => {
                    map.insert("package_hash".to_string(), hash);
                }
                _ => {
                    eprintln!("package is not an object");
                    return ExitCode::from(2);
                }
            }
            write_canonical(&args[3], &package);
            ExitCode::from(0)
        }
        "refresh" => {
            if args.len() != 3 {
                usage();
            }
            let mut package = read_json(&args[1]);
            let hash = evidence_package_hash(&package).unwrap_or_else(|e| {
                eprintln!("cannot hash package: {}", e);
                std::process::exit(2);
            });
            match &mut package {
                Value::Object(map) => {
                    map.insert("package_hash".to_string(), hash);
                }
                _ => {
                    eprintln!("package is not an object");
                    return ExitCode::from(2);
                }
            }
            write_canonical(&args[2], &package);
            ExitCode::from(0)
        }
        "report-hash" => {
            if args.len() != 2 {
                usage();
            }
            let report = read_json(&args[1]);
            let hash = report_content_hash(&report).unwrap_or_else(|e| {
                eprintln!("cannot hash report: {}", e);
                std::process::exit(2);
            });
            print!("{}", String::from_utf8_lossy(&canonical_json(&hash).unwrap()));
            ExitCode::from(0)
        }
        "package-hash" => {
            if args.len() != 2 {
                usage();
            }
            let package = read_json(&args[1]);
            let translator_hash = evidence_package_hash(&package).unwrap_or_else(|e| {
                eprintln!("cannot hash package with translator: {}", e);
                std::process::exit(2);
            });
            let translator_digest = translator_hash
                .get("digest")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let bytes = canonical_json(&package).unwrap_or_else(|e| {
                eprintln!("cannot canonicalize package: {}", e);
                std::process::exit(2);
            });
            let assurance_package = themis_assurance::parse_json_strict(&bytes).unwrap_or_else(|e| {
                eprintln!("cannot parse package with assurance: {}", e);
                std::process::exit(2);
            });
            let assurance_digest = themis_assurance::package_hash_digest(&assurance_package)
                .unwrap_or_else(|e| {
                    eprintln!("cannot hash package with assurance: {:?}", e);
                    std::process::exit(2);
                });
            print!(
                "{{\"assurance_digest\":\"{}\",\"translator_digest\":\"{}\"}}",
                assurance_digest, translator_digest
            );
            ExitCode::from(0)
        }
        _ => usage(),
    }
}

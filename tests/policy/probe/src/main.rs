//! QA probe for the policy library surface the released `themis-policy`
//! binary does not expose: recomputing the evidence package hash or the
//! policy record hash (and its policy signature digests) after a fixture
//! mutation. Calls public library API only; all assertions live in
//! `run_policy_suite.py`.

use std::env;
use std::fs;
use std::process::ExitCode;

use themis_policy::util::{refresh_package_hash, refresh_policy_hash};
use themis_policy::{canonical_json, parse_json_strict, Value};

fn usage() -> ! {
    eprintln!("usage: policy-qa-probe refresh-package <package-in> <package-out>");
    eprintln!("       policy-qa-probe refresh-policy <policy-in> <policy-out>");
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
    let bytes = canonical_json(value);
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
        "refresh-package" => {
            if args.len() != 3 {
                usage();
            }
            let mut package = read_json(&args[1]);
            if package.get("package_hash").is_none() {
                eprintln!("package has no package_hash member");
                return ExitCode::from(2);
            }
            refresh_package_hash(&mut package);
            write_canonical(&args[2], &package);
            ExitCode::from(0)
        }
        "refresh-policy" => {
            if args.len() != 3 {
                usage();
            }
            let mut policy = read_json(&args[1]);
            if policy.get("policy_record_hash").is_none() {
                eprintln!("policy has no policy_record_hash member");
                return ExitCode::from(2);
            }
            refresh_policy_hash(&mut policy);
            let hash = policy.get("policy_record_hash").cloned().unwrap_or(Value::Null);
            let digest = hash
                .get("digest")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if let Some(signatures) = policy.get_mut("signatures").and_then(Value::as_array_mut) {
                for entry in signatures {
                    if let Some(map) = entry.as_object_mut() {
                        map.insert("signed_input_digest".to_string(), hash.clone());
                        if map.get("signature").is_some() && digest.len() >= 32 {
                            map.insert(
                                "signature".to_string(),
                                Value::String(format!("sig{}", &digest[..32])),
                            );
                        }
                    }
                }
            }
            write_canonical(&args[2], &policy);
            ExitCode::from(0)
        }
        _ => usage(),
    }
}

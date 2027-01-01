use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

use themis_tir::{canonical_json, check_bytes, sha256_hex, Value};

use crate::eval;
use crate::generator;
use crate::pass;
use crate::{DEFINED_BEHAVIOUR_SUBSET, PASS_ID, PASS_VERSION, TIR_SCHEMA_VERSION};

pub struct Defect {
    pub case: String,
    pub detail: String,
}

pub struct RunResult {
    pub record: Value,
    pub defects: Vec<Defect>,
    pub cases: usize,
    pub defect_count: usize,
    pub unsupported_count: usize,
    pub duration_ms: u64,
}

fn s(text: &str) -> Value {
    Value::String(text.to_string())
}

fn obj(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in pairs {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

fn hash_record(digest: String) -> Value {
    obj(vec![
        ("canonicalization_version", s("jcs-rfc8785-1")),
        ("hash_algorithm", s("sha-256")),
        ("digest", s(&digest)),
    ])
}

fn digest_cases(cases: &[(String, Vec<u8>)]) -> String {
    let mut sorted: Vec<&(String, Vec<u8>)> = cases.iter().collect();
    sorted.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
    let mut data = Vec::new();
    for (name, content) in sorted {
        data.extend_from_slice(name.as_bytes());
        data.push(0);
        data.extend_from_slice(content);
        data.push(0);
    }
    sha256_hex(&data)
}

fn build_record(
    run_id: &str,
    run_kind: &str,
    corpus_id: &str,
    corpus_digest: String,
    input_source: &str,
    generator_id: Option<&str>,
    generator_version: Option<&str>,
    seed: i64,
    duration_ms: u64,
    cases: usize,
    defect_count: usize,
    unsupported_count: usize,
    output_digest: String,
    limitations: &str,
) -> Value {
    let generator_value = |value: Option<&str>| match value {
        Some(text) => s(text),
        None => Value::Null,
    };
    let result = if defect_count == 0 {
        "no_disagreement"
    } else {
        "disagreement"
    };
    obj(vec![
        ("schema_version", s("1.0")),
        ("canonicalization_version", s("jcs-rfc8785-1")),
        ("record_kind", s("preservation_run")),
        ("run_id", s(run_id)),
        ("run_kind", s(run_kind)),
        ("pass_id", s(PASS_ID)),
        ("pass_version", s(PASS_VERSION)),
        ("mechanism", s("differential-execution")),
        ("corpus_id", s(corpus_id)),
        ("corpus_digest", hash_record(corpus_digest)),
        ("input_source", s(input_source)),
        ("generator_id", generator_value(generator_id)),
        ("generator_version", generator_value(generator_version)),
        ("defined_behaviour_subset", s(DEFINED_BEHAVIOUR_SUBSET)),
        ("seeds", Value::Array(vec![Value::Int(seed)])),
        ("duration_ms", Value::Int(duration_ms as i64)),
        ("cases", Value::Int(cases as i64)),
        ("defect_count", Value::Int(defect_count as i64)),
        ("unsupported_count", Value::Int(unsupported_count as i64)),
        (
            "oracle",
            obj(vec![
                ("evaluator_id", s("themis-vm.reference-tir-eval")),
                ("evaluator_version", s("0.1.0")),
                ("vm_path", Value::Bool(false)),
                ("native_path", Value::Bool(false)),
                ("tir_schema_version", s(TIR_SCHEMA_VERSION)),
            ]),
        ),
        ("output_digest", hash_record(output_digest)),
        (
            "environment",
            obj(vec![
                ("os", s("macOS 27.3.1")),
                ("architecture", s("arm64")),
                ("host_toolchain", s("rustc 1.101.0")),
                ("llvm_pin", s("Apple clang 21.0.0 (clang-2100.5.3.3)")),
            ]),
        ),
        ("limitations", s(limitations)),
        ("result", s(result)),
    ])
}

fn positive_fixture_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.starts_with(b"TIR-")
        && bytes
            .get(4)
            .map(|byte| byte.is_ascii_digit())
            .unwrap_or(false)
}

pub fn run_frozen_corpus(dir: &Path, inject_mismatch: bool) -> Result<RunResult, String> {
    let started = Instant::now();
    let entries = fs::read_dir(dir)
        .map_err(|error| format!("cannot read corpus directory {}: {}", dir.display(), error))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let file_name = entry.file_name();
        let Some(name) = file_name.to_str() else {
            continue;
        };
        if positive_fixture_name(name) {
            names.push(name.to_string());
        }
    }
    names.sort();
    let cases = names.len();
    let mut defects: Vec<Defect> = Vec::new();
    let mut unsupported_count = 0usize;
    let mut corpus_cases: Vec<(String, Vec<u8>)> = Vec::new();
    let mut output_cases: Vec<(String, Vec<u8>)> = Vec::new();

    for name in &names {
        let path = dir.join(name);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                defects.push(Defect {
                    case: name.clone(),
                    detail: format!("read failed: {}", error),
                });
                continue;
            }
        };
        let checked = match check_bytes(name, &bytes) {
            Ok(checked) => checked,
            Err(diagnostic) => {
                defects.push(Defect {
                    case: name.clone(),
                    detail: format!("check_bytes failed: {}", diagnostic.rendered),
                });
                continue;
            }
        };
        let optimized = pass::optimize_document(&checked.document);
        let optimized_bytes = match canonical_json(&optimized.document) {
            Ok(bytes) => bytes,
            Err(error) => {
                defects.push(Defect {
                    case: name.clone(),
                    detail: format!("canonical_json failed: {}", error),
                });
                continue;
            }
        };
        if let Err(diagnostic) = check_bytes(&format!("tir-opt-out:{}", name), &optimized_bytes) {
            defects.push(Defect {
                case: name.clone(),
                detail: format!("optimized output check failed: {}", diagnostic.rendered),
            });
            continue;
        }
        let (mutated, final_bytes) = if inject_mismatch {
            let wrong = pass::inject_defect(&optimized.document);
            let wrong_bytes = match canonical_json(&wrong) {
                Ok(bytes) => bytes,
                Err(error) => {
                    defects.push(Defect {
                        case: name.clone(),
                        detail: format!("injected canonical_json failed: {}", error),
                    });
                    continue;
                }
            };
            if let Err(diagnostic) = check_bytes(&format!("tir-opt-out:{}", name), &wrong_bytes) {
                defects.push(Defect {
                    case: name.clone(),
                    detail: format!("injected output check failed: {}", diagnostic.rendered),
                });
                continue;
            }
            (Some(wrong), wrong_bytes)
        } else {
            (None, optimized_bytes.clone())
        };
        corpus_cases.push((name.clone(), bytes));
        output_cases.push((name.clone(), final_bytes));

        let original_exec = match eval::document_to_vm_db10(&checked.document) {
            Ok(exec) => exec,
            Err(_) => {
                unsupported_count += 1;
                continue;
            }
        };
        let output_document = mutated.as_ref().unwrap_or(&optimized.document);
        let output_exec = match eval::document_to_vm_db10(output_document) {
            Ok(exec) => exec,
            Err(error) => {
                defects.push(Defect {
                    case: name.clone(),
                    detail: format!("output document not executable: {}", error),
                });
                continue;
            }
        };
        let original_outcomes = match eval::evaluate(&original_exec) {
            Ok(outcomes) => outcomes,
            Err(error) => {
                defects.push(Defect {
                    case: name.clone(),
                    detail: format!("original evaluation failed: {}", error),
                });
                continue;
            }
        };
        let output_outcomes = match eval::evaluate(&output_exec) {
            Ok(outcomes) => outcomes,
            Err(error) => {
                defects.push(Defect {
                    case: name.clone(),
                    detail: format!("output evaluation failed: {}", error),
                });
                continue;
            }
        };
        if original_outcomes != output_outcomes {
            defects.push(Defect {
                case: name.clone(),
                detail: format!(
                    "outcome mismatch: original={:?} optimized={:?}",
                    original_outcomes, output_outcomes
                ),
            });
        }
    }

    let duration_ms = started.elapsed().as_millis() as u64;
    let defect_count = defects.len();
    let limitations = "Empirical differential execution over the frozen positive TIR fixtures; cases counts all inspected corpus documents; unsupported_count documents outside DB-1.0 or not representable by the reference projection to the themis-vm interpreter (no br and no cond_br branch args) are never approximated; the run compares original versus tir-opt optimized output through themis-tir-opt.eval on both sides (the reference TIR evaluator path only); the bytecode compiler path and the native path are not exercised by this differential run.";
    let record = build_record(
        "PRES-RUN-TIR-OPT-FROZEN-001",
        "frozen_corpus",
        "frozen-corpus-tir-fixtures-0.0.9-db10",
        digest_cases(&corpus_cases),
        "frozen_corpus",
        None,
        None,
        1,
        duration_ms,
        cases,
        defect_count,
        unsupported_count,
        digest_cases(&output_cases),
        limitations,
    );
    Ok(RunResult {
        record,
        defects,
        cases,
        defect_count,
        unsupported_count,
        duration_ms,
    })
}

pub fn run_fuzz(cases: usize, seed: u64, inject_mismatch: bool) -> Result<RunResult, String> {
    if cases == 0 {
        return Err("cases must be at least 1".to_string());
    }
    if seed > i64::MAX as u64 {
        return Err("seed exceeds i64::MAX".to_string());
    }
    let started = Instant::now();
    let documents = generator::generate(seed, cases);
    let actual_cases = documents.len();
    let mut defects: Vec<Defect> = Vec::new();
    let mut unsupported_count = 0usize;
    let mut corpus_cases: Vec<(String, Vec<u8>)> = Vec::new();
    let mut output_cases: Vec<(String, Vec<u8>)> = Vec::new();

    for (index, document) in documents.iter().enumerate() {
        let name = format!("case-{}", index);
        let original_bytes = match canonical_json(document) {
            Ok(bytes) => bytes,
            Err(error) => {
                defects.push(Defect {
                    case: name.clone(),
                    detail: format!("canonical_json failed: {}", error),
                });
                continue;
            }
        };
        if let Err(diagnostic) = check_bytes(&name, &original_bytes) {
            defects.push(Defect {
                case: name.clone(),
                detail: format!("generated document invalid: {}", diagnostic.rendered),
            });
            continue;
        }
        let optimized = pass::optimize_document(document);
        let optimized_bytes = match canonical_json(&optimized.document) {
            Ok(bytes) => bytes,
            Err(error) => {
                defects.push(Defect {
                    case: name.clone(),
                    detail: format!("canonical_json failed: {}", error),
                });
                continue;
            }
        };
        if let Err(diagnostic) = check_bytes(&format!("tir-opt-out:{}", name), &optimized_bytes) {
            defects.push(Defect {
                case: name.clone(),
                detail: format!("optimized output check failed: {}", diagnostic.rendered),
            });
            continue;
        }
        let (output_document, final_bytes) = if inject_mismatch {
            let wrong = pass::inject_defect(&optimized.document);
            let wrong_bytes = match canonical_json(&wrong) {
                Ok(bytes) => bytes,
                Err(error) => {
                    defects.push(Defect {
                        case: name.clone(),
                        detail: format!("injected canonical_json failed: {}", error),
                    });
                    continue;
                }
            };
            if let Err(diagnostic) = check_bytes(&format!("tir-opt-out:{}", name), &wrong_bytes) {
                defects.push(Defect {
                    case: name.clone(),
                    detail: format!("injected output check failed: {}", diagnostic.rendered),
                });
                continue;
            }
            (wrong, wrong_bytes)
        } else {
            (optimized.document.clone(), optimized_bytes.clone())
        };
        corpus_cases.push((name.clone(), original_bytes));
        output_cases.push((name.clone(), final_bytes));

        let original_exec = match eval::document_to_vm_db10(document) {
            Ok(exec) => exec,
            Err(_) => {
                unsupported_count += 1;
                continue;
            }
        };
        let output_exec = match eval::document_to_vm_db10(&output_document) {
            Ok(exec) => exec,
            Err(error) => {
                defects.push(Defect {
                    case: name.clone(),
                    detail: format!("output document not executable: {}", error),
                });
                continue;
            }
        };
        let original_outcomes = match eval::evaluate(&original_exec) {
            Ok(outcomes) => outcomes,
            Err(error) => {
                defects.push(Defect {
                    case: name.clone(),
                    detail: format!("original evaluation failed: {}", error),
                });
                continue;
            }
        };
        let output_outcomes = match eval::evaluate(&output_exec) {
            Ok(outcomes) => outcomes,
            Err(error) => {
                defects.push(Defect {
                    case: name.clone(),
                    detail: format!("output evaluation failed: {}", error),
                });
                continue;
            }
        };
        if original_outcomes != output_outcomes {
            defects.push(Defect {
                case: name.clone(),
                detail: format!(
                    "outcome mismatch: original={:?} optimized={:?}",
                    original_outcomes, output_outcomes
                ),
            });
        }
    }

    let duration_ms = started.elapsed().as_millis() as u64;
    let defect_count = defects.len();
    let run_id = format!("PRES-RUN-TIR-OPT-FUZZ-{}-S{}", cases, seed);
    let corpus_id = format!("tir-opt-fuzz-cases{}-seed{}", cases, seed);
    let limitations = "Empirical differential execution over the deterministic themis-tir-opt.subset-generator (DB-0.1 programs, which are inside DB-1.0); deterministic seed; 6 argument vectors per generated program (or one empty vector for nullary programs); cases equals the number of generated programs; unsupported programs are never approximated.";
    let record = build_record(
        &run_id,
        "differential_fuzz",
        &corpus_id,
        digest_cases(&corpus_cases),
        "subset_generator",
        Some(generator::GENERATOR_ID),
        Some(generator::GENERATOR_VERSION),
        seed as i64,
        duration_ms,
        actual_cases,
        defect_count,
        unsupported_count,
        digest_cases(&output_cases),
        limitations,
    );
    Ok(RunResult {
        record,
        defects,
        cases: actual_cases,
        defect_count,
        unsupported_count,
        duration_ms,
    })
}

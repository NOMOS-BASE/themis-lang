use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use themis_tir::{canonical_json, parse_json_strict, sha256_hex, Value};

fn repo_docs() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../docs/design")
}

fn load(name: &str) -> Value {
    parse_json_strict(&fs::read(repo_docs().join(name)).unwrap()).unwrap()
}

fn canonical_digest_without_manifest_hash(value: &Value) -> String {
    let mut map: BTreeMap<String, Value> = value.as_object().unwrap().clone();
    map.remove("manifest_hash");
    map.remove("signatures");
    let stripped = Value::Object(map);
    let canonical = canonical_json(&stripped).unwrap();
    sha256_hex(&canonical)
}

fn assert_nonempty_str(value: &Value, key: &str) {
    let s = value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("missing or non-string {key} in {value:?}"));
    assert!(!s.is_empty(), "{key} must be non-empty");
}

fn assert_hex_digest(value: &Value) -> String {
    let digest = value
        .get("digest")
        .and_then(Value::as_str)
        .expect("digest must be a string");
    assert_eq!(digest.len(), 64, "digest must be 64 hex chars: {digest}");
    assert!(
        digest
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
        "digest must be lowercase hex: {digest}"
    );
    digest.to_string()
}

#[test]
fn tcb_manifests_shape_and_hash() {
    let required_entries = [
        "TCB-TIR-DECODER",
        "TCB-VERIFIER",
        "TCB-POLICY",
        "TCB-DECISION-EMITTER",
        "TCB-PROOF-KERNEL",
        "TCB-BYTECODE-DECODER",
        "TCB-BYTECODE-LOWER",
        "TCB-VM-INTERP",
        "TCB-LLVM-LOWER",
        "TCB-LLVM-PASSES",
        "TCB-LLVM-TOOLCHAIN",
        "TCB-TIR-OPT",
        "TCB-TIR-LOWER",
        "TCB-RT-LOADER",
        "TCB-RT-GENID",
        "TCB-RT-REACH",
        "TCB-RT-MIGRATION",
        "TCB-RT-SUPERVISOR",
    ];
    let allowed_kinds = [
        "runtime_evolution",
        "vm_interpreter",
        "compiler_tir_pass",
        "tir_decoder",
        "verifier",
        "tir_lowerer",
        "llvm_pass",
        "policy_engine",
        "llvm_lowering",
        "decision_record_emitter",
        "llvm_toolchain",
        "proof_checker_kernel",
        "bytecode_lowering",
        "bytecode_decoder_validator",
    ];
    let allowed_coverage = ["base_member", "validated", "uncovered"];

    for profile in ["development", "staging", "production"] {
        let manifest = load(&format!("tcb-manifest.{profile}.json"));
        assert_eq!(
            manifest.get("record_kind").and_then(Value::as_str),
            Some("tcb_manifest")
        );
        assert_eq!(
            manifest.get("assurance_profile").and_then(Value::as_str),
            Some(profile)
        );
        assert_eq!(
            manifest.get("schema_version").and_then(Value::as_str),
            Some("1.0")
        );
        assert_eq!(
            manifest
                .get("canonicalization_version")
                .and_then(Value::as_str),
            Some("jcs-rfc8785-1")
        );
        assert_eq!(
            manifest.get("tir_schema_version").and_then(Value::as_str),
            Some("0.0.9")
        );
        assert_eq!(
            manifest.get("release_set").and_then(Value::as_str),
            Some("0.0.42")
        );
        assert!(manifest
            .get("manifest_id")
            .and_then(Value::as_str)
            .unwrap()
            .starts_with("TCB-MAN-"));

        let manifest_hash = manifest.get("manifest_hash").unwrap();
        let hash_obj = manifest_hash.as_object().unwrap();
        assert_eq!(
            hash_obj
                .get("canonicalization_version")
                .and_then(Value::as_str),
            Some("jcs-rfc8785-1")
        );
        assert_eq!(
            hash_obj.get("hash_algorithm").and_then(Value::as_str),
            Some("sha-256")
        );
        let digest = assert_hex_digest(manifest_hash);
        assert_eq!(digest, canonical_digest_without_manifest_hash(&manifest));

        let expected_parent = match profile {
            "development" => Value::Null,
            "staging" => Value::String("development".to_string()),
            "production" => Value::String("staging".to_string()),
            _ => unreachable!(),
        };
        assert_eq!(
            manifest
                .get("profile_delta")
                .unwrap()
                .get("inherits_from")
                .unwrap(),
            &expected_parent
        );

        let entries = manifest
            .get("tcb_entries")
            .and_then(Value::as_array)
            .expect("tcb_entries array");
        assert!(!entries.is_empty());

        let mut seen = std::collections::BTreeSet::new();
        let mut has_development_only = false;
        for entry in entries {
            let entry_id = entry.get("entry_id").and_then(Value::as_str).unwrap();
            assert!(entry_id.starts_with("TCB-"));
            assert!(
                seen.insert(entry_id.to_string()),
                "duplicate entry id {entry_id}"
            );
            assert_nonempty_str(entry, "component");
            let kind = entry.get("component_kind").and_then(Value::as_str).unwrap();
            assert!(allowed_kinds.contains(&kind), "unexpected kind {kind}");
            assert_nonempty_str(entry, "role");
            assert_nonempty_str(entry, "justification");
            let coverage = entry.get("coverage").and_then(Value::as_str).unwrap();
            assert!(
                allowed_coverage.contains(&coverage),
                "unexpected coverage {coverage}"
            );
            let acceptance = entry.get("acceptance").unwrap();
            let state = acceptance.get("state").and_then(Value::as_str).unwrap();

            if profile == "development" {
                if state == "development_only" {
                    has_development_only = true;
                    assert_nonempty_str(acceptance, "justification");
                }
                if state == "planned" {
                    assert_eq!(
                        entry.get("version").and_then(Value::as_str),
                        Some("pending")
                    );
                    assert_eq!(entry.get("content_hash"), Some(&Value::Null));
                }
            } else {
                assert!(
                    state == "validated" || state == "explicitly_accepted",
                    "unexpected state {state} in {profile}"
                );
                assert_ne!(state, "planned");
                assert_ne!(
                    entry.get("version").and_then(Value::as_str),
                    Some("pending")
                );
                assert!(entry
                    .get("content_hash")
                    .map_or(false, |v| v.as_object().is_some()));
                if state == "explicitly_accepted" {
                    assert_nonempty_str(acceptance, "justification");
                    assert_eq!(
                        acceptance
                            .get("independent_approval")
                            .and_then(Value::as_bool),
                        Some(true)
                    );
                    assert_nonempty_str(acceptance, "approver_role");
                    assert_nonempty_str(acceptance, "approval_record_ref");
                }
            }
        }

        if profile == "development" {
            assert!(has_development_only);
        }
        for required in required_entries {
            assert!(seen.contains(required), "missing required entry {required}");
        }

        let tir_opt = entries
            .iter()
            .find(|e| e.get("entry_id").and_then(Value::as_str) == Some("TCB-TIR-OPT"))
            .unwrap();
        assert_eq!(
            tir_opt.get("coverage").and_then(Value::as_str),
            Some("validated")
        );
        assert_eq!(
            tir_opt
                .get("acceptance")
                .unwrap()
                .get("state")
                .and_then(Value::as_str),
            Some("validated")
        );
        assert_eq!(
            tir_opt.get("version").and_then(Value::as_str),
            Some("0.1.0")
        );
        assert!(tir_opt
            .get("content_hash")
            .and_then(Value::as_object)
            .is_some());
        let justification = tir_opt
            .get("justification")
            .and_then(Value::as_str)
            .unwrap();
        assert!(justification.contains("PRES-CONTRACT-TIR-OPT-01"));
        assert!(justification.contains("PRES-RUN-TIR-OPT"));
    }
}

#[test]
fn tcb_manifests_assumptions() {
    let expected_ids = [
        "ASM-HOST-TOOLCHAIN",
        "ASM-LLVM-PIN",
        "ASM-SEED-COMPILER",
        "ASM-OS",
        "ASM-HARDWARE",
        "ASM-CRYPTO",
    ];
    let allowed_states = ["accepted", "pending", "explicitly_accepted"];

    for profile in ["development", "staging", "production"] {
        let manifest = load(&format!("tcb-manifest.{profile}.json"));
        let assumptions = manifest
            .get("assumption_records")
            .and_then(Value::as_array)
            .unwrap();
        assert_eq!(assumptions.len(), 6);
        let mut ids = Vec::new();
        for record in assumptions {
            let id = record.get("assumption_id").and_then(Value::as_str).unwrap();
            ids.push(id.to_string());
            assert_nonempty_str(record, "owner");
            assert_nonempty_str(record, "scope");
            assert_nonempty_str(record, "rationale");
            assert!(
                record.get("review_trigger") != Some(&Value::Null)
                    || record.get("expiry") != Some(&Value::Null),
                "review_trigger or expiry must be non-null for {id}"
            );
            assert!(record
                .get("dependent_claim_ids")
                .and_then(Value::as_array)
                .is_some());
            let state = record
                .get("acceptance_state")
                .and_then(Value::as_str)
                .unwrap();
            assert!(allowed_states.contains(&state), "unexpected state {state}");
            assert_nonempty_str(record.get("provenance").unwrap(), "source");
        }
        ids.sort();
        let mut expected = expected_ids.to_vec();
        expected.sort();
        assert_eq!(ids, expected);

        if profile == "production" {
            for record in assumptions {
                assert_eq!(
                    record.get("acceptance_state").and_then(Value::as_str),
                    Some("accepted")
                );
            }
            let pkg = manifest.get("assurance_package_ref").unwrap();
            assert!(pkg.as_object().is_some());
            assert_hex_digest(pkg);
            let reviewer = manifest.get("independent_reviewer").unwrap();
            assert_eq!(
                reviewer.get("distinct").and_then(Value::as_bool),
                Some(true)
            );
        } else {
            let pkg = manifest.get("assurance_package_ref").unwrap();
            assert!(pkg == &Value::Null || pkg.as_object().is_some());
        }
    }
}

#[test]
fn preservation_contract_record() {
    let contract = load("preservation-report-tir-opt-contract.json");
    assert_eq!(
        contract.get("record_kind").and_then(Value::as_str),
        Some("preservation_contract")
    );
    assert_eq!(
        contract.get("contract_id").and_then(Value::as_str),
        Some("PRES-CONTRACT-TIR-OPT-01")
    );
    assert_eq!(
        contract.get("pass_id").and_then(Value::as_str),
        Some("tir-opt")
    );
    assert_eq!(
        contract.get("pass_version").and_then(Value::as_str),
        Some("0.1.0")
    );
    assert_eq!(
        contract
            .get("defined_behaviour_subset")
            .and_then(Value::as_str),
        Some("DB-1.0")
    );
    assert_eq!(
        contract.get("tir_schema_version").and_then(Value::as_str),
        Some("0.0.9")
    );
    let mechanisms = contract
        .get("mechanisms")
        .and_then(Value::as_array)
        .unwrap();
    assert!(mechanisms
        .iter()
        .any(|m| m.as_str() == Some("differential-execution")));
    assert_eq!(
        contract.get("promotion_eligible").and_then(Value::as_bool),
        Some(true)
    );

    let evidence = contract.get("evidence").unwrap();
    assert_eq!(
        evidence.get("defect_count").and_then(Value::as_i64),
        Some(0)
    );
    assert_eq!(
        evidence.get("result").and_then(Value::as_str),
        Some("no_disagreement")
    );
    assert!(!evidence
        .get("seeds")
        .and_then(Value::as_array)
        .unwrap()
        .is_empty());
    assert_eq!(
        evidence.get("run_id").and_then(Value::as_str),
        Some("PRES-RUN-TIR-OPT-FROZEN-001")
    );
    let run_hash = evidence.get("run_record_hash").unwrap();
    let recorded = assert_hex_digest(run_hash);
    let corpus_bytes =
        fs::read(repo_docs().join("preservation-report-tir-opt-corpus.json")).unwrap();
    assert_eq!(recorded, sha256_hex(&corpus_bytes));
}

#[test]
fn preservation_run_reports() {
    let cases = [
        (
            "preservation-report-tir-opt-corpus.json",
            "frozen_corpus",
            49,
            43,
            "frozen_corpus",
            "PRES-RUN-TIR-OPT-FROZEN-001",
        ),
        (
            "preservation-report-tir-opt-fuzz-2000-s1.json",
            "differential_fuzz",
            2000,
            0,
            "subset_generator",
            "PRES-RUN-TIR-OPT-FUZZ-2000-S1",
        ),
    ];

    for (file, run_kind, expected_cases, expected_unsupported, input_source, run_id) in cases {
        let report = load(file);
        assert_eq!(
            report.get("record_kind").and_then(Value::as_str),
            Some("preservation_run")
        );
        assert_eq!(
            report.get("pass_id").and_then(Value::as_str),
            Some("tir-opt")
        );
        assert_eq!(
            report.get("pass_version").and_then(Value::as_str),
            Some("0.1.0")
        );
        assert_eq!(
            report
                .get("defined_behaviour_subset")
                .and_then(Value::as_str),
            Some("DB-1.0")
        );
        assert_eq!(report.get("defect_count").and_then(Value::as_i64), Some(0));
        assert_eq!(
            report.get("result").and_then(Value::as_str),
            Some("no_disagreement")
        );

        let seeds = report.get("seeds").and_then(Value::as_array).unwrap();
        assert!(!seeds.is_empty());
        assert!(seeds.iter().all(|s| s.as_i64().is_some()));

        let duration = report.get("duration_ms").and_then(Value::as_i64).unwrap();
        assert!(duration >= 0);
        let cases_count = report.get("cases").and_then(Value::as_i64).unwrap();
        assert!(cases_count >= 1);
        assert_nonempty_str(&report, "corpus_id");

        for key in ["corpus_digest", "output_digest"] {
            let digest = report.get(key).unwrap();
            let obj = digest.as_object().unwrap();
            assert!(obj
                .get("canonicalization_version")
                .and_then(Value::as_str)
                .is_some());
            assert_eq!(
                obj.get("hash_algorithm").and_then(Value::as_str),
                Some("sha-256")
            );
            assert_hex_digest(digest);
        }

        let oracle = report.get("oracle").unwrap();
        for key in [
            "evaluator_id",
            "evaluator_version",
            "vm_path",
            "native_path",
            "tir_schema_version",
        ] {
            assert!(
                oracle.as_object().unwrap().contains_key(key),
                "oracle missing {key}"
            );
        }
        let environment = report.get("environment").unwrap();
        for key in ["os", "architecture", "host_toolchain", "llvm_pin"] {
            assert!(
                environment.as_object().unwrap().contains_key(key),
                "environment missing {key}"
            );
        }
        let limitations = report.get("limitations").and_then(Value::as_str).unwrap();
        assert!(!limitations.is_empty());

        assert_eq!(
            report.get("run_kind").and_then(Value::as_str),
            Some(run_kind)
        );
        assert_eq!(
            report.get("cases").and_then(Value::as_i64),
            Some(expected_cases)
        );
        assert_eq!(
            report.get("unsupported_count").and_then(Value::as_i64),
            Some(expected_unsupported)
        );
        assert_eq!(
            report.get("input_source").and_then(Value::as_str),
            Some(input_source)
        );
        assert_eq!(report.get("run_id").and_then(Value::as_str), Some(run_id));

        if run_kind == "frozen_corpus" {
            assert_eq!(report.get("generator_id"), Some(&Value::Null));
            assert_eq!(report.get("generator_version"), Some(&Value::Null));
        } else {
            assert_eq!(
                report.get("generator_id").and_then(Value::as_str),
                Some("themis-tir-opt.subset-generator")
            );
            assert_eq!(
                report.get("generator_version").and_then(Value::as_str),
                Some("0.1.0")
            );
            assert_eq!(
                report.get("seeds"),
                Some(&Value::Array(vec![Value::Int(1)]))
            );
        }
    }
}

#[test]
fn docs_design_artifacts_ascii() {
    let files = [
        "tcb-manifest.development.json",
        "tcb-manifest.staging.json",
        "tcb-manifest.production.json",
        "preservation-report-tir-opt-contract.json",
        "preservation-report-tir-opt-corpus.json",
        "preservation-report-tir-opt-fuzz-2000-s1.json",
    ];
    for name in files {
        let bytes = fs::read(repo_docs().join(name)).unwrap();
        for (i, &b) in bytes.iter().enumerate() {
            assert!(
                b == 0x09 || b == 0x0A || b == 0x0D || (0x20..=0x7E).contains(&b),
                "{name} has non-ASCII byte 0x{b:02X} at offset {i}"
            );
        }
    }
}

fn source_digest(repo_root: &PathBuf, crate_dir: &str, recursive: bool) -> (usize, String) {
    let src_dir = repo_root.join(crate_dir).join("src");
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    collect_rs(&src_dir, &format!("{crate_dir}/src"), recursive, &mut files);
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut data = Vec::new();
    for (rel, bytes) in &files {
        data.extend_from_slice(rel.as_bytes());
        data.push(0);
        data.extend_from_slice(bytes);
        data.push(0);
    }
    (files.len(), sha256_hex(&data))
}

fn collect_rs(dir: &PathBuf, rel_prefix: &str, recursive: bool, out: &mut Vec<(String, Vec<u8>)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let rel = format!("{rel_prefix}/{name}");
        if path.is_dir() {
            if recursive {
                collect_rs(&path, &rel, recursive, out);
            }
        } else if rel.ends_with(".rs") {
            out.push((rel, fs::read(&path).unwrap()));
        }
    }
}

#[test]
fn source_hash_bound_to_manifest() {
    let manifest = load("tcb-manifest.development.json");
    let entry = manifest
        .get("tcb_entries")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .find(|e| e.get("entry_id").and_then(Value::as_str) == Some("TCB-TIR-OPT"))
        .unwrap();
    let recorded = entry
        .get("content_hash")
        .unwrap()
        .get("digest")
        .and_then(Value::as_str)
        .unwrap();

    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let (count, digest) = source_digest(&repo_root, "compiler/crates/tir-opt", false);
    assert_eq!(count, 8);
    assert_eq!(recorded, digest);
}

#[test]
fn llvm_tcb_entries_bind_real_version_and_source_hash() {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let (count, digest) = source_digest(&repo_root, "compiler/crates/llvm", true);
    assert!(
        count >= 11,
        "expected the themis-llvm source files, got {count}"
    );

    for profile in ["development", "staging", "production"] {
        let manifest = load(&format!("tcb-manifest.{profile}.json"));
        let entries = manifest
            .get("tcb_entries")
            .and_then(Value::as_array)
            .unwrap();
        for entry_id in ["TCB-LLVM-LOWER", "TCB-LLVM-PASSES"] {
            let entry = entries
                .iter()
                .find(|e| e.get("entry_id").and_then(Value::as_str) == Some(entry_id))
                .unwrap();
            let text = String::from_utf8(canonical_json(entry).unwrap()).unwrap();
            assert!(
                !text.contains("unimplemented"),
                "{profile} {entry_id} still records version unimplemented"
            );
            assert!(
                !text.contains("\"pending\""),
                "{profile} {entry_id} still records a pending placeholder"
            );
            assert_eq!(
                entry.get("version").and_then(Value::as_str),
                Some("0.0.1"),
                "{profile} {entry_id} version"
            );
            assert_eq!(
                entry.get("coverage").and_then(Value::as_str),
                Some("uncovered"),
                "{profile} {entry_id} coverage"
            );
            let content_hash = entry
                .get("content_hash")
                .and_then(Value::as_object)
                .unwrap_or_else(|| panic!("{profile} {entry_id} content_hash must be an object"));
            assert_eq!(
                content_hash
                    .get("canonicalization_version")
                    .and_then(Value::as_str),
                Some("source-files-sorted")
            );
            assert_eq!(
                content_hash.get("hash_algorithm").and_then(Value::as_str),
                Some("sha-256")
            );
            assert_eq!(
                content_hash.get("digest").and_then(Value::as_str),
                Some(digest.as_str()),
                "{profile} {entry_id} content_hash must equal the themis-llvm 0.0.1 source digest"
            );
            let acceptance = entry.get("acceptance").unwrap();
            if profile == "development" {
                assert_eq!(
                    acceptance.get("state").and_then(Value::as_str),
                    Some("development_only")
                );
                assert_nonempty_str(acceptance, "justification");
            } else {
                assert_eq!(
                    acceptance.get("state").and_then(Value::as_str),
                    Some("explicitly_accepted")
                );
                assert_nonempty_str(acceptance, "justification");
                assert_eq!(
                    acceptance
                        .get("independent_approval")
                        .and_then(Value::as_bool),
                    Some(true)
                );
                assert_nonempty_str(acceptance, "approver_role");
                assert_nonempty_str(acceptance, "approval_record_ref");
            }
        }
    }
}

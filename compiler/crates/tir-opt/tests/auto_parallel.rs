// SPDX-License-Identifier: Apache-2.0

//! Tests for the opt-in automatic-parallelization Stage A analyzer.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use themis_tir::{canonical_json, parse_json_strict, Value};
use themis_tir_opt::parallel::{
    analyze_bytes, analyze_document, AnalysisOptions, REPORT_SCHEMA_VERSION,
};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/auto-parallel/fixtures")
}

fn fixture_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(fixtures_dir())
        .unwrap()
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_dir() && path.join("input.tir.json").exists())
        .collect();
    dirs.sort();
    dirs
}

fn load_fixture(name: &str) -> (Vec<u8>, Value) {
    let dir = fixtures_dir().join(name);
    let input = fs::read(dir.join("input.tir.json")).unwrap();
    let expected = parse_json_strict(&fs::read(dir.join("expected.json")).unwrap()).unwrap();
    (input, expected)
}

fn reports_equal(left: &Value, right: &Value) {
    assert_eq!(
        canonical_json(left).unwrap(),
        canonical_json(right).unwrap(),
        "reports differ"
    );
}

#[test]
fn fixtures_match_expected_reports() {
    let dirs = fixture_dirs();
    assert_eq!(dirs.len(), 11, "fixture count");
    for dir in dirs {
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        let input = fs::read(dir.join("input.tir.json")).unwrap();
        let expected = parse_json_strict(&fs::read(dir.join("expected.json")).unwrap()).unwrap();
        let report = analyze_bytes(&input, &AnalysisOptions::default())
            .unwrap_or_else(|error| panic!("{}: {}", name, error));
        assert_eq!(
            report.get("schema_version").and_then(Value::as_str),
            Some(REPORT_SCHEMA_VERSION)
        );
        reports_equal(&report, &expected);
        // No host path may leak into a report.
        let serialized = String::from_utf8(canonical_json(&report).unwrap()).unwrap();
        assert!(
            !serialized.contains(env!("CARGO_MANIFEST_DIR")),
            "{} leaked host path",
            name
        );
    }
}

#[test]
fn analysis_is_deterministic_and_document_api_matches_bytes_api() {
    for dir in fixture_dirs() {
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        let input = fs::read(dir.join("input.tir.json")).unwrap();
        let document = parse_json_strict(&input).unwrap();
        let first = analyze_bytes(&input, &AnalysisOptions::default()).unwrap();
        let second = analyze_bytes(&input, &AnalysisOptions::default()).unwrap();
        let via_document = analyze_document(&document, &AnalysisOptions::default()).unwrap();
        reports_equal(&first, &second);
        reports_equal(&first, &via_document);
        let _ = name;
    }
}

#[test]
fn positive_fixtures_report_candidates_and_proof_facts() {
    for name in [
        "pure_lets",
        "pure_call_args",
        "pure_const_arithmetic",
        "pure_float_arithmetic",
    ] {
        let (input, expected) = load_fixture(name);
        let report = analyze_bytes(&input, &AnalysisOptions::default()).unwrap();
        assert_eq!(report, expected);
        let candidates = report.get("candidates").and_then(Value::as_array).unwrap();
        assert_eq!(candidates.len(), 1, "{}", name);
        let candidate = &candidates[0];
        let proof = candidate.get("proof").unwrap();
        assert_eq!(proof.get("effects").and_then(Value::as_str), Some("none"));
        assert_eq!(proof.get("pure").and_then(Value::as_bool), Some(true));
        assert_eq!(proof.get("total").and_then(Value::as_bool), Some(true));
        assert_eq!(
            proof.get("non_trapping").and_then(Value::as_bool),
            Some(true)
        );
        assert_eq!(
            report
                .get("analysis")
                .and_then(|analysis| analysis.get("auto_spawn"))
                .and_then(Value::as_bool),
            Some(false)
        );
        assert_eq!(
            report
                .get("analysis")
                .and_then(|analysis| analysis.get("codegen_enabled"))
                .and_then(Value::as_bool),
            Some(false)
        );
        let facts: Vec<&str> = proof
            .get("facts")
            .and_then(Value::as_array)
            .unwrap()
            .iter()
            .filter_map(|fact| fact.get("code").and_then(Value::as_str))
            .collect();
        assert!(
            facts.contains(&"independence_disjoint_ssa_slices"),
            "{}",
            name
        );
        assert!(facts.contains(&"cost_threshold_met"), "{}", name);
        assert!(facts.contains(&"call_closure_pure_total"), "{}", name);
        if name == "pure_const_arithmetic" {
            assert!(facts.contains(&"checked_arithmetic_proven_safe_by_constants"));
            let checks: Vec<&str> = proof
                .get("runtime_checks_proven_safe")
                .and_then(Value::as_array)
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .collect();
            assert!(checks.contains(&"rc.f0.b0.1"), "checks={:?}", checks);
        }
        if name == "pure_float_arithmetic" {
            assert!(facts.contains(&"f64_arithmetic_total_without_runtime_check"));
        }
        if name == "pure_call_args" {
            assert!(facts.contains(&"call_target_pure_total"));
        }
    }
}

fn reason_codes(entry: &Value) -> Vec<String> {
    entry
        .get("reasons")
        .and_then(Value::as_array)
        .map(|reasons| {
            reasons
                .iter()
                .filter_map(|reason| reason.get("code").and_then(Value::as_str))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn function_by_id<'a>(report: &'a Value, id: &str) -> &'a Value {
    report
        .get("functions")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .find(|function| function.get("function_id").and_then(Value::as_str) == Some(id))
        .unwrap_or_else(|| panic!("missing function {}", id))
}

fn dnp_region<'a>(report: &'a Value, region_id: &str) -> &'a Value {
    report
        .get("do_not_parallelize")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .find(|entry| {
            entry.get("scope").and_then(Value::as_str) == Some("region")
                && entry.get("region_id").and_then(Value::as_str) == Some(region_id)
        })
        .unwrap_or_else(|| panic!("missing rejected region {}", region_id))
}

#[test]
fn checked_arithmetic_and_effect_traps_are_rejected_with_reasons() {
    let (input, _) = load_fixture("checked_arithmetic_trap");
    let report = analyze_bytes(&input, &AnalysisOptions::default()).unwrap();
    assert_eq!(
        report
            .get("candidates")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(0)
    );
    let inc = function_by_id(&report, "f0");
    assert_eq!(inc.get("pure_total").and_then(Value::as_bool), Some(false));
    assert!(reason_codes(inc).contains(&"checked_arithmetic_potential_trap".to_string()));
    let overflow_check = inc
        .get("checks")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .find(|check| check.get("check_id").and_then(Value::as_str) == Some("rc.f0.b0.1"))
        .unwrap();
    assert_eq!(
        overflow_check.get("status").and_then(Value::as_str),
        Some("unproven")
    );
    let region = dnp_region(&report, "region.f1.b0.lets.0");
    assert!(reason_codes(region).contains(&"checked_arithmetic_potential_trap".to_string()));
    let caller = function_by_id(&report, "f1");
    assert!(reason_codes(caller).contains(&"call_to_non_pure_total_callee".to_string()));

    let (input, _) = load_fixture("effects_memory_mutate");
    let report = analyze_bytes(&input, &AnalysisOptions::default()).unwrap();
    assert_eq!(
        report
            .get("candidates")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(0)
    );
    let side = function_by_id(&report, "f0");
    assert!(reason_codes(side).contains(&"declared_effects".to_string()));
    let caller = function_by_id(&report, "f1");
    assert!(reason_codes(caller).contains(&"effectful_callee".to_string()));
    let region = dnp_region(&report, "region.f1.b0.lets.0");
    assert!(reason_codes(region).contains(&"effectful_callee".to_string()));
    assert!(reason_codes(region).contains(&"declared_effects".to_string()));
}

#[test]
fn loops_recursion_and_structured_tasks_are_rejected_with_reasons() {
    let (input, _) = load_fixture("loop_not_bounded");
    let report = analyze_bytes(&input, &AnalysisOptions::default()).unwrap();
    let sum_to = function_by_id(&report, "f0");
    assert_eq!(
        sum_to.get("pure_total").and_then(Value::as_bool),
        Some(false)
    );
    assert!(reason_codes(sum_to).contains(&"loop_or_back_edge".to_string()));

    let (input, _) = load_fixture("recursion_factorial");
    let report = analyze_bytes(&input, &AnalysisOptions::default()).unwrap();
    let fact = function_by_id(&report, "f0");
    assert_eq!(fact.get("recursive").and_then(Value::as_bool), Some(true));
    assert!(reason_codes(fact).contains(&"recursion".to_string()));
    let caller = function_by_id(&report, "f1");
    assert_eq!(
        caller.get("call_graph_acyclic").and_then(Value::as_bool),
        Some(false)
    );
    assert!(reason_codes(caller).contains(&"call_to_non_pure_total_callee".to_string()));
    let region = dnp_region(&report, "region.f1.b0.lets.0");
    assert!(reason_codes(region).contains(&"recursion".to_string()));

    let (input, _) = load_fixture("structured_tasks");
    let report = analyze_bytes(&input, &AnalysisOptions::default()).unwrap();
    let run_scope = function_by_id(&report, "f0");
    let codes = reason_codes(run_scope);
    assert!(codes.contains(&"structured_task_or_scope".to_string()));
    assert!(codes.contains(&"declared_effects".to_string()));
    assert_eq!(
        report
            .get("candidates")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(0)
    );
}

#[test]
fn independence_and_threshold_rejections_are_explicit() {
    let (input, _) = load_fixture("dependent_let_pair");
    let report = analyze_bytes(&input, &AnalysisOptions::default()).unwrap();
    let region = dnp_region(&report, "region.f1.b0.lets.0");
    assert!(reason_codes(region).contains(&"dependent_let_rhs".to_string()));
    assert_eq!(
        report
            .get("summary")
            .and_then(|summary| summary.get("candidate_regions"))
            .and_then(Value::as_i64),
        Some(0)
    );

    let (input, expected) = load_fixture("below_threshold");
    let report = analyze_bytes(&input, &AnalysisOptions::default()).unwrap();
    assert_eq!(report, expected);
    let region = dnp_region(&report, "region.f0.b0.lets.0");
    assert!(reason_codes(region).contains(&"below_cost_threshold".to_string()));
}

#[test]
fn threshold_override_disables_and_enables() {
    let (input, _) = load_fixture("pure_lets");
    let disabled = analyze_bytes(&input, &AnalysisOptions { min_cost: 100 }).unwrap();
    assert_eq!(
        disabled
            .get("summary")
            .and_then(|summary| summary.get("candidate_regions"))
            .and_then(Value::as_i64),
        Some(0)
    );
    assert!(reason_codes(dnp_region(&disabled, "region.f2.b0.lets.0"))
        .contains(&"below_cost_threshold".to_string()));

    let (input, _) = load_fixture("below_threshold");
    let enabled = analyze_bytes(&input, &AnalysisOptions { min_cost: 1 }).unwrap();
    assert_eq!(
        enabled
            .get("summary")
            .and_then(|summary| summary.get("candidate_regions"))
            .and_then(Value::as_i64),
        Some(1)
    );
    let candidate = &enabled.get("candidates").and_then(Value::as_array).unwrap()[0];
    assert_eq!(
        candidate.get("region_id").and_then(Value::as_str),
        Some("region.f0.b0.lets.0")
    );
    assert_eq!(
        candidate
            .get("cost")
            .and_then(|cost| cost.get("units"))
            .and_then(Value::as_i64),
        Some(6)
    );
    assert_eq!(
        candidate
            .get("cost")
            .and_then(|cost| cost.get("threshold"))
            .and_then(Value::as_i64),
        Some(1)
    );
}

#[test]
fn invalid_inputs_fail_closed() {
    let options = AnalysisOptions::default();
    let malformed = analyze_bytes(b"{not json", &options).unwrap_err();
    assert!(malformed.contains("invalid TIR JSON"), "{}", malformed);
    let invalid = analyze_bytes(b"{\"bad\":1}", &options).unwrap_err();
    assert!(invalid.contains("invalid TIR document"), "{}", invalid);
    let (valid, _) = load_fixture("pure_lets");
    let document = parse_json_strict(&valid).unwrap();
    let zero = analyze_document(&document, &AnalysisOptions { min_cost: 0 }).unwrap_err();
    assert!(zero.contains("min-cost"), "{}", zero);
}

#[test]
fn cli_version_and_out_are_canonical() {
    let binary = env!("CARGO_BIN_EXE_themis-parallel-analyze");
    let version = Command::new(binary).arg("--version").output().unwrap();
    assert!(version.status.success());
    assert_eq!(
        String::from_utf8_lossy(&version.stdout),
        "themis-parallel-analyze 0.1.0\n"
    );
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let out = dir.join("auto-parallel-cli-report.json");
    let fixture = fixtures_dir().join("pure_lets").join("input.tir.json");
    let expected = parse_json_strict(
        &fs::read(fixtures_dir().join("pure_lets").join("expected.json")).unwrap(),
    )
    .unwrap();
    let output = Command::new(binary)
        .arg(&fixture)
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let stdout = output.stdout;
    assert!(stdout.ends_with(b"\n"));
    let stripped = &stdout[..stdout.len() - 1];
    let parsed = parse_json_strict(stripped).unwrap();
    assert_eq!(parsed, expected);
    assert_eq!(canonical_json(&parsed).unwrap(), stripped);
    assert_eq!(fs::read(&out).unwrap(), stripped);
    let _ = fs::remove_file(&out);
}

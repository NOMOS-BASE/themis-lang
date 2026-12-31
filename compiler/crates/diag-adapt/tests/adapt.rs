// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use themis_diag::Span;
use themis_diag_adapt::{
    runtime_check_record_json, sarif_result, to_lsp, to_sarif, unproject_lsp, unproject_sarif,
    validate_diagnostic, validate_runtime_check_record, CheckInput, Diagnostic, EvidenceRef,
    ProgramPoint, Registry, Related, Remediation, RemediationSpan, RuntimeCheckRecord,
};
use themis_tir::{parse_json_strict, Value};

fn spec_path(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../spec/diagnostics")
        .join(rel)
}

fn load_registry() -> Registry {
    Registry::from_file(&spec_path("registry.json")).unwrap()
}

fn read_fixture(rel: &str) -> Value {
    let bytes = std::fs::read(spec_path(rel)).unwrap();
    parse_json_strict(&bytes).unwrap()
}

fn fixture_diag_value() -> Value {
    read_fixture("fixtures/diagnostic-1.2.json")
}

fn fixture_diag() -> Diagnostic {
    Diagnostic::from_json(&fixture_diag_value()).unwrap()
}

fn fixture_record_value() -> Value {
    read_fixture("fixtures/runtime-check-record.json")
}

fn sample_span(line: u64) -> Span {
    Span {
        file: "main.themis".to_string(),
        start_byte: 10,
        end_byte: 20,
        start_line: line,
        start_col: 5,
        end_line: line,
        end_col: 15,
    }
}

fn rem(grade: &str, replacement: &str, start_byte: u64, end_byte: u64) -> Remediation {
    Remediation {
        span: RemediationSpan {
            file: None,
            start_byte,
            end_byte,
        },
        replacement: replacement.to_string(),
        applicability: grade.to_string(),
    }
}

fn make_diag(
    code: &str,
    severity: &str,
    category: &str,
    remediation: Option<Remediation>,
    related: Vec<Related>,
    subject: Option<String>,
) -> Diagnostic {
    let span = sample_span(2);
    let expected = vec!["seq".to_string()];
    let actual = "acquire".to_string();
    let rendered = themis_diag::rendered_text(code, &span, &expected, &actual);
    Diagnostic {
        schema_version: "1.2".to_string(),
        code: code.to_string(),
        severity: severity.to_string(),
        category: category.to_string(),
        span,
        subject,
        expected,
        actual,
        constraints: vec!["two-tier atomics".to_string()],
        related,
        remediation,
        rendered,
    }
}

fn nested_diag() -> Diagnostic {
    make_diag(
        "SYN-UNTERMINATED-BLOCK",
        "error",
        "syntax",
        None,
        Vec::new(),
        None,
    )
}

fn matrix_diags() -> Vec<Diagnostic> {
    let categories = [
        ("SYN-ATOMIC-TIER-INVALID", "syntax"),
        ("TYP-MISMATCH", "type"),
        ("COH-OVERLAP", "coherence"),
        ("BUDGET-CYCLE", "budget"),
        ("MONO-CYCLE", "monomorphization"),
        ("TIR-22", "tir"),
    ];
    let severities = ["error", "warning", "info", "hint"];
    let remediations: Vec<Option<Remediation>> = vec![
        None,
        Some(rem("MachineApplicable", "relaxed", 10, 20)),
        Some(rem("MaybeIncorrect", "relaxed", 10, 20)),
        Some(rem("HasPlaceholders", "<tier>", 10, 20)),
        Some(rem("Unspecified", "", 10, 10)),
    ];
    let related_variants: Vec<Vec<Related>> = vec![
        Vec::new(),
        vec![Related::Span(sample_span(3))],
        vec![
            Related::Span(sample_span(3)),
            Related::Diagnostic(Box::new(nested_diag())),
        ],
    ];
    let mut out = Vec::new();
    for (code, category) in categories {
        for severity in severities {
            for remediation in &remediations {
                for related in &related_variants {
                    for subject in [None, Some("sym.hello.main".to_string())] {
                        out.push(make_diag(
                            code,
                            severity,
                            category,
                            remediation.clone(),
                            related.clone(),
                            subject,
                        ));
                    }
                }
            }
        }
    }
    out
}

fn object_map(value: &Value) -> BTreeMap<String, Value> {
    value.as_object().unwrap().clone()
}

fn with_key(value: &Value, key: &str, new_value: Value) -> Value {
    let mut map = object_map(value);
    map.insert(key.to_string(), new_value);
    Value::Object(map)
}

fn without_key(value: &Value, key: &str) -> Value {
    let mut map = object_map(value);
    map.remove(key);
    Value::Object(map)
}

fn lsp_fixture() -> Value {
    to_lsp(&fixture_diag())
}

fn sarif_fixture_result() -> Value {
    let registry = load_registry();
    let log = to_sarif(&[fixture_diag()], &registry);
    let runs = log.get("runs").unwrap().as_array().unwrap();
    runs[0].get("results").unwrap().as_array().unwrap()[0].clone()
}

fn tamper_sarif_result(key: &str, new_value: Value) -> Value {
    with_key(&sarif_fixture_result(), key, new_value)
}

// ---- LSP / SARIF lossless round-trips ----

#[test]
fn lsp_round_trip_matrix() {
    let registry = load_registry();
    let diags = matrix_diags();
    assert_eq!(diags.len(), 720);
    for diag in diags {
        assert!(
            registry.entry(&diag.code).is_some(),
            "code {} missing from registry",
            diag.code
        );
        let lsp = to_lsp(&diag);
        let back = unproject_lsp(&lsp).unwrap();
        assert_eq!(back, diag);
        assert_eq!(to_lsp(&back), lsp);
    }
}

#[test]
fn sarif_round_trip_matrix() {
    let registry = load_registry();
    for diag in matrix_diags() {
        let log = to_sarif(std::slice::from_ref(&diag), &registry);
        let runs = log.get("runs").unwrap().as_array().unwrap();
        let result = &runs[0].get("results").unwrap().as_array().unwrap()[0];
        let back = unproject_sarif(result).unwrap();
        assert_eq!(back, diag);
        let projected = sarif_result(&diag);
        for key in [
            "ruleId",
            "level",
            "message",
            "locations",
            "relatedLocations",
            "fixes",
            "properties",
        ] {
            assert_eq!(
                result.get(key),
                projected.get(key),
                "projection mismatch on key {} for {}",
                key,
                diag.code
            );
        }
        let log_again = to_sarif(std::slice::from_ref(&back), &registry);
        assert_eq!(log_again, log);
    }
}

#[test]
fn related_information_uses_related_code() {
    let diag = make_diag(
        "TYP-MISMATCH",
        "error",
        "type",
        None,
        vec![
            Related::Span(sample_span(3)),
            Related::Diagnostic(Box::new(nested_diag())),
        ],
        None,
    );
    let lsp = to_lsp(&diag);
    let related = lsp
        .get("relatedInformation")
        .unwrap()
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(related.len(), 2);
    assert_eq!(
        related[0].get("message").unwrap().as_str(),
        Some("related: TYP-MISMATCH")
    );
    assert_eq!(
        related[1].get("message").unwrap().as_str(),
        Some("related: SYN-UNTERMINATED-BLOCK")
    );
    let result = sarif_result(&diag);
    let locations = result
        .get("relatedLocations")
        .unwrap()
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(locations[0].get("id").unwrap().as_i64(), Some(1));
    assert_eq!(
        locations[0]
            .get("message")
            .unwrap()
            .get("text")
            .unwrap()
            .as_str(),
        Some("related: TYP-MISMATCH")
    );
    assert_eq!(locations[1].get("id").unwrap().as_i64(), Some(2));
    assert_eq!(
        locations[1]
            .get("message")
            .unwrap()
            .get("text")
            .unwrap()
            .as_str(),
        Some("related: SYN-UNTERMINATED-BLOCK")
    );
}

// ---- Fixture projection ----

#[test]
fn fixture_lsp_projection_matches_spec() {
    let lsp = lsp_fixture();
    let expected: Value = parse_json_strict(
        br#"{
          "code": "SYN-ATOMIC-TIER-INVALID",
          "message": "line 7:13: SYN-ATOMIC-TIER-INVALID: expected seq or relaxed, found acquire",
          "range": {"start": {"line": 6, "character": 12}, "end": {"line": 6, "character": 19}},
          "severity": 1,
          "source": "themis-lang"
        }"#,
    )
    .unwrap();
    let projected = without_key(&lsp, "data");
    assert_eq!(projected, expected);
    assert_eq!(lsp.get("data").unwrap(), &fixture_diag_value());
    assert!(lsp.get("codeDescription").is_none());
}

#[test]
fn fixture_sarif_projection_matches_spec() {
    let registry = load_registry();
    let log = to_sarif(&[fixture_diag()], &registry);
    assert_eq!(
        log.get("$schema").unwrap().as_str(),
        Some("https://docs.oasis-open.org/sarif/sarif/v2.1.0/cs01/schemas/sarif-schema-2.1.0.json")
    );
    assert_eq!(log.get("version").unwrap().as_str(), Some("2.1.0"));
    let runs = log.get("runs").unwrap().as_array().unwrap();
    assert_eq!(runs.len(), 1);
    let driver = runs[0].get("tool").unwrap().get("driver").unwrap();
    assert_eq!(driver.get("name").unwrap().as_str(), Some("themis-lang"));
    let rules = driver.get("rules").unwrap().as_array().unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!(
        rules[0].get("id").unwrap().as_str(),
        Some("SYN-ATOMIC-TIER-INVALID")
    );
    assert_eq!(
        rules[0]
            .get("shortDescription")
            .unwrap()
            .get("text")
            .unwrap()
            .as_str(),
        Some("Atomic ordering is not seq or relaxed")
    );
    let result = &runs[0].get("results").unwrap().as_array().unwrap()[0];
    let expected: Value = parse_json_strict(
        br#"{
          "ruleId": "SYN-ATOMIC-TIER-INVALID",
          "level": "error",
          "message": {"text": "line 7:13: SYN-ATOMIC-TIER-INVALID: expected seq or relaxed, found acquire"},
          "locations": [
            {
              "physicalLocation": {
                "artifactLocation": {"uri": "main.themis"},
                "region": {"startLine": 7, "startColumn": 13, "endLine": 7, "endColumn": 20}
              }
            }
          ],
          "fixes": [
            {
              "artifactChanges": [
                {
                  "artifactLocation": {"uri": "main.themis"},
                  "replacements": [
                    {"deletedRegion": {"charOffset": 142, "charLength": 7}, "insertedContent": {"text": "relaxed"}}
                  ]
                }
              ],
              "properties": {"applicability": "MaybeIncorrect"}
            }
          ]
        }"#,
    )
    .unwrap();
    let projected = without_key(result, "properties");
    assert_eq!(projected, expected);
    assert_eq!(result.get("properties").unwrap(), &fixture_diag_value());
}

#[test]
fn sarif_level_map() {
    let expected = [
        ("error", "error"),
        ("warning", "warning"),
        ("info", "note"),
        ("hint", "note"),
    ];
    for (severity, level) in expected {
        let diag = make_diag(
            "SYN-ATOMIC-TIER-INVALID",
            severity,
            "syntax",
            None,
            Vec::new(),
            None,
        );
        assert_eq!(
            sarif_result(&diag).get("level").unwrap().as_str(),
            Some(level),
            "severity {}",
            severity
        );
    }
}

#[test]
fn sarif_fix_with_reversed_remediation_span_does_not_panic() {
    let registry = load_registry();
    let diag = make_diag(
        "SYN-ATOMIC-TIER-INVALID",
        "error",
        "syntax",
        Some(rem("MachineApplicable", "relaxed", 20, 10)),
        Vec::new(),
        None,
    );
    let result = sarif_result(&diag);
    let fixes = result.get("fixes").unwrap().as_array().unwrap();
    let changes = fixes[0].get("artifactChanges").unwrap().as_array().unwrap();
    let replacements = changes[0].get("replacements").unwrap().as_array().unwrap();
    let deleted = replacements[0].get("deletedRegion").unwrap();
    assert_eq!(deleted.get("charOffset").unwrap().as_i64(), Some(20));
    assert_eq!(deleted.get("charLength").unwrap().as_i64(), Some(0));
    let log = to_sarif(std::slice::from_ref(&diag), &registry);
    let runs = log.get("runs").unwrap().as_array().unwrap();
    let projected = &runs[0].get("results").unwrap().as_array().unwrap()[0];
    assert_eq!(unproject_sarif(projected).unwrap(), diag);
}

#[test]
fn sarif_rules_dedup_and_sorted() {
    let registry = load_registry();
    let diags = vec![
        make_diag("TYP-MISMATCH", "error", "type", None, Vec::new(), None),
        make_diag(
            "SYN-ATOMIC-TIER-INVALID",
            "error",
            "syntax",
            None,
            Vec::new(),
            None,
        ),
        make_diag("TYP-MISMATCH", "error", "type", None, Vec::new(), None),
    ];
    let log = to_sarif(&diags, &registry);
    let runs = log.get("runs").unwrap().as_array().unwrap();
    let rules = runs[0]
        .get("tool")
        .unwrap()
        .get("driver")
        .unwrap()
        .get("rules")
        .unwrap()
        .as_array()
        .unwrap();
    let ids: Vec<&str> = rules
        .iter()
        .map(|rule| rule.get("id").unwrap().as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["SYN-ATOMIC-TIER-INVALID", "TYP-MISMATCH"]);
    for rule in rules {
        let id = rule.get("id").unwrap().as_str().unwrap();
        assert_eq!(
            rule.get("shortDescription")
                .unwrap()
                .get("text")
                .unwrap()
                .as_str(),
            Some(registry.title(id))
        );
    }
    let results = runs[0].get("results").unwrap().as_array().unwrap();
    let result_ids: Vec<&str> = results
        .iter()
        .map(|result| result.get("ruleId").unwrap().as_str().unwrap())
        .collect();
    assert_eq!(
        result_ids,
        vec!["TYP-MISMATCH", "SYN-ATOMIC-TIER-INVALID", "TYP-MISMATCH"]
    );
}

// ---- LSP unproject rejections ----

#[test]
fn unproject_lsp_rejects_missing_data() {
    let lsp = without_key(&lsp_fixture(), "data");
    assert!(unproject_lsp(&lsp).is_err());
}

#[test]
fn unproject_lsp_rejects_tampered_range() {
    let mut lsp = lsp_fixture();
    let mut range = object_map(lsp.get("range").unwrap());
    let mut start = object_map(range.get("start").unwrap());
    start.insert("line".to_string(), Value::Int(0));
    range.insert("start".to_string(), Value::Object(start));
    lsp = with_key(&lsp, "range", Value::Object(range));
    assert!(unproject_lsp(&lsp).is_err());
}

#[test]
fn unproject_lsp_rejects_tampered_severity() {
    let lsp = with_key(&lsp_fixture(), "severity", Value::Int(2));
    assert!(unproject_lsp(&lsp).is_err());
}

#[test]
fn unproject_lsp_rejects_tampered_code() {
    let lsp = with_key(
        &lsp_fixture(),
        "code",
        Value::String("SYN-NOPE".to_string()),
    );
    assert!(unproject_lsp(&lsp).is_err());
}

#[test]
fn unproject_lsp_rejects_tampered_message() {
    let lsp = with_key(
        &lsp_fixture(),
        "message",
        Value::String("tampered".to_string()),
    );
    assert!(unproject_lsp(&lsp).is_err());
}

#[test]
fn unproject_lsp_rejects_tampered_source() {
    let lsp = with_key(&lsp_fixture(), "source", Value::String("other".to_string()));
    assert!(unproject_lsp(&lsp).is_err());
}

// ---- SARIF unproject rejections ----

#[test]
fn unproject_sarif_rejects_missing_properties() {
    let result = without_key(&sarif_fixture_result(), "properties");
    assert!(unproject_sarif(&result).is_err());
}

#[test]
fn unproject_sarif_rejects_tampered_rule_id() {
    let result = tamper_sarif_result("ruleId", Value::String("TYP-MISMATCH".to_string()));
    assert!(unproject_sarif(&result).is_err());
}

#[test]
fn unproject_sarif_rejects_tampered_level() {
    let result = tamper_sarif_result("level", Value::String("note".to_string()));
    assert!(unproject_sarif(&result).is_err());
}

#[test]
fn unproject_sarif_rejects_tampered_region() {
    let result = sarif_fixture_result();
    let mut locations = result.get("locations").unwrap().as_array().unwrap().clone();
    let mut location = object_map(&locations[0]);
    let mut physical = object_map(location.get("physicalLocation").unwrap());
    let mut region = object_map(physical.get("region").unwrap());
    region.insert("startLine".to_string(), Value::Int(99));
    physical.insert("region".to_string(), Value::Object(region));
    location.insert("physicalLocation".to_string(), Value::Object(physical));
    locations[0] = Value::Object(location);
    let tampered = tamper_sarif_result("locations", Value::Array(locations));
    assert!(unproject_sarif(&tampered).is_err());
}

#[test]
fn unproject_sarif_rejects_tampered_message() {
    let mut message = BTreeMap::new();
    message.insert("text".to_string(), Value::String("tampered".to_string()));
    let result = tamper_sarif_result("message", Value::Object(message));
    assert!(unproject_sarif(&result).is_err());
}

#[test]
fn unproject_sarif_rejects_tampered_fixes() {
    let result = sarif_fixture_result();
    let mut fixes = result.get("fixes").unwrap().as_array().unwrap().clone();
    let mut fix = object_map(&fixes[0]);
    let mut changes = fix
        .get("artifactChanges")
        .unwrap()
        .as_array()
        .unwrap()
        .clone();
    let mut change = object_map(&changes[0]);
    let mut replacements = change
        .get("replacements")
        .unwrap()
        .as_array()
        .unwrap()
        .clone();
    let mut replacement = object_map(&replacements[0]);
    let mut inserted = object_map(replacement.get("insertedContent").unwrap());
    inserted.insert("text".to_string(), Value::String("acquire".to_string()));
    replacement.insert("insertedContent".to_string(), Value::Object(inserted));
    replacements[0] = Value::Object(replacement);
    change.insert("replacements".to_string(), Value::Array(replacements));
    changes[0] = Value::Object(change);
    fix.insert("artifactChanges".to_string(), Value::Array(changes));
    fixes[0] = Value::Object(fix);
    let tampered = tamper_sarif_result("fixes", Value::Array(fixes));
    assert!(unproject_sarif(&tampered).is_err());
}

// ---- validate_diagnostic ----

fn validate_fixture_mutation(mutator: impl FnOnce(Value) -> Value) -> Vec<String> {
    let registry = load_registry();
    let value = mutator(fixture_diag_value());
    validate_diagnostic(&value, &registry)
}

#[test]
fn validate_fixture_has_no_errors() {
    let registry = load_registry();
    assert_eq!(
        validate_diagnostic(&fixture_diag_value(), &registry),
        Vec::<String>::new()
    );
}

#[test]
fn validate_rejects_unknown_code() {
    let errors =
        validate_fixture_mutation(|v| with_key(&v, "code", Value::String("SYN-NOPE".to_string())));
    assert!(
        errors.iter().any(|e| e.contains("SYN-NOPE")),
        "{:?}",
        errors
    );
}

#[test]
fn validate_rejects_bad_severity() {
    let errors =
        validate_fixture_mutation(|v| with_key(&v, "severity", Value::String("fatal".to_string())));
    assert!(
        errors.iter().any(|e| e.contains("severity")),
        "{:?}",
        errors
    );
}

#[test]
fn validate_rejects_bad_category() {
    let errors = validate_fixture_mutation(|v| {
        with_key(&v, "category", Value::String("nonsense".to_string()))
    });
    assert!(
        errors.iter().any(|e| e.contains("category")),
        "{:?}",
        errors
    );
}

#[test]
fn validate_rejects_category_registry_mismatch() {
    let errors =
        validate_fixture_mutation(|v| with_key(&v, "category", Value::String("type".to_string())));
    assert!(
        errors.iter().any(|e| e.contains("registry category")),
        "{:?}",
        errors
    );
}

#[test]
fn validate_rejects_rendered_mismatch() {
    let errors =
        validate_fixture_mutation(|v| with_key(&v, "rendered", Value::String("wrong".to_string())));
    assert!(
        errors.iter().any(|e| e.contains("rendered")),
        "{:?}",
        errors
    );
}

#[test]
fn validate_rejects_bad_schema_version() {
    let errors = validate_fixture_mutation(|v| {
        with_key(&v, "schema_version", Value::String("1.0".to_string()))
    });
    assert!(
        errors.iter().any(|e| e.contains("schema_version")),
        "{:?}",
        errors
    );
}

#[test]
fn validate_rejects_missing_subject_key() {
    let errors = validate_fixture_mutation(|v| without_key(&v, "subject"));
    assert!(errors.iter().any(|e| e.contains("subject")), "{:?}", errors);
}

#[test]
fn validate_rejects_extra_key() {
    let errors = validate_fixture_mutation(|v| with_key(&v, "extra", Value::Null));
    assert!(errors.iter().any(|e| e.contains("extra")), "{:?}", errors);
}

#[test]
fn validate_rejects_bad_remediation_applicability() {
    let errors = validate_fixture_mutation(|v| {
        let mut map = object_map(&v);
        let mut remediation = object_map(map.get("remediation").unwrap());
        remediation.insert(
            "applicability".to_string(),
            Value::String("Bogus".to_string()),
        );
        map.insert("remediation".to_string(), Value::Object(remediation));
        Value::Object(map)
    });
    assert!(
        errors.iter().any(|e| e.contains("applicability")),
        "{:?}",
        errors
    );
}

#[test]
fn validate_rejects_unspecified_with_nonempty_replacement() {
    let errors = validate_fixture_mutation(|v| {
        let mut map = object_map(&v);
        let mut remediation = object_map(map.get("remediation").unwrap());
        remediation.insert("replacement".to_string(), Value::String("x".to_string()));
        remediation.insert(
            "applicability".to_string(),
            Value::String("Unspecified".to_string()),
        );
        let mut span = object_map(remediation.get("span").unwrap());
        span.insert("start_byte".to_string(), Value::Int(142));
        span.insert("end_byte".to_string(), Value::Int(142));
        remediation.insert("span".to_string(), Value::Object(span));
        map.insert("remediation".to_string(), Value::Object(remediation));
        Value::Object(map)
    });
    assert!(
        errors.iter().any(|e| e.contains("Unspecified")),
        "{:?}",
        errors
    );
}

#[test]
fn validate_rejects_missing_span_field() {
    let errors = validate_fixture_mutation(|v| {
        let mut map = object_map(&v);
        let span = without_key(map.get("span").unwrap(), "start_line");
        map.insert("span".to_string(), span);
        Value::Object(map)
    });
    assert!(
        errors.iter().any(|e| e.contains("start_line")),
        "{:?}",
        errors
    );
}

#[test]
fn validate_rejects_invalid_related_diagnostic_with_prefix() {
    let errors = validate_fixture_mutation(|v| {
        let mut map = object_map(&v);
        let mut bad = fixture_diag_value();
        bad = with_key(&bad, "code", Value::String("SYN-NOPE".to_string()));
        map.insert("related".to_string(), Value::Array(vec![bad]));
        Value::Object(map)
    });
    assert!(
        errors
            .iter()
            .any(|e| e.starts_with("related[0]: ") && e.contains("SYN-NOPE")),
        "{:?}",
        errors
    );
}

#[test]
fn from_themis_diag_diagnostic_validates() {
    let registry = load_registry();
    let span = Span {
        file: "TIR-01.json".to_string(),
        start_byte: 0,
        end_byte: 10,
        start_line: 1,
        start_col: 1,
        end_line: 1,
        end_col: 11,
    };
    let base = themis_diag::Diagnostic::new(themis_diag::DiagnosticCode::Tir21, span)
        .with_subject("sym.hello.main")
        .with_expected("0.0.5")
        .with_actual("missing")
        .with_constraint("closed-world");
    let adapted = Diagnostic::from(&base);
    let value = adapted.to_value();
    assert_eq!(validate_diagnostic(&value, &registry), Vec::<String>::new());
    assert_eq!(Diagnostic::from_json(&value).unwrap(), adapted);
}

// ---- runtime-check record ----

fn validate_record_mutation(mutator: impl FnOnce(Value) -> Value) -> Vec<String> {
    let registry = load_registry();
    let value = mutator(fixture_record_value());
    validate_runtime_check_record(&value, &registry)
}

#[test]
fn runtime_check_fixture_validates() {
    let registry = load_registry();
    assert_eq!(
        validate_runtime_check_record(&fixture_record_value(), &registry),
        Vec::<String>::new()
    );
}

#[test]
fn runtime_check_rejects_missing_required_field() {
    let errors = validate_record_mutation(|v| without_key(&v, "condition"));
    assert!(
        errors.iter().any(|e| e.contains("condition")),
        "{:?}",
        errors
    );
}

#[test]
fn runtime_check_rejects_renamed_required_field() {
    let errors = validate_record_mutation(|v| {
        let mut map = object_map(&v);
        let evidence = map.remove("evidence_ref").unwrap();
        map.insert("evidence".to_string(), evidence);
        Value::Object(map)
    });
    assert!(
        errors.iter().any(|e| e.contains("evidence_ref")),
        "{:?}",
        errors
    );
    assert!(
        errors
            .iter()
            .any(|e| e.contains("unknown key") && e.contains("evidence")),
        "{:?}",
        errors
    );
}

#[test]
fn runtime_check_rejects_both_mandatory_and_policy_selected_true() {
    let errors = validate_record_mutation(|v| {
        let v = with_key(&v, "mandatory", Value::Bool(true));
        with_key(&v, "policy_selected", Value::Bool(true))
    });
    assert!(
        errors.iter().any(|e| e.contains("exactly one")),
        "{:?}",
        errors
    );
}

#[test]
fn runtime_check_rejects_both_false() {
    let errors = validate_record_mutation(|v| with_key(&v, "policy_selected", Value::Bool(false)));
    assert!(
        errors.iter().any(|e| e.contains("exactly one")),
        "{:?}",
        errors
    );
}

#[test]
fn runtime_check_rejects_bad_check_id() {
    for bad in [
        "rc.f0.b0",
        "rc.f0..0",
        "xx.f0.b0.0",
        "rc.f-0.b0.0",
        "rc.f0.b0.x",
    ] {
        let errors =
            validate_record_mutation(|v| with_key(&v, "check_id", Value::String(bad.to_string())));
        assert!(
            errors.iter().any(|e| e.contains("check_id")),
            "{} -> {:?}",
            bad,
            errors
        );
    }
}

#[test]
fn runtime_check_rejects_bad_check_kind() {
    let errors = validate_record_mutation(|v| {
        with_key(&v, "check_kind", Value::String("magic".to_string()))
    });
    assert!(
        errors.iter().any(|e| e.contains("check_kind")),
        "{:?}",
        errors
    );
}

#[test]
fn runtime_check_rejects_bad_embedded_diagnostic_with_prefix() {
    let errors = validate_record_mutation(|v| {
        let mut map = object_map(&v);
        let diagnostic = with_key(
            map.get("diagnostic").unwrap(),
            "code",
            Value::String("SYN-NOPE".to_string()),
        );
        map.insert("diagnostic".to_string(), diagnostic);
        Value::Object(map)
    });
    assert!(
        errors
            .iter()
            .any(|e| e.starts_with("diagnostic: ") && e.contains("SYN-NOPE")),
        "{:?}",
        errors
    );
}

#[test]
fn runtime_check_record_json_round_trip() {
    let registry = load_registry();
    let fixture = fixture_record_value();
    let diagnostic = Diagnostic::from_json(fixture.get("diagnostic").unwrap()).unwrap();
    let record = RuntimeCheckRecord {
        check_id: "rc.f0.b0.0".to_string(),
        check_kind: "bounds".to_string(),
        condition: "index v2 is less than extent v1".to_string(),
        program_point: ProgramPoint {
            function: "f0".to_string(),
            block: "b0".to_string(),
            instruction: Some("v2".to_string()),
        },
        inputs: vec![
            CheckInput {
                value: "v2".to_string(),
                role: "index".to_string(),
            },
            CheckInput {
                value: "v1".to_string(),
                role: "extent".to_string(),
            },
        ],
        failure_behavior: "abort".to_string(),
        mandatory: false,
        policy_selected: true,
        removable_under: None,
        evidence_ref: EvidenceRef {
            artifact: "artifact:hello.bytecode".to_string(),
            section: "function f0 block b0 instruction v2".to_string(),
        },
        diagnostic,
    };
    let value = runtime_check_record_json(&record);
    let map = value.as_object().unwrap();
    assert_eq!(map.len(), 13);
    assert_eq!(
        validate_runtime_check_record(&value, &registry),
        Vec::<String>::new()
    );
    assert_eq!(value, fixture);
}

// ---- CLI ----

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_themis-diag")
}

fn registry_arg() -> String {
    spec_path("registry.json").to_string_lossy().to_string()
}

fn run_cli(args: &[&str]) -> Output {
    Command::new(bin()).args(args).output().unwrap()
}

fn temp_path(label: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "themis-diag-test-{}-{}-{}.json",
        label,
        std::process::id(),
        nanos
    ))
}

fn cleanup(path: &Path) {
    let _ = std::fs::remove_file(path);
}

#[test]
fn cli_project_and_unproject_lsp_round_trip() {
    let fixture = spec_path("fixtures/diagnostic-1.2.json")
        .to_string_lossy()
        .to_string();
    let registry = registry_arg();
    let output = run_cli(&[
        "project",
        "--format",
        "lsp",
        "--registry",
        &registry,
        &fixture,
    ]);
    assert_eq!(output.status.code(), Some(0), "{:?}", output);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(stdout.trim_end().lines().count(), 1);
    let lsp_value = parse_json_strict(stdout.as_bytes()).unwrap();

    let temp = temp_path("lsp");
    std::fs::write(&temp, stdout.as_bytes()).unwrap();
    let unproject = run_cli(&[
        "unproject",
        "--format",
        "lsp",
        temp.to_string_lossy().as_ref(),
    ]);
    cleanup(&temp);
    assert_eq!(unproject.status.code(), Some(0), "{:?}", unproject);
    let document = parse_json_strict(&unproject.stdout).unwrap();
    assert_eq!(
        document.get("schema_version").unwrap().as_str(),
        Some("1.2")
    );
    let diagnostics = document.get("diagnostics").unwrap().as_array().unwrap();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0], fixture_diag_value());
    assert_eq!(unproject_lsp(&lsp_value).unwrap(), fixture_diag());
}

#[test]
fn cli_project_and_unproject_sarif_round_trip() {
    let fixture = spec_path("fixtures/diagnostic-1.2.json")
        .to_string_lossy()
        .to_string();
    let registry = registry_arg();
    let output = run_cli(&[
        "project",
        "--format",
        "sarif",
        "--registry",
        &registry,
        &fixture,
    ]);
    assert_eq!(output.status.code(), Some(0), "{:?}", output);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(stdout.trim_end().lines().count(), 1);
    let sarif_value = parse_json_strict(stdout.as_bytes()).unwrap();

    let temp = temp_path("sarif");
    std::fs::write(&temp, stdout.as_bytes()).unwrap();
    let unproject = run_cli(&[
        "unproject",
        "--format",
        "sarif",
        temp.to_string_lossy().as_ref(),
    ]);
    cleanup(&temp);
    assert_eq!(unproject.status.code(), Some(0), "{:?}", unproject);
    let document = parse_json_strict(&unproject.stdout).unwrap();
    assert_eq!(
        document.get("schema_version").unwrap().as_str(),
        Some("1.2")
    );
    let diagnostics = document.get("diagnostics").unwrap().as_array().unwrap();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0], fixture_diag_value());
    let runs = sarif_value.get("runs").unwrap().as_array().unwrap();
    let result = &runs[0].get("results").unwrap().as_array().unwrap()[0];
    assert_eq!(unproject_sarif(result).unwrap(), fixture_diag());
}

#[test]
fn cli_validate_fixture_ok() {
    let fixture = spec_path("fixtures/diagnostic-1.2.json")
        .to_string_lossy()
        .to_string();
    let registry = registry_arg();
    let output = run_cli(&["validate", "--registry", &registry, &fixture]);
    assert_eq!(output.status.code(), Some(0), "{:?}", output);
    assert!(output.stdout.is_empty());
}

#[test]
fn cli_validate_tampered_code_exit_1() {
    let registry = registry_arg();
    let tampered = with_key(
        &fixture_diag_value(),
        "code",
        Value::String("SYN-NOPE".to_string()),
    );
    let bytes = themis_tir::canonical_json(&tampered).unwrap();
    let temp = temp_path("tampered");
    std::fs::write(&temp, &bytes).unwrap();
    let output = run_cli(&[
        "validate",
        "--registry",
        &registry,
        temp.to_string_lossy().as_ref(),
    ]);
    cleanup(&temp);
    assert_eq!(output.status.code(), Some(1), "{:?}", output);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("SYN-NOPE"), "{}", stdout);
}

#[test]
fn cli_validate_missing_file_exit_2() {
    let registry = registry_arg();
    let output = run_cli(&[
        "validate",
        "--registry",
        &registry,
        "/nonexistent/themis-diag-missing.json",
    ]);
    assert_eq!(output.status.code(), Some(2), "{:?}", output);
    assert!(!output.stderr.is_empty());
}

#[test]
fn cli_bad_usage_exit_2() {
    let output = run_cli(&["validate"]);
    assert_eq!(output.status.code(), Some(2), "{:?}", output);
    let unknown = run_cli(&["nope"]);
    assert_eq!(unknown.status.code(), Some(2), "{:?}", unknown);
    let bad_format = run_cli(&["project", "--format", "xml", "x.json"]);
    assert_eq!(bad_format.status.code(), Some(2), "{:?}", bad_format);
}

#[test]
fn cli_runtime_check_fixture_ok() {
    let record = spec_path("fixtures/runtime-check-record.json")
        .to_string_lossy()
        .to_string();
    let registry = registry_arg();
    let output = run_cli(&["runtime-check", "--check", &record, "--registry", &registry]);
    assert_eq!(output.status.code(), Some(0), "{:?}", output);
    let reversed = run_cli(&["runtime-check", "--registry", &registry, "--check", &record]);
    assert_eq!(reversed.status.code(), Some(0), "{:?}", reversed);
}

#[test]
fn cli_project_is_deterministic() {
    let fixture = spec_path("fixtures/diagnostic-1.2.json")
        .to_string_lossy()
        .to_string();
    let registry = registry_arg();
    for format in ["lsp", "sarif"] {
        let first = run_cli(&[
            "project",
            "--format",
            format,
            "--registry",
            &registry,
            &fixture,
        ]);
        let second = run_cli(&[
            "project",
            "--format",
            format,
            "--registry",
            &registry,
            &fixture,
        ]);
        assert_eq!(first.status.code(), Some(0));
        assert_eq!(second.status.code(), Some(0));
        assert_eq!(first.stdout, second.stdout, "format {}", format);
        assert!(first.stdout.ends_with(b"\n"));
    }
}

#[test]
fn registry_titles_and_fallback() {
    let registry = load_registry();
    let spec = read_fixture("registry.json");
    let codes_array = spec.get("codes").unwrap().as_array().unwrap();
    assert_eq!(registry.codes.len(), codes_array.len());
    assert_eq!(
        registry.title("SYN-ATOMIC-TIER-INVALID"),
        "Atomic ordering is not seq or relaxed"
    );
    assert_eq!(
        registry.title("TYP-MISMATCH"),
        "Value type does not match the expected type"
    );
    assert_eq!(
        registry.title("TIR-HASH-01"),
        "Computed digest does not match the expected digest record"
    );
    assert_eq!(
        registry.title("TIR-CHANGE-CLASS-01"),
        "Two TIR documents of the same module_id differ in a layout, export or signature change class"
    );
    let change_class = registry.entry("TIR-CHANGE-CLASS-01").unwrap();
    assert_eq!(change_class.category, "tir");
    assert_eq!(change_class.severity, "error");
    assert_eq!(registry.title("NOT-A-CODE"), "NOT-A-CODE");
    let entry = registry.entry("COH-OVERLAP").unwrap();
    assert_eq!(entry.category, "coherence");
    assert_eq!(entry.severity, "error");
    assert_eq!(
        entry.title,
        "Two impls overlap for the same type and trait pair"
    );
}

#[test]
fn registry_rejects_malformed_json() {
    assert!(Registry::from_json(b"[]").is_err());
    assert!(Registry::from_json(br#"{"codes": {}}"#).is_err());
    assert!(Registry::from_json(b"not json").is_err());
}

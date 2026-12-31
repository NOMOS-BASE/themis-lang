use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use themis_diag::{Category, DiagnosticCode, Severity};
use themis_tir::{canonical_json, parse_json_strict, Value};
use themis_verify::{
    change_class_report_to_json, classify_change_pair, ChangeClass, CHANGE_CLASS_CODE,
};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../spec/tir/fixtures")
}

fn load_fixture(name: &str) -> Value {
    let bytes = fs::read(fixtures_dir().join(name)).expect("fixture bytes");
    parse_json_strict(&bytes).expect("fixture parses")
}

fn obj_mut(value: &mut Value) -> &mut BTreeMap<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => panic!("expected object"),
    }
}

fn arr_mut(value: &mut Value) -> &mut Vec<Value> {
    match value {
        Value::Array(items) => items,
        _ => panic!("expected array"),
    }
}

fn nth_mut(value: &mut Value, index: usize) -> &mut Value {
    arr_mut(value).get_mut(index).expect("index in bounds")
}

fn field_mut<'a>(value: &'a mut Value, key: &str) -> &'a mut Value {
    obj_mut(value).get_mut(key).expect("field")
}

fn field_mut_raw<'a>(map: &'a mut BTreeMap<String, Value>, key: &str) -> &'a mut Value {
    map.get_mut(key).expect("field")
}

fn module_mut(document: &mut Value) -> &mut Value {
    field_mut(document, "module")
}

fn to_bytes(document: &Value) -> Vec<u8> {
    canonical_json(document).expect("canonical JSON")
}

fn bool_type() -> Value {
    let mut map = BTreeMap::new();
    map.insert("kind".to_string(), Value::String("bool".to_string()));
    Value::Object(map)
}

fn body_only_change() -> Value {
    let mut doc = load_fixture("TIR-05.json");
    obj_mut(module_mut(&mut doc)).insert(
        "generation_id".to_string(),
        Value::String("gen-0002".to_string()),
    );
    let functions = field_mut(module_mut(&mut doc), "functions");
    let function = obj_mut(nth_mut(functions, 0));
    let regions = field_mut_raw(function, "regions");
    let blocks = field_mut_raw(obj_mut(nth_mut(regions, 0)), "blocks");
    let instructions = field_mut_raw(obj_mut(nth_mut(blocks, 0)), "instructions");
    obj_mut(nth_mut(instructions, 0)).insert("value".to_string(), Value::Int(43));
    doc
}

fn export_change() -> Value {
    let mut doc = load_fixture("TIR-05.json");
    let exports = field_mut(field_mut(module_mut(&mut doc), "export_table"), "exports");
    obj_mut(nth_mut(exports, 0)).insert(
        "export_name".to_string(),
        Value::String("answer_v2".to_string()),
    );
    doc
}

fn signature_change() -> Value {
    let mut doc = load_fixture("TIR-05.json");
    let functions = field_mut(module_mut(&mut doc), "functions");
    let function = obj_mut(nth_mut(functions, 0));
    obj_mut(field_mut_raw(function, "signature")).insert("result".to_string(), bool_type());
    let regions = field_mut_raw(function, "regions");
    let blocks = field_mut_raw(obj_mut(nth_mut(regions, 0)), "blocks");
    let instructions = field_mut_raw(obj_mut(nth_mut(blocks, 0)), "instructions");
    let mut instruction = BTreeMap::new();
    instruction.insert("id".to_string(), Value::String("v0".to_string()));
    instruction.insert("kind".to_string(), Value::String("const".to_string()));
    instruction.insert("type".to_string(), bool_type());
    instruction.insert("value".to_string(), Value::Bool(true));
    *nth_mut(instructions, 0) = Value::Object(instruction);
    let exports = field_mut(field_mut(module_mut(&mut doc), "export_table"), "exports");
    let export = obj_mut(nth_mut(exports, 0));
    obj_mut(export.get_mut("signature").unwrap()).insert("result".to_string(), bool_type());
    doc
}

fn layout_change() -> Value {
    let mut doc = load_fixture("TIR-07.json");
    let declarations = field_mut(module_mut(&mut doc), "declarations");
    let record = obj_mut(nth_mut(declarations, 0));
    let fields = field_mut_raw(record, "fields");
    obj_mut(nth_mut(fields, 0)).insert("name".to_string(), Value::String("x1".to_string()));
    doc
}

fn multi_class_change() -> Value {
    let mut doc = signature_change();
    let module = module_mut(&mut doc);
    obj_mut(module).insert("module_name".to_string(), Value::String("api2".to_string()));
    let exports = field_mut(field_mut(module, "export_table"), "exports");
    obj_mut(nth_mut(exports, 0)).insert(
        "export_name".to_string(),
        Value::String("answer_v2".to_string()),
    );
    doc
}

fn verify_value_bytes(document: &Value) -> Vec<u8> {
    to_bytes(document)
}

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "tir-verify-change-class-{}-{}-{}",
        name,
        std::process::id(),
        nanos
    ));
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn body_only_change_is_allowed() {
    let a = load_fixture("TIR-05.json");
    let b = body_only_change();
    let report = classify_change_pair(&to_bytes(&a), "a", &to_bytes(&b), "b");
    assert_eq!(report.verdict, "allowed");
    assert_eq!(report.code, None);
    assert_eq!(report.change_class, None);
    assert!(report.changed_classes.is_empty());
    assert!(report.diagnostics.is_empty());
    let json = change_class_report_to_json(&report);
    assert!(json.contains("\"verdict\":\"allowed\""));
    assert!(json.contains("\"code\":null"));
    assert!(!json.contains(CHANGE_CLASS_CODE));
}

#[test]
fn export_change_is_rejected_with_registry_code() {
    let a = load_fixture("TIR-05.json");
    let b = export_change();
    let report = classify_change_pair(&to_bytes(&a), "a", &to_bytes(&b), "b");
    assert_eq!(report.verdict, "rejected");
    assert_eq!(report.code.as_deref(), Some(CHANGE_CLASS_CODE));
    assert_eq!(report.change_class, Some(ChangeClass::Export));
    assert_eq!(report.changed_classes, vec![ChangeClass::Export]);
    assert_eq!(report.reason.as_deref(), Some("change_class"));
    assert_eq!(report.diagnostics.len(), 1);
    assert_eq!(report.diagnostics[0].code, DiagnosticCode::TirChangeClass01);
    assert_eq!(report.diagnostics[0].category, Category::Tir);
    assert_eq!(report.diagnostics[0].severity, Severity::Error);
    assert!(!report.details.is_empty());
    let json = change_class_report_to_json(&report);
    assert!(json.contains("\"code\":\"TIR-CHANGE-CLASS-01\""));
    assert!(json.contains("\"change_class\":\"export\""));
}

#[test]
fn signature_change_is_rejected() {
    let a = load_fixture("TIR-05.json");
    let b = signature_change();
    let report = classify_change_pair(&to_bytes(&a), "a", &to_bytes(&b), "b");
    assert_eq!(report.code.as_deref(), Some(CHANGE_CLASS_CODE));
    assert_eq!(report.change_class, Some(ChangeClass::Signature));
    assert_eq!(report.changed_classes, vec![ChangeClass::Signature]);
}

#[test]
fn layout_change_is_rejected() {
    let a = load_fixture("TIR-07.json");
    let b = layout_change();
    let report = classify_change_pair(&to_bytes(&a), "a", &to_bytes(&b), "b");
    assert_eq!(report.code.as_deref(), Some(CHANGE_CLASS_CODE));
    assert_eq!(report.change_class, Some(ChangeClass::Layout));
    assert_eq!(report.changed_classes, vec![ChangeClass::Layout]);
    assert!(report
        .details
        .iter()
        .any(|detail| detail.contains("declarations")));
}

#[test]
fn multi_class_priority_is_export_then_signature_then_layout() {
    let a = load_fixture("TIR-05.json");
    let b = multi_class_change();
    let report = classify_change_pair(&to_bytes(&a), "a", &to_bytes(&b), "b");
    assert_eq!(report.change_class, Some(ChangeClass::Export));
    assert_eq!(
        report.changed_classes,
        vec![
            ChangeClass::Export,
            ChangeClass::Signature,
            ChangeClass::Layout
        ]
    );
}

#[test]
fn module_id_mismatch_is_rejected() {
    let a = load_fixture("TIR-05.json");
    let b = load_fixture("TIR-19.json");
    let report = classify_change_pair(&to_bytes(&a), "a", &to_bytes(&b), "b");
    assert_eq!(report.verdict, "rejected");
    assert_eq!(report.code.as_deref(), Some(CHANGE_CLASS_CODE));
    assert_eq!(report.change_class, None);
    assert_eq!(report.reason.as_deref(), Some("module_id_mismatch"));
    assert!(report.diagnostics.is_empty());
}

#[test]
fn malformed_document_is_rejected() {
    let a = load_fixture("TIR-05.json");
    let a_bytes = to_bytes(&a);
    let report = classify_change_pair(&a_bytes, "a", b"not json", "b");
    assert_eq!(report.verdict, "rejected");
    assert_eq!(report.reason.as_deref(), Some("document_rejected"));
    assert_eq!(report.rejected_document.as_deref(), Some("b"));
    assert_eq!(report.code.as_deref(), Some("VR-DECODE-JSON"));
    assert!(report.documents[1].1.is_none());

    let mut pretty = a_bytes.clone();
    pretty.push(b'\n');
    let report = classify_change_pair(&pretty, "a", &a_bytes, "b");
    assert_eq!(report.verdict, "rejected");
    assert_eq!(report.reason.as_deref(), Some("document_rejected"));
    assert_eq!(report.rejected_document.as_deref(), Some("a"));
    assert_eq!(report.code.as_deref(), Some("TIR-18"));
}

#[test]
fn classification_is_deterministic() {
    let a = load_fixture("TIR-05.json");
    let body = body_only_change();
    let export = export_change();
    let a_bytes = to_bytes(&a);
    let body_bytes = to_bytes(&body);
    let export_bytes = to_bytes(&export);

    let allowed_one =
        change_class_report_to_json(&classify_change_pair(&a_bytes, "a", &body_bytes, "b"));
    let allowed_two =
        change_class_report_to_json(&classify_change_pair(&a_bytes, "a", &body_bytes, "b"));
    assert_eq!(allowed_one, allowed_two);

    let export_one =
        change_class_report_to_json(&classify_change_pair(&a_bytes, "a", &export_bytes, "b"));
    let export_two =
        change_class_report_to_json(&classify_change_pair(&a_bytes, "a", &export_bytes, "b"));
    assert_eq!(export_one, export_two);

    let dir = temp_dir("determinism");
    let path_a = dir.join("a.json");
    let path_body = dir.join("body.json");
    let path_export = dir.join("export.json");
    fs::write(&path_a, &a_bytes).unwrap();
    fs::write(&path_body, &body_bytes).unwrap();
    fs::write(&path_export, &export_bytes).unwrap();

    for (path_b, expected_code) in [(&path_body, 0), (&path_export, 1)] {
        let run_once = || {
            Command::new(env!("CARGO_BIN_EXE_tir-verify"))
                .arg("--pair")
                .arg(&path_a)
                .arg(path_b)
                .output()
                .expect("tir-verify runs")
        };
        let first = run_once();
        let second = run_once();
        assert_eq!(first.stdout, second.stdout);
        assert_eq!(first.status.code(), Some(expected_code));
        assert_eq!(second.status.code(), Some(expected_code));
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn cli_pair_mode_exit_codes() {
    let a = load_fixture("TIR-05.json");
    let dir = temp_dir("cli");
    let path_a = dir.join("a.json");
    let path_body = dir.join("body.json");
    let path_export = dir.join("export.json");
    fs::write(&path_a, to_bytes(&a)).unwrap();
    fs::write(&path_body, verify_value_bytes(&body_only_change())).unwrap();
    fs::write(&path_export, verify_value_bytes(&export_change())).unwrap();

    let allowed = Command::new(env!("CARGO_BIN_EXE_tir-verify"))
        .arg("--pair")
        .arg(&path_a)
        .arg(&path_body)
        .output()
        .expect("tir-verify runs");
    assert_eq!(allowed.status.code(), Some(0));
    let stdout = String::from_utf8(allowed.stdout).unwrap();
    let parsed = parse_json_strict(&stdout.as_bytes()).expect("stdout JSON");
    assert_eq!(
        parsed.get("verdict").and_then(Value::as_str),
        Some("allowed")
    );

    let rejected = Command::new(env!("CARGO_BIN_EXE_tir-verify"))
        .arg("--pair")
        .arg(&path_a)
        .arg(&path_export)
        .output()
        .expect("tir-verify runs");
    assert_eq!(rejected.status.code(), Some(1));
    let stdout = String::from_utf8(rejected.stdout).unwrap();
    let parsed = parse_json_strict(&stdout.as_bytes()).expect("stdout JSON");
    assert_eq!(
        parsed.get("code").and_then(Value::as_str),
        Some("TIR-CHANGE-CLASS-01")
    );
    assert_eq!(
        parsed.get("change_class").and_then(Value::as_str),
        Some("export")
    );

    let usage = Command::new(env!("CARGO_BIN_EXE_tir-verify"))
        .arg("--pair")
        .arg(&path_a)
        .output()
        .expect("tir-verify runs");
    assert_eq!(usage.status.code(), Some(2));
    let _ = fs::remove_dir_all(&dir);
}

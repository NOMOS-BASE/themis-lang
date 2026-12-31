use std::collections::BTreeMap;

use themis_tir::{canonical_json, parse_json_strict, Value};
use themis_verify::{verify_bytes, Verdict, VerificationReport};

const BASE_JSON: &str = r#"{"canonical_form_version":"0.0.8","module":{"aliasing":"tree_borrows","declarations":[{"function_id":"f0","kind":"fn","name":"f0","symbol_id":"sym.prim.f0"}],"export_table":{"exports":[],"schema_version":"0.0.8"},"functions":[{"arguments":[{"id":"v0","name":"t","type":{"kind":"text"}},{"id":"v1","name":"b","type":{"kind":"bytes"}},{"id":"v2","name":"n","type":{"kind":"i64"}},{"id":"v3","name":"al","type":{"kind":"allocator"}}],"coverage":{"capabilities":"absent","effects":"absent","regions":"absent"},"display_name":"f0","effects":[],"entry_block":"b0","generic_params":[],"id":"f0","regions":[{"blocks":[{"id":"b0","instructions":[{"id":"v4","kind":"const","type":{"kind":"i64"},"value":7}],"terminator":{"kind":"return","value":"v4"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"},{"allocator":"al0","blocks":[{"id":"b1","instructions":[{"id":"v90","kind":"const","type":{"kind":"i64"},"value":0}],"terminator":{"kind":"unreachable"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r1","kind":"region_alloc","name":"tmp"}],"signature":{"params":[{"kind":"text"},{"kind":"bytes"},{"kind":"i64"},{"kind":"allocator"}],"result":{"kind":"i64"}},"symbol_id":"sym.prim.f0","visibility":"public"}],"generation_id":"gen-0001","metadata":{"compile_time_budgets":{"const_eval_fuel":{"limit":1000000,"source":"default"},"recursion_depth":{"limit":128,"source":"default"},"type_length":{"limit":1048576,"source":"default"}},"monomorphization_caps":{"build_time_seconds":{"limit":300,"source":"default"},"code_size_bytes":{"limit":67108864,"source":"default"},"instantiation_depth":{"limit":128,"source":"default"},"specializations_per_item":{"limit":1024,"source":"default"}},"specializations":[]},"module_id":"m.themis.primitive.f0","module_name":"primitive"},"source_revision":"test:primitive","tir_schema_version":"0.0.8"}"#;

const VALID_PRIMITIVES: [&str; 10] = [
    r#"{"id":"v5","kind":"text_len","text":"v0","type":{"kind":"i64"}}"#,
    r#"{"id":"v6","index":"v2","kind":"text_byte_at","text":"v0","type":{"element":{"kind":"i64"},"kind":"option"}}"#,
    r#"{"allocator":"al0","end":"v2","id":"v7","kind":"text_slice","region":"tmp","start":"v2","text":"v0","type":{"element":{"kind":"text"},"kind":"option"}}"#,
    r#"{"allocator":"al0","id":"v8","kind":"text_concat","left":"v0","region":"tmp","right":"v0","type":{"kind":"text"}}"#,
    r#"{"bytes":"v1","id":"v9","kind":"bytes_len","type":{"kind":"i64"}}"#,
    r#"{"bytes":"v1","id":"v10","index":"v2","kind":"bytes_get","type":{"element":{"kind":"i64"},"kind":"option"}}"#,
    r#"{"allocator":"al0","bytes":"v1","end":"v2","id":"v11","kind":"bytes_slice","region":"tmp","start":"v2","type":{"element":{"kind":"bytes"},"kind":"option"}}"#,
    r#"{"allocator":"al0","id":"v12","kind":"bytes_concat","left":"v1","region":"tmp","right":"v1","type":{"kind":"bytes"}}"#,
    r#"{"id":"v13","kind":"int_bitwise","op":"xor","operands":["v2","v4"],"type":{"kind":"i64"}}"#,
    r#"{"id":"v14","kind":"int_bitwise","op":"not","operands":["v2"],"type":{"kind":"i64"}}"#,
];

fn parse_value(json: &str) -> Value {
    parse_json_strict(json.as_bytes()).expect("inline JSON parses")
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

fn function_mut(document: &mut Value) -> &mut Value {
    let module = obj_mut(document).get_mut("module").expect("module");
    let functions = arr_mut(obj_mut(module).get_mut("functions").expect("functions"));
    &mut functions[0]
}

fn instructions_mut(document: &mut Value) -> &mut Vec<Value> {
    let function = function_mut(document);
    let regions = arr_mut(obj_mut(function).get_mut("regions").expect("regions"));
    let region = &mut regions[0];
    let blocks = arr_mut(obj_mut(region).get_mut("blocks").expect("blocks"));
    let block = &mut blocks[0];
    arr_mut(
        obj_mut(block)
            .get_mut("instructions")
            .expect("instructions"),
    )
}

fn metadata_mut(document: &mut Value) -> &mut Value {
    let module = obj_mut(document).get_mut("module").expect("module");
    obj_mut(module).get_mut("metadata").expect("metadata")
}

fn push_instruction(document: &mut Value, json: &str) {
    instructions_mut(document).push(parse_value(json));
}

fn all_primitives_document() -> Value {
    let mut document = parse_json_strict(BASE_JSON.as_bytes()).expect("base document parses");
    for instruction in VALID_PRIMITIVES {
        push_instruction(&mut document, instruction);
    }
    document
}

fn verify_document(document: &Value) -> VerificationReport {
    let bytes = canonical_json(document).expect("canonical JSON");
    verify_bytes(&bytes)
}

#[test]
fn verify_all_primitive_instructions_passes() {
    let report = verify_document(&all_primitives_document());
    assert!(
        matches!(report.verdict, Verdict::Pass),
        "{:?}",
        report.verdict
    );
    assert_eq!(report.obligation_status("VR-STRUCT"), Some("pass"));
}

#[test]
fn verify_invalid_bitwise_op_fails_tir21() {
    let mut document = all_primitives_document();
    push_instruction(
        &mut document,
        r#"{"id":"v15","kind":"int_bitwise","op":"nand","operands":["v2","v4"],"type":{"kind":"i64"}}"#,
    );
    assert_eq!(
        verify_document(&document).verdict,
        Verdict::Fail {
            code: "TIR-21".to_string()
        }
    );
}

#[test]
fn verify_text_slice_unknown_region_fails_tir22() {
    let mut document = all_primitives_document();
    push_instruction(
        &mut document,
        r#"{"allocator":"al0","end":"v2","id":"v15","kind":"text_slice","region":"missing","start":"v2","text":"v0","type":{"element":{"kind":"text"},"kind":"option"}}"#,
    );
    assert_eq!(
        verify_document(&document).verdict,
        Verdict::Fail {
            code: "TIR-22".to_string()
        }
    );
}

#[test]
fn verify_text_len_bytes_operand_fails_tir22() {
    let mut document = all_primitives_document();
    push_instruction(
        &mut document,
        r#"{"id":"v15","kind":"text_len","text":"v1","type":{"kind":"i64"}}"#,
    );
    assert_eq!(
        verify_document(&document).verdict,
        Verdict::Fail {
            code: "TIR-22".to_string()
        }
    );
}

#[test]
fn verify_int_bitwise_bad_arity_fails_tir22() {
    let mut document = all_primitives_document();
    push_instruction(
        &mut document,
        r#"{"id":"v15","kind":"int_bitwise","op":"xor","operands":["v2"],"type":{"kind":"i64"}}"#,
    );
    assert_eq!(
        verify_document(&document).verdict,
        Verdict::Fail {
            code: "TIR-22".to_string()
        }
    );
}

#[test]
fn verify_text_slice_allocator_mismatch_flagged_by_vr_rgn() {
    let mut document = all_primitives_document();
    let instruction = instructions_mut(&mut document)
        .iter_mut()
        .find(|instruction| instruction.get("id").and_then(Value::as_str) == Some("v7"))
        .expect("text_slice instruction");
    obj_mut(instruction).insert("allocator".to_string(), parse_value(r#""al1""#));
    let report = verify_document(&document);
    assert_eq!(report.obligation_status("VR-STRUCT"), Some("pass"));
    assert!(
        report
            .obligation_status("VR-RGN")
            .map(|status| status.starts_with("fail"))
            .unwrap_or(false),
        "VR-RGN status: {:?}",
        report.obligation_status("VR-RGN")
    );
    assert_eq!(
        report.verdict,
        Verdict::Fail {
            code: "RGN-ALLOCATOR-MISMATCH".to_string()
        }
    );
}

#[test]
fn verify_metadata_recursion_budget_invalid_source_fails_tir21() {
    let mut document = all_primitives_document();
    obj_mut(metadata_mut(&mut document)).insert(
        "recursion_budget".to_string(),
        parse_value(r#"{"limit":1024,"source":"bogus"}"#),
    );
    assert_eq!(
        verify_document(&document).verdict,
        Verdict::Fail {
            code: "TIR-21".to_string()
        }
    );
}

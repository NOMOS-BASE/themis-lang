// SPDX-License-Identifier: Apache-2.0

//! WP-27 TIR 0.0.9 validation tests: bytes conversion primitives (`bytes_from_text`,
//! `text_from_bytes`), Bytes equality (`bytes_eq`), function references (`fn_ref`),
//! indirect calls (`call_indirect`) and the `requires` right list on grant capability
//! arguments.

use std::collections::BTreeMap;

use themis_tir::{canonical_json, check_bytes, parse_json_strict, validate_document, Value};

const BASE_JSON: &str = r#"{"canonical_form_version":"0.0.9","module":{"aliasing":"tree_borrows","declarations":[{"function_id":"f0","kind":"fn","name":"f0","symbol_id":"sym.wp27.f0"},{"function_id":"f1","kind":"fn","name":"f1","symbol_id":"sym.wp27.f1"},{"kind":"capability","name":"net_cap","symbol_id":"sym.wp27.cap"}],"export_table":{"exports":[],"schema_version":"0.0.9"},"functions":[{"arguments":[{"id":"v0","name":"t","type":{"kind":"text"}},{"id":"v1","name":"b","type":{"kind":"bytes"}},{"id":"v2","name":"n","type":{"kind":"i64"}},{"id":"v3","name":"al","type":{"kind":"allocator"}},{"id":"v5","modifier":"grant","name":"c","requires":["read","write"],"type":{"kind":"capability","name":"net_cap"}}],"coverage":{"capabilities":"absent","effects":"absent","regions":"absent"},"display_name":"f0","effects":[],"entry_block":"b0","generic_params":[],"id":"f0","regions":[{"blocks":[{"id":"b0","instructions":[{"id":"v4","kind":"const","type":{"kind":"i64"},"value":7}],"terminator":{"kind":"return","value":"v4"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"},{"allocator":"al0","blocks":[{"id":"b1","instructions":[{"id":"v90","kind":"const","type":{"kind":"i64"},"value":0}],"terminator":{"kind":"unreachable"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r1","kind":"region_alloc","name":"tmp"}],"signature":{"params":[{"kind":"text"},{"kind":"bytes"},{"kind":"i64"},{"kind":"allocator"},{"kind":"capability","name":"net_cap"}],"result":{"kind":"i64"}},"symbol_id":"sym.wp27.f0","visibility":"public"},{"arguments":[{"id":"v0","name":"x","type":{"kind":"i64"}}],"coverage":{"capabilities":"absent","effects":"absent","regions":"absent"},"display_name":"f1","effects":[],"entry_block":"b0","generic_params":[],"id":"f1","regions":[{"blocks":[{"id":"b0","instructions":[],"terminator":{"kind":"return","value":"v0"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}],"signature":{"params":[{"kind":"i64"}],"result":{"kind":"i64"}},"symbol_id":"sym.wp27.f1","visibility":"public"}],"generation_id":"gen-0001","metadata":{"compile_time_budgets":{"const_eval_fuel":{"limit":1000000,"source":"default"},"recursion_depth":{"limit":128,"source":"default"},"type_length":{"limit":1048576,"source":"default"}},"monomorphization_caps":{"build_time_seconds":{"limit":300,"source":"default"},"code_size_bytes":{"limit":67108864,"source":"default"},"instantiation_depth":{"limit":128,"source":"default"},"specializations_per_item":{"limit":1024,"source":"default"}},"specializations":[]},"module_id":"m.themis.wp27","module_name":"wp27"},"source_revision":"test:wp27","tir_schema_version":"0.0.9"}"#;

const F1_FN_TYPE: &str = r#"{"kind":"fn","params":[{"kind":"i64"}],"result":{"kind":"i64"}}"#;

fn parse_value(json: &str) -> Value {
    parse_json_strict(json.as_bytes()).expect("inline JSON parses")
}

fn base_document() -> Value {
    parse_json_strict(BASE_JSON.as_bytes()).expect("base document parses")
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

fn push_instruction(document: &mut Value, json: &str) {
    instructions_mut(document).push(parse_value(json));
}

fn base_and_push(instructions: &[String]) -> Value {
    let mut document = base_document();
    for instruction in instructions {
        push_instruction(&mut document, instruction);
    }
    document
}

fn valid_instructions() -> Vec<String> {
    vec![
        r#"{"allocator":"al0","id":"v10","kind":"bytes_from_text","region":"tmp","text":"v0","type":{"kind":"bytes"}}"#.to_string(),
        r#"{"allocator":"al0","bytes":"v1","id":"v11","kind":"text_from_bytes","region":"tmp","type":{"kind":"text"}}"#.to_string(),
        r#"{"id":"v12","kind":"bytes_eq","op":"eq","operands":["v1","v10"],"type":{"kind":"bool"}}"#.to_string(),
        r#"{"id":"v13","kind":"bytes_eq","op":"ne","operands":["v10","v1"],"type":{"kind":"bool"}}"#.to_string(),
        format!(
            r#"{{"id":"v14","kind":"fn_ref","symbol":"f1","type":{}}}"#,
            F1_FN_TYPE
        ),
        r#"{"id":"v15","kind":"const","type":{"kind":"i64"},"value":7}"#.to_string(),
        r#"{"arguments":["v15"],"callee":"v14","id":"v16","kind":"call_indirect","type":{"kind":"i64"}}"#.to_string(),
    ]
}

fn assert_has_code(document: &Value, expected: &str) {
    let errors = validate_document(document);
    assert!(
        errors.iter().any(|error| error.code.as_str() == expected),
        "expected {} in {:?}",
        expected,
        errors
    );
}

#[test]
fn positive_wp27_instructions_validate_and_roundtrip() {
    let mut instructions = valid_instructions();
    instructions[0] = instructions[0].clone();
    let document = base_and_push(&instructions);
    let errors = validate_document(&document);
    assert!(errors.is_empty(), "{:?}", errors);
    let bytes = canonical_json(&document).expect("canonical JSON");
    let checked = check_bytes("wp27.json", &bytes).expect("check_bytes accepts document");
    let reparsed = parse_json_strict(&bytes).expect("canonical bytes parse");
    assert_eq!(reparsed, document);
    assert_eq!(checked.document, document);
}

#[test]
fn bytes_from_text_rejects_non_text_operand() {
    let document = base_and_push(&[
        r#"{"allocator":"al0","id":"v10","kind":"bytes_from_text","region":"tmp","text":"v1","type":{"kind":"bytes"}}"#.to_string(),
    ]);
    assert_has_code(&document, "TIR-22");
}

#[test]
fn bytes_from_text_rejects_text_result_type() {
    let document = base_and_push(&[
        r#"{"allocator":"al0","id":"v10","kind":"bytes_from_text","region":"tmp","text":"v0","type":{"kind":"text"}}"#.to_string(),
    ]);
    assert_has_code(&document, "TIR-22");
}

#[test]
fn bytes_from_text_rejects_unknown_region() {
    let document = base_and_push(&[
        r#"{"allocator":"al0","id":"v10","kind":"bytes_from_text","region":"missing","text":"v0","type":{"kind":"bytes"}}"#.to_string(),
    ]);
    assert_has_code(&document, "TIR-22");
}

#[test]
fn text_from_bytes_rejects_non_bytes_operand() {
    let document = base_and_push(&[
        r#"{"allocator":"al0","bytes":"v0","id":"v11","kind":"text_from_bytes","region":"tmp","type":{"kind":"text"}}"#.to_string(),
    ]);
    assert_has_code(&document, "TIR-22");
}

#[test]
fn text_from_bytes_rejects_missing_allocator_and_region() {
    let document = base_and_push(&[
        r#"{"bytes":"v1","id":"v11","kind":"text_from_bytes","type":{"kind":"text"}}"#.to_string(),
    ]);
    assert_has_code(&document, "TIR-21");
}

#[test]
fn bytes_eq_rejects_op_outside_closed_set() {
    let document = base_and_push(&[
        r#"{"id":"v12","kind":"bytes_eq","op":"lt","operands":["v1","v1"],"type":{"kind":"bool"}}"#
            .to_string(),
    ]);
    assert_has_code(&document, "TIR-21");
}

#[test]
fn bytes_eq_rejects_non_bytes_operand() {
    let document = base_and_push(&[
        r#"{"id":"v12","kind":"bytes_eq","op":"eq","operands":["v0","v1"],"type":{"kind":"bool"}}"#
            .to_string(),
    ]);
    assert_has_code(&document, "TIR-22");
}

#[test]
fn bytes_eq_rejects_non_bool_result_type() {
    let document = base_and_push(&[
        r#"{"id":"v12","kind":"bytes_eq","op":"eq","operands":["v1","v1"],"type":{"kind":"i64"}}"#
            .to_string(),
    ]);
    assert_has_code(&document, "TIR-22");
}

#[test]
fn bytes_eq_rejects_wrong_arity() {
    let document = base_and_push(&[
        r#"{"id":"v12","kind":"bytes_eq","op":"eq","operands":["v1"],"type":{"kind":"bool"}}"#
            .to_string(),
    ]);
    assert_has_code(&document, "TIR-22");
}

#[test]
fn fn_ref_rejects_unknown_function() {
    let document = base_and_push(&[format!(
        r#"{{"id":"v14","kind":"fn_ref","symbol":"f9","type":{}}}"#,
        F1_FN_TYPE
    )]);
    assert_has_code(&document, "TIR-22");
}

#[test]
fn fn_ref_rejects_signature_mismatch() {
    let document = base_and_push(&[
        r#"{"id":"v14","kind":"fn_ref","symbol":"f1","type":{"kind":"fn","params":[{"kind":"bool"}],"result":{"kind":"i64"}}}"#.to_string(),
    ]);
    assert_has_code(&document, "TIR-22");
}

#[test]
fn call_indirect_rejects_non_fn_callee() {
    let document = base_and_push(&[
        r#"{"arguments":["v15"],"callee":"v14","id":"v16","kind":"call_indirect","type":{"kind":"i64"}}"#.to_string(),
        r#"{"id":"v15","kind":"const","type":{"kind":"i64"},"value":7}"#.to_string(),
    ]);
    // v14 does not exist in this document: the callee fails resolution.
    assert_has_code(&document, "TIR-22");
}

#[test]
fn call_indirect_rejects_callee_of_non_fn_type() {
    let document = base_and_push(&[
        r#"{"arguments":["v2"],"callee":"v15","id":"v16","kind":"call_indirect","type":{"kind":"i64"}}"#.to_string(),
        r#"{"id":"v15","kind":"const","type":{"kind":"i64"},"value":7}"#.to_string(),
    ]);
    assert_has_code(&document, "TIR-22");
}

#[test]
fn call_indirect_rejects_argument_type_mismatch() {
    let mut instructions = valid_instructions();
    instructions[6] =
        r#"{"arguments":["v0"],"callee":"v14","id":"v16","kind":"call_indirect","type":{"kind":"i64"}}"#
            .to_string();
    let document = base_and_push(&instructions);
    assert_has_code(&document, "TIR-22");
}

#[test]
fn call_indirect_rejects_result_type_mismatch() {
    let mut instructions = valid_instructions();
    instructions[6] =
        r#"{"arguments":["v15"],"callee":"v14","id":"v16","kind":"call_indirect","type":{"kind":"bool"}}"#
            .to_string();
    let document = base_and_push(&instructions);
    assert_has_code(&document, "TIR-22");
}

#[test]
fn requires_on_grant_capability_argument_is_accepted() {
    let document = base_document();
    assert!(
        validate_document(&document).is_empty(),
        "{:?}",
        validate_document(&document)
    );
}

#[test]
fn requires_on_non_grant_argument_is_rejected() {
    let mut document = base_document();
    let function = function_mut(&mut document);
    let arguments = arr_mut(obj_mut(function).get_mut("arguments").expect("arguments"));
    // v2 is a plain i64 parameter without a modifier.
    obj_mut(&mut arguments[2]).insert("requires".to_string(), parse_value("[\"read\"]"));
    assert_has_code(&document, "TIR-21");
}

#[test]
fn requires_right_outside_closed_set_is_rejected() {
    let mut document = base_document();
    let function = function_mut(&mut document);
    let arguments = arr_mut(obj_mut(function).get_mut("arguments").expect("arguments"));
    arr_mut(
        obj_mut(&mut arguments[4])
            .get_mut("requires")
            .expect("requires"),
    )
    .push(parse_value("\"admin\""));
    assert_has_code(&document, "TIR-21");
}

#[test]
fn requires_duplicate_right_is_rejected() {
    let mut document = base_document();
    let function = function_mut(&mut document);
    let arguments = arr_mut(obj_mut(function).get_mut("arguments").expect("arguments"));
    arr_mut(
        obj_mut(&mut arguments[4])
            .get_mut("requires")
            .expect("requires"),
    )
    .push(parse_value("\"read\""));
    assert_has_code(&document, "TIR-21");
}

#[test]
fn requires_non_canonical_right_order_is_rejected() {
    let mut document = base_document();
    let function = function_mut(&mut document);
    let arguments = arr_mut(obj_mut(function).get_mut("arguments").expect("arguments"));
    let requires = arr_mut(
        obj_mut(&mut arguments[4])
            .get_mut("requires")
            .expect("requires"),
    );
    let swapped = vec![parse_value("\"write\""), parse_value("\"read\"")];
    *requires = swapped;
    assert_has_code(&document, "TIR-21");
}

#[test]
fn byte_text_validates_and_rejects_bad_shapes() {
    let doc = base_and_push(&[
        r#"{"id":"v10","kind":"const","type":{"kind":"i64"},"value":65}"#.to_string(),
        r#"{"allocator":"al0","id":"v11","kind":"byte_text","n":"v10","region":"tmp","type":{"kind":"option","element":{"kind":"text"}}}"#.to_string(),
    ]);
    assert!(
        validate_document(&doc).is_empty(),
        "{:?}",
        validate_document(&doc)
    );
    // n must be i64.
    let bad_n = base_and_push(&[
        r#"{"allocator":"al0","id":"v11","kind":"byte_text","n":"v0","region":"tmp","type":{"kind":"option","element":{"kind":"text"}}}"#.to_string(),
    ]);
    assert_has_code(&bad_n, "TIR-22");
    // result must be option<text>.
    let bad_type = base_and_push(&[
        r#"{"id":"v10","kind":"const","type":{"kind":"i64"},"value":65}"#.to_string(),
        r#"{"allocator":"al0","id":"v11","kind":"byte_text","n":"v10","region":"tmp","type":{"kind":"text"}}"#.to_string(),
    ]);
    assert_has_code(&bad_type, "TIR-22");
    // allocator and region follow the allocating-primitive rule.
    let bad_region = base_and_push(&[
        r#"{"id":"v10","kind":"const","type":{"kind":"i64"},"value":65}"#.to_string(),
        r#"{"allocator":"al0","id":"v11","kind":"byte_text","n":"v10","region":"missing","type":{"kind":"option","element":{"kind":"text"}}}"#.to_string(),
    ]);
    assert_has_code(&bad_region, "TIR-22");
}

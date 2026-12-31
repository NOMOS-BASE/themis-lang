use std::collections::BTreeMap;

use themis_tir::{canonical_json, check_bytes, parse_json_strict, validate_document, Value};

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

fn metadata_mut(document: &mut Value) -> &mut Value {
    let module = obj_mut(document).get_mut("module").expect("module");
    obj_mut(module).get_mut("metadata").expect("metadata")
}

fn push_instruction(document: &mut Value, json: &str) {
    instructions_mut(document).push(parse_value(json));
}

fn all_primitives_document() -> Value {
    let mut document = base_document();
    for instruction in VALID_PRIMITIVES {
        push_instruction(&mut document, instruction);
    }
    document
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
fn positive_all_primitive_instructions_validate_and_roundtrip() {
    let document = all_primitives_document();
    let errors = validate_document(&document);
    assert!(errors.is_empty(), "{:?}", errors);
    let bytes = canonical_json(&document).expect("canonical JSON");
    let checked = check_bytes("primitive.json", &bytes).expect("check_bytes accepts document");
    let reparsed = parse_json_strict(&bytes).expect("canonical bytes parse");
    assert_eq!(reparsed, document);
    assert_eq!(checked.document, document);
    assert_eq!(checked.canonical_bytes, bytes);
}

#[test]
fn text_len_rejects_bytes_operand() {
    let mut document = base_document();
    push_instruction(
        &mut document,
        r#"{"id":"v5","kind":"text_len","text":"v1","type":{"kind":"i64"}}"#,
    );
    assert_has_code(&document, "TIR-22");
}

#[test]
fn text_len_rejects_non_i64_result() {
    let mut document = base_document();
    push_instruction(
        &mut document,
        r#"{"id":"v5","kind":"text_len","text":"v0","type":{"kind":"bool"}}"#,
    );
    assert_has_code(&document, "TIR-22");
}

#[test]
fn text_byte_at_rejects_non_option_result() {
    let mut document = base_document();
    push_instruction(
        &mut document,
        r#"{"id":"v6","index":"v2","kind":"text_byte_at","text":"v0","type":{"kind":"i64"}}"#,
    );
    assert_has_code(&document, "TIR-22");
}

#[test]
fn text_byte_at_rejects_non_i64_index() {
    let mut document = base_document();
    push_instruction(
        &mut document,
        r#"{"id":"v6","index":"v0","kind":"text_byte_at","text":"v0","type":{"element":{"kind":"i64"},"kind":"option"}}"#,
    );
    assert_has_code(&document, "TIR-22");
}

#[test]
fn text_slice_rejects_missing_allocator() {
    let mut document = base_document();
    push_instruction(
        &mut document,
        r#"{"end":"v2","id":"v7","kind":"text_slice","region":"tmp","start":"v2","text":"v0","type":{"element":{"kind":"text"},"kind":"option"}}"#,
    );
    assert_has_code(&document, "TIR-21");
}

#[test]
fn text_slice_rejects_unknown_region() {
    let mut document = base_document();
    push_instruction(
        &mut document,
        r#"{"allocator":"al0","end":"v2","id":"v7","kind":"text_slice","region":"missing","start":"v2","text":"v0","type":{"element":{"kind":"text"},"kind":"option"}}"#,
    );
    assert_has_code(&document, "TIR-22");
}

#[test]
fn text_slice_rejects_wrong_option_element() {
    let mut document = base_document();
    push_instruction(
        &mut document,
        r#"{"allocator":"al0","end":"v2","id":"v7","kind":"text_slice","region":"tmp","start":"v2","text":"v0","type":{"element":{"kind":"i64"},"kind":"option"}}"#,
    );
    assert_has_code(&document, "TIR-22");
}

#[test]
fn text_concat_rejects_non_text_operand() {
    let mut document = base_document();
    push_instruction(
        &mut document,
        r#"{"allocator":"al0","id":"v8","kind":"text_concat","left":"v1","region":"tmp","right":"v0","type":{"kind":"text"}}"#,
    );
    assert_has_code(&document, "TIR-22");
}

#[test]
fn bytes_len_rejects_text_operand() {
    let mut document = base_document();
    push_instruction(
        &mut document,
        r#"{"bytes":"v0","id":"v9","kind":"bytes_len","type":{"kind":"i64"}}"#,
    );
    assert_has_code(&document, "TIR-22");
}

#[test]
fn bytes_len_rejects_non_i64_result() {
    let mut document = base_document();
    push_instruction(
        &mut document,
        r#"{"bytes":"v1","id":"v9","kind":"bytes_len","type":{"kind":"bool"}}"#,
    );
    assert_has_code(&document, "TIR-22");
}

#[test]
fn bytes_get_rejects_non_i64_index() {
    let mut document = base_document();
    push_instruction(
        &mut document,
        r#"{"bytes":"v1","id":"v10","index":"v1","kind":"bytes_get","type":{"element":{"kind":"i64"},"kind":"option"}}"#,
    );
    assert_has_code(&document, "TIR-22");
}

#[test]
fn bytes_get_rejects_wrong_result_type() {
    let mut document = base_document();
    push_instruction(
        &mut document,
        r#"{"bytes":"v1","id":"v10","index":"v2","kind":"bytes_get","type":{"element":{"kind":"text"},"kind":"option"}}"#,
    );
    assert_has_code(&document, "TIR-22");
}

#[test]
fn bytes_slice_rejects_unknown_region() {
    let mut document = base_document();
    push_instruction(
        &mut document,
        r#"{"allocator":"al0","bytes":"v1","end":"v2","id":"v11","kind":"bytes_slice","region":"missing","start":"v2","type":{"element":{"kind":"bytes"},"kind":"option"}}"#,
    );
    assert_has_code(&document, "TIR-22");
}

#[test]
fn bytes_slice_rejects_missing_field() {
    let mut document = base_document();
    push_instruction(
        &mut document,
        r#"{"allocator":"al0","bytes":"v1","end":"v2","id":"v11","kind":"bytes_slice","region":"tmp","type":{"element":{"kind":"bytes"},"kind":"option"}}"#,
    );
    assert_has_code(&document, "TIR-21");
}

#[test]
fn bytes_concat_rejects_extra_field() {
    let mut document = base_document();
    push_instruction(
        &mut document,
        r#"{"allocator":"al0","extra":true,"id":"v12","kind":"bytes_concat","left":"v1","region":"tmp","right":"v1","type":{"kind":"bytes"}}"#,
    );
    assert_has_code(&document, "TIR-21");
}

#[test]
fn bytes_concat_rejects_non_bytes_operand() {
    let mut document = base_document();
    push_instruction(
        &mut document,
        r#"{"allocator":"al0","id":"v12","kind":"bytes_concat","left":"v0","region":"tmp","right":"v1","type":{"kind":"bytes"}}"#,
    );
    assert_has_code(&document, "TIR-22");
}

#[test]
fn int_bitwise_rejects_invalid_op_and_missing_op() {
    let mut document = base_document();
    push_instruction(
        &mut document,
        r#"{"id":"v13","kind":"int_bitwise","op":"nand","operands":["v2","v4"],"type":{"kind":"i64"}}"#,
    );
    assert_has_code(&document, "TIR-21");

    let mut missing_op = base_document();
    push_instruction(
        &mut missing_op,
        r#"{"id":"v13","kind":"int_bitwise","operands":["v2","v4"],"type":{"kind":"i64"}}"#,
    );
    assert_has_code(&missing_op, "TIR-21");
}

#[test]
fn int_bitwise_rejects_bad_arity() {
    let mut not_two = base_document();
    push_instruction(
        &mut not_two,
        r#"{"id":"v13","kind":"int_bitwise","op":"not","operands":["v2","v4"],"type":{"kind":"i64"}}"#,
    );
    assert_has_code(&not_two, "TIR-22");

    let mut xor_one = base_document();
    push_instruction(
        &mut xor_one,
        r#"{"id":"v13","kind":"int_bitwise","op":"xor","operands":["v2"],"type":{"kind":"i64"}}"#,
    );
    assert_has_code(&xor_one, "TIR-22");
}

#[test]
fn int_bitwise_rejects_non_i64_operand_and_result() {
    let mut non_i64 = base_document();
    push_instruction(
        &mut non_i64,
        r#"{"id":"v13","kind":"int_bitwise","op":"xor","operands":["v0","v4"],"type":{"kind":"i64"}}"#,
    );
    assert_has_code(&non_i64, "TIR-22");

    let mut bool_result = base_document();
    push_instruction(
        &mut bool_result,
        r#"{"id":"v13","kind":"int_bitwise","op":"xor","operands":["v2","v4"],"type":{"kind":"bool"}}"#,
    );
    assert_has_code(&bool_result, "TIR-22");
}

#[test]
fn metadata_recursion_budget_validates() {
    let mut document = base_document();
    obj_mut(metadata_mut(&mut document)).insert(
        "recursion_budget".to_string(),
        parse_value(r#"{"limit":1024,"source":"default"}"#),
    );
    assert!(validate_document(&document).is_empty());
}

#[test]
fn metadata_recursion_budget_rejects_bad_source_negative_limit_missing_source_and_extra_field() {
    for budget in [
        r#"{"limit":1024,"source":"bogus"}"#,
        r#"{"limit":-1,"source":"default"}"#,
        r#"{"limit":1024}"#,
        r#"{"limit":1024,"source":"default","extra":1}"#,
    ] {
        let mut document = base_document();
        obj_mut(metadata_mut(&mut document))
            .insert("recursion_budget".to_string(), parse_value(budget));
        assert_has_code(&document, "TIR-21");
    }
}

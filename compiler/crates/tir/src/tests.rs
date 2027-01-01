use std::collections::BTreeMap;

use themis_diag::DiagnosticCode;

use super::*;

const SAMPLE: &str = r#"{"canonical_form_version":"0.0.7","module":{"aliasing":"tree_borrows","declarations":[{"function_id":"f0","kind":"fn","name":"main","symbol_id":"sym.hello.main"}],"export_table":{"exports":[],"schema_version":"0.0.7"},"functions":[{"arguments":[{"id":"v0","name":"p0","type":{"kind":"i64"}}],"coverage":{"capabilities":"absent","effects":"absent","regions":"absent"},"display_name":"main","effects":[],"entry_block":"b0","generic_params":[],"id":"f0","regions":[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"const","type":{"kind":"i64"},"value":1},{"id":"v2","kind":"binop","op":"add","operands":["v0","v1"],"type":{"kind":"i64"}},{"id":"v3","kind":"let","name":"x","type":{"kind":"i64"},"value":"v2"}],"terminator":{"kind":"return","value":"v3"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}],"signature":{"params":[{"kind":"i64"}],"result":{"kind":"i64"}},"symbol_id":"sym.hello.main","visibility":"public"}],"generation_id":"gen-0001","metadata":{"compile_time_budgets":{"const_eval_fuel":{"limit":1000000,"source":"default"},"recursion_depth":{"limit":128,"source":"default"},"type_length":{"limit":1048576,"source":"default"}},"monomorphization_caps":{"build_time_seconds":{"limit":300,"source":"default"},"code_size_bytes":{"limit":67108864,"source":"default"},"instantiation_depth":{"limit":128,"source":"default"},"specializations_per_item":{"limit":1024,"source":"default"}},"specializations":[]},"module_id":"m.themis.fixture.hello","module_name":"hello"},"source_revision":"fixture:tir-01","tir_schema_version":"0.0.7"}"#;

const ENUM_SAMPLE: &str = r#"{"canonical_form_version":"0.0.7","module":{"aliasing":"tree_borrows","declarations":[{"generic_params":[],"kind":"enum","name":"color","symbol_id":"sym.enum.color","variants":[{"name":"red","payload":[]},{"name":"green","payload":[{"kind":"i64"}]}]},{"function_id":"f0","kind":"fn","name":"describe","symbol_id":"sym.enum.describe"}],"export_table":{"exports":[],"schema_version":"0.0.7"},"functions":[{"arguments":[],"coverage":{"capabilities":"absent","effects":"absent","regions":"absent"},"display_name":"describe","effects":[],"entry_block":"b0","generic_params":[],"id":"f0","regions":[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"const","type":{"kind":"i64"},"value":5},{"enum":"color","id":"v2","kind":"variant","payload":["v1"],"type":{"args":[],"kind":"enum","name":"color"},"variant":"green"}],"terminator":{"arms":[{"args":[],"pattern_kind":"variant","payload_count":0,"target":"b1","variant":"red"},{"args":[],"pattern_kind":"variant","payload_count":1,"target":"b2","variant":"green"}],"kind":"switch","scrutinee":"v2"}},{"id":"b1","instructions":[{"id":"v3","kind":"const","type":{"kind":"i64"},"value":0}],"terminator":{"kind":"return","value":"v3"}},{"id":"b2","instructions":[{"id":"v4","index":0,"kind":"variant_payload","scrutinee":"v2","type":{"kind":"i64"},"variant":"green"}],"terminator":{"kind":"return","value":"v4"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}],"signature":{"params":[],"result":{"kind":"i64"}},"symbol_id":"sym.enum.describe","visibility":"public"}],"generation_id":"gen-0001","metadata":{"compile_time_budgets":{"const_eval_fuel":{"limit":1000000,"source":"default"},"recursion_depth":{"limit":128,"source":"default"},"type_length":{"limit":1048576,"source":"default"}},"monomorphization_caps":{"build_time_seconds":{"limit":300,"source":"default"},"code_size_bytes":{"limit":67108864,"source":"default"},"instantiation_depth":{"limit":128,"source":"default"},"specializations_per_item":{"limit":1024,"source":"default"}},"specializations":[]},"module_id":"m.themis.fixture.enum","module_name":"enums"},"source_revision":"fixture:tir-08","tir_schema_version":"0.0.7"}"#;

fn sample_document() -> Value {
    parse_json_strict(SAMPLE.as_bytes()).unwrap()
}

fn enum_document() -> Value {
    parse_json_strict(ENUM_SAMPLE.as_bytes()).unwrap()
}

fn object(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in pairs {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::new();
    for byte in bytes {
        out.push_str(&format!("{:02x}", byte));
    }
    out
}

fn from_hex(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    assert_eq!(bytes.len() % 2, 0);
    let mut out = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let pair = std::str::from_utf8(&bytes[index..index + 2]).unwrap();
        out.push(u8::from_str_radix(pair, 16).unwrap());
        index += 2;
    }
    out
}

fn object_mut(value: &mut Value) -> &mut BTreeMap<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => panic!("expected object"),
    }
}

fn array_mut(value: &mut Value) -> &mut Vec<Value> {
    match value {
        Value::Array(items) => items,
        _ => panic!("expected array"),
    }
}

fn module_mut(document: &mut Value) -> &mut Value {
    object_mut(document).get_mut("module").unwrap()
}

fn functions_mut(document: &mut Value) -> &mut Vec<Value> {
    array_mut(
        object_mut(module_mut(document))
            .get_mut("functions")
            .unwrap(),
    )
}

fn first_function_mut(document: &mut Value) -> &mut Value {
    &mut functions_mut(document)[0]
}

fn first_instructions_mut(function: &mut Value) -> &mut Vec<Value> {
    let regions = array_mut(object_mut(function).get_mut("regions").unwrap());
    let region = &mut regions[0];
    let blocks = array_mut(object_mut(region).get_mut("blocks").unwrap());
    let block = &mut blocks[0];
    array_mut(object_mut(block).get_mut("instructions").unwrap())
}

fn first_block_mut(function: &mut Value) -> &mut Value {
    let regions = array_mut(object_mut(function).get_mut("regions").unwrap());
    let region = &mut regions[0];
    let blocks = array_mut(object_mut(region).get_mut("blocks").unwrap());
    &mut blocks[0]
}

fn first_terminator_mut(function: &mut Value) -> &mut Value {
    object_mut(first_block_mut(function))
        .get_mut("terminator")
        .unwrap()
}

fn declarations_mut(document: &mut Value) -> &mut Vec<Value> {
    array_mut(
        object_mut(module_mut(document))
            .get_mut("declarations")
            .unwrap(),
    )
}

fn metadata_mut(document: &mut Value) -> &mut Value {
    object_mut(module_mut(document))
        .get_mut("metadata")
        .unwrap()
}

fn parse_fragment(text: &str) -> Value {
    parse_json_strict(text.as_bytes()).unwrap()
}

fn has_code(errors: &[ValidationError], code: DiagnosticCode) -> bool {
    errors.iter().any(|error| error.code == code)
}

fn has_message(errors: &[ValidationError], code: DiagnosticCode, needle: &str) -> bool {
    errors
        .iter()
        .any(|error| error.code == code && error.message.contains(needle))
}

#[test]
fn jcs_key_order_and_no_whitespace() {
    let value = object(vec![
        ("b", Value::Int(1)),
        ("a", Value::Array(vec![Value::Int(2)])),
    ]);
    assert_eq!(canonical_json(&value).unwrap(), b"{\"a\":[2],\"b\":1}");
    assert_eq!(
        canonical_json(&Value::Array(vec![
            Value::Int(1),
            Value::Int(2),
            object(vec![(
                "k",
                Value::Array(vec![Value::Bool(true), Value::Bool(false)])
            )]),
        ]))
        .unwrap(),
        b"[1,2,{\"k\":[true,false]}]"
    );
    assert_eq!(
        canonical_json(&object(vec![
            ("a", Value::Int(1)),
            ("A", Value::Int(2)),
            ("b", Value::Int(3)),
        ]))
        .unwrap(),
        b"{\"A\":2,\"a\":1,\"b\":3}"
    );
}

#[test]
fn jcs_key_order_uses_utf16_code_units() {
    let value = object(vec![
        ("\u{ffff}", Value::Int(1)),
        ("\u{1f600}", Value::Int(2)),
    ]);
    let expected = "{\"\u{1f600}\":2,\"\u{ffff}\":1}".as_bytes();
    assert_eq!(canonical_json(&value).unwrap(), expected);
}

#[test]
fn jcs_string_escaping() {
    let value = object(vec![(
        "s",
        Value::String("q\"b\\c\n\u{0001}\u{00e9}".to_string()),
    )]);
    let expected = "{\"s\":\"q\\\"b\\\\c\\n\\u0001\u{00e9}\"}";
    assert_eq!(canonical_json(&value).unwrap(), expected.as_bytes());
}

#[test]
fn jcs_rejects_float_literal_and_tolerates_valid_json_whitespace() {
    assert!(parse_json_strict(b"{\"a\":1.0}").is_err());
    assert!(parse_json_strict(b"1e3").is_err());
    assert!(parse_json_strict(b"NaN").is_err());
    assert!(parse_json_strict(b"Infinity").is_err());
    let parsed = parse_json_strict(b" { \"a\" : 1 } ").unwrap();
    assert_eq!(canonical_json(&parsed).unwrap(), b"{\"a\":1}");
}

#[test]
fn parse_rejects_duplicates_lone_surrogates_and_out_of_range_integers() {
    assert!(parse_json_strict(b"{\"a\":1,\"a\":2}").is_err());
    assert!(parse_json_strict(b"\"\\ud800\"").is_err());
    assert!(parse_json_strict(b"\"\\udc00\"").is_err());
    assert_eq!(
        canonical_json(&parse_json_strict(b"\"\\ud83d\\ude00\"").unwrap()).unwrap(),
        "\"\u{1f600}\"".as_bytes()
    );
    assert!(parse_json_strict(b"9223372036854775808").is_err());
    assert!(parse_json_strict(b"-9223372036854775809").is_err());
}

#[test]
fn parse_rejects_excessive_nesting_without_stack_overflow() {
    // Untrusted request bodies reach this parser from the HTTP servers and
    // the LSP transport. Deeply nested arrays and objects must be a
    // deterministic error, never a native stack overflow.
    let mut deep_arrays = vec![b'['; 30_000];
    deep_arrays.extend(std::iter::repeat(b']').take(30_000));
    let error = parse_json_strict(&deep_arrays).expect_err("deep arrays must be rejected");
    assert!(error.0.contains("nesting depth"));

    let mut deep_objects = Vec::new();
    for _ in 0..30_000 {
        deep_objects.extend_from_slice(b"{\"a\":");
    }
    deep_objects.extend_from_slice(b"1");
    for _ in 0..30_000 {
        deep_objects.push(b'}');
    }
    let error = parse_json_strict(&deep_objects).expect_err("deep objects must be rejected");
    assert!(error.0.contains("nesting depth"));

    // A document below the declared limit still parses.
    let mut shallow = vec![b'['; 200];
    shallow.extend(std::iter::repeat(b']').take(200));
    assert!(parse_json_strict(&shallow).is_ok());
}

#[test]
fn integers_only_and_i64_bounds() {
    assert_eq!(
        canonical_json(&parse_json_strict(b"9223372036854775807").unwrap()).unwrap(),
        b"9223372036854775807"
    );
    assert_eq!(
        canonical_json(&parse_json_strict(b"-9223372036854775808").unwrap()).unwrap(),
        b"-9223372036854775808"
    );
    assert_eq!(canonical_json(&Value::Int(0)).unwrap(), b"0");
    assert_eq!(canonical_json(&Value::Int(-1)).unwrap(), b"-1");
    assert_eq!(
        canonical_json(&Value::Int(I64_MIN)).unwrap(),
        b"-9223372036854775808"
    );
    assert_eq!(
        canonical_json(&Value::Int(I64_MAX)).unwrap(),
        b"9223372036854775807"
    );
}

#[test]
fn cbor_vectors_match_reference_self_test() {
    let vectors: Vec<(Value, &str)> = vec![
        (Value::Int(0), "00"),
        (Value::Int(23), "17"),
        (Value::Int(24), "1818"),
        (Value::Int(255), "18ff"),
        (Value::Int(256), "190100"),
        (Value::Int(65536), "1a00010000"),
        (Value::Int(1i64 << 32), "1b0000000100000000"),
        (Value::Int(-1), "20"),
        (Value::Int(-24), "37"),
        (Value::Int(-25), "3818"),
        (Value::Bool(true), "f5"),
        (Value::Bool(false), "f4"),
        (Value::Null, "f6"),
        (Value::String(String::new()), "60"),
        (Value::String("a".to_string()), "6161"),
        (Value::Array(vec![Value::Int(1), Value::Int(2)]), "820102"),
        (
            object(vec![("b", Value::Int(1)), ("a", Value::Int(2))]),
            "a2616102616201",
        ),
        (
            object(vec![
                ("a", Value::Int(3)),
                ("b", Value::Int(1)),
                ("aa", Value::Int(2)),
            ]),
            "a361610361620162616102",
        ),
    ];
    for (value, expected) in vectors {
        let encoded = cbor_encode(&value).unwrap();
        assert_eq!(hex(&encoded), expected);
        assert_eq!(cbor_decode(&encoded).unwrap(), value);
    }
    assert_eq!(cbor_encode(&Value::Int(i64::MIN)).unwrap().len(), 9);
    assert_eq!(
        cbor_decode(&from_hex("3b7fffffffffffffff")).unwrap(),
        Value::Int(i64::MIN)
    );
}

#[test]
fn cbor_round_trip_nested_document() {
    let document = sample_document();
    let encoded = cbor_encode(&document).unwrap();
    let decoded = cbor_decode(&encoded).unwrap();
    assert_eq!(decoded, document);
    assert_eq!(cbor_encode(&decoded).unwrap(), encoded);
}

#[test]
fn strict_cbor_decode_rejects_defects() {
    let rejected = [
        "a2616101616102",
        "a2616201616102",
        "1817",
        "9f01ff",
        "c000",
        "f93c00",
        "fb3ff0000000000000",
        "420102",
        "a10102",
        "0000",
        "1900ff",
    ];
    for encoded in rejected {
        assert!(
            cbor_decode(&from_hex(encoded)).is_err(),
            "expected CBOR defect to be rejected: {}",
            encoded
        );
    }
}

#[test]
fn sha256_known_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(sha256(b"abc").len(), 32);
}

#[test]
fn validation_rules_and_codes() {
    assert!(validate_document(&sample_document()).is_empty());

    let mut missing_coverage = sample_document();
    object_mut(first_function_mut(&mut missing_coverage)).remove("coverage");
    let errors = validate_document(&missing_coverage);
    assert!(has_code(&errors, DiagnosticCode::Tir20));

    let mut unknown_field = sample_document();
    object_mut(first_function_mut(&mut unknown_field))
        .insert("unknown_field".to_string(), Value::Int(1));
    let errors = validate_document(&unknown_field);
    assert!(has_code(&errors, DiagnosticCode::Tir21));

    let mut unresolved_block = sample_document();
    object_mut(first_function_mut(&mut unresolved_block))
        .insert("entry_block".to_string(), Value::String("b9".to_string()));
    let errors = validate_document(&unresolved_block);
    assert!(has_code(&errors, DiagnosticCode::Tir22));

    let mut wrong_binop_type = sample_document();
    let instruction = parse_json_strict(
        br#"{"kind":"binop","id":"v4","op":"add","operands":["v0","v1"],"type":{"kind":"bool"}}"#,
    )
    .unwrap();
    first_instructions_mut(first_function_mut(&mut wrong_binop_type)).push(instruction);
    let errors = validate_document(&wrong_binop_type);
    assert!(has_code(&errors, DiagnosticCode::Tir22));

    let mut wrong_version = sample_document();
    object_mut(&mut wrong_version).insert(
        "tir_schema_version".to_string(),
        Value::String("0.0.1".to_string()),
    );
    let errors = validate_document(&wrong_version);
    assert!(has_code(&errors, DiagnosticCode::Tir21));
}

#[test]
fn hash_input_layout_and_version_binding() {
    let document = sample_document();
    let preimage = tir_hash_preimage(&document).unwrap();
    let mut manual = Vec::new();
    manual.extend_from_slice(b"themis-tir-hash-v0");
    manual.extend_from_slice(b"\x00\x00\x00\x050.0.7");
    manual.extend_from_slice(b"\x00\x00\x00\x050.0.7");
    manual.extend_from_slice(b"\x00\x00\x00\x0efixture:tir-01");
    manual.extend_from_slice(&cbor_encode(&document).unwrap());
    assert_eq!(preimage, manual);
    assert_eq!(DOMAIN_TAG.len(), 18);
    assert_eq!(length_prefix("ab").unwrap(), b"\x00\x00\x00\x02ab");

    let record = tir_hash_record(&document).unwrap();
    assert_eq!(record.canonicalization_version, "0.0.7");
    assert_eq!(record.hash_algorithm, HashAlgorithm::Sha256);
    assert_eq!(record.hash_algorithm.as_str(), "sha-256");
    assert_eq!(record.digest.len(), 64);
    assert!(record
        .digest
        .chars()
        .all(|ch| ch.is_ascii_digit() || ('a'..='f').contains(&ch)));
    assert_eq!(record.digest, sha256_hex(&manual));
    let value = record.to_value();
    let map = value.as_object().unwrap();
    assert_eq!(map.len(), 3);
    assert_eq!(
        map.get("hash_algorithm").and_then(Value::as_str),
        Some("sha-256")
    );
    assert_eq!(
        map.get("canonicalization_version").and_then(Value::as_str),
        Some("0.0.7")
    );

    let mut changed_version = document.clone();
    object_mut(&mut changed_version).insert(
        "tir_schema_version".to_string(),
        Value::String("0.0.1".to_string()),
    );
    assert_ne!(
        tir_hash_record(&changed_version).unwrap().digest,
        record.digest
    );

    let mut changed_revision = document.clone();
    object_mut(&mut changed_revision).insert(
        "source_revision".to_string(),
        Value::String("fixture:tir-01bis".to_string()),
    );
    assert_ne!(
        tir_hash_record(&changed_revision).unwrap().digest,
        record.digest
    );

    assert_eq!(HashAlgorithm::parse("blake3").unwrap().as_str(), "blake3");
    let blake3_error = tir_hash_record_with_algorithm(&document, "blake3").unwrap_err();
    assert!(blake3_error.0.contains("not implemented"));
    assert!(tir_hash_record_with_algorithm(&document, "md5").is_err());
    assert_eq!(
        digest_for_algorithm(b"abc", HashAlgorithm::Sha256).unwrap(),
        sha256_hex(b"abc")
    );
}

#[test]
fn negative_fixture_classification() {
    assert!(is_negative_fixture_name("TIR-N01.json"));
    assert!(is_negative_fixture_name("TIR-N02.json"));
    assert!(is_negative_fixture_name("TIR-N14.json"));
    assert!(is_negative_fixture_name("TIR-EXT-N01.json"));
    assert!(is_negative_fixture_name("TIR-EXT-N14.json"));
    assert!(!is_negative_fixture_name("TIR-01.json"));
    assert!(!is_negative_fixture_name("TIR-EXT-01.json"));
    assert!(!is_negative_fixture_name("TIR-28.json"));
    assert!(!is_negative_fixture_name("expected-tir-hashes.json"));
}

#[test]
fn check_bytes_accepts_canonical_and_rejects_non_canonical() {
    let document = sample_document();
    let canonical = canonical_json(&document).unwrap();
    let checked = check_bytes("sample.json", &canonical).unwrap();
    assert_eq!(checked.document, document);
    assert_eq!(checked.canonical_bytes, canonical);
    assert_eq!(checked.digest_record, tir_hash_record(&document).unwrap());

    let mut with_newline = canonical.clone();
    with_newline.push(b'\n');
    let error = check_bytes("sample.json", &with_newline).unwrap_err();
    assert_eq!(error.code, DiagnosticCode::Tir18);
    assert_eq!(error.span.start_byte, 0);
    assert_eq!(error.span.end_byte, with_newline.len() as u64);
}

// ---- schema 0.0.7 validation rules ---------------------------------------

#[test]
fn version_fields_must_be_003() {
    let mut document = sample_document();
    object_mut(&mut document).insert(
        "canonical_form_version".to_string(),
        Value::String("0.0.1".to_string()),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "unsupported version"
    ));
}

#[test]
fn unknown_type_kind_is_rejected() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document))
        .get_mut("signature")
        .map(|signature| {
            object_mut(signature).insert("result".to_string(), parse_fragment(r#"{"kind":"i32"}"#))
        });
    let errors = validate_document(&document);
    assert!(has_message(&errors, DiagnosticCode::Tir21, "type kind"));
}

#[test]
fn record_type_requires_unique_fields() {
    let mut document = sample_document();
    let mut function = first_function_mut(&mut document);
    object_mut(&mut function).insert(
        "arguments".to_string(),
        parse_fragment(
            r#"[{"id":"v0","name":"p0","type":{"kind":"record","fields":[{"name":"a","type":{"kind":"i64"}},{"name":"a","type":{"kind":"bool"}}]}}]"#,
        ),
    );
    object_mut(&mut function).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[{"kind":"record","fields":[{"name":"a","type":{"kind":"i64"}},{"name":"a","type":{"kind":"bool"}}]}],"result":{"kind":"i64"}}"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "duplicate field name"
    ));
}

#[test]
fn record_type_requires_non_empty_fields() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(r#"{"params":[],"result":{"kind":"record","fields":[]}}"#),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "non-empty array"
    ));
}

#[test]
fn array_type_size_must_be_positive() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[],"result":{"kind":"array","element":{"kind":"i64"},"size":0}}"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "expected integer in"
    ));
}

#[test]
fn tuple_type_requires_elements() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(r#"{"params":[],"result":{"kind":"tuple","elements":[]}}"#),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "non-empty array"
    ));
}

#[test]
fn borrow_type_requires_identifier_region() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[],"result":{"kind":"borrow","region":"9x","mutable":true,"target":{"kind":"i64"}}}"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "expected identifier"
    ));
}

#[test]
fn undeclared_generic_param_is_rejected() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "arguments".to_string(),
        parse_fragment(r#"[{"id":"v0","name":"p0","type":{"kind":"param","name":"T"}}]"#),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(r#"{"params":[{"kind":"param","name":"T"}],"result":{"kind":"i64"}}"#),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"let","name":"x","type":{"kind":"param","name":"T"},"value":"v0"}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[{"kind":"param","name":"T"}],"result":{"kind":"param","name":"T"}}"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "generic parameter"
    ));
}

#[test]
fn generic_params_reject_duplicates() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "generic_params".to_string(),
        parse_fragment(r#"[{"name":"T"},{"name":"T"}]"#),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "duplicate generic parameter"
    ));
}

#[test]
fn effects_reject_duplicates() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "effects".to_string(),
        parse_fragment(r#"["filesystem","filesystem"]"#),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "duplicate effect"
    ));
}

#[test]
fn module_requires_metadata() {
    let mut document = sample_document();
    object_mut(module_mut(&mut document)).remove("metadata");
    let errors = validate_document(&document);
    assert!(has_message(&errors, DiagnosticCode::Tir21, "metadata"));
}

#[test]
fn metadata_requires_all_budget_and_cap_fields() {
    let mut document = sample_document();
    object_mut(
        object_mut(metadata_mut(&mut document))
            .get_mut("monomorphization_caps")
            .unwrap(),
    )
    .get_mut("build_time_seconds")
    .map(|entry| object_mut(entry).remove("source"));
    let errors = validate_document(&document);
    assert!(has_message(&errors, DiagnosticCode::Tir21, "source"));
}

#[test]
fn metadata_source_must_be_closed_set() {
    let mut document = sample_document();
    object_mut(
        object_mut(metadata_mut(&mut document))
            .get_mut("compile_time_budgets")
            .unwrap(),
    )
    .get_mut("recursion_depth")
    .map(|entry| object_mut(entry).insert("source".to_string(), Value::String("env".to_string())));
    let errors = validate_document(&document);
    assert!(has_message(&errors, DiagnosticCode::Tir21, "closed set"));
}

#[test]
fn metadata_limit_must_be_non_negative() {
    let mut document = sample_document();
    object_mut(
        object_mut(metadata_mut(&mut document))
            .get_mut("compile_time_budgets")
            .unwrap(),
    )
    .get_mut("recursion_depth")
    .map(|entry| object_mut(entry).insert("limit".to_string(), Value::Int(-1)));
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "expected integer in"
    ));
}

#[test]
fn specializations_must_be_strictly_sorted() {
    let mut document = sample_document();
    // Add a generic function and two out-of-order specializations.
    let generic_fn = parse_fragment(
        r#"{"arguments":[{"id":"v0","name":"p0","type":{"kind":"param","name":"T"}}],"coverage":{"capabilities":"absent","effects":"absent","regions":"absent"},"display_name":"identity","effects":[],"entry_block":"b0","generic_params":[{"name":"T"}],"id":"f1","regions":[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"let","name":"x","type":{"kind":"param","name":"T"},"value":"v0"}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}],"signature":{"params":[{"kind":"param","name":"T"}],"result":{"kind":"param","name":"T"}},"symbol_id":"sym.generic.identity","visibility":"public"}"#,
    );
    functions_mut(&mut document).push(generic_fn);
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"function_id":"f1","kind":"fn","name":"identity","symbol_id":"sym.generic.identity"}"#,
    ));
    object_mut(metadata_mut(&mut document)).insert(
        "specializations".to_string(),
        parse_fragment(
            r#"[{"identity":"sym.generic.identity[i64]","symbol_id":"sym.generic.identity","type_args":[{"kind":"i64"}]},{"identity":"sym.generic.identity[bool]","symbol_id":"sym.generic.identity","type_args":[{"kind":"bool"}]}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "strict ascending"
    ));
}

#[test]
fn specialization_identity_must_match_rendered_type_args() {
    let mut document = sample_document();
    let generic_fn = parse_fragment(
        r#"{"arguments":[{"id":"v0","name":"p0","type":{"kind":"param","name":"T"}}],"coverage":{"capabilities":"absent","effects":"absent","regions":"absent"},"display_name":"identity","effects":[],"entry_block":"b0","generic_params":[{"name":"T"}],"id":"f1","regions":[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"let","name":"x","type":{"kind":"param","name":"T"},"value":"v0"}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}],"signature":{"params":[{"kind":"param","name":"T"}],"result":{"kind":"param","name":"T"}},"symbol_id":"sym.generic.identity","visibility":"public"}"#,
    );
    functions_mut(&mut document).push(generic_fn);
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"function_id":"f1","kind":"fn","name":"identity","symbol_id":"sym.generic.identity"}"#,
    ));
    object_mut(metadata_mut(&mut document)).insert(
        "specializations".to_string(),
        parse_fragment(
            r#"[{"identity":"sym.generic.identity<T>","symbol_id":"sym.generic.identity","type_args":[{"kind":"i64"}]}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(&errors, DiagnosticCode::Tir22, "expected"));
}

#[test]
fn specialization_symbol_must_resolve() {
    let mut document = sample_document();
    object_mut(metadata_mut(&mut document)).insert(
        "specializations".to_string(),
        parse_fragment(
            r#"[{"identity":"sym.missing[i64]","symbol_id":"sym.missing","type_args":[{"kind":"i64"}]}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "unresolved symbol"
    ));
}

#[test]
fn declaration_kind_closed_set_and_fn_resolution() {
    let mut document = sample_document();
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"kind":"module","name":"x","symbol_id":"sym.x"}"#,
    ));
    let errors = validate_document(&document);
    assert!(has_message(&errors, DiagnosticCode::Tir21, "closed set"));

    let mut document = sample_document();
    declarations_mut(&mut document)[0]
        .as_object()
        .map(|entry| entry.clone())
        .unwrap();
    object_mut(&mut declarations_mut(&mut document)[0])
        .insert("function_id".to_string(), Value::String("f7".to_string()));
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "unresolved function"
    ));
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "missing fn declaration"
    ));
}

#[test]
fn const_declaration_f64_value_must_be_canonical_string() {
    let mut document = sample_document();
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"budget":100,"kind":"const","name":"pi","symbol_id":"sym.const.pi","type":{"kind":"f64"},"value":"3.14"}"#,
    ));
    assert!(validate_document(&document).is_empty());
    let errors_doc = {
        let mut d = sample_document();
        declarations_mut(&mut d).push(parse_fragment(
            r#"{"budget":100,"kind":"const","name":"pi","symbol_id":"sym.const.pi","type":{"kind":"f64"},"value":"03.14"}"#,
        ));
        validate_document(&d)
    };
    assert!(has_message(
        &errors_doc,
        DiagnosticCode::Tir22,
        "canonical decimal"
    ));
}

#[test]
fn const_declaration_bytes_must_be_lowercase_hex() {
    let mut document = sample_document();
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"budget":100,"kind":"const","name":"magic","symbol_id":"sym.const.magic","type":{"kind":"bytes"},"value":"0A1B"}"#,
    ));
    let errors = validate_document(&document);
    assert!(has_message(&errors, DiagnosticCode::Tir22, "lowercase hex"));
}

#[test]
fn const_declaration_type_must_be_scalar() {
    let mut document = sample_document();
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"budget":100,"kind":"const","name":"bad","symbol_id":"sym.const.bad","type":{"kind":"slice","element":{"kind":"i64"}},"value":1}"#,
    ));
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "const values carry only"
    ));
}

#[test]
fn grant_capability_must_resolve() {
    let mut document = sample_document();
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"boundary":"bnd","capability":"net","kind":"grant","name":"g","symbol_id":"sym.grant.g"}"#,
    ));
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "unresolved capability"
    ));
}

#[test]
fn impl_trait_must_resolve() {
    let mut document = sample_document();
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"for_type":{"kind":"i64"},"generic_params":[],"kind":"impl","methods":[],"name":"imp","symbol_id":"sym.impl.imp","trait_name":"Show"}"#,
    ));
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "unresolved trait"
    ));
}

#[test]
fn export_kind_and_signature_rules() {
    let mut document = sample_document();
    object_mut(object_mut(module_mut(&mut document)).get_mut("export_table").unwrap()).insert(
        "exports".to_string(),
        parse_fragment(
            r#"[{"version":1,"kind":"const","symbol_id":"sym.x","export_name":"x","signature":{"params":[],"result":{"kind":"i64"}}}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "must be absent"
    ));

    let mut document = sample_document();
    object_mut(object_mut(module_mut(&mut document)).get_mut("export_table").unwrap()).insert(
        "exports".to_string(),
        parse_fragment(
            r#"[{"version":1,"kind":"fn","symbol_id":"sym.hello.main","export_name":"main","signature":{"params":[],"result":{"kind":"i64"}}}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "export signature does not match"
    ));
}

#[test]
fn instruction_kind_outside_closed_set_is_rejected() {
    let mut document = sample_document();
    first_instructions_mut(first_function_mut(&mut document)).push(parse_fragment(
        r#"{"kind":"jump","id":"v9","type":{"kind":"unit"}}"#,
    ));
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "instruction kind"
    ));
}

#[test]
fn binop_closed_operator_set_and_typing() {
    // pow is rejected
    let mut document = sample_document();
    first_instructions_mut(first_function_mut(&mut document)).push(parse_fragment(
        r#"{"id":"v9","kind":"binop","op":"pow","operands":["v0","v0"],"type":{"kind":"i64"}}"#,
    ));
    let errors = validate_document(&document);
    assert!(has_message(&errors, DiagnosticCode::Tir21, "closed set"));

    // rem requires i64 operands
    let mut document = sample_document();
    first_instructions_mut(first_function_mut(&mut document)).push(parse_fragment(
        r#"{"id":"v9","kind":"binop","op":"rem","operands":["v0","v1"],"type":{"kind":"i64"}}"#,
    ));
    assert!(validate_document(&document).is_empty());
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "arguments".to_string(),
        parse_fragment(r#"[{"id":"v0","name":"p0","type":{"kind":"f64"}}]"#),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(r#"{"params":[{"kind":"f64"}],"result":{"kind":"i64"}}"#),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"const","type":{"kind":"f64"},"value":"1.5"},{"id":"v2","kind":"binop","op":"rem","operands":["v0","v1"],"type":{"kind":"i64"}}],"terminator":{"kind":"return","value":"v2"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "rem takes two i64"
    ));
}

#[test]
fn load_atomic_requires_atomic_place_and_tier() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"load_atomic","tier":"relaxed","place":"v0","type":{"kind":"i64"}}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "place of atomic type"
    ));

    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "arguments".to_string(),
        parse_fragment(
            r#"[{"id":"v0","name":"p0","type":{"kind":"atomic","element":{"kind":"i64"}}}]"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[{"kind":"atomic","element":{"kind":"i64"}}],"result":{"kind":"i64"}}"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"load_atomic","tier":"fast","place":"v0","type":{"kind":"i64"}}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(&errors, DiagnosticCode::Tir21, "closed set"));
}

#[test]
fn store_atomic_and_cas_result_types() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "arguments".to_string(),
        parse_fragment(
            r#"[{"id":"v0","name":"p0","type":{"kind":"atomic","element":{"kind":"i64"}}}]"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[{"kind":"atomic","element":{"kind":"i64"}}],"result":{"kind":"unit"}}"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"const","type":{"kind":"i64"},"value":1},{"id":"v2","kind":"store_atomic","tier":"seq","place":"v0","value":"v1","type":{"kind":"i64"}}],"terminator":{"kind":"return","value":"v2"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "store_atomic yields unit"
    ));

    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "arguments".to_string(),
        parse_fragment(
            r#"[{"id":"v0","name":"p0","type":{"kind":"atomic","element":{"kind":"i64"}}}]"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[{"kind":"atomic","element":{"kind":"i64"}}],"result":{"kind":"i64"}}"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"const","type":{"kind":"i64"},"value":1},{"id":"v2","kind":"cas","tier":"seq","place":"v0","expected":"v1","desired":"v1","type":{"kind":"i64"}}],"terminator":{"kind":"return","value":"v2"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "cas yields bool"
    ));
}

#[test]
fn region_alloc_instruction_requires_matching_region() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(r#"{"params":[{"kind":"i64"}],"result":{"kind":"unit"}}"#),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"region_alloc","region":"r_a","allocator":"arena","type":{"kind":"unit"}}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(&errors, DiagnosticCode::Tir22, "region_alloc"));
}

#[test]
fn region_alloc_fields_only_on_region_alloc_kind() {
    let mut document = sample_document();
    let regions = array_mut(
        object_mut(first_function_mut(&mut document))
            .get_mut("regions")
            .unwrap(),
    );
    object_mut(&mut regions[0]).insert("name".to_string(), Value::String("r_a".to_string()));
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "allowed only for region_alloc"
    ));
}

#[test]
fn scope_region_requires_scope_name_on_first_block() {
    let mut document = sample_document();
    let regions = array_mut(
        object_mut(first_function_mut(&mut document))
            .get_mut("regions")
            .unwrap(),
    );
    object_mut(&mut regions[0]).insert("kind".to_string(), Value::String("scope".to_string()));
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "required on the first block of a scope region"
    ));

    let mut document = sample_document();
    let regions = array_mut(
        object_mut(first_function_mut(&mut document))
            .get_mut("regions")
            .unwrap(),
    );
    object_mut(&mut regions[0]).insert("kind".to_string(), Value::String("scope".to_string()));
    object_mut(&mut regions[0])
        .insert("policy".to_string(), Value::String("fail_fast".to_string()));
    object_mut(&mut regions[0]).insert(
        "timeout".to_string(),
        parse_fragment(r#"{"unit":"milliseconds","value":100}"#),
    );
    object_mut(&mut regions[0])
        .insert("cancel_token".to_string(), Value::String("tok".to_string()));
    let blocks = array_mut(object_mut(&mut regions[0]).get_mut("blocks").unwrap());
    object_mut(&mut blocks[0]).insert(
        "scope_name".to_string(),
        Value::String("critical".to_string()),
    );
    assert!(validate_document(&document).is_empty());
}

#[test]
fn unsupported_construct_only_allows_load_and_unload() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(r#"{"params":[{"kind":"i64"}],"result":{"kind":"unit"}}"#),
    );
    let mk = |construct: &str, source_text: &str| {
        let mut doc = document.clone();
        object_mut(first_function_mut(&mut doc)).insert(
            "regions".to_string(),
            parse_fragment(&format!(
                r#"[{{"blocks":[{{"id":"b0","instructions":[{{"id":"v1","kind":"unsupported_construct","construct":"{}","source_text":"{}","type":{{"kind":"unit"}}}}],"terminator":{{"kind":"return","value":"v1"}}}}],"coverage":{{"capabilities":"absent","effects":"absent"}},"id":"r0","kind":"function_body"}}]"#,
                construct, source_text
            )),
        );
        doc
    };
    assert!(validate_document(&mk("load", "load \\\"mod/path\\\"")).is_empty());
    assert!(validate_document(&mk("unload", "unload some_mod")).is_empty());
    let errors = validate_document(&mk("macro", "macro m"));
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "only for load and unload"
    ));
    let errors = validate_document(&mk("load", "load path"));
    assert!(has_message(&errors, DiagnosticCode::Tir22, "load"));
    let errors = validate_document(&mk("unload", "unload 9bad"));
    assert!(has_message(&errors, DiagnosticCode::Tir22, "unload"));
}

#[test]
fn switch_non_exhaustive_enum_requires_default() {
    let mut document = enum_document();
    let terminator = first_terminator_mut(first_function_mut(&mut document));
    let arms = array_mut(object_mut(terminator).get_mut("arms").unwrap());
    arms.pop();
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "default is required"
    ));
}

#[test]
fn switch_exhaustive_enum_rejects_default() {
    let mut document = enum_document();
    let terminator = first_terminator_mut(first_function_mut(&mut document));
    object_mut(terminator).insert(
        "default".to_string(),
        parse_fragment(r#"{"target":"b1","args":[]}"#),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "default must be absent when the match is exhaustive"
    ));
}

#[test]
fn switch_catch_all_and_default_conflict() {
    let mut document = enum_document();
    let terminator = first_terminator_mut(first_function_mut(&mut document));
    object_mut(terminator).insert(
        "default".to_string(),
        parse_fragment(r#"{"target":"b1","args":[]}"#),
    );
    let arms = array_mut(object_mut(terminator).get_mut("arms").unwrap());
    arms.clear();
    arms.push(parse_fragment(
        r#"{"pattern_kind":"wildcard","target":"b1","args":[]}"#,
    ));
    let errors = validate_document(&document);
    assert!(has_message(&errors, DiagnosticCode::Tir22, "catch-all"));
}

#[test]
fn switch_duplicate_variant_arm_and_payload_count() {
    let mut document = enum_document();
    let terminator = first_terminator_mut(first_function_mut(&mut document));
    let arms = array_mut(object_mut(terminator).get_mut("arms").unwrap());
    arms[1] = parse_fragment(
        r#"{"args":[],"pattern_kind":"variant","payload_count":1,"target":"b2","variant":"red"}"#,
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "duplicate arm for variant red"
    ));
    assert!(has_message(&errors, DiagnosticCode::Tir22, "payload arity"));
}

#[test]
fn switch_bool_patterns_require_both_arms() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[],"terminator":{"kind":"switch","scrutinee":"v0","arms":[{"pattern_kind":"bool","value":true,"target":"b0","args":["v0"]}]}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "arguments".to_string(),
        parse_fragment(r#"[{"id":"v0","name":"p0","type":{"kind":"bool"}}]"#),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(r#"{"params":[{"kind":"bool"}],"result":{"kind":"i64"}}"#),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "default is required"
    ));

    let mut complete = document.clone();
    let terminator = first_terminator_mut(first_function_mut(&mut complete));
    let arms = array_mut(object_mut(terminator).get_mut("arms").unwrap());
    arms.push(parse_fragment(
        r#"{"pattern_kind":"bool","value":false,"target":"b0","args":["v0"]}"#,
    ));
    let errors = validate_document(&complete);
    assert!(!has_message(&errors, DiagnosticCode::Tir22, "default"));
}

#[test]
fn edge_args_must_match_block_parameters() {
    let mut document = sample_document();
    // b0 branches to b1 which declares one parameter; pass zero args.
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[],"terminator":{"kind":"br","target":"b1","args":[]}},{"id":"b1","instructions":[],"params":[{"id":"v5","type":{"kind":"i64"}}],"terminator":{"kind":"return","value":"v5"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "declares 1 parameter"
    ));

    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"const","type":{"kind":"bool"},"value":true}],"terminator":{"kind":"br","target":"b1","args":["v1"]}},{"id":"b1","instructions":[],"params":[{"id":"v5","type":{"kind":"i64"}}],"terminator":{"kind":"return","value":"v5"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "does not match expected type"
    ));
}

#[test]
fn entry_block_must_not_declare_params() {
    let mut document = sample_document();
    object_mut(first_block_mut(first_function_mut(&mut document))).insert(
        "params".to_string(),
        parse_fragment(r#"[{"id":"v9","type":{"kind":"i64"}}]"#),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "entry block must not declare parameters"
    ));
}

#[test]
fn let_and_move_types_must_match_value() {
    let mut document = sample_document();
    let instruction = parse_fragment(
        r#"{"id":"v4","kind":"let","name":"y","type":{"kind":"bool"},"value":"v1"}"#,
    );
    first_instructions_mut(first_function_mut(&mut document)).push(instruction);
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "let type does not match"
    ));

    let mut document = sample_document();
    let instruction =
        parse_fragment(r#"{"id":"v4","kind":"move","value":"v1","type":{"kind":"bool"}}"#);
    first_instructions_mut(first_function_mut(&mut document)).push(instruction);
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "move type does not match"
    ));
}

#[test]
fn record_literal_and_field_rules() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[{"kind":"i64"}],"result":{"kind":"record","fields":[{"name":"a","type":{"kind":"i64"}}]}}"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"record_literal","fields":[{"name":"b","value":"v0"}],"type":{"kind":"record","fields":[{"name":"a","type":{"kind":"i64"}}]}},{"id":"v2","kind":"field","base":"v1","field":"missing","type":{"kind":"i64"}}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "does not match record type field name"
    ));
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "unknown record field"
    ));
}

#[test]
fn array_literal_size_and_type_rules() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[{"kind":"i64"}],"result":{"kind":"array","element":{"kind":"i64"},"size":3}}"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"array_literal","elements":["v0"],"element_type":{"kind":"bool"},"size":1,"type":{"kind":"array","element":{"kind":"i64"},"size":2}}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "array type size"
    ));
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "array element type"
    ));
}

#[test]
fn variant_payload_index_must_be_in_range() {
    let mut document = enum_document();
    let regions = array_mut(
        object_mut(first_function_mut(&mut document))
            .get_mut("regions")
            .unwrap(),
    );
    let blocks = array_mut(object_mut(&mut regions[0]).get_mut("blocks").unwrap());
    object_mut(&mut blocks[2]).insert("instructions".to_string(), parse_fragment(
        r#"[{"id":"v4","index":5,"kind":"variant_payload","scrutinee":"v2","type":{"kind":"i64"},"variant":"green"}]"#,
    ));
    let errors = validate_document(&document);
    assert!(has_message(&errors, DiagnosticCode::Tir22, "out of range"));
}

#[test]
fn generic_function_must_be_called_via_specialization() {
    let generic_fn = r#"{"arguments":[{"id":"v0","name":"p0","type":{"kind":"param","name":"T"}}],"coverage":{"capabilities":"absent","effects":"absent","regions":"absent"},"display_name":"identity","effects":[],"entry_block":"b0","generic_params":[{"name":"T"}],"id":"f1","regions":[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"let","name":"x","type":{"kind":"param","name":"T"},"value":"v0"}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}],"signature":{"params":[{"kind":"param","name":"T"}],"result":{"kind":"param","name":"T"}},"symbol_id":"sym.generic.identity","visibility":"public"}"#;
    let mut document = sample_document();
    functions_mut(&mut document).push(parse_fragment(generic_fn));
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"function_id":"f1","kind":"fn","name":"identity","symbol_id":"sym.generic.identity"}"#,
    ));
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"const","type":{"kind":"i64"},"value":1},{"id":"v2","kind":"binop","op":"add","operands":["v0","v1"],"type":{"kind":"i64"}},{"id":"v3","kind":"let","name":"x","type":{"kind":"i64"},"value":"v2"},{"id":"v9","kind":"call","callee":"f1","arguments":["v0"],"type":{"kind":"i64"}}],"terminator":{"kind":"return","value":"v3"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "specialization identity"
    ));
}

#[test]
fn specialization_call_checks_instantiated_signature() {
    let generic_fn = r#"{"arguments":[{"id":"v0","name":"p0","type":{"kind":"param","name":"T"}}],"coverage":{"capabilities":"absent","effects":"absent","regions":"absent"},"display_name":"identity","effects":[],"entry_block":"b0","generic_params":[{"name":"T"}],"id":"f1","regions":[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"let","name":"x","type":{"kind":"param","name":"T"},"value":"v0"}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}],"signature":{"params":[{"kind":"param","name":"T"}],"result":{"kind":"param","name":"T"}},"symbol_id":"sym.generic.identity","visibility":"public"}"#;
    let mut document = sample_document();
    functions_mut(&mut document).push(parse_fragment(generic_fn));
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"function_id":"f1","kind":"fn","name":"identity","symbol_id":"sym.generic.identity"}"#,
    ));
    object_mut(metadata_mut(&mut document)).insert(
        "specializations".to_string(),
        parse_fragment(
            r#"[{"identity":"sym.generic.identity[i64]","symbol_id":"sym.generic.identity","type_args":[{"kind":"i64"}]}]"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"const","type":{"kind":"i64"},"value":1},{"id":"v2","kind":"binop","op":"add","operands":["v0","v1"],"type":{"kind":"i64"}},{"id":"v3","kind":"call","callee":"sym.generic.identity[i64]","arguments":["v0"],"type":{"kind":"i64"}}],"terminator":{"kind":"return","value":"v3"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    assert!(validate_document(&document).is_empty());

    let mut document = enum_document();
    let generic_fn = parse_fragment(generic_fn);
    functions_mut(&mut document).push(generic_fn);
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"function_id":"f1","kind":"fn","name":"identity","symbol_id":"sym.generic.identity"}"#,
    ));
    object_mut(metadata_mut(&mut document)).insert(
        "specializations".to_string(),
        parse_fragment(
            r#"[{"identity":"sym.generic.identity[i64]","symbol_id":"sym.generic.identity","type_args":[{"kind":"i64"}]}]"#,
        ),
    );
    let regions = array_mut(
        object_mut(first_function_mut(&mut document))
            .get_mut("regions")
            .unwrap(),
    );
    let blocks = array_mut(object_mut(&mut regions[0]).get_mut("blocks").unwrap());
    object_mut(&mut blocks[0]).insert(
        "instructions".to_string(),
        parse_fragment(
            r#"[{"id":"v1","kind":"const","type":{"kind":"i64"},"value":5},{"enum":"color","id":"v2","kind":"variant","payload":["v1"],"type":{"args":[],"kind":"enum","name":"color"},"variant":"green"},{"id":"v3","kind":"call","callee":"sym.generic.identity[i64]","arguments":["v2"],"type":{"kind":"i64"}}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "does not match expected type"
    ));
}

#[test]
fn dispatch_requires_fn_export_name() {
    let mut document = sample_document();
    object_mut(object_mut(module_mut(&mut document)).get_mut("export_table").unwrap()).insert(
        "exports".to_string(),
        parse_fragment(
            r#"[{"version":1,"kind":"fn","symbol_id":"sym.hello.main","export_name":"main","signature":{"params":[{"kind":"i64"}],"result":{"kind":"i64"}}}]"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"dispatch","callee":"main","arguments":["v0"],"type":{"kind":"i64"}}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "coverage".to_string(),
        parse_fragment(
            r#"{"capabilities":"incomplete","effects":"incomplete","regions":"absent"}"#,
        ),
    );
    assert!(validate_document(&document).is_empty());

    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"dispatch","callee":"main","arguments":["v0"],"type":{"kind":"i64"}}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "unresolved function export"
    ));
}

#[test]
fn const_ref_resolves_const_declaration_and_type() {
    let mut clean = sample_document();
    declarations_mut(&mut clean).push(parse_fragment(
        r#"{"budget":100,"kind":"const","name":"limit","symbol_id":"sym.const.limit","type":{"kind":"i64"},"value":10}"#,
    ));
    object_mut(first_function_mut(&mut clean)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"const_ref","symbol":"sym.const.limit","type":{"kind":"i64"}}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    assert!(validate_document(&clean).is_empty());

    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"const_ref","symbol":"sym.missing","type":{"kind":"i64"}}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "unresolved const declaration"
    ));
}

#[test]
fn unary_not_requires_bool_operand_and_result() {
    let mut document = sample_document();
    let instruction = parse_fragment(
        r#"{"id":"v4","kind":"unary","op":"not","operand":"v1","type":{"kind":"i64"}}"#,
    );
    first_instructions_mut(first_function_mut(&mut document)).push(instruction);
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "unary not yields bool"
    ));
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "does not match expected type"
    ));
}

#[test]
fn tuple_and_atomic_instructions_check_result_types() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"tuple","elements":["v0"],"type":{"kind":"tuple","elements":[{"kind":"bool"}]}},{"id":"v2","kind":"atomic","value":"v0","type":{"kind":"atomic","element":{"kind":"bool"}}}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "does not match expected type"
    ));
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "atomic element does not match"
    ));
}

#[test]
fn borrow_instruction_matches_borrow_type_fields() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"borrow","region":"r0","mutable":true,"value":"v0","type":{"kind":"borrow","region":"r0","mutable":false,"target":{"kind":"i64"}}}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(r#"{"params":[{"kind":"i64"}],"result":{"kind":"borrow","region":"r0","mutable":true,"target":{"kind":"i64"}}}"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "region and mutability"
    ));
}

// ---- schema 0.0.7 record and match rules ---------------------------------

fn record_switch_document(arms: &str, field_instruction: &str) -> Value {
    let mut document = sample_document();
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"fields":[{"name":"num","type":{"kind":"i64"}},{"name":"tag","type":{"kind":"bool"}}],"generic_params":[],"kind":"record","name":"card","symbol_id":"sym.record.card"}"#,
    ));
    object_mut(first_function_mut(&mut document)).insert(
        "arguments".to_string(),
        parse_fragment(
            r#"[{"id":"v0","name":"c","type":{"fields":[{"name":"num","type":{"kind":"i64"}},{"name":"tag","type":{"kind":"bool"}}],"kind":"record"}}]"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[{"fields":[{"name":"num","type":{"kind":"i64"}},{"name":"tag","type":{"kind":"bool"}}],"kind":"record"}],"result":{"kind":"i64"}}"#,
        ),
    );
    let regions = r#"[{"blocks":[{"id":"b0","instructions":[],"terminator":{"kind":"switch","scrutinee":"v0","arms":ARMS}},{"id":"b1","instructions":[FIELD],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#;
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            &regions
                .replace("ARMS", arms)
                .replace("FIELD", field_instruction),
        ),
    );
    document
}

const RECORD_IRREFUTABLE_ARMS: &str = r#"[{"args":[],"fields":[{"name":"num","pattern":{"kind":"wildcard"}},{"name":"tag","pattern":{"kind":"wildcard"}}],"pattern_kind":"record","record_name":"card","target":"b1"}]"#;

const VALID_FIELD_INSTRUCTION: &str =
    r#"{"id":"v1","kind":"scrutinee_field","path":["num"],"scrutinee":"v0","type":{"kind":"i64"}}"#;

#[test]
fn match_0_0_3_argument_name_required() {
    let mut document = sample_document();
    let arguments = array_mut(
        object_mut(first_function_mut(&mut document))
            .get_mut("arguments")
            .unwrap(),
    );
    object_mut(&mut arguments[0]).remove("name");
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "missing required field name"
    ));
}

#[test]
fn match_0_0_3_argument_name_unique() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(r#"{"params":[{"kind":"i64"},{"kind":"i64"}],"result":{"kind":"i64"}}"#),
    );
    let arguments = array_mut(
        object_mut(first_function_mut(&mut document))
            .get_mut("arguments")
            .unwrap(),
    );
    arguments.push(parse_fragment(
        r#"{"id":"v9","name":"p0","type":{"kind":"i64"}}"#,
    ));
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "duplicate argument name p0"
    ));
}

#[test]
fn match_0_0_3_record_alias_name_requires_args() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[{"kind":"i64"}],"result":{"kind":"record","name":"box","fields":[{"name":"item","type":{"kind":"i64"}}]}}"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "name and args must be present together"
    ));
}

#[test]
fn match_0_0_3_record_alias_args_requires_name() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[{"kind":"i64"}],"result":{"kind":"record","args":[],"fields":[{"name":"item","type":{"kind":"i64"}}]}}"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "name and args must be present together"
    ));
}

#[test]
fn match_0_0_3_record_alias_must_resolve_declaration() {
    let mut document = sample_document();
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[{"kind":"i64"}],"result":{"kind":"record","name":"missing","args":[],"fields":[{"name":"item","type":{"kind":"i64"}}]}}"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "unresolved record declaration"
    ));
}

#[test]
fn match_0_0_3_record_alias_arity_matches_generics() {
    let mut document = sample_document();
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"fields":[{"name":"item","type":{"kind":"param","name":"T"}}],"generic_params":[{"name":"T"}],"kind":"record","name":"box","symbol_id":"sym.record.box"}"#,
    ));
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[{"kind":"i64"}],"result":{"kind":"record","name":"box","args":[],"fields":[{"name":"item","type":{"kind":"i64"}}]}}"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "argument count does not match record generic parameters"
    ));
}

#[test]
fn match_0_0_3_record_alias_fields_must_match_declaration() {
    let mut document = sample_document();
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"fields":[{"name":"item","type":{"kind":"param","name":"T"}}],"generic_params":[{"name":"T"}],"kind":"record","name":"box","symbol_id":"sym.record.box"}"#,
    ));
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[{"kind":"i64"}],"result":{"kind":"record","name":"box","args":[{"kind":"i64"}],"fields":[{"name":"item","type":{"kind":"bool"}}]}}"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "record alias structural fields do not match record declaration box"
    ));
}

#[test]
fn match_0_0_3_variant_payload_name_must_be_identifier() {
    let mut document = enum_document();
    let regions = array_mut(
        object_mut(first_function_mut(&mut document))
            .get_mut("regions")
            .unwrap(),
    );
    let blocks = array_mut(object_mut(&mut regions[0]).get_mut("blocks").unwrap());
    let instructions = array_mut(object_mut(&mut blocks[2]).get_mut("instructions").unwrap());
    object_mut(&mut instructions[0]).insert("name".to_string(), Value::String("9bad".to_string()));
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "expected identifier"
    ));
    assert!(errors.iter().any(|error| {
        error.code == DiagnosticCode::Tir21
            && error.path.ends_with(".name")
            && error.message.contains("expected identifier")
    }));
}

#[test]
fn match_0_0_3_record_arm_refutable_requires_default() {
    let arms = r#"[{"args":[],"fields":[{"name":"num","pattern":{"kind":"int","value":1}},{"name":"tag","pattern":{"kind":"wildcard"}}],"pattern_kind":"record","record_name":"card","target":"b1"}]"#;
    let document = record_switch_document(arms, VALID_FIELD_INSTRUCTION);
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "default is required"
    ));
}

#[test]
fn match_0_0_5_irrefutable_record_arm_with_wildcard_accepted() {
    let arms = r#"[{"args":[],"fields":[{"name":"num","pattern":{"kind":"ident","name":"k"}},{"name":"tag","pattern":{"kind":"wildcard"}}],"pattern_kind":"record","record_name":"card","target":"b1"},{"args":[],"pattern_kind":"wildcard","target":"b1"}]"#;
    let document = record_switch_document(arms, VALID_FIELD_INSTRUCTION);
    assert!(validate_document(&document).is_empty());
}

#[test]
fn match_0_0_3_nested_record_variant_pattern_accepts() {
    let mut document = sample_document();
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"fields":[{"name":"x","type":{"kind":"i64"}}],"generic_params":[],"kind":"record","name":"inner","symbol_id":"sym.record.inner"}"#,
    ));
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"fields":[{"name":"inner","type":{"fields":[{"name":"x","type":{"kind":"i64"}}],"kind":"record"}},{"name":"color","type":{"args":[],"kind":"enum","name":"color"}}],"generic_params":[],"kind":"record","name":"card","symbol_id":"sym.record.card"}"#,
    ));
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"generic_params":[],"kind":"enum","name":"color","symbol_id":"sym.enum.color","variants":[{"name":"red","payload":[]},{"name":"green","payload":[{"kind":"i64"}]}]}"#,
    ));
    object_mut(first_function_mut(&mut document)).insert(
        "arguments".to_string(),
        parse_fragment(
            r#"[{"id":"v0","name":"c","type":{"fields":[{"name":"inner","type":{"fields":[{"name":"x","type":{"kind":"i64"}}],"kind":"record"}},{"name":"color","type":{"args":[],"kind":"enum","name":"color"}}],"kind":"record"}}]"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[{"fields":[{"name":"inner","type":{"fields":[{"name":"x","type":{"kind":"i64"}}],"kind":"record"}},{"name":"color","type":{"args":[],"kind":"enum","name":"color"}}],"kind":"record"}],"result":{"kind":"i64"}}"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[],"terminator":{"arms":[{"args":[],"fields":[{"name":"inner","pattern":{"fields":[{"name":"x","pattern":{"kind":"ident","name":"n"}}],"kind":"record","record_name":"inner"}},{"name":"color","pattern":{"kind":"variant","payload":[{"kind":"int","value":3}],"payload_count":1,"variant":"green"}}],"pattern_kind":"record","record_name":"card","target":"b1"}],"default":{"args":[],"target":"b1"},"kind":"switch","scrutinee":"v0"}},{"id":"b1","instructions":[{"id":"v1","kind":"scrutinee_field","path":["inner","x"],"scrutinee":"v0","type":{"kind":"i64"}}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    assert!(validate_document(&document).is_empty());
}

#[test]
fn match_0_0_3_scrutinee_field_path_must_be_non_empty() {
    let field =
        r#"{"id":"v1","kind":"scrutinee_field","path":[],"scrutinee":"v0","type":{"kind":"i64"}}"#;
    let document = record_switch_document(RECORD_IRREFUTABLE_ARMS, field);
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "expected non-empty array"
    ));
}

#[test]
fn match_0_0_3_scrutinee_field_path_must_exist() {
    let field = r#"{"id":"v1","kind":"scrutinee_field","path":["missing"],"scrutinee":"v0","type":{"kind":"i64"}}"#;
    let document = record_switch_document(RECORD_IRREFUTABLE_ARMS, field);
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "does not exist in the record value type"
    ));
}

#[test]
fn match_0_0_3_scrutinee_field_type_must_match() {
    let field = r#"{"id":"v1","kind":"scrutinee_field","path":["num"],"scrutinee":"v0","type":{"kind":"bool"}}"#;
    let mut document = record_switch_document(RECORD_IRREFUTABLE_ARMS, field);
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[{"fields":[{"name":"num","type":{"kind":"i64"}},{"name":"tag","type":{"kind":"bool"}}],"kind":"record"}],"result":{"kind":"bool"}}"#,
        ),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "does not match the type of the field selected by path"
    ));
}

#[test]
fn match_0_0_3_rejects_older_schema_version() {
    let mut document = sample_document();
    object_mut(&mut document).insert(
        "tir_schema_version".to_string(),
        Value::String("0.0.2".to_string()),
    );
    object_mut(&mut document).insert(
        "canonical_form_version".to_string(),
        Value::String("0.0.2".to_string()),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "unsupported version"
    ));
}

#[test]
fn match_0_0_3_record_alias_substitution_and_structural_equality() {
    let mut document = sample_document();
    declarations_mut(&mut document).push(parse_fragment(
        r#"{"fields":[{"name":"item","type":{"kind":"param","name":"T"}}],"generic_params":[{"name":"T"}],"kind":"record","name":"box","symbol_id":"sym.record.box"}"#,
    ));
    object_mut(first_function_mut(&mut document)).insert(
        "arguments".to_string(),
        parse_fragment(
            r#"[{"id":"v0","name":"b","type":{"fields":[{"name":"item","type":{"kind":"i64"}}],"kind":"record"}}]"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[{"args":[{"kind":"i64"}],"fields":[{"name":"item","type":{"kind":"i64"}}],"kind":"record","name":"box"}],"result":{"kind":"i64"}}"#,
        ),
    );
    object_mut(first_function_mut(&mut document)).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"base":"v0","field":"item","id":"v1","kind":"field","type":{"kind":"i64"}}],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    assert!(validate_document(&document).is_empty());
}

// ---- schema 0.0.7 trait, impl and modifier rules -------------------------

fn trait_impl_document() -> Value {
    let mut document = sample_document();
    let parsed = parse_fragment(
        r#"[{"generic_params":[{"name":"t"}],"kind":"trait","methods":[{"effects":[],"name":"stamp","signature":{"params":[{"name":"item","type":{"kind":"param","name":"t"}}],"result":{"kind":"text"}}}],"name":"stamp","symbol_id":"sym.trait.stamp"},{"for_type":{"kind":"param","name":"t"},"generic_params":[{"name":"t"}],"kind":"impl","methods":["f0"],"name":"stamp_t","symbol_id":"sym.impl.stamp_t","trait_name":"stamp"},{"function_id":"f0","kind":"fn","name":"stamp","symbol_id":"sym.impl.stamp_t.stamp"}]"#,
    );
    *declarations_mut(&mut document) = match parsed {
        Value::Array(items) => items,
        _ => panic!("expected array"),
    };
    let function = first_function_mut(&mut document);
    object_mut(function).insert(
        "display_name".to_string(),
        Value::String("stamp".to_string()),
    );
    object_mut(function).insert(
        "arguments".to_string(),
        parse_fragment(r#"[{"id":"v0","name":"item","type":{"kind":"param","name":"t"}}]"#),
    );
    object_mut(function).insert(
        "signature".to_string(),
        parse_fragment(r#"{"params":[{"kind":"param","name":"t"}],"result":{"kind":"text"}}"#),
    );
    object_mut(function).insert("generic_params".to_string(), parse_fragment("[]"));
    object_mut(function).insert(
        "symbol_id".to_string(),
        Value::String("sym.impl.stamp_t.stamp".to_string()),
    );
    object_mut(function).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v1","kind":"const","type":{"kind":"text"},"value":"stamped"}],"params":[],"terminator":{"kind":"return","value":"v1"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    document
}

#[test]
fn trait_method_named_params_validate_cleanly() {
    let document = trait_impl_document();
    assert!(validate_document(&document).is_empty());
}

#[test]
fn trait_method_param_missing_name_rejected() {
    let mut document = trait_impl_document();
    let declarations = declarations_mut(&mut document);
    let method = &mut array_mut(object_mut(&mut declarations[0]).get_mut("methods").unwrap())[0];
    let signature = object_mut(object_mut(method).get_mut("signature").unwrap());
    let param = &mut array_mut(signature.get_mut("params").unwrap())[0];
    object_mut(param).remove("name");
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "missing required field name"
    ));
}

#[test]
fn trait_method_duplicate_param_name_rejected() {
    let mut document = trait_impl_document();
    let declarations = declarations_mut(&mut document);
    let method = &mut array_mut(object_mut(&mut declarations[0]).get_mut("methods").unwrap())[0];
    let signature = object_mut(object_mut(method).get_mut("signature").unwrap());
    let param = parse_fragment(r#"{"name":"item","type":{"kind":"param","name":"t"}}"#);
    array_mut(signature.get_mut("params").unwrap()).push(param);
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "duplicate trait method parameter name"
    ));
}

#[test]
fn trait_method_old_param_shape_rejected() {
    let mut document = trait_impl_document();
    let declarations = declarations_mut(&mut document);
    let method = &mut array_mut(object_mut(&mut declarations[0]).get_mut("methods").unwrap())[0];
    let signature = object_mut(object_mut(method).get_mut("signature").unwrap());
    *array_mut(signature.get_mut("params").unwrap()) =
        vec![parse_fragment(r#"[{"kind":"param","name":"t"}]"#)];
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "expected object"
    ));
}

#[test]
fn argument_modifiers_move_allocator_grant_valid() {
    for modifier in ["move", "allocator", "grant"] {
        let mut document = sample_document();
        let arguments = array_mut(
            object_mut(first_function_mut(&mut document))
                .get_mut("arguments")
                .unwrap(),
        );
        object_mut(&mut arguments[0])
            .insert("modifier".to_string(), Value::String(modifier.to_string()));
        assert!(
            validate_document(&document).is_empty(),
            "modifier {} must be accepted",
            modifier
        );
    }
}

#[test]
fn argument_modifier_borrow_rejected() {
    let mut document = sample_document();
    let arguments = array_mut(
        object_mut(first_function_mut(&mut document))
            .get_mut("arguments")
            .unwrap(),
    );
    object_mut(&mut arguments[0])
        .insert("modifier".to_string(), Value::String("borrow".to_string()));
    let errors = validate_document(&document);
    assert!(errors.iter().any(|error| {
        error.code == DiagnosticCode::Tir21
            && error.path.ends_with(".modifier")
            && error.message.contains("modifier value")
            && error.message.contains("is not in the closed set")
    }));
}

#[test]
fn impl_method_duplicate_generic_param_rejected() {
    let mut document = trait_impl_document();
    object_mut(first_function_mut(&mut document)).insert(
        "generic_params".to_string(),
        parse_fragment(r#"[{"name":"t"}]"#),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir21,
        "duplicate generic parameter"
    ));
}

#[test]
fn impl_method_own_generic_param_distinct_valid() {
    let mut document = trait_impl_document();
    let function = first_function_mut(&mut document);
    object_mut(function).insert(
        "generic_params".to_string(),
        parse_fragment(r#"[{"name":"u"}]"#),
    );
    object_mut(function).insert(
        "arguments".to_string(),
        parse_fragment(
            r#"[{"id":"v0","name":"item","type":{"kind":"param","name":"t"}},{"id":"v1","name":"extra","type":{"kind":"param","name":"u"}}]"#,
        ),
    );
    object_mut(function).insert(
        "signature".to_string(),
        parse_fragment(
            r#"{"params":[{"kind":"param","name":"t"},{"kind":"param","name":"u"}],"result":{"kind":"text"}}"#,
        ),
    );
    object_mut(function).insert(
        "regions".to_string(),
        parse_fragment(
            r#"[{"blocks":[{"id":"b0","instructions":[{"id":"v2","kind":"const","type":{"kind":"text"},"value":"both"}],"params":[],"terminator":{"kind":"return","value":"v2"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}]"#,
        ),
    );
    assert!(validate_document(&document).is_empty());
}

#[test]
fn impl_method_undeclared_generic_param_rejected() {
    let mut document = trait_impl_document();
    let function = first_function_mut(&mut document);
    object_mut(function).insert(
        "arguments".to_string(),
        parse_fragment(r#"[{"id":"v0","name":"item","type":{"kind":"param","name":"z"}}]"#),
    );
    object_mut(function).insert(
        "signature".to_string(),
        parse_fragment(r#"{"params":[{"kind":"param","name":"z"}],"result":{"kind":"text"}}"#),
    );
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "undeclared generic parameter"
    ));
}

#[test]
fn non_impl_function_does_not_inherit_impl_generic_scope() {
    let mut document = trait_impl_document();
    object_mut(first_function_mut(&mut document))
        .insert("generic_params".to_string(), parse_fragment("[]"));
    let declarations = declarations_mut(&mut document);
    let impl_decl = &mut declarations[1];
    object_mut(impl_decl).insert("methods".to_string(), parse_fragment("[]"));
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "undeclared generic parameter"
    ));
}

#[test]
fn older_schema_versions_0_0_3_and_0_0_4_rejected() {
    for version in ["0.0.3", "0.0.4"] {
        let mut document = sample_document();
        object_mut(&mut document).insert(
            "tir_schema_version".to_string(),
            Value::String(version.to_string()),
        );
        object_mut(&mut document).insert(
            "canonical_form_version".to_string(),
            Value::String(version.to_string()),
        );
        let errors = validate_document(&document);
        assert!(
            has_message(&errors, DiagnosticCode::Tir21, "unsupported version"),
            "version {} must be rejected",
            version
        );
    }
}

#[test]
fn switch_two_catch_all_wildcard_ident_arms_rejected() {
    let arms = r#"[{"args":[],"pattern_kind":"wildcard","target":"b1"},{"args":[],"pattern_kind":"ident","value":"k","target":"b1"}]"#;
    let document = record_switch_document(arms, VALID_FIELD_INSTRUCTION);
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "at most one catch-all wildcard/ident arm is allowed"
    ));
}

#[test]
fn switch_two_irrefutable_record_arms_rejected() {
    let arms = r#"[{"args":[],"fields":[{"name":"num","pattern":{"kind":"wildcard"}},{"name":"tag","pattern":{"kind":"wildcard"}}],"pattern_kind":"record","record_name":"card","target":"b1"},{"args":[],"fields":[{"name":"num","pattern":{"kind":"wildcard"}},{"name":"tag","pattern":{"kind":"wildcard"}}],"pattern_kind":"record","record_name":"card","target":"b1"}]"#;
    let document = record_switch_document(arms, VALID_FIELD_INSTRUCTION);
    let errors = validate_document(&document);
    assert!(has_message(
        &errors,
        DiagnosticCode::Tir22,
        "at most one irrefutable record arm is allowed"
    ));
}

#[test]
fn switch_irrefutable_record_arm_followed_by_wildcard_accepted() {
    let arms = r#"[{"args":[],"fields":[{"name":"num","pattern":{"kind":"wildcard"}},{"name":"tag","pattern":{"kind":"wildcard"}}],"pattern_kind":"record","record_name":"card","target":"b1"},{"args":[],"pattern_kind":"wildcard","target":"b1"}]"#;
    let document = record_switch_document(arms, VALID_FIELD_INSTRUCTION);
    assert!(validate_document(&document).is_empty());
}

#[test]
fn pipeline_diagnostic_renders_schema_1_1_envelope() {
    let bytes = b"{";
    let error = check_bytes("sample.json", bytes).unwrap_err();
    assert_eq!(error.schema_version, "1.2");
    assert_eq!(error.code, DiagnosticCode::Tir18);
    assert_eq!(error.category, themis_diag::Category::Tir);
    assert_eq!(error.severity, themis_diag::Severity::Error);
    assert_eq!(error.subject, None);
    assert_eq!(error.span.file, "sample.json");
    assert_eq!(error.span.start_line, 1);
    assert_eq!(error.span.start_col, 1);
    assert_eq!(error.span.end_byte, bytes.len() as u64);
    assert_eq!(
        error.rendered,
        themis_diag::rendered_text(
            error.code.as_str(),
            &error.span,
            &error.expected,
            &error.actual
        )
    );
    assert!(error
        .rendered
        .starts_with("line 1:1: TIR-18: expected canonical JCS bytes, found "));
    let json = error.to_json();
    assert!(json.contains("\"schema_version\":\"1.2\""));
    assert!(json.contains("\"category\":\"tir\""));
    assert!(json.contains("\"subject\":null"));
    assert!(json.contains("\"rendered\":\"line 1:1: TIR-18: expected canonical JCS bytes, found "));
    assert!(!json.contains('\n'));
}

// ---- schema 0.0.7 validation rules ---------------------------------------

fn spec_fixture(name: &str) -> Value {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../spec/tir/fixtures")
        .join(name);
    let bytes = std::fs::read(path).expect("fixture readable");
    parse_json_strict(&bytes).expect("fixture parses")
}

fn fixture_function(document: &Value, index: usize) -> &Value {
    &array_value(document.get("module").unwrap().get("functions").unwrap())[index]
}

fn array_value(value: &Value) -> &Vec<Value> {
    match value {
        Value::Array(items) => items,
        _ => panic!("expected array"),
    }
}

fn arm_failure_path(functions: &mut [Value]) -> &mut Value {
    let regions = array_mut(object_mut(&mut functions[0]).get_mut("regions").unwrap());
    let blocks = array_mut(object_mut(&mut regions[0]).get_mut("blocks").unwrap());
    let terminator = object_mut(&mut blocks[0]).get_mut("terminator").unwrap();
    let arms = array_mut(object_mut(terminator).get_mut("arms").unwrap());
    object_mut(&mut arms[1]).get_mut("failure_path").unwrap()
}

#[test]
fn schema_0_0_7_result_switch_fixture_validates() {
    let document = spec_fixture("TIR-45.json");
    assert!(validate_document(&document).is_empty());
    let function = fixture_function(&document, 0);
    let regions = array_value(function.get("regions").unwrap());
    let blocks = array_value(regions[0].get("blocks").unwrap());
    let arms = array_value(blocks[0].get("terminator").unwrap().get("arms").unwrap());
    assert_eq!(
        arms[0].get("pattern_kind").and_then(Value::as_str),
        Some("ok")
    );
    assert_eq!(arms[0].get("binding").and_then(Value::as_str), Some("n"));
    assert_eq!(
        arms[1].get("pattern_kind").and_then(Value::as_str),
        Some("err")
    );
    assert!(arms[1].get("failure_path").is_some());
}

#[test]
fn schema_0_0_7_option_switch_fixture_validates() {
    let document = spec_fixture("TIR-46.json");
    assert!(validate_document(&document).is_empty());
    let function = fixture_function(&document, 0);
    let regions = array_value(function.get("regions").unwrap());
    let blocks = array_value(regions[0].get("blocks").unwrap());
    let arms = array_value(blocks[0].get("terminator").unwrap().get("arms").unwrap());
    assert_eq!(
        arms[0].get("pattern_kind").and_then(Value::as_str),
        Some("some")
    );
    assert_eq!(
        arms[1].get("pattern_kind").and_then(Value::as_str),
        Some("none")
    );
}

#[test]
fn schema_0_0_7_failure_path_node_pairing_rejects_mismatched_path_id() {
    let mut document = spec_fixture("TIR-45.json");
    let failure = arm_failure_path(functions_mut(&mut document));
    object_mut(failure).insert(
        "path_id".to_string(),
        Value::String("p.f0.b0.other".to_string()),
    );
    let errors = validate_document(&document);
    assert!(has_code(&errors, DiagnosticCode::Tir22));
}

#[test]
fn schema_0_0_7_failure_arm_requires_failure_path_present() {
    let mut document = spec_fixture("TIR-45.json");
    let regions = array_mut(
        object_mut(&mut functions_mut(&mut document)[0])
            .get_mut("regions")
            .unwrap(),
    );
    let blocks = array_mut(object_mut(&mut regions[0]).get_mut("blocks").unwrap());
    let terminator = object_mut(&mut blocks[0]).get_mut("terminator").unwrap();
    let arms = array_mut(object_mut(terminator).get_mut("arms").unwrap());
    object_mut(&mut arms[1]).remove("failure_path");
    let errors = validate_document(&document);
    assert!(has_code(&errors, DiagnosticCode::Tir22));
}

#[test]
fn schema_0_0_7_result_option_pattern_scrutinee_type_agreement() {
    let errors = validate_document(&spec_fixture("TIR-N30.json"));
    assert!(has_code(&errors, DiagnosticCode::Tir22));
}

#[test]
fn schema_0_0_7_err_arm_without_failure_path_fixture_rejected() {
    let errors = validate_document(&spec_fixture("TIR-N31.json"));
    assert!(has_code(&errors, DiagnosticCode::Tir22));
}

#[test]
fn schema_0_0_7_payload_instruction_type_must_match_case() {
    let mut document = spec_fixture("TIR-45.json");
    let regions = array_mut(
        object_mut(&mut functions_mut(&mut document)[0])
            .get_mut("regions")
            .unwrap(),
    );
    let blocks = array_mut(object_mut(&mut regions[0]).get_mut("blocks").unwrap());
    let instructions = array_mut(object_mut(&mut blocks[1]).get_mut("instructions").unwrap());
    object_mut(&mut instructions[0]).insert(
        "type".to_string(),
        parse_json_strict(br#"{"kind":"text"}"#).unwrap(),
    );
    let errors = validate_document(&document);
    assert!(has_code(&errors, DiagnosticCode::Tir22));
}

#[test]
fn schema_0_0_7_propagate_relation_may_convert_error_type() {
    let document = spec_fixture("TIR-47.json");
    assert!(validate_document(&document).is_empty());
}

#[test]
fn schema_0_0_7_propagate_relation_mismatch_fixture_rejected() {
    let errors = validate_document(&spec_fixture("TIR-N29.json"));
    assert!(has_code(&errors, DiagnosticCode::Tir22));
}

#[test]
fn schema_0_0_7_propagate_and_convert_require_path_id() {
    let mut document = spec_fixture("TIR-41.json");
    let regions = array_mut(
        object_mut(&mut functions_mut(&mut document)[0])
            .get_mut("regions")
            .unwrap(),
    );
    let blocks = array_mut(object_mut(&mut regions[0]).get_mut("blocks").unwrap());
    let instructions = array_mut(object_mut(&mut blocks[0]).get_mut("instructions").unwrap());
    object_mut(&mut instructions[0]).remove("path_id");
    let errors = validate_document(&document);
    assert!(has_code(&errors, DiagnosticCode::Tir21));
}

#[test]
fn schema_0_0_7_region_handle_is_a_borrow_region() {
    let document = spec_fixture("TIR-48.json");
    assert!(validate_document(&document).is_empty());
}

#[test]
fn schema_0_0_7_low_level_function_and_incomplete_coverage() {
    let document = spec_fixture("TIR-49.json");
    assert!(validate_document(&document).is_empty());
    let function = fixture_function(&document, 1);
    assert_eq!(
        function.get("low_level").and_then(Value::as_bool),
        Some(true)
    );
    let coverage = function.get("coverage").unwrap();
    for field in ["effects", "capabilities", "regions"] {
        assert_eq!(
            coverage.get(field).and_then(Value::as_str),
            Some("incomplete")
        );
    }
}

#[test]
fn schema_0_0_7_low_level_function_requires_module_low_level_true() {
    let mut document = spec_fixture("TIR-49.json");
    object_mut(module_mut(&mut document)).remove("low_level");
    let errors = validate_document(&document);
    assert!(has_code(&errors, DiagnosticCode::Tir22));
}

#[test]
fn schema_0_0_7_module_low_level_true_requires_a_low_level_function() {
    let mut document = spec_fixture("TIR-49.json");
    object_mut(&mut functions_mut(&mut document)[1]).remove("low_level");
    let errors = validate_document(&document);
    assert!(has_code(&errors, DiagnosticCode::Tir22));
}

#[test]
fn schema_0_0_7_dispatch_requires_incomplete_coverage_fixture_rejected() {
    let errors = validate_document(&spec_fixture("TIR-N32.json"));
    assert!(has_code(&errors, DiagnosticCode::Tir20));
}

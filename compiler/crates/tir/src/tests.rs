use std::collections::BTreeMap;

use themis_diag::DiagnosticCode;

use super::*;

const SAMPLE: &str = r#"
{
  "tir_schema_version": "0.0.1",
  "canonical_form_version": "0.0.1",
  "source_revision": "fixture:self-test",
  "module": {
    "module_id": "m.self.test",
    "generation_id": "gen-0000",
    "export_table": {"schema_version": "0.0.1", "exports": []},
    "functions": [
      {
        "id": "f0",
        "symbol_id": "sym.self.main",
        "display_name": "main",
        "visibility": "public",
        "signature": {"params": [{"kind": "i64"}], "result": {"kind": "i64"}},
        "arguments": [{"id": "v0", "type": {"kind": "i64"}}],
        "entry_block": "b0",
        "regions": [
          {
            "id": "r0",
            "kind": "function_body",
            "blocks": [
              {
                "id": "b0",
                "instructions": [
                  {"kind": "const", "id": "v1", "type": {"kind": "i64"}, "value": 0}
                ],
                "terminator": {"kind": "return", "value": "v1"}
              }
            ],
            "coverage": {"effects": "absent", "capabilities": "absent"}
          }
        ],
        "coverage": {"effects": "absent", "capabilities": "absent"}
      }
    ]
  }
}
"#;

fn sample_document() -> Value {
    parse_json_strict(SAMPLE.as_bytes()).unwrap()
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

fn first_function_mut(document: &mut Value) -> &mut Value {
    let module = object_mut(document).get_mut("module").unwrap();
    let functions = array_mut(object_mut(module).get_mut("functions").unwrap());
    &mut functions[0]
}

fn first_instructions_mut(function: &mut Value) -> &mut Vec<Value> {
    let regions = array_mut(object_mut(function).get_mut("regions").unwrap());
    let region = &mut regions[0];
    let blocks = array_mut(object_mut(region).get_mut("blocks").unwrap());
    let block = &mut blocks[0];
    array_mut(object_mut(block).get_mut("instructions").unwrap())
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
    assert!(errors.iter().any(|e| e.code == DiagnosticCode::Tir20));

    let mut unknown_field = sample_document();
    object_mut(first_function_mut(&mut unknown_field))
        .insert("unknown_field".to_string(), Value::Int(1));
    let errors = validate_document(&unknown_field);
    assert!(errors.iter().any(|e| e.code == DiagnosticCode::Tir21));

    let mut unresolved_block = sample_document();
    object_mut(first_function_mut(&mut unresolved_block))
        .insert("entry_block".to_string(), Value::String("b9".to_string()));
    let errors = validate_document(&unresolved_block);
    assert!(errors.iter().any(|e| e.code == DiagnosticCode::Tir22));

    let mut wrong_binop_type = sample_document();
    let instruction = parse_json_strict(
        br#"{"kind":"binop","id":"v2","op":"add","operands":["v0","v1"],"type":{"kind":"bool"}}"#,
    )
    .unwrap();
    first_instructions_mut(first_function_mut(&mut wrong_binop_type)).push(instruction);
    let errors = validate_document(&wrong_binop_type);
    assert!(errors.iter().any(|e| e.code == DiagnosticCode::Tir22));

    let mut wrong_version = sample_document();
    object_mut(&mut wrong_version).insert(
        "tir_schema_version".to_string(),
        Value::String("0.0.2".to_string()),
    );
    let errors = validate_document(&wrong_version);
    assert!(errors.iter().any(|e| e.code == DiagnosticCode::Tir21));
}

#[test]
fn hash_input_layout_and_version_binding() {
    let document = sample_document();
    let preimage = tir_hash_preimage(&document).unwrap();
    let mut manual = Vec::new();
    manual.extend_from_slice(b"themis-tir-hash-v0");
    manual.extend_from_slice(b"\x00\x00\x00\x050.0.1");
    manual.extend_from_slice(b"\x00\x00\x00\x050.0.1");
    manual.extend_from_slice(b"\x00\x00\x00\x11fixture:self-test");
    manual.extend_from_slice(&cbor_encode(&document).unwrap());
    assert_eq!(preimage, manual);
    assert_eq!(DOMAIN_TAG.len(), 18);
    assert_eq!(length_prefix("ab").unwrap(), b"\x00\x00\x00\x02ab");

    let record = tir_hash_record(&document).unwrap();
    assert_eq!(record.canonicalization_version, "0.0.1");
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
        Some("0.0.1")
    );

    let mut changed_version = document.clone();
    object_mut(&mut changed_version).insert(
        "tir_schema_version".to_string(),
        Value::String("0.0.2".to_string()),
    );
    assert_ne!(
        tir_hash_record(&changed_version).unwrap().digest,
        record.digest
    );

    let mut changed_revision = document.clone();
    object_mut(&mut changed_revision).insert(
        "source_revision".to_string(),
        Value::String("fixture:self-test-2".to_string()),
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
    assert!(is_negative_fixture_name("TIR-N03.json"));
    assert!(!is_negative_fixture_name("TIR-01.json"));
    assert!(!is_negative_fixture_name("TIR-06.json"));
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
    assert_eq!(error.range.start_byte, 0);
    assert_eq!(error.range.end_byte, with_newline.len() as u64);
}

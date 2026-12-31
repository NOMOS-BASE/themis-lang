use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use themis_tir::{canonical_json, check_bytes, parse_json_strict, Value};

use crate::{diff, eval, generator, optimize_bytes, optimize_document};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../spec/tir/fixtures")
}

fn load_fixture(name: &str) -> Value {
    parse_json_strict(&fs::read(fixtures_dir().join(name)).unwrap()).unwrap()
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

fn s(text: &str) -> Value {
    Value::String(text.to_string())
}

fn ty(kind: &str) -> Value {
    let mut map = BTreeMap::new();
    map.insert("kind".to_string(), s(kind));
    Value::Object(map)
}

fn const_i64(id: &str, value: i64) -> Value {
    let mut map = BTreeMap::new();
    map.insert("kind".to_string(), s("const"));
    map.insert("id".to_string(), s(id));
    map.insert("type".to_string(), ty("i64"));
    map.insert("value".to_string(), Value::Int(value));
    Value::Object(map)
}

fn binop(id: &str, op: &str, left: &str, right: &str, type_kind: &str) -> Value {
    let mut map = BTreeMap::new();
    map.insert("kind".to_string(), s("binop"));
    map.insert("id".to_string(), s(id));
    map.insert("op".to_string(), s(op));
    map.insert(
        "operands".to_string(),
        Value::Array(vec![s(left), s(right)]),
    );
    map.insert("type".to_string(), ty(type_kind));
    Value::Object(map)
}

fn let_instruction(id: &str, name: &str, value: &str) -> Value {
    let mut map = BTreeMap::new();
    map.insert("kind".to_string(), s("let"));
    map.insert("id".to_string(), s(id));
    map.insert("name".to_string(), s(name));
    map.insert("type".to_string(), ty("i64"));
    map.insert("value".to_string(), s(value));
    Value::Object(map)
}

fn ret(value: &str) -> Value {
    let mut map = BTreeMap::new();
    map.insert("kind".to_string(), s("return"));
    map.insert("value".to_string(), s(value));
    Value::Object(map)
}

fn set_first_block(doc: &mut Value, instructions: Vec<Value>, terminator: Value) {
    let root = object_mut(doc);
    let module = object_mut(root.get_mut("module").unwrap());
    let functions = array_mut(module.get_mut("functions").unwrap());
    let f0 = object_mut(&mut functions[0]);
    let regions = array_mut(f0.get_mut("regions").unwrap());
    let region = object_mut(&mut regions[0]);
    let blocks = array_mut(region.get_mut("blocks").unwrap());
    let block = object_mut(&mut blocks[0]);
    block.insert("instructions".to_string(), Value::Array(instructions));
    block.insert("terminator".to_string(), terminator);
}

fn tir05_with(instructions: Vec<Value>, terminator: Value) -> Value {
    let mut doc = load_fixture("TIR-05.json");
    set_first_block(&mut doc, instructions, terminator);
    doc
}

fn tir06_with_binop(op: &str, left: i64, right: i64) -> Value {
    let mut doc = load_fixture("TIR-06.json");
    set_first_block(
        &mut doc,
        vec![
            const_i64("v1", left),
            const_i64("v3", right),
            binop("v2", op, "v1", "v3", "bool"),
        ],
        ret("v2"),
    );
    doc
}

fn first_block(doc: &Value) -> &Value {
    &doc.get("module")
        .unwrap()
        .get("functions")
        .unwrap()
        .as_array()
        .unwrap()[0]
        .get("regions")
        .unwrap()
        .as_array()
        .unwrap()[0]
        .get("blocks")
        .unwrap()
        .as_array()
        .unwrap()[0]
}

fn instructions_of(doc: &Value) -> &Vec<Value> {
    first_block(doc)
        .get("instructions")
        .unwrap()
        .as_array()
        .unwrap()
}

fn find_instruction<'a>(doc: &'a Value, id: &str) -> &'a Value {
    instructions_of(doc)
        .iter()
        .find(|instruction| instruction.get("id").and_then(Value::as_str) == Some(id))
        .unwrap()
}

fn eval_doc(doc: &Value) -> Vec<String> {
    eval::evaluate(&eval::document_to_vm(doc).unwrap()).unwrap()
}

fn contains_kind(value: &Value, kind: &str) -> bool {
    match value {
        Value::Object(map) => {
            if map.get("kind").and_then(Value::as_str) == Some(kind) {
                return true;
            }
            map.values().any(|item| contains_kind(item, kind))
        }
        Value::Array(items) => items.iter().any(|item| contains_kind(item, kind)),
        _ => false,
    }
}

#[test]
fn fold_add_sub_mul_constants() {
    let cases = [("add", 13i64), ("sub", -1), ("mul", 42)];
    for (op, expected) in cases {
        let doc = tir05_with(
            vec![
                const_i64("v0", 6),
                const_i64("v1", 7),
                binop("v2", op, "v0", "v1", "i64"),
            ],
            ret("v2"),
        );
        let output = optimize_document(&doc);
        let instructions = instructions_of(&output.document);
        assert_eq!(instructions.len(), 1);
        let v2 = find_instruction(&output.document, "v2");
        assert_eq!(v2.get("kind").and_then(Value::as_str), Some("const"));
        assert_eq!(v2.get("value").and_then(Value::as_i64), Some(expected));
        assert_eq!(output.metadata.folded_binops, 1);
        assert_eq!(
            eval_doc(&output.document),
            vec![format!("value:i64:{}", expected)]
        );
    }
}

#[test]
fn fold_eq_lt_constants() {
    let cases = [
        ("eq", 4, 4, true),
        ("eq", 4, 5, false),
        ("eq", 5, 5, true),
        ("lt", 4, 5, true),
        ("lt", 5, 5, false),
        ("lt", 5, 4, false),
    ];
    for (op, left, right, flag) in cases {
        let doc = tir06_with_binop(op, left, right);
        let output = optimize_document(&doc);
        let v2 = find_instruction(&output.document, "v2");
        assert_eq!(v2.get("kind").and_then(Value::as_str), Some("const"));
        assert_eq!(v2.get("value"), Some(&Value::Bool(flag)));
        assert_eq!(output.metadata.folded_binops, 1);
        let outcomes = eval_doc(&output.document);
        assert_eq!(outcomes.len(), 6);
        let expected = format!("value:bool:{}", flag);
        assert!(outcomes.iter().all(|outcome| outcome == &expected));
    }
}

#[test]
fn fold_overflow_not_folded_preserves_trap() {
    let doc = tir05_with(
        vec![
            const_i64("v0", i64::MAX),
            const_i64("v1", 1),
            binop("v2", "add", "v0", "v1", "i64"),
        ],
        ret("v2"),
    );
    let original_outcomes = eval_doc(&doc);
    let output = optimize_document(&doc);
    assert_eq!(output.metadata.folded_binops, 0);
    let v2 = find_instruction(&output.document, "v2");
    assert_eq!(v2.get("kind").and_then(Value::as_str), Some("binop"));
    let optimized_outcomes = eval_doc(&output.document);
    assert_eq!(original_outcomes, vec!["trap:VM-07".to_string()]);
    assert_eq!(optimized_outcomes, vec!["trap:VM-07".to_string()]);
}

#[test]
fn fold_mul_and_sub_overflow_not_folded() {
    let cases = [("mul", i64::MIN, -1), ("sub", i64::MIN, 1)];
    for (op, left, right) in cases {
        let doc = tir05_with(
            vec![
                const_i64("v0", left),
                const_i64("v1", right),
                binop("v2", op, "v0", "v1", "i64"),
            ],
            ret("v2"),
        );
        let output = optimize_document(&doc);
        assert_eq!(output.metadata.folded_binops, 0);
        let v2 = find_instruction(&output.document, "v2");
        assert_eq!(v2.get("kind").and_then(Value::as_str), Some("binop"));
        assert_eq!(eval_doc(&output.document), vec!["trap:VM-07".to_string()]);
    }
}

#[test]
fn dce_removes_unused_const() {
    let doc = tir05_with(
        vec![
            const_i64("v0", 42),
            const_i64("v1", 99),
            let_instruction("v2", "y", "v1"),
        ],
        ret("v0"),
    );
    let output = optimize_document(&doc);
    assert_eq!(output.metadata.eliminated_instructions, 2);
    let instructions = instructions_of(&output.document);
    assert_eq!(instructions.len(), 1);
    assert_eq!(
        instructions[0].get("id").and_then(Value::as_str),
        Some("v0")
    );
    assert_eq!(
        instructions[0].get("kind").and_then(Value::as_str),
        Some("const")
    );
    assert_eq!(eval_doc(&output.document), vec!["value:i64:42".to_string()]);
}

#[test]
fn dce_removes_unused_let_chain() {
    let doc = tir05_with(
        vec![
            const_i64("v0", 42),
            const_i64("v1", 5),
            let_instruction("v2", "a", "v1"),
            let_instruction("v3", "b", "v2"),
        ],
        ret("v0"),
    );
    let output = optimize_document(&doc);
    assert_eq!(output.metadata.eliminated_instructions, 3);
    let instructions = instructions_of(&output.document);
    assert_eq!(instructions.len(), 1);
    assert_eq!(
        instructions[0].get("id").and_then(Value::as_str),
        Some("v0")
    );
    assert_eq!(eval_doc(&output.document), vec!["value:i64:42".to_string()]);
}

#[test]
fn dce_keeps_cross_block_constants() {
    let doc = load_fixture("TIR-02.json");
    let original_outcomes = eval_doc(&doc);
    let output = optimize_document(&doc);
    assert_eq!(output.metadata.eliminated_instructions, 0);
    let blocks = output
        .document
        .get("module")
        .unwrap()
        .get("functions")
        .unwrap()
        .as_array()
        .unwrap()[0]
        .get("regions")
        .unwrap()
        .as_array()
        .unwrap()[0]
        .get("blocks")
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(blocks.len(), 3);
    assert_eq!(
        blocks[1]
            .get("terminator")
            .unwrap()
            .get("value")
            .and_then(Value::as_str),
        Some("v2")
    );
    assert_eq!(
        blocks[2]
            .get("terminator")
            .unwrap()
            .get("value")
            .and_then(Value::as_str),
        Some("v3")
    );
    let optimized_outcomes = eval_doc(&output.document);
    assert_eq!(optimized_outcomes, original_outcomes);
    assert!(optimized_outcomes.contains(&"value:i64:10".to_string()));
    assert!(optimized_outcomes.contains(&"value:i64:20".to_string()));
}

#[test]
fn dce_keeps_unused_trapping_binop() {
    let doc = tir05_with(
        vec![
            const_i64("v0", i64::MAX),
            const_i64("v1", 1),
            binop("v2", "add", "v0", "v1", "i64"),
            const_i64("v3", 7),
        ],
        ret("v3"),
    );
    let original_outcomes = eval_doc(&doc);
    let output = optimize_document(&doc);
    let v2 = find_instruction(&output.document, "v2");
    assert_eq!(v2.get("kind").and_then(Value::as_str), Some("binop"));
    let v3 = find_instruction(&output.document, "v3");
    assert_eq!(v3.get("kind").and_then(Value::as_str), Some("const"));
    assert_eq!(v3.get("value").and_then(Value::as_i64), Some(7));
    let optimized_outcomes = eval_doc(&output.document);
    assert_eq!(original_outcomes, vec!["trap:VM-07".to_string()]);
    assert_eq!(optimized_outcomes, vec!["trap:VM-07".to_string()]);
}

#[test]
fn dce_keeps_call_instruction() {
    let bytes = fs::read(fixtures_dir().join("TIR-03.json")).unwrap();
    let original = parse_json_strict(&bytes).unwrap();
    let output = optimize_bytes(&bytes).unwrap();
    let functions = output
        .document
        .get("module")
        .unwrap()
        .get("functions")
        .unwrap()
        .as_array()
        .unwrap();
    let f0_instructions = functions[0].get("regions").unwrap().as_array().unwrap()[0]
        .get("blocks")
        .unwrap()
        .as_array()
        .unwrap()[0]
        .get("instructions")
        .unwrap()
        .as_array()
        .unwrap();
    assert!(f0_instructions.iter().any(|instruction| {
        instruction.get("kind").and_then(Value::as_str) == Some("call")
            && instruction.get("id").and_then(Value::as_str) == Some("v1")
    }));
    let f1_instructions = functions[1].get("regions").unwrap().as_array().unwrap()[0]
        .get("blocks")
        .unwrap()
        .as_array()
        .unwrap()[0]
        .get("instructions")
        .unwrap()
        .as_array()
        .unwrap();
    assert!(f1_instructions.iter().any(|instruction| {
        instruction.get("kind").and_then(Value::as_str) == Some("binop")
            && instruction.get("id").and_then(Value::as_str) == Some("v2")
    }));
    let canonical = canonical_json(&output.document).unwrap();
    check_bytes("out", &canonical).unwrap();
    let original_outcomes = eval_doc(&original);
    let optimized_outcomes = eval_doc(&output.document);
    assert_eq!(original_outcomes, optimized_outcomes);
    assert_eq!(
        optimized_outcomes,
        vec![
            "value:i64:1".to_string(),
            "value:i64:2".to_string(),
            "value:i64:0".to_string(),
            "value:i64:8".to_string(),
            "trap:VM-07".to_string(),
            "value:i64:-9223372036854775807".to_string(),
        ]
    );
}

#[test]
fn unsupported_document_untouched() {
    for name in ["TIR-07.json", "TIR-16.json"] {
        let bytes = fs::read(fixtures_dir().join(name)).unwrap();
        let output = optimize_bytes(&bytes).unwrap();
        assert_eq!(canonical_json(&output.document).unwrap(), bytes);
        assert_eq!(output.metadata.supported_functions, 0);
        assert!(output.metadata.unsupported_functions >= 1);
        assert!(!output.metadata.changed());
    }
}

#[test]
fn unsupported_function_in_supported_module_untouched() {
    let bytes = fs::read(fixtures_dir().join("TIR-15.json")).unwrap();
    let output = optimize_bytes(&bytes).unwrap();
    assert_eq!(canonical_json(&output.document).unwrap(), bytes);
    assert!(output.metadata.unsupported_functions >= 1);
    assert!(!output.metadata.changed());
}

#[test]
fn br_terminator_is_outside_db01() {
    let bytes = fs::read(fixtures_dir().join("TIR-04.json")).unwrap();
    let output = optimize_bytes(&bytes).unwrap();
    assert_eq!(canonical_json(&output.document).unwrap(), bytes);
    assert_eq!(output.metadata.supported_functions, 0);
    assert!(output.metadata.unsupported_functions >= 1);
    assert!(!output.metadata.changed());
}

#[test]
fn cond_br_edge_with_block_args_is_outside_db01() {
    let mut doc = load_fixture("TIR-02.json");
    let root = object_mut(&mut doc);
    let module = object_mut(root.get_mut("module").unwrap());
    let functions = array_mut(module.get_mut("functions").unwrap());
    let f0 = object_mut(&mut functions[0]);
    let regions = array_mut(f0.get_mut("regions").unwrap());
    let region = object_mut(&mut regions[0]);
    let blocks = array_mut(region.get_mut("blocks").unwrap());
    let terminator = object_mut(object_mut(&mut blocks[0]).get_mut("terminator").unwrap());
    let then_edge = object_mut(terminator.get_mut("then").unwrap());
    then_edge.insert("args".to_string(), Value::Array(vec![s("v2")]));
    let bytes = canonical_json(&doc).unwrap();
    let output = optimize_bytes(&bytes).unwrap();
    assert_eq!(canonical_json(&output.document).unwrap(), bytes);
    assert_eq!(output.metadata.supported_functions, 0);
    assert!(output.metadata.unsupported_functions >= 1);
    assert!(!output.metadata.changed());
}

#[test]
fn cond_br_over_return_blocks_stays_supported() {
    let bytes = fs::read(fixtures_dir().join("TIR-02.json")).unwrap();
    let output = optimize_bytes(&bytes).unwrap();
    assert!(output.metadata.supported_functions >= 1);
    let canonical = canonical_json(&output.document).unwrap();
    check_bytes("out", &canonical).unwrap();
}

#[test]
fn optimize_deterministic() {
    for name in ["TIR-01.json", "TIR-03.json"] {
        let bytes = fs::read(fixtures_dir().join(name)).unwrap();
        let first = optimize_bytes(&bytes).unwrap();
        let second = optimize_bytes(&bytes).unwrap();
        let first_bytes = canonical_json(&first.document).unwrap();
        let second_bytes = canonical_json(&second.document).unwrap();
        assert_eq!(first_bytes, second_bytes);
        check_bytes("out", &first_bytes).unwrap();
    }
}

#[test]
fn optimized_valid_fixtures() {
    for name in [
        "TIR-01.json",
        "TIR-02.json",
        "TIR-03.json",
        "TIR-05.json",
        "TIR-06.json",
    ] {
        let bytes = fs::read(fixtures_dir().join(name)).unwrap();
        let output = optimize_bytes(&bytes).unwrap();
        let canonical = canonical_json(&output.document).unwrap();
        check_bytes("out", &canonical).unwrap();
    }
}

#[test]
fn metadata_contains_pass_identity() {
    let bytes = fs::read(fixtures_dir().join("TIR-01.json")).unwrap();
    let output = optimize_bytes(&bytes).unwrap();
    let metadata = output.metadata.to_json();
    let map = metadata.as_object().unwrap();
    assert_eq!(map.get("pass_id").and_then(Value::as_str), Some("tir-opt"));
    assert_eq!(
        map.get("pass_version").and_then(Value::as_str),
        Some("0.1.0")
    );
    assert_eq!(
        map.get("preservation_contract").and_then(Value::as_str),
        Some("themis.preservation_contract.v1")
    );
    assert_eq!(
        map.get("contract_id").and_then(Value::as_str),
        Some("PRES-CONTRACT-TIR-OPT-01")
    );
    assert_eq!(
        map.get("defined_behaviour_subset").and_then(Value::as_str),
        Some("DB-0.1")
    );
    assert_eq!(
        map.get("tir_schema_version").and_then(Value::as_str),
        Some("0.0.8")
    );
    assert_eq!(map.get("changed").and_then(Value::as_bool), Some(false));
}

#[test]
fn eval_trap_and_value_outcomes() {
    let doc = load_fixture("TIR-05.json");
    assert_eq!(eval_doc(&doc), vec!["value:i64:42".to_string()]);
    let overflow = tir05_with(
        vec![
            const_i64("v0", i64::MAX),
            const_i64("v1", 1),
            binop("v2", "add", "v0", "v1", "i64"),
        ],
        ret("v2"),
    );
    assert_eq!(eval_doc(&overflow), vec!["trap:VM-07".to_string()]);
}

#[test]
fn differential_corpus_clean() {
    let result = diff::run_frozen_corpus(&fixtures_dir(), false).unwrap();
    assert_eq!(result.defect_count, 0);
    assert_eq!(result.cases, 49);
    assert_eq!(result.unsupported_count, 44);
    let record = result.record.as_object().unwrap();
    assert_eq!(
        record.get("result").and_then(Value::as_str),
        Some("no_disagreement")
    );
    assert_eq!(
        record.get("run_kind").and_then(Value::as_str),
        Some("frozen_corpus")
    );
    assert_eq!(
        record.get("seeds"),
        Some(&Value::Array(vec![Value::Int(1)]))
    );
    let keys = [
        "schema_version",
        "canonicalization_version",
        "record_kind",
        "run_id",
        "run_kind",
        "pass_id",
        "pass_version",
        "mechanism",
        "corpus_id",
        "corpus_digest",
        "input_source",
        "generator_id",
        "generator_version",
        "defined_behaviour_subset",
        "seeds",
        "duration_ms",
        "cases",
        "defect_count",
        "unsupported_count",
        "oracle",
        "output_digest",
        "environment",
        "limitations",
        "result",
    ];
    for key in keys {
        assert!(record.contains_key(key), "missing key {}", key);
    }
    assert_eq!(record.get("generator_id"), Some(&Value::Null));
    assert_eq!(record.get("generator_version"), Some(&Value::Null));
    let oracle = record.get("oracle").unwrap().as_object().unwrap();
    for key in [
        "evaluator_id",
        "evaluator_version",
        "vm_path",
        "native_path",
        "tir_schema_version",
    ] {
        assert!(oracle.contains_key(key), "missing oracle key {}", key);
    }
}

#[test]
fn differential_corpus_inject_detects_defect() {
    let result = diff::run_frozen_corpus(&fixtures_dir(), true).unwrap();
    assert!(result.defect_count > 0);
    assert!(!result.defects.is_empty());
    let record = result.record.as_object().unwrap();
    assert_eq!(
        record.get("result").and_then(Value::as_str),
        Some("disagreement")
    );
    assert!(record.get("defect_count").and_then(Value::as_i64).unwrap() > 0);
    assert!(result
        .defects
        .iter()
        .any(|defect| defect.detail.contains("mismatch")));
}

#[test]
fn differential_fuzz_inject_detects_defect() {
    let result = diff::run_fuzz(50, 1, true).unwrap();
    assert!(result.defect_count > 0);
    assert_eq!(
        result.record.get("result").and_then(Value::as_str),
        Some("disagreement")
    );
}

#[test]
fn fuzz_generator_reproducible() {
    let first = generator::generate(7, 25);
    let second = generator::generate(7, 25);
    assert_eq!(first, second);
    let first_bytes: Vec<Vec<u8>> = first
        .iter()
        .map(|doc| canonical_json(doc).unwrap())
        .collect();
    let second_bytes: Vec<Vec<u8>> = second
        .iter()
        .map(|doc| canonical_json(doc).unwrap())
        .collect();
    assert_eq!(first_bytes, second_bytes);
    let other = generator::generate(8, 25);
    assert!(other != first);
}

#[test]
fn fuzz_generated_documents_validate() {
    let documents = generator::generate(1, 100);
    let mut has_binop = false;
    let mut has_cond_br = false;
    for (index, document) in documents.iter().enumerate() {
        let canonical = canonical_json(document).unwrap();
        check_bytes(&format!("case-{}", index), &canonical).unwrap();
        if contains_kind(document, "binop") {
            has_binop = true;
        }
        if contains_kind(document, "cond_br") {
            has_cond_br = true;
        }
    }
    assert!(has_binop);
    assert!(has_cond_br);
}

#[test]
fn fuzz_run_clean() {
    let result = diff::run_fuzz(150, 1, false).unwrap();
    assert_eq!(result.defect_count, 0);
    assert_eq!(result.unsupported_count, 0);
    assert_eq!(result.cases, 150);
    let record = result.record.as_object().unwrap();
    assert_eq!(
        record.get("run_kind").and_then(Value::as_str),
        Some("differential_fuzz")
    );
    assert_eq!(
        record.get("input_source").and_then(Value::as_str),
        Some("subset_generator")
    );
    assert_eq!(
        record.get("generator_id").and_then(Value::as_str),
        Some("themis-tir-opt.subset-generator")
    );
    assert_eq!(
        record.get("generator_version").and_then(Value::as_str),
        Some("0.1.0")
    );
    assert_eq!(
        record.get("seeds"),
        Some(&Value::Array(vec![Value::Int(1)]))
    );
    assert_eq!(
        record.get("result").and_then(Value::as_str),
        Some("no_disagreement")
    );
}

#[test]
fn fuzz_report_run_id_and_shapes() {
    let result = diff::run_fuzz(3, 2966, false).unwrap();
    let record = result.record.as_object().unwrap();
    assert_eq!(
        record.get("run_id").and_then(Value::as_str),
        Some("PRES-RUN-TIR-OPT-FUZZ-3-S2966")
    );
    assert_eq!(
        record.get("corpus_id").and_then(Value::as_str),
        Some("tir-opt-fuzz-cases3-seed2966")
    );
}

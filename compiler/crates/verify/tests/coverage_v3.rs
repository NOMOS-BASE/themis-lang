//! Rule-level conformance tests for obligations v3: moved-value ownership,
//! closed-match exhaustiveness, ABI/module contract, required capability
//! rights, the 0.0.9 allocating byte primitives and indirect calls.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use themis_tir::{canonical_json, parse_json_strict, Value};
use themis_verify::{check_proof, evaluate, verify_bytes, Verdict, VerificationReport};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../spec/tir/fixtures")
}

fn verify_fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/verify/fixtures")
}

fn load_fixture(name: &str) -> Value {
    let bytes = fs::read(fixtures_dir().join(name)).expect("fixture bytes");
    parse_json_strict(&bytes).expect("fixture parses")
}

fn load_verify_fixture(name: &str) -> Value {
    let bytes = fs::read(verify_fixtures_dir().join(name)).expect("verify fixture bytes");
    parse_json_strict(&bytes).expect("verify fixture parses")
}

fn to_bytes(document: &Value) -> Vec<u8> {
    canonical_json(document).expect("canonical JSON")
}

fn report_for(document: &Value) -> VerificationReport {
    verify_bytes(&to_bytes(document))
}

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

fn module_mut(document: &mut Value) -> &mut Value {
    obj_mut(document).get_mut("module").expect("module")
}

fn func_mut(document: &mut Value, index: usize) -> &mut Value {
    let module = module_mut(document);
    let functions = arr_mut(obj_mut(module).get_mut("functions").expect("functions"));
    &mut functions[index]
}

fn region_mut<'a>(function: &'a mut Value, index: usize) -> &'a mut Value {
    let regions = arr_mut(obj_mut(function).get_mut("regions").expect("regions"));
    &mut regions[index]
}

fn block_mut<'a>(function: &'a mut Value, region: usize, block: usize) -> &'a mut Value {
    let region = region_mut(function, region);
    let blocks = arr_mut(obj_mut(region).get_mut("blocks").expect("blocks"));
    &mut blocks[block]
}

fn instructions_mut(function: &mut Value, region: usize, block: usize) -> &mut Vec<Value> {
    let block = block_mut(function, region, block);
    arr_mut(
        obj_mut(block)
            .get_mut("instructions")
            .expect("instructions"),
    )
}

fn set_return(function: &mut Value, region: usize, block: usize, value_id: &str) {
    let terminator = obj_mut(block_mut(function, region, block))
        .get_mut("terminator")
        .expect("terminator");
    obj_mut(terminator).insert("value".to_string(), Value::String(value_id.to_string()));
}

fn switch_mut(function: &mut Value, region: usize, block: usize) -> &mut Value {
    obj_mut(block_mut(function, region, block))
        .get_mut("terminator")
        .expect("terminator")
}

fn assert_proven(report: &VerificationReport, obligation: &str, rule: &str) {
    assert_eq!(report.verdict, Verdict::Pass);
    assert_eq!(report.obligation_status(obligation), Some("pass"));
    assert!(
        report.claims.iter().any(|claim| {
            claim.obligation_id == obligation
                && claim.rule_id == rule
                && claim.verdict == "proven_static"
                && claim.proof.is_some()
        }),
        "expected proven claim {} in {:?}",
        rule,
        report.claims
    );
}

fn assert_fail(document: &Value, expected: &str) {
    let report = report_for(document);
    assert_eq!(
        report.verdict,
        Verdict::Fail {
            code: expected.to_string()
        },
        "claims: {:?}",
        report.claims
    );
    assert!(
        report
            .claims
            .iter()
            .any(|claim| claim.verdict == "failed" && claim.rule_id == expected),
        "expected failed claim {}",
        expected
    );
}

fn assert_eval_fail(document: &Value, expected: &str) {
    let report = evaluate(document, None);
    assert!(
        report
            .claims
            .iter()
            .any(|claim| claim.verdict == "failed" && claim.rule_id == expected),
        "expected failed {} in {:?}",
        expected,
        report.claims
    );
}

fn assert_obligation_unknown(report: &VerificationReport, obligation: &str, rule: &str) {
    assert_eq!(report.obligation_status(obligation), Some("unknown"));
    assert!(
        report.claims.iter().any(|claim| {
            claim.obligation_id == obligation
                && claim.rule_id == rule
                && claim.verdict == "unknown"
                && claim.reason.is_some()
        }),
        "expected unknown {}/{} in {:?}",
        obligation,
        rule,
        report.claims
    );
}

// --- VR-OWN: moved values --------------------------------------------------

fn moved_document(use_moved_result: bool) -> Value {
    let mut document = load_fixture("TIR-01.json");
    let function = func_mut(&mut document, 0);
    instructions_mut(function, 0, 0).push(parse_value(
        r#"{"id":"v4","kind":"move","type":{"kind":"i64"},"value":"v3"}"#,
    ));
    set_return(function, 0, 0, if use_moved_result { "v4" } else { "v3" });
    document
}

#[test]
fn own_moved_result_used_once_is_proven() {
    let report = report_for(&moved_document(true));
    assert_proven(&report, "VR-OWN", "OWN-LINEAR-DISCIPLINE");
}

#[test]
fn own_use_after_move_fails() {
    assert_fail(&moved_document(false), "OWN-USE-AFTER-MOVE");
}

// --- VR-EXH: closed-match exhaustiveness ----------------------------------

#[test]
fn exh_proven_on_closed_matches() {
    for name in [
        "TIR-08.json",
        "TIR-26.json",
        "TIR-30.json",
        "TIR-31.json",
        "TIR-32.json",
        "TIR-36.json",
        "TIR-44.json",
        "TIR-45.json",
        "TIR-46.json",
    ] {
        let report = verify_bytes(&fs::read(fixtures_dir().join(name)).expect("fixture"));
        assert_proven(&report, "VR-EXH", "EXH-MATCH-DISCIPLINE");
    }
}

#[test]
fn exh_pattern_kind_mismatch_fails() {
    let mut document = load_fixture("TIR-30.json");
    let switch = switch_mut(func_mut(&mut document, 0), 0, 0);
    let arms = arr_mut(obj_mut(switch).get_mut("arms").expect("arms"));
    obj_mut(&mut arms[0]).insert(
        "pattern_kind".to_string(),
        Value::String("variant".to_string()),
    );
    assert_eval_fail(&document, "EXH-PATTERN-KIND");
}

#[test]
fn exh_missing_closed_variant_fails() {
    let mut document = load_fixture("TIR-32.json");
    let switch = switch_mut(func_mut(&mut document, 0), 0, 0);
    arr_mut(obj_mut(switch).get_mut("arms").expect("arms")).pop();
    assert_eval_fail(&document, "EXH-CLOSED-COVERAGE");
}

#[test]
fn exh_default_on_exhaustive_match_fails() {
    let mut document = load_fixture("TIR-32.json");
    let switch = switch_mut(func_mut(&mut document, 0), 0, 0);
    obj_mut(switch).insert(
        "default".to_string(),
        parse_value(r#"{"target":"b1","args":[]}"#),
    );
    assert_eval_fail(&document, "EXH-DEFAULT-DISPOSITION");
}

#[test]
fn exh_partial_closed_match_with_default_is_proven() {
    let mut document = load_fixture("TIR-32.json");
    let switch = switch_mut(func_mut(&mut document, 0), 0, 0);
    {
        let arms = arr_mut(obj_mut(switch).get_mut("arms").expect("arms"));
        arms.pop();
    }
    obj_mut(switch).insert(
        "default".to_string(),
        parse_value(r#"{"target":"b2","args":[]}"#),
    );
    let report = report_for(&document);
    assert_proven(&report, "VR-EXH", "EXH-MATCH-DISCIPLINE");
}

#[test]
fn exh_missing_default_on_open_match_fails() {
    let mut document = load_fixture("TIR-31.json");
    let switch = switch_mut(func_mut(&mut document, 0), 0, 0);
    obj_mut(switch).remove("default");
    assert_eval_fail(&document, "EXH-DEFAULT-DISPOSITION");
}

#[test]
fn exh_duplicate_arms_fail() {
    let mut document = load_fixture("TIR-32.json");
    let switch = switch_mut(func_mut(&mut document, 0), 0, 0);
    let arms = arr_mut(obj_mut(switch).get_mut("arms").expect("arms"));
    obj_mut(&mut arms[1]).insert("variant".to_string(), Value::String("stop".to_string()));
    assert_eval_fail(&document, "EXH-ARM-UNIQUE");
}

#[test]
fn exh_misattributed_payload_binding_fails() {
    let mut document = load_fixture("TIR-45.json");
    let switch = switch_mut(func_mut(&mut document, 0), 0, 0);
    let arms = arr_mut(obj_mut(switch).get_mut("arms").expect("arms"));
    obj_mut(&mut arms[1]).insert("binding".to_string(), Value::String("n".to_string()));
    assert_eval_fail(&document, "EXH-PAYLOAD-ATTRIBUTION");
}

#[test]
fn exh_payload_reading_a_different_scrutinee_fails_through_verify() {
    let result_type = r#"{"error":{"kind":"text"},"kind":"result","ok":{"kind":"i64"}}"#;
    let mut document = load_fixture("TIR-45.json");
    let function = func_mut(&mut document, 0);
    instructions_mut(function, 0, 0).push(parse_value(&format!(
        r#"{{"id":"v8","kind":"let","name":"alias","type":{},"value":"v0"}}"#,
        result_type
    )));
    let payload = obj_mut(&mut instructions_mut(function, 0, 1)[0]);
    assert_eq!(payload.get("kind").and_then(Value::as_str), Some("payload"));
    payload.insert("scrutinee".to_string(), Value::String("v8".to_string()));
    assert_fail(&document, "EXH-PAYLOAD-ATTRIBUTION");
}

// --- VR-ABI: ABI and module contract --------------------------------------

#[test]
fn abi_proven_on_export_fixtures() {
    for name in ["TIR-05.json", "TIR-19.json", "TIR-22.json", "TIR-49.json"] {
        let report = verify_bytes(&fs::read(fixtures_dir().join(name)).expect("fixture"));
        assert_proven(&report, "VR-ABI", "ABI-CONTRACT-DISCIPLINE");
    }
}

#[test]
fn abi_entry_accepts_the_fixed_unit_i64_signature() {
    let mut document = load_fixture("TIR-05.json");
    let exports = arr_mut(
        obj_mut(
            obj_mut(module_mut(&mut document))
                .get_mut("export_table")
                .unwrap(),
        )
        .get_mut("exports")
        .unwrap(),
    );
    obj_mut(&mut exports[0]).insert(
        "export_name".to_string(),
        Value::String("themis_main".to_string()),
    );
    let report = report_for(&document);
    assert_proven(&report, "VR-ABI", "ABI-CONTRACT-DISCIPLINE");
}

#[test]
fn abi_entry_rejects_non_unit_signature() {
    let mut document = load_fixture("TIR-01.json");
    let module = module_mut(&mut document);
    let exports = arr_mut(
        obj_mut(obj_mut(module).get_mut("export_table").unwrap())
            .get_mut("exports")
            .unwrap(),
    );
    exports.push(parse_value(
        r#"{"export_name":"themis_main","kind":"fn","signature":{"params":[{"kind":"i64"}],"result":{"kind":"i64"}},"symbol_id":"sym.hello.main","version":1}"#,
    ));
    assert_fail(&document, "ABI-ENTRY-SIGNATURE");
}

#[test]
fn abi_entry_shape_requires_fn_kind() {
    let mut document = load_fixture("TIR-22.json");
    let exports = arr_mut(
        obj_mut(
            obj_mut(module_mut(&mut document))
                .get_mut("export_table")
                .unwrap(),
        )
        .get_mut("exports")
        .unwrap(),
    );
    for export in exports.iter_mut() {
        if export.get("kind").and_then(Value::as_str) == Some("const") {
            obj_mut(export).insert(
                "export_name".to_string(),
                Value::String("themis_main".to_string()),
            );
        }
    }
    assert_fail(&document, "ABI-ENTRY-SHAPE");
}

#[test]
fn abi_exported_function_must_be_public() {
    let mut document = load_fixture("TIR-05.json");
    obj_mut(func_mut(&mut document, 0)).insert(
        "visibility".to_string(),
        Value::String("private".to_string()),
    );
    assert_fail(&document, "ABI-EXPORT-VISIBILITY");
}

#[test]
fn abi_capability_export_requires_grant_boundary() {
    let mut document = load_fixture("TIR-22.json");
    let declarations = arr_mut(
        obj_mut(module_mut(&mut document))
            .get_mut("declarations")
            .expect("declarations"),
    );
    declarations
        .retain(|declaration| declaration.get("kind").and_then(Value::as_str) != Some("grant"));
    assert_fail(&document, "ABI-CAPABILITY-GRANT");
}

#[test]
fn abi_export_signature_mismatch_is_evaluated_independently() {
    let mut document = load_fixture("TIR-22.json");
    let exports = arr_mut(
        obj_mut(
            obj_mut(module_mut(&mut document))
                .get_mut("export_table")
                .unwrap(),
        )
        .get_mut("exports")
        .unwrap(),
    );
    let signature = obj_mut(&mut exports[0])
        .get_mut("signature")
        .expect("signature");
    obj_mut(signature).insert("result".to_string(), parse_value(r#"{"kind":"i64"}"#));
    assert_eval_fail(&document, "ABI-EXPORT-RESOLUTION");
}

#[test]
fn abi_dispatch_target_is_rechecked() {
    let mut document = load_fixture("TIR-19.json");
    let functions = arr_mut(
        obj_mut(module_mut(&mut document))
            .get_mut("functions")
            .expect("functions"),
    );
    let mut mutated = false;
    for function in functions.iter_mut() {
        let regions = arr_mut(obj_mut(function).get_mut("regions").expect("regions"));
        for region in regions.iter_mut() {
            let blocks = arr_mut(obj_mut(region).get_mut("blocks").expect("blocks"));
            for block in blocks.iter_mut() {
                let instructions = arr_mut(
                    obj_mut(block)
                        .get_mut("instructions")
                        .expect("instructions"),
                );
                for instruction in instructions.iter_mut() {
                    if instruction.get("kind").and_then(Value::as_str) == Some("dispatch") {
                        obj_mut(instruction).insert(
                            "callee".to_string(),
                            Value::String("missing_export".to_string()),
                        );
                        mutated = true;
                    }
                }
            }
        }
    }
    assert!(mutated, "TIR-19 has a dispatch instruction");
    assert_eval_fail(&document, "ABI-DISPATCH-TARGET");
}

#[test]
fn abi_module_identity_is_rechecked() {
    let mut document = load_fixture("TIR-05.json");
    obj_mut(module_mut(&mut document))
        .insert("module_id".to_string(), Value::String(String::new()));
    assert_eval_fail(&document, "ABI-MODULE-CONTRACT");
}

// --- VR-CAP: required grant rights ----------------------------------------

fn cap_rights_document(derive_rights: &str) -> Value {
    let template = r#"{
      "canonical_form_version":"0.0.9",
      "module":{
        "module_id":"m.cap.rights",
        "generation_id":"gen-0001",
        "module_name":"cap_rights",
        "aliasing":"tree_borrows",
        "export_table":{"schema_version":"0.0.9","exports":[]},
        "declarations":[
          {"kind":"capability","name":"fs","symbol_id":"sym.cap.fs","class":"filesystem"},
          {"kind":"grant","name":"grant_fs","symbol_id":"sym.grant.fs","capability":"fs","boundary":"entry"},
          {"kind":"fn","name":"caller","symbol_id":"sym.caller","function_id":"f0"},
          {"kind":"fn","name":"callee","symbol_id":"sym.callee","function_id":"f1"}
        ],
        "metadata":{
          "compile_time_budgets":{"const_eval_fuel":{"limit":1000000,"source":"default"},"recursion_depth":{"limit":128,"source":"default"},"type_length":{"limit":1048576,"source":"default"}},
          "monomorphization_caps":{"build_time_seconds":{"limit":300,"source":"default"},"code_size_bytes":{"limit":67108864,"source":"default"},"instantiation_depth":{"limit":128,"source":"default"},"specializations_per_item":{"limit":1024,"source":"default"}},
          "specializations":[]
        },
        "functions":[
          {
            "id":"f0","symbol_id":"sym.caller","display_name":"caller","visibility":"public",
            "entry_block":"b0","generic_params":[],"lifetime_params":[],
            "arguments":[{"id":"v0","name":"cap","type":{"kind":"capability","name":"fs"},"modifier":"grant"}],
            "signature":{"params":[{"kind":"capability","name":"fs"}],"result":{"kind":"i64"}},
            "effects":["filesystem"],
            "coverage":{"capabilities":"absent","effects":"absent","regions":"absent"},
            "regions":[{"id":"r0","kind":"function_body","coverage":{"capabilities":"absent","effects":"absent"},"blocks":[{
              "id":"b0","params":[],
              "instructions":[
                {"id":"v1","kind":"capability_grant","capability":"fs","boundary":"entry","type":{"kind":"capability","name":"fs"}},
                {"id":"v2","kind":"capability_derive","parent":"v1","capability":"fs","rights":RIGHTS,"type":{"kind":"capability","name":"fs"}},
                {"id":"v3","kind":"const","type":{"kind":"i64"},"value":0},
                {"id":"v4","kind":"call","callee":"f1","arguments":["v2"],"type":{"kind":"i64"}}
              ],
              "terminator":{"kind":"return","value":"v4"}
            }]}]
          },
          {
            "id":"f1","symbol_id":"sym.callee","display_name":"callee","visibility":"public",
            "entry_block":"b0","generic_params":[],"lifetime_params":[],
            "arguments":[{"id":"v0","name":"cap","type":{"kind":"capability","name":"fs"},"modifier":"grant","requires":["write"]}],
            "signature":{"params":[{"kind":"capability","name":"fs"}],"result":{"kind":"i64"}},
            "effects":[],
            "coverage":{"capabilities":"absent","effects":"absent","regions":"absent"},
            "regions":[{"id":"r0","kind":"function_body","coverage":{"capabilities":"absent","effects":"absent"},"blocks":[{
              "id":"b0","params":[],
              "instructions":[{"id":"v1","kind":"const","type":{"kind":"i64"},"value":0}],
              "terminator":{"kind":"return","value":"v1"}
            }]}]
          }
        ]
      },
      "source_revision":"test:cap-rights",
      "tir_schema_version":"0.0.9"
    }"#;
    parse_value(&template.replace("RIGHTS", derive_rights))
}

#[test]
fn cap_required_right_passes_with_sufficient_derived_rights() {
    let report = report_for(&cap_rights_document(r#"["read","write"]"#));
    assert_proven(&report, "VR-CAP", "CAP-DISCIPLINE");
}

#[test]
fn cap_required_right_fails_for_attenuated_capability() {
    assert_fail(&cap_rights_document(r#"["read"]"#), "CAP-REQUIRED-RIGHT");
}

#[test]
fn cap_required_right_of_grant_argument_is_checked() {
    let mut document = cap_rights_document(r#"["read"]"#);
    let caller = func_mut(&mut document, 0);
    let arguments = arr_mut(obj_mut(caller).get_mut("arguments").expect("arguments"));
    obj_mut(&mut arguments[0]).insert("requires".to_string(), parse_value(r#"["read"]"#));
    let instructions = instructions_mut(caller, 0, 0);
    for instruction in instructions.iter_mut() {
        if instruction.get("kind").and_then(Value::as_str) == Some("call") {
            obj_mut(instruction).insert("arguments".to_string(), parse_value(r#"["v1"]"#));
        }
    }
    assert_fail(&document, "CAP-REQUIRED-RIGHT");
}

#[test]
fn cap_derive_cannot_widen_grant_argument_rights() {
    let mut document = cap_rights_document(r#"["read","write"]"#);
    let caller = func_mut(&mut document, 0);
    let arguments = arr_mut(obj_mut(caller).get_mut("arguments").expect("arguments"));
    obj_mut(&mut arguments[0]).insert("requires".to_string(), parse_value(r#"["read"]"#));
    assert_fail(&document, "CAP-ATTENUATION");
}

#[test]
fn cap_requires_declaration_order_is_rechecked() {
    let mut document = cap_rights_document(r#"["read","write"]"#);
    let callee = func_mut(&mut document, 1);
    let arguments = arr_mut(obj_mut(callee).get_mut("arguments").expect("arguments"));
    obj_mut(&mut arguments[0]).insert("requires".to_string(), parse_value(r#"["write","read"]"#));
    assert_eval_fail(&document, "CAP-REQUIRED-RIGHT");
}

// --- VR-RGN: allocating byte primitives -----------------------------------

fn bytes_alloc_document(allocator: &str, escape: bool) -> Value {
    let mut document = load_fixture("TIR-38.json");
    let function = func_mut(&mut document, 0);
    if escape {
        let instructions = instructions_mut(function, 0, 0);
        instructions.push(parse_value(
            r#"{"id":"v5","kind":"const","type":{"kind":"text"},"value":"hi"}"#,
        ));
        instructions.push(parse_value(&format!(
            r#"{{"id":"v6","kind":"bytes_from_text","text":"v5","allocator":"{}","region":"tmp","type":{{"kind":"bytes"}}}}"#,
            allocator
        )));
        instructions.push(parse_value(
            r#"{"id":"v7","kind":"bytes_len","bytes":"v6","type":{"kind":"i64"}}"#,
        ));
        instructions.push(parse_value(
            r#"{"id":"v8","kind":"const","type":{"kind":"i64"},"value":65}"#,
        ));
        instructions.push(parse_value(&format!(
            r#"{{"id":"v9","kind":"byte_text","n":"v8","allocator":"{}","region":"tmp","type":{{"kind":"option","element":{{"kind":"text"}}}}}}"#,
            allocator
        )));
        instructions.push(parse_value(
            r#"{"id":"v10","kind":"let","name":"one_byte","type":{"kind":"option","element":{"kind":"text"}},"value":"v9"}"#,
        ));
    } else {
        let instructions = instructions_mut(function, 1, 0);
        instructions.push(parse_value(
            r#"{"id":"v5","kind":"const","type":{"kind":"text"},"value":"hi"}"#,
        ));
        instructions.push(parse_value(&format!(
            r#"{{"id":"v6","kind":"bytes_from_text","text":"v5","allocator":"{}","region":"tmp","type":{{"kind":"bytes"}}}}"#,
            allocator
        )));
        instructions.push(parse_value(&format!(
            r#"{{"id":"v7","kind":"text_from_bytes","bytes":"v6","allocator":"{}","region":"tmp","type":{{"kind":"text"}}}}"#,
            allocator
        )));
        instructions.push(parse_value(
            r#"{"id":"v8","kind":"const","type":{"kind":"i64"},"value":65}"#,
        ));
        instructions.push(parse_value(&format!(
            r#"{{"id":"v9","kind":"byte_text","n":"v8","allocator":"{}","region":"tmp","type":{{"kind":"option","element":{{"kind":"text"}}}}}}"#,
            allocator
        )));
    }
    document
}

#[test]
fn rgn_byte_conversion_primitives_are_region_checked() {
    let report = report_for(&bytes_alloc_document("al0", false));
    assert_proven(&report, "VR-RGN", "RGN-REGION-DISCIPLINE");
}

#[test]
fn rgn_byte_conversion_allocator_mismatch_fails() {
    assert_fail(
        &bytes_alloc_document("al9", false),
        "RGN-ALLOCATOR-MISMATCH",
    );
}

#[test]
fn rgn_byte_conversion_escape_fails() {
    assert_fail(&bytes_alloc_document("al0", true), "RGN-ESCAPE");
}

#[test]
fn bytes_eq_is_accepted_and_operand_types_are_checked() {
    let mut document = bytes_alloc_document("al0", false);
    instructions_mut(func_mut(&mut document, 0), 1, 0).push(parse_value(
        r#"{"id":"v11","kind":"bytes_eq","op":"eq","operands":["v6","v6"],"type":{"kind":"bool"}}"#,
    ));
    assert_eq!(report_for(&document).verdict, Verdict::Pass);

    let mut invalid = bytes_alloc_document("al0", false);
    instructions_mut(func_mut(&mut invalid, 0), 1, 0).push(parse_value(
        r#"{"id":"v11","kind":"bytes_eq","op":"eq","operands":["v6","v7"],"type":{"kind":"bool"}}"#,
    ));
    assert_fail(&invalid, "TIR-22");
}

// --- VR-EFF / VR-CONC: indirect calls -------------------------------------

fn indirect_call_document(target_effect: bool) -> Value {
    let mut document = load_fixture("TIR-47.json");
    if target_effect {
        let target = func_mut(&mut document, 1);
        obj_mut(target).insert("effects".to_string(), parse_value(r#"["filesystem"]"#));
    }
    let function = func_mut(&mut document, 0);
    let instructions = instructions_mut(function, 0, 0);
    instructions.push(parse_value(
        r#"{"id":"v3","kind":"fn_ref","symbol":"f1","type":{"kind":"fn","params":[{"kind":"text"}],"result":{"error":{"kind":"bytes"},"kind":"result","ok":{"kind":"i64"}}}}"#,
    ));
    instructions.push(parse_value(
        r#"{"id":"v4","kind":"const","type":{"kind":"text"},"value":"x"}"#,
    ));
    instructions.push(parse_value(
        r#"{"id":"v5","kind":"call_indirect","callee":"v3","arguments":["v4"],"type":{"error":{"kind":"bytes"},"kind":"result","ok":{"kind":"i64"}}}"#,
    ));
    set_return(function, 0, 0, "v5");
    document
}

#[test]
fn eff_resolves_direct_fn_ref_indirect_call_effects() {
    let report = report_for(&indirect_call_document(false));
    assert_proven(&report, "VR-EFF", "EFF-INCLUSION");
}

#[test]
fn eff_indirect_call_target_effect_outside_set_fails() {
    assert_fail(&indirect_call_document(true), "EFF-OUTSIDE-SET");
}

#[test]
fn conc_indirect_call_in_task_region_is_analyzed() {
    let mut document = load_fixture("TIR-39.json");
    let function = func_mut(&mut document, 0);
    let instructions = instructions_mut(function, 2, 0);
    instructions.push(parse_value(
        r#"{"id":"v90","kind":"fn_ref","symbol":"f0","type":{"kind":"fn","params":[],"result":{"kind":"unit"}}}"#,
    ));
    instructions.push(parse_value(
        r#"{"id":"v91","kind":"call_indirect","callee":"v90","arguments":[],"type":{"kind":"unit"}}"#,
    ));
    let report = report_for(&document);
    assert_proven(&report, "VR-CONC", "CONC-DR-SUBSET");
}

#[test]
fn conc_unresolved_indirect_callee_stays_unknown() {
    let mut document = load_fixture("TIR-39.json");
    let function = func_mut(&mut document, 0);
    {
        let arguments = arr_mut(obj_mut(function).get_mut("arguments").expect("arguments"));
        arguments.push(parse_value(
            r#"{"id":"v4","name":"f","type":{"kind":"fn","params":[{"kind":"i64"}],"result":{"kind":"unit"}}}"#,
        ));
        let signature = obj_mut(obj_mut(function).get_mut("signature").expect("signature"));
        arr_mut(signature.get_mut("params").expect("params")).push(parse_value(
            r#"{"kind":"fn","params":[{"kind":"i64"}],"result":{"kind":"unit"}}"#,
        ));
    }
    let instructions = instructions_mut(function, 2, 0);
    instructions.push(parse_value(
        r#"{"id":"v92","kind":"const","type":{"kind":"i64"},"value":1}"#,
    ));
    instructions.push(parse_value(
        r#"{"id":"v93","kind":"call_indirect","callee":"v4","arguments":["v92"],"type":{"kind":"unit"}}"#,
    ));
    let report = report_for(&document);
    assert_eq!(report.verdict, Verdict::Pass);
    assert_eq!(report.obligation_status("VR-CONC"), Some("unknown"));
    assert!(report.claims.iter().any(|claim| {
        claim.obligation_id == "VR-CONC"
            && claim.rule_id == "CONC-INTERPROCEDURAL-UNKNOWN"
            && claim.verdict == "unknown"
    }));
}

// --- Pass 2: dispatch effects, fn-type callees, block params, seconds -------

fn dispatch_document(target_effect: bool) -> Value {
    let mut document = load_fixture("TIR-19.json");
    if target_effect {
        obj_mut(func_mut(&mut document, 0))
            .insert("effects".to_string(), parse_value(r#"["filesystem"]"#));
    }
    document
}

#[test]
fn eff_dispatch_target_effects_are_resolved_through_export_table() {
    let report = report_for(&dispatch_document(false));
    assert_proven(&report, "VR-EFF", "EFF-INCLUSION");
    assert_proven(&report, "VR-CAP", "CAP-DISCIPLINE");
}

#[test]
fn eff_dispatch_target_effect_outside_set_fails() {
    assert_fail(&dispatch_document(true), "EFF-OUTSIDE-SET");
}

#[test]
fn unresolved_dispatch_is_a_structural_failure() {
    let mut document = load_fixture("TIR-19.json");
    let functions = arr_mut(
        obj_mut(module_mut(&mut document))
            .get_mut("functions")
            .expect("functions"),
    );
    let mut mutated = false;
    for function in functions.iter_mut() {
        let regions = arr_mut(obj_mut(function).get_mut("regions").expect("regions"));
        for region in regions.iter_mut() {
            let blocks = arr_mut(obj_mut(region).get_mut("blocks").expect("blocks"));
            for block in blocks.iter_mut() {
                let instructions = arr_mut(
                    obj_mut(block)
                        .get_mut("instructions")
                        .expect("instructions"),
                );
                for instruction in instructions.iter_mut() {
                    if instruction.get("kind").and_then(Value::as_str) == Some("dispatch") {
                        obj_mut(instruction).insert(
                            "callee".to_string(),
                            Value::String("missing_export".to_string()),
                        );
                        mutated = true;
                    }
                }
            }
        }
    }
    assert!(mutated, "TIR-19 has a dispatch instruction");
    // Structural validation rejects the unresolved dispatch with TIR-22.
    let report = report_for(&document);
    assert_eq!(
        report.verdict,
        Verdict::Fail {
            code: "TIR-22".to_string()
        }
    );
    // On the public evaluate entry point it is a failed structural claim, not
    // an unknown semantic obligation.
    let evaluated = evaluate(&document, None);
    assert!(evaluated.claims.iter().any(|claim| {
        claim.obligation_id == "VR-STRUCT" && claim.rule_id == "TIR-22" && claim.verdict == "failed"
    }));
    assert!(!evaluated
        .claims
        .iter()
        .any(|claim| { claim.rule_id == "EFF-DISPATCH-UNKNOWN" && claim.verdict == "unknown" }));
}

fn indirect_fn_param_document(target_effect: bool) -> Value {
    let mut document = load_fixture("TIR-47.json");
    if target_effect {
        obj_mut(func_mut(&mut document, 1))
            .insert("effects".to_string(), parse_value(r#"["filesystem"]"#));
    }
    let function = func_mut(&mut document, 0);
    arr_mut(obj_mut(function).get_mut("arguments").expect("arguments")).push(parse_value(
        r#"{"id":"v3","name":"f","type":{"kind":"fn","params":[{"kind":"text"}],"result":{"error":{"kind":"bytes"},"kind":"result","ok":{"kind":"i64"}}}}"#,
    ));
    let signature = obj_mut(obj_mut(function).get_mut("signature").expect("signature"));
    arr_mut(signature.get_mut("params").expect("params")).push(parse_value(
        r#"{"kind":"fn","params":[{"kind":"text"}],"result":{"error":{"kind":"bytes"},"kind":"result","ok":{"kind":"i64"}}}"#,
    ));
    let instructions = instructions_mut(function, 0, 0);
    instructions.push(parse_value(
        r#"{"id":"v4","kind":"const","type":{"kind":"text"},"value":"x"}"#,
    ));
    instructions.push(parse_value(
        r#"{"id":"v5","kind":"call_indirect","callee":"v3","arguments":["v4"],"type":{"error":{"kind":"bytes"},"kind":"result","ok":{"kind":"i64"}}}"#,
    ));
    set_return(function, 0, 0, "v5");
    document
}

#[test]
fn eff_indirect_fn_type_candidates_are_checked() {
    let report = report_for(&indirect_fn_param_document(false));
    assert_proven(&report, "VR-EFF", "EFF-INCLUSION");
}

#[test]
fn eff_indirect_fn_type_candidate_effect_outside_set_fails() {
    assert_fail(&indirect_fn_param_document(true), "EFF-OUTSIDE-SET");
}

fn cap_block_param_document(branch_two_rights: &str) -> Value {
    let mut document = cap_rights_document(r#"["read","write"]"#);
    let caller = func_mut(&mut document, 0);
    let blocks = r#"[
      {"id":"b0","params":[],"instructions":[
        {"id":"v1","kind":"capability_grant","capability":"fs","boundary":"entry","type":{"kind":"capability","name":"fs"}},
        {"id":"v10","kind":"const","type":{"kind":"bool"},"value":true}
      ],"terminator":{"kind":"cond_br","cond":"v10","then":{"target":"b1","args":[]},"else":{"target":"b2","args":[]}}},
      {"id":"b1","params":[],"instructions":[
        {"id":"v21","kind":"capability_derive","parent":"v1","capability":"fs","rights":["read","write"],"type":{"kind":"capability","name":"fs"}}
      ],"terminator":{"kind":"br","target":"b3","args":["v21"]}},
      {"id":"b2","params":[],"instructions":[
        {"id":"v22","kind":"capability_derive","parent":"v1","capability":"fs","rights":BRANCH_RIGHTS,"type":{"kind":"capability","name":"fs"}}
      ],"terminator":{"kind":"br","target":"b3","args":["v22"]}},
      {"id":"b3","params":[{"id":"v20","type":{"kind":"capability","name":"fs"}}],"instructions":[
        {"id":"v23","kind":"call","callee":"f1","arguments":["v20"],"type":{"kind":"i64"}}
      ],"terminator":{"kind":"return","value":"v23"}}
    ]"#
        .replace("BRANCH_RIGHTS", branch_two_rights);
    let region = region_mut(caller, 0);
    obj_mut(region).insert("blocks".to_string(), parse_value(&blocks));
    document
}

#[test]
fn cap_required_right_through_block_param_is_intersected() {
    let positive = report_for(&cap_block_param_document(r#"["read","write"]"#));
    assert_proven(&positive, "VR-CAP", "CAP-DISCIPLINE");
    assert_fail(
        &cap_block_param_document(r#"["read"]"#),
        "CAP-REQUIRED-RIGHT",
    );
}

fn conc_interprocedural_document(callee_writes: bool) -> Value {
    let mut document = load_fixture("TIR-39.json");
    let declarations = arr_mut(
        obj_mut(module_mut(&mut document))
            .get_mut("declarations")
            .expect("declarations"),
    );
    declarations.push(parse_value(
        r#"{"kind":"fn","name":"writer","symbol_id":"sym.writer","function_id":"f1"}"#,
    ));
    let (body, return_value) = if callee_writes {
        (
            r#"{"id":"v1","kind":"const","type":{"kind":"i64"},"value":1},{"id":"v2","kind":"let","name":"slot","type":{"kind":"i64"},"value":"v1"}"#,
            "v2",
        )
    } else {
        (
            r#"{"id":"v1","kind":"let","name":"observed","type":{"kind":"i64"},"value":"v0"}"#,
            "v1",
        )
    };
    let callee = parse_value(&format!(
        r#"{{"id":"f1","symbol_id":"sym.writer","display_name":"writer","visibility":"private","entry_block":"b0","generic_params":[],"lifetime_params":[],"arguments":[{{"id":"v0","name":"slot","type":{{"kind":"i64"}}}}],"signature":{{"params":[{{"kind":"i64"}}],"result":{{"kind":"i64"}}}},"effects":[],"coverage":{{"capabilities":"absent","effects":"absent","regions":"absent"}},"regions":[{{"id":"r0","kind":"function_body","coverage":{{"capabilities":"absent","effects":"absent"}},"blocks":[{{"id":"b0","params":[],"instructions":[{}],"terminator":{{"kind":"return","value":"{}"}}}}]}}]}}"#,
        body, return_value
    ));
    arr_mut(
        obj_mut(module_mut(&mut document))
            .get_mut("functions")
            .expect("functions"),
    )
    .push(callee);
    let function = func_mut(&mut document, 0);
    arr_mut(obj_mut(function).get_mut("arguments").expect("arguments")).push(parse_value(
        r#"{"id":"v4","name":"shared","type":{"kind":"i64"}}"#,
    ));
    let signature = obj_mut(obj_mut(function).get_mut("signature").expect("signature"));
    arr_mut(signature.get_mut("params").expect("params")).push(parse_value(r#"{"kind":"i64"}"#));
    let instructions = instructions_mut(function, 0, 0);
    instructions.insert(
        2,
        parse_value(
            r#"{"id":"v5","kind":"let","name":"observed","type":{"kind":"i64"},"value":"v4"}"#,
        ),
    );
    instructions_mut(function, 2, 0).push(parse_value(
        r#"{"id":"v6","kind":"call","callee":"f1","arguments":["v4"],"type":{"kind":"i64"}}"#,
    ));
    document
}

#[test]
fn conc_interprocedural_callee_write_races_parent_read() {
    assert_fail(&conc_interprocedural_document(true), "CONC-DATA-RACE");
}

#[test]
fn conc_interprocedural_callee_read_only_is_proven() {
    let report = report_for(&conc_interprocedural_document(false));
    assert_proven(&report, "VR-CONC", "CONC-DR-SUBSET");
}

#[test]
fn scp_seconds_timeout_is_proven() {
    let mut document = load_fixture("TIR-21.json");
    let scope = region_mut(func_mut(&mut document, 0), 1);
    let timeout = obj_mut(scope).get_mut("timeout").expect("timeout");
    obj_mut(timeout).insert("unit".to_string(), Value::String("seconds".to_string()));
    let report = report_for(&document);
    assert_proven(&report, "VR-SCP", "SCP-STRUCTURED-DISCIPLINE");
}

#[test]
fn conc_atomic_operand_types_are_rechecked() {
    let mut document = load_fixture("TIR-17.json");
    let instructions = instructions_mut(func_mut(&mut document, 0), 0, 0);
    let mut mutated = false;
    for instruction in instructions.iter_mut() {
        if instruction.get("kind").and_then(Value::as_str) == Some("load_atomic") {
            obj_mut(instruction).insert("type".to_string(), parse_value(r#"{"kind":"bool"}"#));
            mutated = true;
        }
    }
    assert!(mutated, "TIR-17 has a load_atomic instruction");
    let report = evaluate(&document, None);
    assert!(report
        .claims
        .iter()
        .any(|claim| { claim.rule_id == "CONC-ATOMIC-OPERAND-TYPE" && claim.verdict == "failed" }));
}

// --- Pass 3: host-provisioned boundary grants are not host effects ---------

fn cap_grant_only_document() -> Value {
    let mut document = cap_rights_document(r#"["read","write"]"#);
    let caller = func_mut(&mut document, 0);
    obj_mut(caller).insert("effects".to_string(), parse_value(r#"[]"#));
    let blocks = r#"[
      {"id":"b0","params":[],"instructions":[
        {"id":"v1","kind":"capability_grant","capability":"fs","boundary":"entry","type":{"kind":"capability","name":"fs"}},
        {"id":"v3","kind":"const","type":{"kind":"i64"},"value":0}
      ],"terminator":{"kind":"return","value":"v3"}}
    ]"#;
    let region = region_mut(caller, 0);
    obj_mut(region).insert("blocks".to_string(), parse_value(blocks));
    document
}

fn cap_derive_without_effect_document() -> Value {
    let mut document = cap_rights_document(r#"["read","write"]"#);
    obj_mut(func_mut(&mut document, 0)).insert("effects".to_string(), parse_value(r#"[]"#));
    document
}

#[test]
fn eff_boundary_capability_grant_is_not_a_host_effect() {
    let report = report_for(&cap_grant_only_document());
    assert_proven(&report, "VR-EFF", "EFF-INCLUSION");
    assert_proven(&report, "VR-CAP", "CAP-DISCIPLINE");
}

#[test]
fn eff_capability_derive_still_requires_its_class_effect() {
    assert_fail(&cap_derive_without_effect_document(), "EFF-OUTSIDE-SET");
}

// --- Pass 3: low_level analysis, capability provenance, unresolved targets

#[test]
fn lowlevel_modeled_obligations_are_proven() {
    let report = report_for(&load_verify_fixture("lowlevel-modeled.json"));
    assert_proven(&report, "VR-RGN", "RGN-REGION-DISCIPLINE");
    assert_proven(&report, "VR-EFF", "EFF-INCLUSION");
    assert_proven(&report, "VR-CAP", "CAP-DISCIPLINE");
    assert_proven(&report, "VR-ERR", "ERR-MODEL-DISCIPLINE");
}

#[test]
fn lowlevel_unsupported_construct_remains_unknown() {
    let report = report_for(&load_verify_fixture("lowlevel-unsupported.json"));
    assert_eq!(report.verdict, Verdict::Pass);
    assert_obligation_unknown(&report, "VR-RGN", "RGN-LOWLEVEL-UNKNOWN");
    assert_obligation_unknown(&report, "VR-EFF", "EFF-ANALYSIS-INCOMPLETE");
    assert_obligation_unknown(&report, "VR-CAP", "CAP-ANALYSIS-INCOMPLETE");
    assert_obligation_unknown(&report, "VR-ERR", "ERR-LOWLEVEL-UNKNOWN");
}

#[test]
fn capability_returned_from_call_keeps_its_rights() {
    let positive = report_for(&load_verify_fixture("cap-return-positive.json"));
    assert_proven(&positive, "VR-CAP", "CAP-DISCIPLINE");

    assert_fail(
        &load_verify_fixture("cap-return-negative.json"),
        "CAP-REQUIRED-RIGHT",
    );
    assert_fail(
        &load_verify_fixture("cap-return-attenuation.json"),
        "CAP-ATTENUATION",
    );
}

#[test]
fn capability_extracted_from_composite_argument_is_explicit_unknown() {
    let report = report_for(&load_verify_fixture("cap-composite-unknown.json"));
    assert_eq!(report.verdict, Verdict::Pass);
    assert_obligation_unknown(&report, "VR-CAP", "CAP-ATTENUATION");
    assert!(report.claims.iter().any(|claim| {
        claim.rule_id == "CAP-ATTENUATION"
            && claim.verdict == "unknown"
            && claim
                .reason
                .as_deref()
                .map(|reason| reason.contains("composite-carried capability is outside"))
                .unwrap_or(false)
    }));
    assert!(!report
        .claims
        .iter()
        .any(|claim| claim.obligation_id == "VR-CAP" && claim.verdict == "failed"));
}

fn cap_block_param_derive_document(branch_two_rights: &str, derive_rights: &str) -> Value {
    let mut document = cap_rights_document(r#"["read","write"]"#);
    let caller = func_mut(&mut document, 0);
    let blocks = r#"[
      {"id":"b0","params":[],"instructions":[
        {"id":"v1","kind":"capability_grant","capability":"fs","boundary":"entry","type":{"kind":"capability","name":"fs"}},
        {"id":"v10","kind":"const","type":{"kind":"bool"},"value":true}
      ],"terminator":{"kind":"cond_br","cond":"v10","then":{"target":"b1","args":[]},"else":{"target":"b2","args":[]}}},
      {"id":"b1","params":[],"instructions":[
        {"id":"v21","kind":"capability_derive","parent":"v1","capability":"fs","rights":["read","write"],"type":{"kind":"capability","name":"fs"}}
      ],"terminator":{"kind":"br","target":"b3","args":["v21"]}},
      {"id":"b2","params":[],"instructions":[
        {"id":"v22","kind":"capability_derive","parent":"v1","capability":"fs","rights":BRANCH_RIGHTS,"type":{"kind":"capability","name":"fs"}}
      ],"terminator":{"kind":"br","target":"b3","args":["v22"]}},
      {"id":"b3","params":[{"id":"v20","type":{"kind":"capability","name":"fs"}}],"instructions":[
        {"id":"v23","kind":"capability_derive","parent":"v20","capability":"fs","rights":DERIVE_RIGHTS,"type":{"kind":"capability","name":"fs"}},
        {"id":"v24","kind":"capability_revoke","value":"v23","type":{"kind":"unit"}},
        {"id":"v25","kind":"const","type":{"kind":"i64"},"value":0}
      ],"terminator":{"kind":"return","value":"v25"}}
    ]"#
    .replace("BRANCH_RIGHTS", branch_two_rights)
    .replace("DERIVE_RIGHTS", derive_rights);
    let region = region_mut(caller, 0);
    obj_mut(region).insert("blocks".to_string(), parse_value(&blocks));
    document
}

#[test]
fn capability_through_block_parameter_is_ambient_and_rights_preserving() {
    let positive = report_for(&cap_block_param_derive_document(
        r#"["read","write"]"#,
        r#"["read"]"#,
    ));
    assert_proven(&positive, "VR-CAP", "CAP-DISCIPLINE");
    let negative = report_for(&cap_block_param_derive_document(
        r#"["read"]"#,
        r#"["read","write"]"#,
    ));
    assert_eq!(
        negative.verdict,
        Verdict::Fail {
            code: "CAP-ATTENUATION".to_string()
        }
    );
}

#[test]
fn unresolved_call_is_a_structural_failure() {
    let mut document = load_fixture("TIR-03.json");
    let function = func_mut(&mut document, 0);
    let instructions = instructions_mut(function, 0, 0);
    let call = instructions
        .iter_mut()
        .find(|instruction| instruction.get("kind").and_then(Value::as_str) == Some("call"))
        .expect("TIR-03 has a call instruction");
    obj_mut(call).insert("callee".to_string(), Value::String("f9".to_string()));
    assert_fail(&document, "TIR-22");
    let evaluated = evaluate(&document, None);
    assert!(evaluated.claims.iter().any(|claim| {
        claim.obligation_id == "VR-STRUCT" && claim.rule_id == "TIR-22" && claim.verdict == "failed"
    }));
    assert!(!evaluated
        .claims
        .iter()
        .any(|claim| { claim.rule_id == "EFF-DISPATCH-UNKNOWN" && claim.verdict == "unknown" }));
}

#[test]
fn call_indirect_with_uninhabited_fn_type_is_out_of_fragment_unknown() {
    let report = report_for(&load_verify_fixture("call-indirect-zero-candidates.json"));
    assert_eq!(report.verdict, Verdict::Pass);
    assert_obligation_unknown(&report, "VR-EFF", "EFF-DISPATCH-UNKNOWN");
    assert_obligation_unknown(&report, "VR-CAP", "CAP-ANALYSIS-INCOMPLETE");
    assert_obligation_unknown(&report, "VR-CONC", "CONC-INTERPROCEDURAL-UNKNOWN");
    assert!(report.claims.iter().any(|claim| {
        claim.rule_id == "CONC-INTERPROCEDURAL-UNKNOWN"
            && claim
                .reason
                .as_deref()
                .map(|reason| reason.contains("out-of-fragment"))
                .unwrap_or(false)
    }));
}

#[test]
fn supported_v1_proofs_are_accepted_by_the_proof_checker() {
    let mut checked = 0usize;
    for entry in fs::read_dir(verify_fixtures_dir()).expect("verify fixtures dir") {
        let path = entry.expect("dir entry").path();
        let name = path.file_name().and_then(|name| name.to_str());
        if name == Some("manifest.json")
            || path.extension().and_then(|e| e.to_str()) != Some("json")
        {
            continue;
        }
        let bytes = fs::read(&path).expect("fixture bytes");
        let report = verify_bytes(&bytes);
        for claim in report
            .claims
            .iter()
            .filter(|claim| claim.verdict == "proven_static")
        {
            let proof = claim.proof.as_ref().expect("proven claim has proof");
            assert_eq!(
                check_proof(proof, &claim.proposition),
                Ok(()),
                "{} {:?}",
                path.display(),
                claim.rule_id
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "no supported V1 proofs were checked");
}

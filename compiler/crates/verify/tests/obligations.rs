use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use themis_tir::{canonical_json, parse_json_strict, validate_document, Value};
use themis_verify::{
    build_proof, check_document_bounds, check_proof, decode_bounded, evaluate, fuzz_run,
    report_to_json, verify_bytes, Verdict, VerificationReport, MAX_BYTES, MAX_DEPTH,
    MAX_INSTRUCTIONS, MAX_NODES, MAX_TYPE_NESTING,
};

fn spec_fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../spec/tir/fixtures")
}

fn obl_fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn read_spec_bytes(name: &str) -> Vec<u8> {
    fs::read(spec_fixtures_dir().join(name)).expect("spec fixture bytes")
}

fn read_obl_bytes(name: &str) -> Vec<u8> {
    fs::read(obl_fixtures_dir().join(name)).expect("obligation fixture bytes")
}

fn load_spec_value(name: &str) -> Value {
    parse_json_strict(&read_spec_bytes(name)).expect("spec fixture parses")
}

fn to_bytes(document: &Value) -> Vec<u8> {
    canonical_json(document).expect("canonical JSON")
}

fn report_for(document: &Value) -> VerificationReport {
    verify_bytes(&to_bytes(document))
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

fn functions_mut(document: &mut Value) -> &mut Vec<Value> {
    let module = module_mut(document);
    arr_mut(obj_mut(module).get_mut("functions").expect("functions"))
}

fn func_mut(document: &mut Value, index: usize) -> &mut Value {
    &mut functions_mut(document)[index]
}

fn regions_mut(function: &mut Value) -> &mut Vec<Value> {
    arr_mut(obj_mut(function).get_mut("regions").expect("regions"))
}

fn region_mut(function: &mut Value, index: usize) -> &mut Value {
    &mut regions_mut(function)[index]
}

fn block_mut(function: &mut Value, region: usize, block: usize) -> &mut Value {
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

fn args_mut(function: &mut Value) -> &mut Vec<Value> {
    arr_mut(obj_mut(function).get_mut("arguments").expect("arguments"))
}

fn parse_value(json: &str) -> Value {
    parse_json_strict(json.as_bytes()).expect("inline JSON parses")
}

fn set_field(target: &mut Value, key: &str, value: Value) {
    obj_mut(target).insert(key.to_string(), value);
}

fn str_value(text: &str) -> Value {
    Value::String(text.to_string())
}

fn i64_const(id: &str, value: i64) -> Value {
    parse_value(&format!(
        r#"{{"id":"{}","kind":"const","type":{{"kind":"i64"}},"value":{}}}"#,
        id, value
    ))
}

fn i64_let(id: &str, name: &str, value_id: &str) -> Value {
    parse_value(&format!(
        r#"{{"id":"{}","kind":"let","name":"{}","type":{{"kind":"i64"}},"value":"{}"}}"#,
        id, name, value_id
    ))
}

fn spawn_task(id: &str, task: &str) -> Value {
    parse_value(&format!(
        r#"{{"id":"{}","kind":"task_spawn","task":"{}","type":{{"kind":"unit"}}}}"#,
        id, task
    ))
}

fn join_task(id: &str, task: &str) -> Value {
    parse_value(&format!(
        r#"{{"id":"{}","kind":"task_join","task":"{}","type":{{"kind":"unit"}}}}"#,
        id, task
    ))
}

fn push_task_region(
    function: &mut Value,
    region_id: &str,
    block_id: &str,
    task_name: &str,
    instructions: Vec<Value>,
) {
    let mut block = BTreeMap::new();
    block.insert("id".to_string(), str_value(block_id));
    block.insert("instructions".to_string(), Value::Array(instructions));
    block.insert(
        "terminator".to_string(),
        parse_value(r#"{"kind":"unreachable"}"#),
    );
    let mut region = BTreeMap::new();
    region.insert(
        "blocks".to_string(),
        Value::Array(vec![Value::Object(block)]),
    );
    region.insert(
        "coverage".to_string(),
        parse_value(r#"{"capabilities":"absent","effects":"absent"}"#),
    );
    region.insert("id".to_string(), str_value(region_id));
    region.insert("kind".to_string(), str_value("task"));
    region.insert("name".to_string(), str_value(task_name));
    region.insert("parent_scope".to_string(), str_value("s0"));
    regions_mut(function).push(Value::Object(region));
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
    assert!(report.diagnostics.is_empty());
}

fn assert_proven(report: &VerificationReport, obligation: &str, rule: &str) {
    assert_eq!(report.verdict, Verdict::Pass);
    assert_eq!(report.obligation_status(obligation), Some("pass"));
    assert!(report.claims.iter().any(|claim| {
        claim.obligation_id == obligation
            && claim.rule_id == rule
            && claim.verdict == "proven_static"
            && claim.proof.is_some()
    }));
}

fn assert_unknown(report: &VerificationReport, obligation: &str, rule: &str) {
    assert_eq!(report.verdict, Verdict::Pass);
    assert_eq!(report.obligation_status(obligation), Some("unknown"));
    let claims: Vec<_> = report
        .claims
        .iter()
        .filter(|claim| claim.obligation_id == obligation)
        .collect();
    assert!(!claims.is_empty());
    assert!(claims.iter().any(|claim| claim.rule_id == rule
        && claim.verdict == "unknown"
        && claim.reason.is_some()));
    assert!(claims.iter().all(|claim| claim.verdict == "unknown"));
}

// --- VR-OWN ---------------------------------------------------------------

#[test]
fn own_proven_ok_tir_13() {
    let report = verify_bytes(&read_spec_bytes("TIR-13.json"));
    assert_proven(&report, "VR-OWN", "OWN-LINEAR-DISCIPLINE");
}

#[test]
fn own_fails_linear_use_twice_obl_01() {
    let report = verify_bytes(&read_obl_bytes("TIR-OBL-01.json"));
    assert_eq!(
        report.verdict,
        Verdict::Fail {
            code: "OWN-LINEAR-USE-TWICE".to_string()
        }
    );
    assert!(report
        .claims
        .iter()
        .any(|claim| claim.rule_id == "OWN-LINEAR-USE-TWICE" && claim.verdict == "failed"));
    assert_eq!(
        report.obligation_status("VR-OWN"),
        Some("fail(OWN-LINEAR-USE-TWICE)")
    );
}

#[test]
fn own_fails_panic_live_linear() {
    let mut document = load_spec_value("TIR-43.json");
    let function = func_mut(&mut document, 0);
    args_mut(function).push(parse_value(
        r#"{"id":"v2","modifier":"move","name":"extra","type":{"element":{"kind":"i64"},"kind":"linear"}}"#,
    ));
    let signature = obj_mut(function).get_mut("signature").expect("signature");
    arr_mut(obj_mut(signature).get_mut("params").expect("params"))
        .push(parse_value(r#"{"element":{"kind":"i64"},"kind":"linear"}"#));
    assert_fail(&document, "OWN-PANIC-LIVE-LINEAR");
}

#[test]
fn own_panic_instruction_is_not_a_live_linear_definition() {
    // `evaluate` is a public verifier API. A panic instruction is never a
    // live linear definition, including when a non-canonical document types
    // the panic instruction itself as linear: at `def.order == instr.order`
    // the panic's own definition must not be treated as live before its use.
    // This pins the equality boundary of `def.order >= instr.order` that
    // canonical TIR cannot reach (`verify_bytes` rejects this document with
    // TIR-22 before ownership evaluation).
    let mut document = load_spec_value("TIR-43.json");
    let function = func_mut(&mut document, 0);
    let instructions = instructions_mut(function, 0, 0);
    let panic = instructions
        .iter_mut()
        .find(|instruction| instruction.get("kind").and_then(Value::as_str) == Some("panic"))
        .expect("TIR-43 has a panic instruction");
    set_field(
        panic,
        "type",
        parse_value(r#"{"kind":"linear","element":{"kind":"i64"}}"#),
    );

    let report = evaluate(&document, None);
    assert!(
        !report
            .claims
            .iter()
            .any(|claim| { claim.rule_id == "OWN-PANIC-LIVE-LINEAR" && claim.verdict == "failed" }),
        "claims: {:?}",
        report.claims
    );

    let verified = verify_bytes(&to_bytes(&document));
    assert_eq!(
        verified.verdict,
        Verdict::Fail {
            code: "TIR-22".to_string()
        }
    );
}

// --- VR-LIFE --------------------------------------------------------------

#[test]
fn life_proven_ok_tir_12() {
    let report = verify_bytes(&read_spec_bytes("TIR-12.json"));
    assert_proven(&report, "VR-LIFE", "LIFE-TREE-BORROWS-SUBSET");
}

#[test]
fn life_fails_borrow_after_move() {
    let mut document = load_spec_value("TIR-12.json");
    let instructions = instructions_mut(func_mut(&mut document, 0), 0, 0);
    instructions.insert(
        0,
        parse_value(r#"{"id":"v3","kind":"move","type":{"kind":"i64"},"value":"v0"}"#),
    );
    assert_fail(&document, "LIFE-BORROW-AFTER-MOVE");
}

#[test]
fn life_fails_borrow_of_move_result() {
    let mut document = load_spec_value("TIR-12.json");
    let instructions = instructions_mut(func_mut(&mut document, 0), 0, 0);
    instructions.insert(
        0,
        parse_value(r#"{"id":"v3","kind":"move","type":{"kind":"i64"},"value":"v0"}"#),
    );
    for borrow in &mut instructions[1..3] {
        set_field(borrow, "value", str_value("v3"));
    }
    assert_fail(&document, "LIFE-BORROW-AFTER-MOVE");
}

#[test]
fn life_fails_borrow_type_undeclared_region() {
    let mut document = load_spec_value("TIR-12.json");
    let instructions = instructions_mut(func_mut(&mut document, 0), 0, 0);
    assert_eq!(
        instructions[0].get("kind").and_then(Value::as_str),
        Some("borrow")
    );
    let borrow_type = obj_mut(&mut instructions[0])
        .get_mut("type")
        .expect("borrow type");
    set_field(borrow_type, "region", str_value("r_missing"));
    let report = evaluate(&document, None);
    assert!(
        report
            .claims
            .iter()
            .any(|claim| claim.verdict == "failed"
                && claim.rule_id == "LIFE-BORROW-REGION-UNDECLARED"),
        "claims: {:?}",
        report.claims
    );
}

// --- VR-RGN ---------------------------------------------------------------

#[test]
fn rgn_proven_ok_tir_38() {
    let report = verify_bytes(&read_spec_bytes("TIR-38.json"));
    assert_proven(&report, "VR-RGN", "RGN-REGION-DISCIPLINE");
}

#[test]
fn rgn_fails_allocator_mismatch() {
    let mut document = load_spec_value("TIR-38.json");
    let alloc = &mut instructions_mut(func_mut(&mut document, 0), 1, 0)[0];
    set_field(alloc, "allocator", str_value("other"));
    assert_fail(&document, "RGN-ALLOCATOR-MISMATCH");
}

#[test]
fn rgn_fails_escape() {
    let mut document = load_spec_value("TIR-38.json");
    let function = func_mut(&mut document, 0);
    set_field(
        block_mut(function, 1, 0),
        "terminator",
        parse_value(r#"{"args":[],"kind":"br","target":"b3"}"#),
    );
    let r0 = region_mut(function, 0);
    let blocks = arr_mut(obj_mut(r0).get_mut("blocks").expect("blocks"));
    blocks.push(parse_value(
        r#"{"id":"b3","instructions":[],"terminator":{"kind":"return","value":"v2"}}"#,
    ));
    assert_fail(&document, "RGN-ESCAPE");
}

// --- VR-SCP ---------------------------------------------------------------

fn scp_exit_block_document() -> Value {
    let mut document = load_spec_value("TIR-39.json");
    let function = func_mut(&mut document, 0);
    instructions_mut(function, 1, 0).push(parse_value(
        r#"{"id":"v9","kind":"const","type":{"kind":"unit"},"value":null}"#,
    ));
    let block = block_mut(function, 1, 0);
    set_field(
        block,
        "terminator",
        parse_value(r#"{"kind":"return","value":"v9"}"#),
    );
    document
}

#[test]
fn scp_exit_block_missing_task_join_fails() {
    let document = scp_exit_block_document();
    assert_fail(&document, "SCP-JOIN-MISSING");
}

#[test]
fn scp_exit_block_missing_scope_join_fails() {
    let mut document = scp_exit_block_document();
    let function = func_mut(&mut document, 0);
    instructions_mut(function, 1, 0).push(parse_value(
        r#"{"id":"v10","kind":"task_join","task":"t0","type":{"kind":"unit"}}"#,
    ));
    assert_fail(&document, "SCP-JOIN-MISSING");
}

#[test]
fn scp_exit_block_all_joined_proven() {
    let mut document = scp_exit_block_document();
    let function = func_mut(&mut document, 0);
    instructions_mut(function, 1, 0).push(parse_value(
        r#"{"id":"v10","kind":"task_join","task":"t0","type":{"kind":"unit"}}"#,
    ));
    instructions_mut(function, 1, 0).push(parse_value(
        r#"{"id":"v11","kind":"scope_join","scope":"s0","type":{"kind":"unit"}}"#,
    ));
    let report = report_for(&document);
    assert_proven(&report, "VR-SCP", "SCP-STRUCTURED-DISCIPLINE");
}

#[test]
fn scp_exit_block_mutation_dead_block_does_not_satisfy_return_block() {
    let mut document = scp_exit_block_document();
    let function = func_mut(&mut document, 0);
    let region = region_mut(function, 1);
    arr_mut(obj_mut(region).get_mut("blocks").expect("blocks")).push(parse_value(
        r#"{"id":"b9","instructions":[{"id":"v10","kind":"task_join","task":"t0","type":{"kind":"unit"}},{"id":"v11","kind":"scope_join","scope":"s0","type":{"kind":"unit"}}],"terminator":{"kind":"unreachable"}}"#,
    ));
    assert_fail(&document, "SCP-JOIN-MISSING");
}

#[test]
fn scp_proven_ok_tir_39() {
    let report = verify_bytes(&read_spec_bytes("TIR-39.json"));
    assert_proven(&report, "VR-SCP", "SCP-STRUCTURED-DISCIPLINE");
}

fn task_scope_ret_dead_document() -> Value {
    // Shape produced by tir-lower for a structured scope inside a task whose
    // nested scope exits through a mid-block task-local `ret` (lowered to an
    // `unreachable` terminator), with a dead continuation block carrying joins
    // and branching into the enclosing task region:
    // r1 scope s (b1 entry br->task t1, b8 exit joins + return)
    // r2 task t1 parent s (b2 entry br->inner scope b3, b7 exit unreachable)
    // r3 scope inner (b3 entry br->task t2, b5 exit joins + unreachable,
    //                 b6 dead block with joins br->b7 outer task region)
    // r4 task t2 parent inner (b4 unreachable)
    let mut document = load_spec_value("TIR-39.json");
    let function = func_mut(&mut document, 0);
    let regions = regions_mut(function);
    regions.clear();
    regions.push(parse_value(
        r#"{"blocks":[{"id":"b0","instructions":[{"id":"v0","kind":"const","type":{"kind":"unit"},"value":null}],"terminator":{"kind":"return","value":"v0"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r0","kind":"function_body"}"#,
    ));
    regions.push(parse_value(
        r#"{"blocks":[{"id":"b1","instructions":[{"id":"v1","kind":"task_spawn","task":"t1","type":{"kind":"unit"}}],"scope_name":"s","terminator":{"args":[],"kind":"br","target":"b2"}},{"id":"b8","instructions":[{"id":"v2","kind":"const","type":{"kind":"unit"},"value":null},{"id":"v3","kind":"task_join","task":"t1","type":{"kind":"unit"}},{"id":"v4","kind":"scope_join","scope":"s","type":{"kind":"unit"}}],"terminator":{"kind":"return","value":"v2"}}],"cancel_token":"tok_s","coverage":{"capabilities":"absent","effects":"absent"},"id":"r1","kind":"scope","policy":"collect_all","timeout":{"unit":"milliseconds","value":250}}"#,
    ));
    regions.push(parse_value(
        r#"{"blocks":[{"id":"b2","instructions":[],"terminator":{"args":[],"kind":"br","target":"b3"}},{"id":"b7","instructions":[],"terminator":{"kind":"unreachable"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r2","kind":"task","name":"t1","parent_scope":"s"}"#,
    ));
    regions.push(parse_value(
        r#"{"blocks":[{"id":"b3","instructions":[{"id":"v5","kind":"task_spawn","task":"t2","type":{"kind":"unit"}}],"scope_name":"inner","terminator":{"args":[],"kind":"br","target":"b4"}},{"id":"b5","instructions":[{"id":"v6","kind":"task_join","task":"t2","type":{"kind":"unit"}},{"id":"v7","kind":"scope_join","scope":"inner","type":{"kind":"unit"}}],"terminator":{"kind":"unreachable"}},{"id":"b6","instructions":[{"id":"v8","kind":"task_join","task":"t2","type":{"kind":"unit"}},{"id":"v9","kind":"scope_join","scope":"inner","type":{"kind":"unit"}}],"terminator":{"args":[],"kind":"br","target":"b7"}}],"cancel_token":"tok_inner","coverage":{"capabilities":"absent","effects":"absent"},"id":"r3","kind":"scope","policy":"collect_all","timeout":{"unit":"milliseconds","value":250}}"#,
    ));
    regions.push(parse_value(
        r#"{"blocks":[{"id":"b4","instructions":[],"terminator":{"kind":"unreachable"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r4","kind":"task","name":"t2","parent_scope":"inner"}"#,
    ));
    document
}

fn remove_instruction_kind(function: &mut Value, region: usize, block: usize, kind: &str) {
    let instructions = instructions_mut(function, region, block);
    instructions
        .retain(|instruction| instruction.get("kind").and_then(Value::as_str) != Some(kind));
}

#[test]
fn scp_task_scope_ret_dead_proven() {
    let document = task_scope_ret_dead_document();
    let report = report_for(&document);
    assert_proven(&report, "VR-SCP", "SCP-STRUCTURED-DISCIPLINE");
}

#[test]
fn scp_task_scope_ret_dead_missing_task_join_fails() {
    let mut document = task_scope_ret_dead_document();
    remove_instruction_kind(func_mut(&mut document, 0), 3, 1, "task_join");
    assert_fail(&document, "SCP-JOIN-MISSING");
}

#[test]
fn scp_task_scope_ret_dead_missing_scope_join_fails() {
    let mut document = task_scope_ret_dead_document();
    remove_instruction_kind(func_mut(&mut document, 0), 3, 1, "scope_join");
    assert_fail(&document, "SCP-JOIN-MISSING");
}

#[test]
fn scp_task_scope_ret_dead_missing_both_joins_fails() {
    let mut document = task_scope_ret_dead_document();
    let function = func_mut(&mut document, 0);
    remove_instruction_kind(function, 3, 1, "task_join");
    remove_instruction_kind(function, 3, 1, "scope_join");
    assert_fail(&document, "SCP-JOIN-MISSING");
}

#[test]
fn scp_task_scope_ret_dead_block_joins_ignored_proven() {
    let mut document = task_scope_ret_dead_document();
    let function = func_mut(&mut document, 0);
    remove_instruction_kind(function, 3, 2, "task_join");
    remove_instruction_kind(function, 3, 2, "scope_join");
    let report = report_for(&document);
    assert_proven(&report, "VR-SCP", "SCP-STRUCTURED-DISCIPLINE");
}

#[test]
fn scp_task_scope_ret_dead_outer_exit_join_missing_fails() {
    let mut document = task_scope_ret_dead_document();
    let function = func_mut(&mut document, 0);
    remove_instruction_kind(function, 1, 1, "task_join");
    assert_fail(&document, "SCP-JOIN-MISSING");
}

#[test]
fn scp_task_scope_ret_dead_branch_into_outer_task_is_exit() {
    let mut document = task_scope_ret_dead_document();
    let function = func_mut(&mut document, 0);
    remove_instruction_kind(function, 3, 1, "task_join");
    remove_instruction_kind(function, 3, 1, "scope_join");
    set_field(
        block_mut(function, 3, 1),
        "terminator",
        parse_value(r#"{"args":[],"kind":"br","target":"b7"}"#),
    );
    assert_fail(&document, "SCP-JOIN-MISSING");
}

#[test]
fn scp_fails_join_missing() {
    let mut document = load_spec_value("TIR-39.json");
    let instructions = instructions_mut(func_mut(&mut document, 0), 0, 0);
    instructions
        .retain(|instruction| instruction.get("kind").and_then(Value::as_str) != Some("task_join"));
    assert_fail(&document, "SCP-JOIN-MISSING");
}

#[test]
fn scp_fails_join_without_spawn() {
    let mut document = load_spec_value("TIR-39.json");
    let instructions = instructions_mut(func_mut(&mut document, 0), 0, 0);
    instructions.retain(|instruction| {
        instruction.get("kind").and_then(Value::as_str) != Some("task_spawn")
    });
    assert_fail(&document, "SCP-JOIN-MISSING");
}

fn set_scope_timeout_seconds(document: &mut Value) {
    let scope = region_mut(func_mut(document, 0), 1);
    let timeout = obj_mut(scope).get_mut("timeout").expect("timeout");
    set_field(timeout, "unit", str_value("seconds"));
}

#[test]
fn scp_seconds_timeout_still_fails_join_missing() {
    let mut document = load_spec_value("TIR-39.json");
    set_scope_timeout_seconds(&mut document);
    let instructions = instructions_mut(func_mut(&mut document, 0), 0, 0);
    instructions
        .retain(|instruction| instruction.get("kind").and_then(Value::as_str) != Some("task_join"));
    assert_fail(&document, "SCP-JOIN-MISSING");
}

#[test]
fn scp_seconds_timeout_complete_is_proven() {
    let mut document = load_spec_value("TIR-39.json");
    set_scope_timeout_seconds(&mut document);
    let report = report_for(&document);
    assert_proven(&report, "VR-SCP", "SCP-STRUCTURED-DISCIPLINE");
    assert!(!report
        .claims
        .iter()
        .any(|claim| { claim.rule_id == "SCP-TIMEOUT-UNIT-UNKNOWN" }));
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
    assert!(!report
        .claims
        .iter()
        .any(|claim| claim.rule_id == "SCP-STRUCTURED-DISCIPLINE"));
}

#[test]
fn scp_seconds_timeout_still_checks_scope_fields_and_cancel() {
    let mut missing_field = load_spec_value("TIR-39.json");
    set_scope_timeout_seconds(&mut missing_field);
    obj_mut(region_mut(func_mut(&mut missing_field, 0), 1)).remove("cancel_token");
    assert_eval_fail(&missing_field, "SCP-SCOPE-REGION-FIELDS");

    let mut bad_cancel = load_spec_value("TIR-39.json");
    set_scope_timeout_seconds(&mut bad_cancel);
    let instructions = instructions_mut(func_mut(&mut bad_cancel, 0), 0, 0);
    set_field(&mut instructions[0], "token", str_value("ghost"));
    assert_eval_fail(&bad_cancel, "SCP-CANCEL-MISUSE");
}

fn nested_scope_document() -> Value {
    let mut document = load_spec_value("TIR-39.json");
    let function = func_mut(&mut document, 0);
    {
        let instructions = instructions_mut(function, 0, 0);
        instructions.push(parse_value(
            r#"{"id":"v4","kind":"task_spawn","task":"t1","type":{"kind":"unit"}}"#,
        ));
        instructions.push(parse_value(
            r#"{"id":"v5","kind":"task_join","task":"t1","type":{"kind":"unit"}}"#,
        ));
        instructions.push(parse_value(
            r#"{"id":"v6","kind":"scope_join","scope":"s1","type":{"kind":"unit"}}"#,
        ));
    }
    let regions = regions_mut(function);
    regions.push(parse_value(
        r#"{"blocks":[{"id":"b3","instructions":[],"scope_name":"s1","terminator":{"kind":"unreachable"}}],"cancel_token":"tok_inner","coverage":{"capabilities":"absent","effects":"absent"},"id":"r3","kind":"scope","policy":"fail_fast","timeout":{"unit":"milliseconds","value":100}}"#,
    ));
    regions.push(parse_value(
        r#"{"blocks":[{"id":"b4","instructions":[],"terminator":{"kind":"unreachable"}}],"coverage":{"capabilities":"absent","effects":"absent"},"id":"r4","kind":"task","name":"t1","parent_scope":"s1"}"#,
    ));
    document
}

#[test]
fn scp_proven_nested_scopes_tir() {
    let mut document = nested_scope_document();
    let report = report_for(&document);
    assert_proven(&report, "VR-SCP", "SCP-STRUCTURED-DISCIPLINE");
    let regions = regions_mut(func_mut(&mut document, 0));
    let scope_names: Vec<&str> = regions
        .iter()
        .filter(|region| region.get("kind").and_then(Value::as_str) == Some("scope"))
        .filter_map(|region| {
            region
                .get("blocks")
                .and_then(Value::as_array)
                .and_then(|blocks| blocks.first())
                .and_then(|block| block.get("scope_name"))
                .and_then(Value::as_str)
        })
        .collect();
    assert!(scope_names.contains(&"s0"));
    assert!(scope_names.contains(&"s1"));
}

#[test]
fn scp_nested_duplicate_cancel_token_rejected_tir_21() {
    let mut document = nested_scope_document();
    let scope = region_mut(func_mut(&mut document, 0), 3);
    set_field(scope, "cancel_token", str_value("tok_s"));
    let errors = validate_document(&document);
    assert!(errors.iter().any(|error| error.code.as_str() == "TIR-21"));
}

// --- VR-CONC --------------------------------------------------------------

#[test]
fn conc_proven_ok_tir_17() {
    let report = verify_bytes(&read_spec_bytes("TIR-17.json"));
    assert_proven(&report, "VR-CONC", "CONC-DR-SUBSET");
}

fn borrow_type_json() -> Value {
    parse_value(r#"{"kind":"borrow","mutable":true,"region":"static","target":{"kind":"i64"}}"#)
}

#[test]
fn conc_fails_data_race_two_task_regions() {
    let mut document = load_spec_value("TIR-39.json");
    let function = func_mut(&mut document, 0);
    {
        let b0 = instructions_mut(function, 0, 0);
        b0.push(parse_value(
            r#"{"id":"v4","kind":"const","type":{"kind":"i64"},"value":0}"#,
        ));
        b0.push(parse_value(
            r#"{"id":"v5","kind":"borrow","mutable":true,"region":"static","type":{"kind":"borrow","mutable":true,"region":"static","target":{"kind":"i64"}},"value":"v4"}"#,
        ));
        b0.push(parse_value(
            r#"{"id":"v6","kind":"task_spawn","task":"t1","type":{"kind":"unit"}}"#,
        ));
        b0.push(parse_value(
            r#"{"id":"v7","kind":"task_join","task":"t1","type":{"kind":"unit"}}"#,
        ));
    }
    let t0_block = instructions_mut(function, 2, 0);
    t0_block.push(parse_value(
        r#"{"id":"v8","kind":"let","name":"a","type":{"kind":"borrow","mutable":true,"region":"static","target":{"kind":"i64"}},"value":"v5"}"#,
    ));
    let regions = regions_mut(function);
    let mut new_region = BTreeMap::new();
    new_region.insert(
        "coverage".to_string(),
        parse_value(r#"{"capabilities":"absent","effects":"absent"}"#),
    );
    new_region.insert("id".to_string(), str_value("r3"));
    new_region.insert("kind".to_string(), str_value("task"));
    new_region.insert("name".to_string(), str_value("t1"));
    new_region.insert("parent_scope".to_string(), str_value("s0"));
    let block = parse_value(
        r#"{"id":"b3","instructions":[{"id":"v9","kind":"let","name":"b","type":{"kind":"borrow","mutable":true,"region":"static","target":{"kind":"i64"}},"value":"v5"}],"terminator":{"kind":"unreachable"}}"#,
    );
    new_region.insert("blocks".to_string(), Value::Array(vec![block]));
    regions.push(Value::Object(new_region));
    let _ = borrow_type_json();
    assert_fail(&document, "CONC-DATA-RACE");
}

#[test]
fn conc_fails_data_race_task_and_non_task() {
    let mut document = load_spec_value("TIR-39.json");
    let function = func_mut(&mut document, 0);
    {
        let b0 = instructions_mut(function, 0, 0);
        b0.push(parse_value(
            r#"{"id":"v4","kind":"const","type":{"kind":"i64"},"value":0}"#,
        ));
        b0.push(parse_value(
            r#"{"id":"v5","kind":"borrow","mutable":true,"region":"static","type":{"kind":"borrow","mutable":true,"region":"static","target":{"kind":"i64"}},"value":"v4"}"#,
        ));
        b0.push(parse_value(
            r#"{"id":"v6","kind":"let","name":"a","type":{"kind":"borrow","mutable":true,"region":"static","target":{"kind":"i64"}},"value":"v5"}"#,
        ));
    }
    let t0_block = instructions_mut(function, 2, 0);
    t0_block.push(parse_value(
        r#"{"id":"v7","kind":"let","name":"b","type":{"kind":"borrow","mutable":true,"region":"static","target":{"kind":"i64"}},"value":"v5"}"#,
    ));
    assert_fail(&document, "CONC-DATA-RACE");
}

#[test]
fn conc_fails_task_vs_parent_on_scope_exit_join() {
    let mut document = load_spec_value("TIR-39.json");
    let function = func_mut(&mut document, 0);
    let original = instructions_mut(function, 0, 0).clone();
    *instructions_mut(function, 0, 0) = vec![
        original[0].clone(),
        i64_const("v4", 0),
        i64_let("v5", "shared", "v4"),
        original[1].clone(),
        i64_const("v6", 2),
        i64_let("v7", "shared", "v6"),
        original[2].clone(),
        original[3].clone(),
    ];
    *instructions_mut(function, 2, 0) = vec![i64_const("v8", 1), i64_let("v9", "shared", "v8")];
    assert_fail(&document, "CONC-DATA-RACE");
    let report = report_for(&document);
    assert_eq!(
        report.obligation_status("VR-CONC"),
        Some("fail(CONC-DATA-RACE)")
    );
}

#[test]
fn conc_passes_task_order_join_at_exit_atomic_siblings() {
    let mut document = load_spec_value("TIR-39.json");
    let function = func_mut(&mut document, 0);
    let original = instructions_mut(function, 0, 0).clone();
    *instructions_mut(function, 0, 0) = vec![
        original[0].clone(),
        i64_const("v4", 0),
        i64_let("v5", "shared", "v4"),
        original[1].clone(),
        spawn_task("v6", "t1"),
        original[2].clone(),
        join_task("v7", "t1"),
        original[3].clone(),
    ];
    *instructions_mut(function, 2, 0) = vec![i64_let("v8", "a", "v5")];
    push_task_region(function, "r3", "b3", "t1", vec![i64_let("v9", "b", "v5")]);
    let report = report_for(&document);
    assert_proven(&report, "VR-CONC", "CONC-DR-SUBSET");
}

#[test]
fn conc_fails_sibling_tasks_overlap_nonatomic_write() {
    let mut document = load_spec_value("TIR-39.json");
    let function = func_mut(&mut document, 0);
    let original = instructions_mut(function, 0, 0).clone();
    *instructions_mut(function, 0, 0) = vec![
        original[0].clone(),
        i64_const("v4", 0),
        i64_let("v5", "shared", "v4"),
        original[1].clone(),
        spawn_task("v6", "t1"),
        original[2].clone(),
        join_task("v7", "t1"),
        original[3].clone(),
    ];
    *instructions_mut(function, 2, 0) = vec![i64_const("v8", 1), i64_let("v9", "shared", "v8")];
    push_task_region(
        function,
        "r3",
        "b3",
        "t1",
        vec![i64_const("v10", 2), i64_let("v11", "shared", "v10")],
    );
    assert_fail(&document, "CONC-DATA-RACE");
}

#[test]
fn conc_passes_parent_write_after_join() {
    let mut document = load_spec_value("TIR-39.json");
    let function = func_mut(&mut document, 0);
    let original = instructions_mut(function, 0, 0).clone();
    *instructions_mut(function, 0, 0) = vec![
        original[0].clone(),
        i64_const("v4", 0),
        i64_let("v5", "shared", "v4"),
        original[1].clone(),
        original[2].clone(),
        i64_const("v6", 2),
        i64_let("v7", "shared", "v6"),
        original[3].clone(),
    ];
    *instructions_mut(function, 2, 0) = vec![i64_const("v8", 1), i64_let("v9", "shared", "v8")];
    let report = report_for(&document);
    assert_proven(&report, "VR-CONC", "CONC-DR-SUBSET");
}

#[test]
fn conc_passes_old_serialized_order_does_not_race_parent() {
    let mut document = load_spec_value("TIR-39.json");
    let function = func_mut(&mut document, 0);
    let original = instructions_mut(function, 0, 0).clone();
    *instructions_mut(function, 0, 0) = vec![
        original[0].clone(),
        original[1].clone(),
        original[2].clone(),
        i64_const("v4", 2),
        i64_let("v5", "shared", "v4"),
        original[3].clone(),
    ];
    *instructions_mut(function, 2, 0) = vec![i64_const("v6", 1), i64_let("v7", "shared", "v6")];
    let report = report_for(&document);
    assert_proven(&report, "VR-CONC", "CONC-DR-SUBSET");
}

#[test]
fn conc_fails_task_vs_parent_write_read() {
    let mut document = load_spec_value("TIR-39.json");
    let function = func_mut(&mut document, 0);
    let original = instructions_mut(function, 0, 0).clone();
    *instructions_mut(function, 0, 0) = vec![
        original[0].clone(),
        i64_const("v4", 0),
        i64_let("v5", "shared", "v4"),
        original[1].clone(),
        i64_let("v6", "observed", "v5"),
        original[2].clone(),
        original[3].clone(),
    ];
    *instructions_mut(function, 2, 0) = vec![i64_const("v7", 1), i64_let("v8", "shared", "v7")];
    assert_fail(&document, "CONC-DATA-RACE");
}

// --- VR-EFF ---------------------------------------------------------------

#[test]
fn eff_proven_ok_tir_03() {
    let report = verify_bytes(&read_spec_bytes("TIR-03.json"));
    assert_proven(&report, "VR-EFF", "EFF-INCLUSION");
}

#[test]
fn eff_fails_callee_outside_set_obl_02() {
    let report = verify_bytes(&read_obl_bytes("TIR-OBL-02.json"));
    assert_eq!(
        report.verdict,
        Verdict::Fail {
            code: "EFF-OUTSIDE-SET".to_string()
        }
    );
    assert!(report
        .claims
        .iter()
        .any(|claim| claim.rule_id == "EFF-OUTSIDE-SET" && claim.verdict == "failed"));
}

#[test]
fn eff_fails_task_spawn_without_task_control() {
    let mut document = load_spec_value("TIR-39.json");
    let function = func_mut(&mut document, 0);
    let effects = arr_mut(obj_mut(function).get_mut("effects").expect("effects"));
    effects.retain(|effect| effect.as_str() != Some("task_control"));
    assert_fail(&document, "EFF-OUTSIDE-SET");
}

// --- VR-CAP ---------------------------------------------------------------

#[test]
fn cap_proven_ok_tir_42() {
    let report = verify_bytes(&read_spec_bytes("TIR-42.json"));
    assert_proven(&report, "VR-CAP", "CAP-DISCIPLINE");
}

#[test]
fn cap_fails_grant_boundary() {
    let mut document = load_spec_value("TIR-42.json");
    let grant = &mut instructions_mut(func_mut(&mut document, 0), 0, 0)[0];
    set_field(grant, "boundary", str_value("other_boundary"));
    assert_fail(&document, "CAP-GRANT-DECLARED");
}

#[test]
fn cap_fails_attenuation_subset() {
    let mut document = load_spec_value("TIR-42.json");
    let function = func_mut(&mut document, 0);
    {
        let instructions = instructions_mut(function, 0, 0);
        set_field(&mut instructions[1], "rights", parse_value(r#"["read"]"#));
        instructions[2] = parse_value(
            r#"{"capability":"github","id":"v3","kind":"capability_derive","parent":"v2","rights":["write"],"type":{"kind":"capability","name":"github"}}"#,
        );
        instructions.push(parse_value(
            r#"{"id":"v4","kind":"capability_revoke","type":{"kind":"unit"},"value":"v3"}"#,
        ));
    }
    set_field(
        block_mut(function, 0, 0),
        "terminator",
        parse_value(r#"{"kind":"return","value":"v4"}"#),
    );
    assert_fail(&document, "CAP-ATTENUATION");
}

// --- VR-ERR ---------------------------------------------------------------

#[test]
fn err_proven_ok_tir_41() {
    let report = verify_bytes(&read_spec_bytes("TIR-41.json"));
    assert_proven(&report, "VR-ERR", "ERR-MODEL-DISCIPLINE");
}

#[test]
fn err_fails_failure_path_node() {
    let mut document = load_spec_value("TIR-44.json");
    let function = func_mut(&mut document, 0);
    let block = block_mut(function, 0, 0);
    let terminator = obj_mut(block).get_mut("terminator").expect("terminator");
    let arms = arr_mut(obj_mut(terminator).get_mut("arms").expect("arms"));
    let failure_path = obj_mut(
        obj_mut(&mut arms[0])
            .get_mut("failure_path")
            .expect("failure_path"),
    );
    failure_path.insert("node".to_string(), str_value("v2"));
    failure_path.insert("path_id".to_string(), str_value("p.f0.b0.badnode"));
    assert_fail(&document, "ERR-FAILURE-PATH");
}

#[test]
fn err_fails_failure_path_pair() {
    let mut document = load_spec_value("TIR-44.json");
    let function = func_mut(&mut document, 0);
    let block = block_mut(function, 0, 0);
    let terminator = obj_mut(block).get_mut("terminator").expect("terminator");
    let arms = arr_mut(obj_mut(terminator).get_mut("arms").expect("arms"));
    let failure_path = obj_mut(
        obj_mut(&mut arms[0])
            .get_mut("failure_path")
            .expect("failure_path"),
    );
    failure_path.insert("exit_kind".to_string(), str_value("cancel_return"));
    assert_fail(&document, "ERR-FAILURE-PATH");
}

// --- Unknown obligation criteria ------------------------------------------

#[test]
fn unknown_life_aliasing_model() {
    let mut document = load_spec_value("TIR-12.json");
    set_field(
        module_mut(&mut document),
        "aliasing",
        str_value("stacked_borrows"),
    );
    let report = report_for(&document);
    assert_unknown(&report, "VR-LIFE", "LIFE-ALIASING-UNSUPPORTED");
    let claim = report
        .claims
        .iter()
        .find(|claim| claim.rule_id == "LIFE-ALIASING-UNSUPPORTED")
        .expect("claim");
    assert_eq!(
        claim.reason.as_deref(),
        Some("aliasing model outside declared Tree Borrows subset")
    );
}

#[test]
fn low_level_with_modeled_instructions_is_analyzed() {
    let mut document = load_spec_value("TIR-20.json");
    set_field(module_mut(&mut document), "low_level", Value::Bool(true));
    let function = func_mut(&mut document, 0);
    set_field(function, "low_level", Value::Bool(true));
    set_field(
        function,
        "coverage",
        parse_value(
            r#"{"capabilities":"incomplete","effects":"incomplete","regions":"incomplete"}"#,
        ),
    );
    let report = report_for(&document);
    assert_proven(&report, "VR-RGN", "RGN-REGION-DISCIPLINE");
    assert_proven(&report, "VR-ERR", "ERR-MODEL-DISCIPLINE");
    assert_proven(&report, "VR-EFF", "EFF-INCLUSION");
    assert_proven(&report, "VR-CAP", "CAP-DISCIPLINE");
}

#[test]
fn low_level_with_unsupported_construct_is_unknown() {
    let mut document = load_spec_value("TIR-23.json");
    set_field(module_mut(&mut document), "low_level", Value::Bool(true));
    let function = func_mut(&mut document, 0);
    set_field(function, "low_level", Value::Bool(true));
    set_field(
        function,
        "coverage",
        parse_value(
            r#"{"capabilities":"incomplete","effects":"incomplete","regions":"incomplete"}"#,
        ),
    );
    let report = report_for(&document);
    assert_unknown(&report, "VR-RGN", "RGN-LOWLEVEL-UNKNOWN");
    assert_unknown(&report, "VR-ERR", "ERR-LOWLEVEL-UNKNOWN");
    assert_unknown(&report, "VR-EFF", "EFF-ANALYSIS-INCOMPLETE");
    assert_unknown(&report, "VR-CAP", "CAP-ANALYSIS-INCOMPLETE");
}

#[test]
fn scp_seconds_timeout_is_proven() {
    let mut document = load_spec_value("TIR-21.json");
    let function = func_mut(&mut document, 0);
    let scope = region_mut(function, 1);
    let timeout = obj_mut(scope).get_mut("timeout").expect("timeout");
    set_field(timeout, "unit", str_value("seconds"));
    let report = report_for(&document);
    assert_proven(&report, "VR-SCP", "SCP-STRUCTURED-DISCIPLINE");
}

#[test]
fn conc_call_inside_task_region_is_analyzed() {
    let mut document = load_spec_value("TIR-39.json");
    let function = func_mut(&mut document, 0);
    instructions_mut(function, 2, 0).push(parse_value(
        r#"{"arguments":[],"callee":"f0","id":"v4","kind":"call","type":{"kind":"unit"}}"#,
    ));
    let report = report_for(&document);
    assert_proven(&report, "VR-CONC", "CONC-DR-SUBSET");
}

#[test]
fn unknown_eff_analysis_incomplete() {
    let report = verify_bytes(&read_spec_bytes("TIR-23.json"));
    assert_unknown(&report, "VR-EFF", "EFF-ANALYSIS-INCOMPLETE");
}

#[test]
fn unknown_cap_analysis_incomplete() {
    let report = verify_bytes(&read_spec_bytes("TIR-23.json"));
    assert_unknown(&report, "VR-CAP", "CAP-ANALYSIS-INCOMPLETE");
}

#[test]
fn unknown_err_unsupported_construct() {
    let report = verify_bytes(&read_spec_bytes("TIR-23.json"));
    assert_unknown(&report, "VR-ERR", "ERR-LOWLEVEL-UNKNOWN");
    assert_unknown(&report, "VR-RGN", "RGN-LOWLEVEL-UNKNOWN");
}

// --- Decoder bounds --------------------------------------------------------

#[test]
fn decoder_rejects_oversized_input() {
    let oversized = vec![b'0'; MAX_BYTES + 1];
    let error = decode_bounded(&oversized).expect_err("byte limit");
    assert_eq!(error.code, "VR-DECODE-BYTE-LIMIT");
    let report = verify_bytes(&oversized);
    assert_eq!(
        report.verdict,
        Verdict::Fail {
            code: "VR-DECODE-BYTE-LIMIT".to_string()
        }
    );
    assert!(report.diagnostics.is_empty());
    assert_eq!(report.claims.len(), 1);
    assert_eq!(report.claims[0].rule_id, "VR-DECODE-BYTE-LIMIT");
    assert_eq!(
        report.obligation_status("VR-STRUCT"),
        Some("fail(VR-DECODE-BYTE-LIMIT)")
    );
    for id in [
        "VR-OWN", "VR-LIFE", "VR-RGN", "VR-SCP", "VR-CONC", "VR-EFF", "VR-CAP", "VR-ERR", "VR-EXH",
        "VR-ABI",
    ] {
        assert_eq!(report.obligation_status(id), Some("unknown"));
    }
}

#[test]
fn decoder_rejects_excessive_depth() {
    let too_deep = format!(
        "{}0{}",
        "[".repeat(MAX_DEPTH + 1),
        "]".repeat(MAX_DEPTH + 1)
    );
    let error = decode_bounded(too_deep.as_bytes()).expect_err("depth limit");
    assert_eq!(error.code, "VR-DECODE-DEPTH");
    let at_limit = format!("{}0{}", "[".repeat(MAX_DEPTH), "]".repeat(MAX_DEPTH));
    assert!(decode_bounded(at_limit.as_bytes()).is_ok());
    let report = verify_bytes(too_deep.as_bytes());
    assert_eq!(
        report.verdict,
        Verdict::Fail {
            code: "VR-DECODE-DEPTH".to_string()
        }
    );
    assert!(report.diagnostics.is_empty());
}

#[test]
fn decoder_rejects_malformed_and_empty_input() {
    let cases: [&[u8]; 6] = [
        b"",
        b"{",
        b"{\"a\":1,\"a\":2}",
        b"1.5",
        b"[1,]",
        b"\xff\xfe",
    ];
    for input in cases {
        let error = decode_bounded(input).expect_err("malformed JSON");
        assert_eq!(error.code, "VR-DECODE-JSON", "input {:?}", input);
    }
    let report = verify_bytes(b"");
    assert_eq!(
        report.verdict,
        Verdict::Fail {
            code: "VR-DECODE-JSON".to_string()
        }
    );
    assert!(report.diagnostics.is_empty());
    assert_eq!(report.claims.len(), 1);
}

#[test]
fn decoder_rejects_too_many_nodes() {
    let mut input = Vec::with_capacity(MAX_NODES * 2 + 2);
    input.push(b'[');
    for index in 0..=MAX_NODES {
        if index > 0 {
            input.push(b',');
        }
        input.push(b'0');
    }
    input.push(b']');
    assert!(input.len() <= MAX_BYTES);
    let error = decode_bounded(&input).expect_err("node limit");
    assert_eq!(error.code, "VR-DECODE-NODES");
}

#[test]
fn check_document_bounds_rejects_instruction_overflow() {
    let mut block = BTreeMap::new();
    block.insert(
        "instructions".to_string(),
        Value::Array(vec![Value::Null; MAX_INSTRUCTIONS + 1]),
    );
    let mut region = BTreeMap::new();
    region.insert(
        "blocks".to_string(),
        Value::Array(vec![Value::Object(block)]),
    );
    let mut function = BTreeMap::new();
    function.insert(
        "regions".to_string(),
        Value::Array(vec![Value::Object(region)]),
    );
    let mut module = BTreeMap::new();
    module.insert(
        "functions".to_string(),
        Value::Array(vec![Value::Object(function)]),
    );
    let mut document = BTreeMap::new();
    document.insert("module".to_string(), Value::Object(module));
    let error = check_document_bounds(&Value::Object(document)).expect_err("instruction limit");
    assert_eq!(error.code, "VR-DECODE-INSTRUCTIONS");
}

fn nested_type(depth: usize) -> Value {
    let mut ty = parse_value(r#"{"kind":"i64"}"#);
    for _ in 1..depth {
        let mut object = BTreeMap::new();
        object.insert("kind".to_string(), str_value("linear"));
        object.insert("element".to_string(), ty);
        ty = Value::Object(object);
    }
    ty
}

fn document_with_type(ty: Value) -> Value {
    let mut arg = BTreeMap::new();
    arg.insert("type".to_string(), ty);
    let mut function = BTreeMap::new();
    function.insert(
        "arguments".to_string(),
        Value::Array(vec![Value::Object(arg)]),
    );
    let mut module = BTreeMap::new();
    module.insert(
        "functions".to_string(),
        Value::Array(vec![Value::Object(function)]),
    );
    let mut document = BTreeMap::new();
    document.insert("module".to_string(), Value::Object(module));
    Value::Object(document)
}

#[test]
fn check_document_bounds_rejects_type_nesting() {
    assert!(check_document_bounds(&document_with_type(nested_type(MAX_TYPE_NESTING))).is_ok());
    let error = check_document_bounds(&document_with_type(nested_type(MAX_TYPE_NESTING + 1)))
        .expect_err("type nesting");
    assert_eq!(error.code, "VR-DECODE-TYPE-NESTING");
}

// --- Proof object ----------------------------------------------------------

fn valid_proof() -> Value {
    let premises = vec![(
        "$.module.functions[f0]".to_string(),
        "linear values used at most once".to_string(),
    )];
    build_proof(
        "Every linear value is used at most once",
        "OWN-LINEAR-DISCIPLINE",
        &premises,
    )
}

#[test]
fn proof_build_and_check_accept_valid_proof() {
    let proof = valid_proof();
    let map = proof.as_object().expect("proof object");
    assert_eq!(map.len(), 9);
    for key in [
        "checker_id",
        "checker_version",
        "conclusion",
        "format",
        "logic",
        "logic_version",
        "premises",
        "proposition",
        "rule_id",
    ] {
        assert!(map.contains_key(key), "missing {}", key);
    }
    assert_eq!(
        check_proof(&proof, "Every linear value is used at most once"),
        Ok(())
    );
    let premises = map
        .get("premises")
        .and_then(Value::as_array)
        .expect("premises");
    assert_eq!(premises.len(), 1);
    assert_eq!(
        premises[0].get("ref").and_then(Value::as_str),
        Some("$.module.functions[f0]")
    );
}

#[test]
fn proof_checker_rejects_malformed_and_missing_keys() {
    let proof = valid_proof();
    let mut missing = proof.clone();
    obj_mut(&mut missing).remove("rule_id");
    assert_eq!(
        check_proof(&missing, "Every linear value is used at most once"),
        Err("PROOF-MALFORMED")
    );

    let mut extra = proof.clone();
    set_field(&mut extra, "extra", str_value("x"));
    assert_eq!(
        check_proof(&extra, "Every linear value is used at most once"),
        Err("PROOF-MALFORMED")
    );

    let mut wrong_type = proof.clone();
    set_field(&mut wrong_type, "proposition", Value::Int(1));
    assert_eq!(
        check_proof(&wrong_type, "Every linear value is used at most once"),
        Err("PROOF-MALFORMED")
    );

    let mut conclusion = proof;
    set_field(&mut conclusion, "conclusion", str_value("failed"));
    assert_eq!(
        check_proof(&conclusion, "Every linear value is used at most once"),
        Err("PROOF-MALFORMED")
    );
}

#[test]
fn proof_checker_rejects_wrong_logic_and_format() {
    let proof = valid_proof();
    for (key, value) in [
        ("logic", "other-logic"),
        ("logic_version", "9.9.9"),
        ("checker_id", "other-checker"),
        ("checker_version", "9.9.9"),
    ] {
        let mut bad = proof.clone();
        set_field(&mut bad, key, str_value(value));
        assert_eq!(
            check_proof(&bad, "Every linear value is used at most once"),
            Err("PROOF-WRONG-LOGIC"),
            "{}",
            key
        );
    }
    let mut bad_format = proof.clone();
    set_field(&mut bad_format, "format", str_value("themis-proof.v0"));
    assert_eq!(
        check_proof(&bad_format, "Every linear value is used at most once"),
        Err("PROOF-WRONG-FORMAT")
    );
}

#[test]
fn proof_checker_rejects_wrong_proposition() {
    assert_eq!(
        check_proof(&valid_proof(), "Different proposition"),
        Err("PROOF-WRONG-PROPOSITION")
    );
}

#[test]
fn proof_checker_rejects_empty_and_duplicate_premises() {
    let empty = build_proof("P", "RULE", &[]);
    assert_eq!(check_proof(&empty, "P"), Err("PROOF-EMPTY"));
    let empty_fact = build_proof("P", "RULE", &[("$.x".to_string(), String::new())]);
    assert_eq!(check_proof(&empty_fact, "P"), Err("PROOF-EMPTY"));
    let empty_ref = build_proof("P", "RULE", &[(String::new(), "fact".to_string())]);
    assert_eq!(check_proof(&empty_ref, "P"), Err("PROOF-EMPTY"));
    let duplicate = build_proof(
        "P",
        "RULE",
        &[
            ("$.x".to_string(), "fact one".to_string()),
            ("$.x".to_string(), "fact two".to_string()),
        ],
    );
    assert_eq!(check_proof(&duplicate, "P"), Err("PROOF-EMPTY"));
    let mut missing = valid_proof();
    obj_mut(&mut missing).remove("premises");
    assert_eq!(
        check_proof(&missing, "Every linear value is used at most once"),
        Err("PROOF-EMPTY")
    );
}

#[test]
fn proof_present_iff_proven_static_and_checks_on_all_fixtures() {
    for index in 1..=49 {
        let name = format!("TIR-{:02}.json", index);
        let report = verify_bytes(&read_spec_bytes(&name));
        assert_eq!(report.claims.len(), report.evidence.len(), "{}", name);
        for claim in &report.claims {
            if claim.verdict == "proven_static" {
                let proof = claim.proof.as_ref().expect("proven claim has proof");
                assert_eq!(check_proof(proof, &claim.proposition), Ok(()), "{}", name);
            } else {
                assert!(claim.proof.is_none(), "{}", name);
            }
            assert!(claim.reason.is_some() || claim.verdict == "proven_static");
        }
    }
    let report = verify_bytes(&read_obl_bytes("TIR-OBL-01.json"));
    for claim in &report.claims {
        assert!(claim.proof.is_none() || claim.verdict == "proven_static");
    }
}

#[test]
fn claims_have_sequential_ids_and_matching_evidence() {
    let report = verify_bytes(&read_spec_bytes("TIR-01.json"));
    for (index, claim) in report.claims.iter().enumerate() {
        let suffix = index + 1;
        assert_eq!(claim.claim_id, format!("clm_{:06}", suffix));
        assert_eq!(claim.evidence_id, format!("evd_{:06}", suffix));
        let evidence = &report.evidence[index];
        assert_eq!(evidence.evidence_id, claim.evidence_id);
        assert_eq!(evidence.kind, "tir_span");
        assert_eq!(evidence.location, claim.location);
        assert_eq!(evidence.tir_path, claim.location.to_tir_path("$"));
        assert!(evidence
            .tir_hash
            .as_deref()
            .map(|hash| hash.starts_with("sha256:"))
            .unwrap_or(false));
    }
    let report = verify_bytes(&read_obl_bytes("TIR-OBL-02.json"));
    for claim in &report.claims {
        if claim.obligation_id != "VR-STRUCT" && claim.obligation_id != "VR-ABI" {
            assert!(claim.location.function.starts_with('f'));
        }
    }
}

// --- Report JSON, fuzz, CLI ------------------------------------------------

#[test]
fn report_to_json_is_deterministic_canonical_and_complete() {
    let bytes = read_spec_bytes("TIR-01.json");
    let report = verify_bytes(&bytes);
    let first = report_to_json(&report, &bytes);
    let second = report_to_json(&report, &bytes);
    assert_eq!(first, second);
    let parsed = parse_json_strict(first.as_bytes()).expect("report JSON parses");
    assert_eq!(
        String::from_utf8(canonical_json(&parsed).unwrap()).unwrap(),
        first
    );
    for token in [
        "\"canonical_form_version\":\"0.0.9\"",
        "\"ruleset\":\"themis-verify.obligations.v3\"",
        "\"ruleset_version\":\"0.2.0\"",
        "\"tir_schema_version\":\"0.0.9\"",
        "\"verdict\":\"pass\"",
        "\"verifier\":\"themis-verify\"",
        "\"verifier_version\":\"0.1.0\"",
        "\"proven_static\"",
        "\"decoder_bounds\":",
        "\"tir_hash\":\"sha256:",
    ] {
        assert!(first.contains(token), "missing {}", token);
    }
    assert!(!first.contains('\n'));
    let map = parsed.as_object().expect("report object");
    let bounds = map
        .get("decoder_bounds")
        .and_then(Value::as_object)
        .expect("decoder_bounds");
    assert_eq!(bounds.len(), 5);
    assert_eq!(
        bounds.get("max_bytes").and_then(Value::as_i64),
        Some(MAX_BYTES as i64)
    );
    assert_eq!(
        bounds.get("max_depth").and_then(Value::as_i64),
        Some(MAX_DEPTH as i64)
    );
    assert_eq!(
        bounds.get("max_instructions").and_then(Value::as_i64),
        Some(MAX_INSTRUCTIONS as i64)
    );
    assert_eq!(
        bounds.get("max_nodes").and_then(Value::as_i64),
        Some(MAX_NODES as i64)
    );
    assert_eq!(
        bounds.get("max_type_nesting").and_then(Value::as_i64),
        Some(MAX_TYPE_NESTING as i64)
    );
    let oblique_bytes = read_obl_bytes("TIR-OBL-01.json");
    let oblique_report = verify_bytes(&oblique_bytes);
    let oblique_json = report_to_json(&oblique_report, &oblique_bytes);
    assert!(oblique_json.contains("\"verdict\":\"fail(OWN-LINEAR-USE-TWICE)\""));
    assert!(oblique_json.contains("\"proof\":null"));
}

#[test]
fn fuzz_run_reports_zero_crashes_and_is_deterministic() {
    let mut corpus: Vec<Vec<u8>> = Vec::new();
    let mut names: Vec<String> = fs::read_dir(spec_fixtures_dir())
        .expect("fixtures dir")
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
        .filter(|name| name.starts_with("TIR-") && name.ends_with(".json"))
        .collect();
    names.sort();
    for name in &names {
        corpus.push(read_spec_bytes(name));
    }
    let first = fuzz_run(300, 1, &corpus);
    let second = fuzz_run(300, 1, &corpus);
    assert_eq!(first.cases, 300);
    assert_eq!(first.seed, 1);
    assert_eq!(first.crashes, 0);
    assert_eq!(first.hangs, 0);
    assert_eq!(first.corpus_fixtures, corpus.len());
    assert!(first.mutations > 0);
    assert!(first.random > 0);
    assert_eq!(first.mutations, second.mutations);
    assert_eq!(first.random, second.random);
    assert!(first.duration_ms < 60_000);
    let zero_seed = fuzz_run(20, 0, &corpus);
    assert_eq!(zero_seed.crashes, 0);
    assert_eq!(zero_seed.seed, 0);
}

#[test]
fn cli_json_and_claims_modes_are_deterministic_with_exit_codes() {
    let compiler_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let positive = spec_fixtures_dir().join("TIR-01.json");
    let negative = obl_fixtures_dir().join("TIR-OBL-01.json");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_tir-verify"))
            .current_dir(&compiler_dir)
            .args(args)
            .output()
            .expect("run tir-verify")
    };
    let first = run(&["--json", positive.to_str().unwrap()]);
    let second = run(&["--json", positive.to_str().unwrap()]);
    assert!(first.status.success());
    assert!(second.status.success());
    assert_eq!(first.stdout, second.stdout);
    let stdout = String::from_utf8(first.stdout).expect("utf8");
    assert_eq!(stdout.lines().count(), 1);
    assert!(stdout.contains("\"verdict\":\"pass\""));
    let parsed = parse_json_strict(stdout.as_bytes()).expect("report JSON");
    assert!(parsed.get("claims").and_then(Value::as_array).is_some());

    let claims = run(&["--claims", positive.to_str().unwrap()]);
    assert!(claims.status.success());
    assert_eq!(claims.stdout, second.stdout);

    let failing_json = run(&["--json", negative.to_str().unwrap()]);
    assert_eq!(failing_json.status.code(), Some(1));
    let failing_stdout = String::from_utf8(failing_json.stdout).expect("utf8");
    assert!(failing_stdout.contains("\"verdict\":\"fail(OWN-LINEAR-USE-TWICE)\""));
    let failing_claims = run(&["--claims", negative.to_str().unwrap()]);
    assert_eq!(failing_claims.status.code(), Some(1));
}

#[test]
fn cli_fuzz_mode_and_arg_errors() {
    let compiler_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_tir-verify"))
            .current_dir(&compiler_dir)
            .args(args)
            .output()
            .expect("run tir-verify")
    };
    let output = run(&["--fuzz", "50", "--seed", "1"]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("utf8");
    assert_eq!(stdout.lines().count(), 1);
    let parsed = parse_json_strict(stdout.as_bytes()).expect("fuzz JSON");
    let map = parsed.as_object().expect("fuzz object");
    assert_eq!(map.get("cases").and_then(Value::as_i64), Some(50));
    assert_eq!(map.get("seed").and_then(Value::as_i64), Some(1));
    assert_eq!(map.get("crashes").and_then(Value::as_i64), Some(0));
    assert_eq!(map.get("hangs").and_then(Value::as_i64), Some(0));
    assert!(map.get("mutations").and_then(Value::as_i64).unwrap_or(0) > 0);
    assert!(map.get("random").and_then(Value::as_i64).unwrap_or(0) > 0);
    assert_eq!(
        String::from_utf8(canonical_json(&parsed).unwrap()).unwrap(),
        stdout.trim_end()
    );

    for args in [
        vec![],
        vec!["--unknown"],
        vec!["--json"],
        vec!["--fuzz", "not-a-number", "--seed", "1"],
        vec!["--fuzz", "5"],
        vec!["--fuzz", "5", "--seed", "1", "--bogus"],
    ] {
        let result = run(&args);
        assert_eq!(result.status.code(), Some(2), "args {:?}", args);
    }
}

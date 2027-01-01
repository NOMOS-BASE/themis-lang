// SPDX-License-Identifier: Apache-2.0

use std::collections::HashSet;

use themis_parser::{canonical_text, collect_symbols, parse_module, SymbolKind};
use themis_tir::{parse_json_strict, validate_document, Value};

use crate::{lower_source, tir_to_ans, LowerOutcome};

fn module(items: &str) -> String {
    format!(
        "module t id \"themis.test.lower\" generation 1 aliasing tree_borrows do\n{}\nend\n",
        items
    )
}

fn lower_items(items: &str) -> LowerOutcome {
    let source = module(items);
    let outcome = lower_source("test.themis", &source, Some("test:case"));
    if let Some(message) = &outcome.internal_error {
        panic!("internal lowering error: {}", message);
    }
    outcome
}

fn assert_ok(items: &str) -> LowerOutcome {
    let outcome = lower_items(items);
    assert!(
        outcome.ok,
        "expected ok, diagnostics: {:?}",
        outcome
            .diagnostics
            .iter()
            .map(|d| d.rendered.clone())
            .collect::<Vec<_>>()
    );
    let document = outcome.tir.as_ref().expect("tir document");
    let errors = validate_document(document);
    assert!(errors.is_empty(), "validation errors: {:?}", errors);
    assert!(outcome.tir_json.is_some());
    assert!(outcome.digest.is_some());
    outcome
}

fn functions(document: &Value) -> &Vec<Value> {
    document
        .get("module")
        .and_then(|module| module.get("functions"))
        .and_then(Value::as_array)
        .expect("module.functions")
}

fn region<'a>(function: &'a Value, index: usize) -> &'a Value {
    &function
        .get("regions")
        .and_then(Value::as_array)
        .expect("regions")[index]
}

fn blocks(region: &Value) -> &Vec<Value> {
    region
        .get("blocks")
        .and_then(Value::as_array)
        .expect("blocks")
}

fn instructions(block: &Value) -> &Vec<Value> {
    block
        .get("instructions")
        .and_then(Value::as_array)
        .expect("instructions")
}

fn instruction_kinds(function: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for region in function
        .get("regions")
        .and_then(Value::as_array)
        .expect("regions")
    {
        for block in blocks(region) {
            for instruction in instructions(block) {
                out.push(
                    instruction
                        .get("kind")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                );
            }
        }
    }
    out
}

fn region_instruction_kinds(region: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for block in blocks(region) {
        for instruction in instructions(block) {
            out.push(
                instruction
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            );
        }
    }
    out
}

fn region_task_values(region: &Value, kind: &str) -> Vec<String> {
    let mut out = Vec::new();
    for block in blocks(region) {
        for instruction in instructions(block) {
            if instruction.get("kind").and_then(Value::as_str) == Some(kind) {
                out.push(
                    instruction
                        .get("task")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                );
            }
        }
    }
    out
}

fn terminator_kinds(function: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for region in function
        .get("regions")
        .and_then(Value::as_array)
        .expect("regions")
    {
        for block in blocks(region) {
            out.push(
                block
                    .get("terminator")
                    .and_then(|t| t.get("kind"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            );
        }
    }
    out
}

#[test]
fn record_literal_and_field_access_lower() {
    let outcome = assert_ok(
        r#"  record point { x: Int, y: Int }
  fn f (p: point) -> Int effects none do
    let q: point = { x: 1, y: 2 }
    let a: Int = q.x
    ret a add p.y
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let kinds = instruction_kinds(f);
    assert!(kinds.contains(&"record_literal".to_string()));
    assert!(kinds.contains(&"field".to_string()));
    assert!(kinds.contains(&"binop".to_string()));
    assert_eq!(schema_version(document), "0.0.9");
}

#[test]
fn record_field_assignment_rebuilds_record() {
    // TIR has no field-write instruction: `p.x = 7` reads the old record,
    // rebuilds it with x replaced and rebinds the locals.
    let outcome = assert_ok(
        r#"  record point { x: Int, y: Int }
  fn f () -> Int effects none do
    let mut p: point = { x: 1, y: 2 }
    p.x = 7
    ret p.x
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let kinds = instruction_kinds(f);
    assert_eq!(
        kinds
            .iter()
            .filter(|kind| kind.as_str() == "record_literal")
            .count(),
        2,
        "the initial literal and the rebuilt record"
    );
    assert!(
        kinds.iter().filter(|kind| kind.as_str() == "field").count() >= 2,
        "the unchanged field is read from the old record and x is read after the update"
    );
}

fn schema_version(document: &Value) -> &str {
    document
        .get("tir_schema_version")
        .and_then(Value::as_str)
        .expect("tir_schema_version")
}

#[test]
fn enum_match_lowering_has_switch_variant_payload_and_join() {
    let outcome = assert_ok(
        r#"  enum opt { empty, full(Int) }
  fn choose (o: opt) -> Int effects none do
    ret match o { empty -> 0, full(v) -> v add 1 }
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let kinds = terminator_kinds(f);
    assert_eq!(kinds.iter().filter(|k| k.as_str() == "switch").count(), 1);
    assert_eq!(kinds.iter().filter(|k| k.as_str() == "br").count(), 2);
    assert!(instruction_kinds(f).contains(&"variant_payload".to_string()));
    let blocks = blocks(region(f, 0));
    // b0 switch, b1 empty arm, b2 full arm, b3 join with one parameter.
    assert_eq!(blocks.len(), 4);
    let join = &blocks[3];
    let params = join
        .get("params")
        .and_then(Value::as_array)
        .expect("join params");
    assert_eq!(params.len(), 1);
    let switch = blocks[0]
        .get("terminator")
        .expect("switch terminator")
        .clone();
    assert_eq!(switch.get("kind").and_then(Value::as_str), Some("switch"));
    let arms = switch
        .get("arms")
        .and_then(Value::as_array)
        .expect("switch arms");
    assert_eq!(arms.len(), 2);
    assert_eq!(
        arms[0].get("variant").and_then(Value::as_str),
        Some("empty")
    );
    assert_eq!(
        arms[0].get("payload_count").and_then(Value::as_i64),
        Some(0)
    );
    assert_eq!(arms[1].get("variant").and_then(Value::as_str), Some("full"));
    assert_eq!(
        arms[1].get("payload_count").and_then(Value::as_i64),
        Some(1)
    );
    assert!(switch.get("default").is_none());
}

#[test]
fn tuple_literal_and_type_lower() {
    let outcome = assert_ok(
        r#"  fn f () -> (Int, Bool) effects none do
    let t: (Int, Bool) = (1, true)
    ret t
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    assert!(instruction_kinds(f).contains(&"tuple".to_string()));
}

#[test]
fn array_literal_and_type_lower() {
    let outcome = assert_ok(
        r#"  fn f () -> array Int 3 effects none do
    let xs: array Int 3 = array(1, 2, 3)
    ret xs
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let array_literal = instructions(&blocks(region(f, 0))[0])
        .iter()
        .find(|i| i.get("kind").and_then(Value::as_str) == Some("array_literal"))
        .expect("array_literal");
    assert_eq!(array_literal.get("size").and_then(Value::as_i64), Some(3));
}

#[test]
fn generic_fn_specializations_metadata_uses_tir_identity() {
    let outcome = assert_ok(
        r#"  fn identity[t] (x: t) -> t effects none do
    ret x
  end
  fn main () -> Int effects none do
    let a: Int = identity(1)
    let b: Bool = identity(true)
    ret a
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let specs = document
        .get("module")
        .and_then(|m| m.get("metadata"))
        .and_then(|m| m.get("specializations"))
        .and_then(Value::as_array)
        .expect("specializations");
    assert_eq!(specs.len(), 2);
    let identities: Vec<&str> = specs
        .iter()
        .map(|s| s.get("identity").and_then(Value::as_str).expect("identity"))
        .collect();
    assert!(identities[0].ends_with("[bool]"), "{:?}", identities);
    assert!(identities[1].ends_with("[i64]"), "{:?}", identities);
    let main_kinds = instruction_kinds(&functions(document)[1]);
    assert_eq!(
        main_kinds.iter().filter(|k| k.as_str() == "call").count(),
        2
    );
}

#[test]
fn const_declaration_and_const_ref_lower() {
    let outcome = assert_ok(
        r#"  const k: Int = 21 budget 100
  fn f () -> Int effects none do
    ret k add k
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let decls = document
        .get("module")
        .and_then(|m| m.get("declarations"))
        .and_then(Value::as_array)
        .expect("declarations");
    let const_decl = decls
        .iter()
        .find(|d| d.get("kind").and_then(Value::as_str) == Some("const"))
        .expect("const declaration");
    assert_eq!(const_decl.get("budget").and_then(Value::as_i64), Some(100));
    assert_eq!(const_decl.get("value").and_then(Value::as_i64), Some(21));
    let f = &functions(document)[0];
    assert_eq!(
        instruction_kinds(f)
            .iter()
            .filter(|k| k.as_str() == "const_ref")
            .count(),
        2
    );
}

#[test]
fn trait_and_impl_declarations_lower() {
    let outcome = assert_ok(
        r#"  trait show do
    fn render (p0: Int) -> Int effects none
  end
  impl show for Int do
    fn render (x: Int) -> Int effects none do
      ret x
    end
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let decls = document
        .get("module")
        .and_then(|m| m.get("declarations"))
        .and_then(Value::as_array)
        .expect("declarations");
    let trait_decl = decls
        .iter()
        .find(|d| d.get("kind").and_then(Value::as_str) == Some("trait"))
        .expect("trait declaration");
    let methods = trait_decl
        .get("methods")
        .and_then(Value::as_array)
        .expect("trait methods");
    assert_eq!(methods.len(), 1);
    let impl_decl = decls
        .iter()
        .find(|d| d.get("kind").and_then(Value::as_str) == Some("impl"))
        .expect("impl declaration");
    let ids = impl_decl
        .get("methods")
        .and_then(Value::as_array)
        .expect("impl methods");
    assert_eq!(ids[0].as_str(), Some("f0"));
    let fn_decls: Vec<&Value> = decls
        .iter()
        .filter(|d| d.get("kind").and_then(Value::as_str) == Some("fn"))
        .collect();
    assert_eq!(fn_decls.len(), 1);
    assert_eq!(
        fn_decls[0].get("function_id").and_then(Value::as_str),
        Some("f0")
    );
}

#[test]
fn borrow_atomic_linear_types_lower() {
    let outcome = assert_ok(
        r#"  record pt { x: Int, y: Int }
  fn f [region rr] (cell: atomic Int, tok: linear Int, allocator heap: Allocator) -> linear Int effects memory_mutate do
    store seq cell 1
    let old: Int = load seq cell
    let ok: Bool = cas seq cell old 2
    let a: atomic Int = atomic(old add 1)
    region rr alloc heap do
      let p: pt = { x: 1, y: 2 }
      let b: borrow rr pt = borrow rr p
      let bm: borrow rr mut pt = borrow rr mut p
      ret tok
    end
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let kinds = instruction_kinds(f);
    for kind in [
        "store_atomic",
        "load_atomic",
        "cas",
        "atomic",
        "borrow",
        "region_alloc",
    ] {
        assert!(
            kinds.contains(&kind.to_string()),
            "missing {} in {:?}",
            kind,
            kinds
        );
    }
    let args = f
        .get("arguments")
        .and_then(Value::as_array)
        .expect("arguments");
    assert_eq!(
        args[0]
            .get("type")
            .and_then(|t| t.get("kind"))
            .and_then(Value::as_str),
        Some("atomic")
    );
    assert_eq!(
        args[1]
            .get("type")
            .and_then(|t| t.get("kind"))
            .and_then(Value::as_str),
        Some("linear")
    );
    assert_eq!(
        args[2]
            .get("type")
            .and_then(|t| t.get("kind"))
            .and_then(Value::as_str),
        Some("allocator")
    );
}

#[test]
fn atomic_ops_lower_seq_and_relaxed_tiers() {
    let outcome = assert_ok(
        r#"  fn f (cell: atomic Int) -> Int effects memory_mutate do
    store seq cell 1
    store relaxed cell 2
    let a: Int = load seq cell
    let b: Int = load relaxed cell
    let c: Bool = cas seq cell a b
    let d: Bool = cas relaxed cell a b
    ret a add b
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let mut tiers = Vec::new();
    for region in f.get("regions").and_then(Value::as_array).expect("regions") {
        for block in blocks(region) {
            for instruction in instructions(block) {
                let kind = instruction
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if matches!(kind, "load_atomic" | "store_atomic" | "cas") {
                    tiers.push(
                        instruction
                            .get("tier")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                    );
                }
            }
        }
    }
    assert_eq!(tiers.iter().filter(|t| t.as_str() == "seq").count(), 3);
    assert_eq!(tiers.iter().filter(|t| t.as_str() == "relaxed").count(), 3);
}

#[test]
fn dispatch_to_exported_fn_lowers() {
    let outcome = assert_ok(
        r#"  export version 1 fn target (n: Int) -> Int effects none do
    ret n add 1
  end
  fn caller () -> Int effects none do
    ret dispatch target(4)
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let exports = document
        .get("module")
        .and_then(|m| m.get("export_table"))
        .and_then(|t| t.get("exports"))
        .and_then(Value::as_array)
        .expect("exports");
    assert_eq!(exports.len(), 1);
    assert_eq!(
        exports[0].get("export_name").and_then(Value::as_str),
        Some("target")
    );
    let caller = &functions(document)[1];
    let dispatch = instructions(&blocks(region(caller, 0))[0])
        .iter()
        .find(|i| i.get("kind").and_then(Value::as_str) == Some("dispatch"))
        .expect("dispatch instruction");
    assert_eq!(
        dispatch.get("callee").and_then(Value::as_str),
        Some("target")
    );
}

#[test]
fn region_alloc_and_scope_shapes_lower() {
    let outcome = assert_ok(
        r#"  fn f (heap: Allocator) -> Int effects memory_mutate do
    scope s do
      let z: Int = 1
    end
    region rr alloc heap do
      let q: Int = 2
    end
    ret 3
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let regions = f.get("regions").and_then(Value::as_array).expect("regions");
    assert_eq!(regions.len(), 3);
    assert_eq!(
        regions[0].get("kind").and_then(Value::as_str),
        Some("function_body")
    );
    assert_eq!(
        regions[1].get("kind").and_then(Value::as_str),
        Some("scope")
    );
    assert_eq!(
        blocks(&regions[1])[0]
            .get("scope_name")
            .and_then(Value::as_str),
        Some("s")
    );
    assert_eq!(
        regions[1].get("policy").and_then(Value::as_str),
        Some("fail_fast")
    );
    let timeout = regions[1].get("timeout").expect("scope timeout");
    assert_eq!(timeout.get("value").and_then(Value::as_i64), Some(1));
    assert_eq!(
        timeout.get("unit").and_then(Value::as_str),
        Some("milliseconds")
    );
    assert_eq!(
        regions[1].get("cancel_token").and_then(Value::as_str),
        Some("s")
    );
    assert_eq!(
        regions[2].get("kind").and_then(Value::as_str),
        Some("region_alloc")
    );
    assert_eq!(regions[2].get("name").and_then(Value::as_str), Some("rr"));
    assert_eq!(
        regions[2].get("allocator").and_then(Value::as_str),
        Some("heap")
    );
    assert!(instruction_kinds(f).contains(&"region_alloc".to_string()));
}

#[test]
fn unsupported_marker_covers_only_load_and_unload() {
    let outcome = assert_ok(
        r#"  fn f () -> Unit effects filesystem do
    load "themis.ext.mod"
    unload ext_mod
    ret unit
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let mut found = Vec::new();
    for region in f.get("regions").and_then(Value::as_array).expect("regions") {
        for block in blocks(region) {
            for instruction in instructions(block) {
                if instruction.get("kind").and_then(Value::as_str) == Some("unsupported_construct")
                {
                    found.push((
                        instruction
                            .get("construct")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                        instruction
                            .get("source_text")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                    ));
                }
            }
        }
    }
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].0, "load");
    assert_eq!(found[0].1, "load \"themis.ext.mod\"");
    assert_eq!(found[1].0, "unload");
    assert_eq!(found[1].1, "unload ext_mod");
}

#[test]
fn lowering_is_byte_deterministic() {
    let source = module(
        r#"  enum opt { empty, full(Int) }
  fn pick (o: opt, x: Int) -> Int effects none do
    let v: Int = match o { empty -> 0, full(n) -> n }
    let w: Int = if x lt 0 then v else x
    ret w
  end"#,
    );
    let first = lower_source("test.themis", &source, None);
    let second = lower_source("test.themis", &source, None);
    assert!(first.ok && second.ok);
    assert_eq!(first.tir_json, second.tir_json);
    assert_eq!(first.digest, second.digest);
    let json = first.tir_json.as_ref().expect("json");
    assert_eq!(
        parse_json_strict(json.as_bytes()).expect("canonical json"),
        first.tir.expect("tir")
    );
    // Default source_revision is the sha256 of the exact source bytes.
    let document = parse_json_strict(json.as_bytes()).expect("doc");
    let prefix = document
        .get("source_revision")
        .and_then(Value::as_str)
        .expect("rev");
    assert!(prefix.starts_with("sha256:"));
    assert_eq!(prefix.len(), "sha256:".len() + 64);
}

#[test]
fn declaration_and_function_symbol_ids_match_collect_symbols() {
    let source = module(
        r#"  record boxed { v: Int }
  enum kind { a, b }
  capability cap_a
  grant cap_a at boundary edge
  const lim: Int = 5 budget 10
  trait show do
    fn render (p0: Int) -> Int effects none
  end
  impl show for Int do
    fn render (x: Int) -> Int effects none do
      ret x
    end
  end
  fn f (x: Int) -> Int effects none do
    ret x
  end
  export version 2 fn pub_fn (n: Int) -> Int effects none do
    ret n add lim
  end
  export version 1 capability cap_c
  export version 3 const k: Int = 7 budget 10"#,
    );
    let parsed = parse_module(source.as_bytes(), "test.themis");
    assert!(parsed.ok, "parse diagnostics: {:?}", parsed.diagnostics);
    let module = parsed.module.expect("module");
    let symbols = collect_symbols(&module);
    let trait_ids: HashSet<String> = symbols
        .iter()
        .filter(|symbol| symbol.kind == SymbolKind::Trait)
        .map(|symbol| symbol.id.clone())
        .collect();
    let expected: Vec<String> = symbols
        .iter()
        .filter(|symbol| match symbol.kind {
            SymbolKind::Record
            | SymbolKind::Enum
            | SymbolKind::Trait
            | SymbolKind::Impl
            | SymbolKind::Capability
            | SymbolKind::Grant
            | SymbolKind::Const => true,
            SymbolKind::Fn => !symbol
                .parent
                .as_ref()
                .map(|parent| trait_ids.contains(parent))
                .unwrap_or(false),
            _ => false,
        })
        .map(|symbol| symbol.id.clone())
        .collect();

    let outcome = lower_source("test.themis", &source, Some("test:symbols"));
    assert!(
        outcome.ok,
        "diagnostics: {:?}",
        outcome
            .diagnostics
            .iter()
            .map(|d| d.rendered.clone())
            .collect::<Vec<_>>()
    );
    let document = outcome.tir.as_ref().expect("tir");
    let decls = document
        .get("module")
        .and_then(|m| m.get("declarations"))
        .and_then(Value::as_array)
        .expect("declarations");
    let actual: Vec<String> = decls
        .iter()
        .map(|decl| {
            decl.get("symbol_id")
                .and_then(Value::as_str)
                .expect("symbol")
                .to_string()
        })
        .collect();
    assert_eq!(actual, expected);

    let functions = functions(document);
    let fn_decls: Vec<&str> = decls
        .iter()
        .filter(|decl| decl.get("kind").and_then(Value::as_str) == Some("fn"))
        .map(|decl| {
            decl.get("symbol_id")
                .and_then(Value::as_str)
                .expect("symbol")
        })
        .collect();
    let function_symbols: Vec<&str> = functions
        .iter()
        .map(|f| f.get("symbol_id").and_then(Value::as_str).expect("symbol"))
        .collect();
    assert_eq!(fn_decls, function_symbols);
}

#[test]
fn check_failure_passes_diagnostics_through_without_tir() {
    let source = module(
        r#"  fn f () -> Int effects none do
    ret true
  end"#,
    );
    let outcome = lower_source("test.themis", &source, Some("test:fail"));
    assert!(!outcome.ok);
    assert!(outcome.internal_error.is_none());
    assert!(outcome.tir.is_none());
    assert!(outcome.tir_json.is_none());
    assert!(outcome.digest.is_none());
    assert!(!outcome.diagnostics.is_empty());
    assert!(outcome
        .diagnostics
        .iter()
        .any(|d| d.code.starts_with("TYP-")));
}

fn assert_round_trip(items: &str) -> String {
    let source = module(items);
    let original = lower_source("test.themis", &source, Some("test:roundtrip"));
    assert!(
        original.ok,
        "original lowering failed: internal={:?} diagnostics={:?}",
        original.internal_error,
        original
            .diagnostics
            .iter()
            .map(|d| d.rendered.clone())
            .collect::<Vec<_>>()
    );
    let document = original.tir.as_ref().expect("tir document");
    let printed = match tir_to_ans(document) {
        Ok(text) => text,
        Err(message) => panic!("print failed: {}", message),
    };
    assert!(printed.ends_with('\n'));
    assert!(!printed.ends_with("\n\n"));
    let parsed = parse_module(printed.as_bytes(), "printed.themis");
    assert!(
        parsed.ok,
        "printed source did not parse: {:?}\nsource:\n{}",
        parsed
            .diagnostics
            .iter()
            .map(|d| d.rendered.clone())
            .collect::<Vec<_>>(),
        printed
    );
    let parsed_module = parsed.module.expect("parsed module");
    assert_eq!(canonical_text(&parsed_module), printed);

    let again = lower_source("printed.themis", &printed, Some("test:roundtrip"));
    assert!(
        again.ok,
        "re-lowering printed source failed: internal={:?} diagnostics={:?}\nprinted:\n{}",
        again.internal_error,
        again
            .diagnostics
            .iter()
            .map(|d| d.rendered.clone())
            .collect::<Vec<_>>(),
        printed
    );
    assert_eq!(original.tir_json, again.tir_json, "printed:\n{}", printed);
    assert_eq!(original.digest, again.digest, "printed:\n{}", printed);
    let symbol_ids = |outcome: &LowerOutcome| -> Vec<String> {
        let document = outcome.tir.as_ref().expect("tir document");
        let mut ids = Vec::new();
        for decl in document
            .get("module")
            .and_then(|m| m.get("declarations"))
            .and_then(Value::as_array)
            .expect("declarations")
        {
            ids.push(
                decl.get("symbol_id")
                    .and_then(Value::as_str)
                    .expect("declaration symbol_id")
                    .to_string(),
            );
        }
        for function in functions(document) {
            ids.push(
                function
                    .get("symbol_id")
                    .and_then(Value::as_str)
                    .expect("function symbol_id")
                    .to_string(),
            );
        }
        ids
    };
    assert_eq!(symbol_ids(&original), symbol_ids(&again));
    printed
}

fn assert_canonical_round_trip(source: &str) -> String {
    let original = lower_source("test.themis", source, Some("test:roundtrip"));
    assert!(
        original.ok,
        "lowering failed: internal={:?} diagnostics={:?}",
        original.internal_error,
        original
            .diagnostics
            .iter()
            .map(|d| d.rendered.clone())
            .collect::<Vec<_>>()
    );
    let printed = tir_to_ans(original.tir.as_ref().expect("tir"))
        .unwrap_or_else(|message| panic!("print failed: {}", message));
    assert_eq!(
        printed, source,
        "printed source drifted from canonical input"
    );
    let again = lower_source("printed.themis", &printed, Some("test:roundtrip"));
    assert!(
        again.ok,
        "re-lowering printed source failed: {:?}",
        again.diagnostics
    );
    assert_eq!(original.tir_json, again.tir_json);
    assert_eq!(original.digest, again.digest);
    printed
}

#[test]
fn printer_round_trip_records_and_fields() {
    let printed = assert_round_trip(
        r#"  record point { x: Int, y: Int }
  fn f (p: point) -> Int effects none do
    let q: point = { x: 1, y: 2 }
    let a: Int = q.x
    ret a add p.y
  end"#,
    );
    assert!(printed.contains("record point"));
    assert!(printed.contains("record point { x: Int, y: Int }"));
    assert!(printed.contains("p: point"));
    assert!(printed.contains("let q: point"));
    assert!(!printed.contains("let mut"));
}

#[test]
fn printer_round_trip_enum_match_payload_and_literal_arms() {
    let printed = assert_round_trip(
        r#"  enum opt { empty, full(Int) }
  fn choose (o: opt) -> Int effects none do
    ret match o { empty -> 0, full(v) -> v add 1 }
  end
  fn classify (n: Int) -> Int effects none do
    ret match n { 0 -> 10, 1 -> 20, other -> other }
  end"#,
    );
    assert!(printed.contains("match"));
    assert!(printed.contains("full(v)"));
}

#[test]
fn printer_round_trip_if_and_assignment() {
    let printed = assert_round_trip(
        r#"  fn f (x: Int) -> Int effects none do
    let mut y: Int = if x lt 0 then 0 else x
    y = y add 1
    ret y
  end"#,
    );
    assert!(printed.contains("let mut y: Int = if x lt 0 then 0 else x"));
    assert!(printed.contains("y = y add 1"));
}

#[test]
fn printer_round_trip_const_and_generic_call() {
    let printed = assert_round_trip(
        r#"  const k: Int = 21 budget 100
  fn identity[t] (x: t) -> t effects none do
    ret x
  end
  fn main () -> Int effects none do
    let a: Int = identity(k add k)
    ret a add k
  end"#,
    );
    assert!(printed.contains("const k: Int = 21 budget 100"));
    assert!(printed.contains("identity("));
}

#[test]
fn printer_round_trip_scope_and_region_alloc() {
    let printed = assert_round_trip(
        r#"  fn f (heap: Allocator) -> Int effects memory_mutate do
    scope s do
      let z: Int = 1
    end
    region rr alloc heap do
      let q: Int = 2
    end
    ret 3
  end"#,
    );
    assert!(printed.contains("scope s do"));
    assert!(printed.contains("region rr alloc heap do"));
}

#[test]
fn printer_round_trip_load_unload() {
    let printed = assert_round_trip(
        r#"  fn f () -> Unit effects filesystem do
    load "themis.ext.mod"
    unload ext_mod
    ret unit
  end"#,
    );
    assert!(printed.contains("load \"themis.ext.mod\""));
    assert!(printed.contains("unload ext_mod"));
}

#[test]
fn printer_round_trip_atomics_and_borrow() {
    let printed = assert_round_trip(
        r#"  fn f [region rr] (cell: atomic Int, tok: linear Int, allocator heap: Allocator) -> linear Int effects memory_mutate do
    store seq cell 1
    let old: Int = load seq cell
    let ok: Bool = cas seq cell old 2
    let a: atomic Int = atomic(old add 1)
    region rr alloc heap do
      let p: Int = 2
      let b: borrow rr Int = borrow rr p
      ret tok
    end
  end"#,
    );
    assert!(printed.contains("store seq"));
    assert!(printed.contains("cas seq"));
}

#[test]
fn printer_round_trip_tuple_and_array() {
    let printed = assert_round_trip(
        r#"  fn f () -> (Int, Bool) effects none do
    let t: (Int, Bool) = (1, true)
    let xs: array Int 3 = array(1, 2, 3)
    ret t
  end"#,
    );
    assert!(printed.contains("array (1, 2, 3)"));
}

#[test]
fn printer_round_trip_declarations_and_export_dispatch() {
    let printed = assert_round_trip(
        r#"  record boxed { v: Int }
  enum kind { a, b }
  capability cap_a
  grant cap_a at boundary edge
  const lim: Int = 5 budget 10
  trait show do
    fn render (p0: Int) -> Int effects none
  end
  impl show for Int do
    fn render (x: Int) -> Int effects none do
      ret x
    end
  end
  export version 2 fn pub_fn (n: Int) -> Int effects none do
    ret n add lim
  end
  export version 1 capability cap_c
  export version 3 const k: Int = 7 budget 10
  fn caller () -> Int effects none do
    ret dispatch pub_fn(4)
  end"#,
    );
    assert!(printed.contains("export version 2 fn pub_fn"));
    assert!(printed.contains("export version 1 capability cap_c"));
    assert!(printed.contains("dispatch pub_fn(4)"));
    assert!(printed.contains("impl show for Int do"));
}

#[test]
fn printer_round_trip_primitives_binops_not_and_move() {
    let printed = assert_round_trip(
        r#"  fn f (p0: Int, p1: Float, p2: Bool, p3: Text) -> Bool effects none do
    let sum: Int = p0 add p0 mul 2
    let diff: Int = p0 add 1 sub p0
    let ratio: Float = p1 add 1.5
    let flag: Bool = not (p0 lt 5)
    let moved: Int = move sum
    let txt: Bool = p3 eq "hi"
    ret flag and txt and p2
  end"#,
    );
    assert!(printed.contains("not (p0 lt 5)"));
    assert!(printed.contains("p0 add p0 mul 2"));
    assert!(printed.contains("p0 add 1 sub p0"));
    assert!(printed.contains("move sum"));
}

#[test]
fn printer_round_trip_canonical_text_identity() {
    let source = r#"module t id "themis.test.lower" generation 1 aliasing tree_borrows do
  enum opt { empty, full(Int) }
  fn identity [t] (p0: t) -> t effects none do
    ret p0
  end
  fn pick (p0: opt, p1: Int) -> Int effects none do
    let a: Int = if p1 lt 0 then 0 else p1
    let b: Int = identity(a)
    let mut c: Int = b
    c = c add 1
    ret match p0 { empty -> c, full(w0) -> w0 add c }
  end
end
"#;
    assert_canonical_round_trip(source);
}

#[test]
fn printer_round_trip_canonical_text_bool_text_and_wildcard() {
    let source = r#"module t id "themis.test.lower" generation 1 aliasing tree_borrows do
  fn classify (p0: Bool, p1: Text) -> Int effects none do
    let a: Int = match p0 { true -> 1, false -> 2 }
    ret match p1 { "x" -> a, "y" -> 0, _ -> 3 }
  end
end
"#;
    assert_canonical_round_trip(source);
}

fn find_cond_br_then_target(value: &Value) -> Option<String> {
    match value {
        Value::Object(map) => {
            if map.get("kind").and_then(Value::as_str) == Some("cond_br") {
                return map
                    .get("then")
                    .and_then(|edge| edge.get("target"))
                    .and_then(Value::as_str)
                    .map(str::to_string);
            }
            for child in map.values() {
                if let Some(found) = find_cond_br_then_target(child) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(items) => {
            for child in items {
                if let Some(found) = find_cond_br_then_target(child) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn replace_block_terminator_with_return(value: &mut Value, block_id: &str) -> bool {
    match value {
        Value::Object(map) => {
            if map.get("id").and_then(Value::as_str) == Some(block_id) {
                if let Some(terminator) = map.get("terminator").cloned() {
                    if terminator.get("kind").and_then(Value::as_str) == Some("br") {
                        let argument = terminator
                            .get("args")
                            .and_then(Value::as_array)
                            .and_then(|args| args.first())
                            .cloned()
                            .expect("branch result argument");
                        let mut replacement = std::collections::BTreeMap::new();
                        replacement.insert("kind".to_string(), Value::String("return".to_string()));
                        replacement.insert("value".to_string(), argument);
                        map.insert("terminator".to_string(), Value::Object(replacement));
                        return true;
                    }
                }
            }
            for child in map.values_mut() {
                if replace_block_terminator_with_return(child, block_id) {
                    return true;
                }
            }
            false
        }
        Value::Array(items) => {
            for child in items {
                if replace_block_terminator_with_return(child, block_id) {
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

#[test]
fn tir_to_ans_rejects_unrecognized_valid_tir_shape() {
    let outcome = assert_ok(
        r#"  fn f (p0: Int) -> Int effects none do
    ret if p0 lt 0 then 10 else 20
  end"#,
    );
    let mut document = outcome.tir.expect("tir document");
    let then_target = find_cond_br_then_target(&document).expect("cond_br then target");
    assert!(
        replace_block_terminator_with_return(&mut document, &then_target),
        "mutated branch block"
    );
    let errors = validate_document(&document);
    assert!(
        errors.is_empty(),
        "mutated document must stay valid: {:?}",
        errors
    );
    let error = tir_to_ans(&document).expect_err("foreign CFG shape must be rejected");
    assert!(
        error.starts_with("unrecognized TIR shape: "),
        "unexpected error: {}",
        error
    );
}

#[test]
fn canonical_text_does_not_depend_on_spans() {
    let source = "module m id \"m\" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects none do\n    ret 1\n  end\nend\n";
    let parsed = parse_module(source.as_bytes(), "a.themis");
    assert!(parsed.ok, "parse diagnostics: {:?}", parsed.diagnostics);
    let mut module = parsed.module.expect("module");
    let expected = canonical_text(&module);
    module.span.file = "<tir>".to_string();
    module.span.start_byte = 0;
    module.span.start_line = 0;
    module.name.span.file = "<other>".to_string();
    module.id.span.end_col = 99;
    if let themis_parser::Item::Fn(function) = &mut module.items[0] {
        function.span.file = "<tir>".to_string();
        function.span.end_byte = 77;
        function.name.span.start_col = 5;
    }
    assert_eq!(canonical_text(&module), expected);
}

fn declare_type<'a>(ty: &'a Value, what: &str) -> &'a Value {
    ty.get("type")
        .unwrap_or_else(|| panic!("{} type field", what))
}

fn find_let_instruction<'a>(function: &'a Value, name: &str) -> &'a Value {
    for region in function
        .get("regions")
        .and_then(Value::as_array)
        .expect("regions")
    {
        for block in blocks(region) {
            for instruction in instructions(block) {
                if instruction.get("kind").and_then(Value::as_str) == Some("let")
                    && instruction.get("name").and_then(Value::as_str) == Some(name)
                {
                    return instruction;
                }
            }
        }
    }
    panic!("missing let instruction {:?}", name);
}

fn assert_lossless_items(items: &str) -> String {
    let source = module(items);
    let parsed = parse_module(source.as_bytes(), "test.themis");
    assert!(
        parsed.ok,
        "source parse diagnostics: {:?}",
        parsed
            .diagnostics
            .iter()
            .map(|d| d.rendered.clone())
            .collect::<Vec<_>>()
    );
    let source_module = parsed.module.expect("source module");
    let canonical_source = canonical_text(&source_module);
    let original = lower_source("test.themis", &source, Some("test:lossless"));
    assert!(
        original.ok,
        "original lowering failed: internal={:?} diagnostics={:?}",
        original.internal_error,
        original
            .diagnostics
            .iter()
            .map(|d| d.rendered.clone())
            .collect::<Vec<_>>()
    );
    let printed = tir_to_ans(original.tir.as_ref().expect("tir"))
        .unwrap_or_else(|message| panic!("print failed: {}", message));
    assert_eq!(
        printed, canonical_source,
        "printed source must equal canonical input"
    );
    let printed_parsed = parse_module(printed.as_bytes(), "printed.themis");
    assert!(
        printed_parsed.ok,
        "printed source did not parse: {:?}",
        printed_parsed.diagnostics
    );
    let printed_module = printed_parsed.module.expect("printed module");
    assert_eq!(canonical_text(&printed_module), printed);
    let again = lower_source("printed.themis", &printed, Some("test:lossless"));
    assert!(
        again.ok,
        "re-lowering printed source failed: internal={:?} diagnostics={:?}\nprinted:\n{}",
        again.internal_error,
        again
            .diagnostics
            .iter()
            .map(|d| d.rendered.clone())
            .collect::<Vec<_>>(),
        printed
    );
    assert_eq!(original.tir_json, again.tir_json, "printed:\n{}", printed);
    assert_eq!(original.digest, again.digest, "printed:\n{}", printed);
    let spec_before = original
        .tir
        .as_ref()
        .and_then(|d| d.get("module"))
        .and_then(|m| m.get("metadata"))
        .and_then(|m| m.get("specializations"))
        .cloned();
    let spec_after = again
        .tir
        .as_ref()
        .and_then(|d| d.get("module"))
        .and_then(|m| m.get("metadata"))
        .and_then(|m| m.get("specializations"))
        .cloned();
    assert_eq!(spec_before, spec_after);
    let ids_before: Vec<String> = collect_symbols(&source_module)
        .iter()
        .map(|symbol| symbol.id.clone())
        .collect();
    let ids_after: Vec<String> = collect_symbols(&printed_module)
        .iter()
        .map(|symbol| symbol.id.clone())
        .collect();
    assert_eq!(ids_before, ids_after);
    let doc_before = original.tir.as_ref().expect("tir");
    let doc_after = again.tir.as_ref().expect("tir");
    let decl_ids = |document: &Value| -> Vec<String> {
        document
            .get("module")
            .and_then(|m| m.get("declarations"))
            .and_then(Value::as_array)
            .expect("declarations")
            .iter()
            .map(|decl| {
                decl.get("symbol_id")
                    .and_then(Value::as_str)
                    .expect("symbol id")
                    .to_string()
            })
            .collect()
    };
    assert_eq!(decl_ids(doc_before), decl_ids(doc_after));
    printed
}

#[test]
fn arguments_carry_source_parameter_names() {
    let outcome = assert_ok(
        r#"  fn f (x: Int, flag: Bool) -> Int effects none do
    ret x
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let args = f
        .get("arguments")
        .and_then(Value::as_array)
        .expect("arguments");
    assert_eq!(args.len(), 2);
    assert_eq!(args[0].get("id").and_then(Value::as_str), Some("v0"));
    assert_eq!(args[0].get("name").and_then(Value::as_str), Some("x"));
    assert_eq!(
        args[0]
            .get("type")
            .and_then(|t| t.get("kind"))
            .and_then(Value::as_str),
        Some("i64")
    );
    assert_eq!(args[1].get("id").and_then(Value::as_str), Some("v1"));
    assert_eq!(args[1].get("name").and_then(Value::as_str), Some("flag"));
    assert_eq!(
        args[1]
            .get("type")
            .and_then(|t| t.get("kind"))
            .and_then(Value::as_str),
        Some("bool")
    );
}

#[test]
fn record_alias_generic_and_nongeneric_types_json() {
    let outcome = assert_ok(
        r#"  record card { num: Int, tag: Bool }
  record box[t] { item: t }
  record wrapper { b: box<Int>, c: card }
  fn f (b: box<Int>, p: card) -> box<Int> effects none do
    let x: card = p
    let y: box<Int> = b
    ret y
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let decls = document
        .get("module")
        .and_then(|m| m.get("declarations"))
        .and_then(Value::as_array)
        .expect("declarations");
    let wrapper = decls
        .iter()
        .find(|d| d.get("name").and_then(Value::as_str) == Some("wrapper"))
        .expect("wrapper declaration");
    let fields = wrapper
        .get("fields")
        .and_then(Value::as_array)
        .expect("wrapper fields");
    let b_ty = declare_type(&fields[0], "wrapper.b");
    assert_eq!(b_ty.get("kind").and_then(Value::as_str), Some("record"));
    assert_eq!(b_ty.get("name").and_then(Value::as_str), Some("box"));
    assert_eq!(
        b_ty.get("args").and_then(Value::as_array).map(Vec::len),
        Some(1)
    );
    assert_eq!(
        b_ty.get("args")
            .and_then(Value::as_array)
            .map(|args| args[0].get("kind").and_then(Value::as_str)),
        Some(Some("i64"))
    );
    let c_ty = declare_type(&fields[1], "wrapper.c");
    assert_eq!(c_ty.get("kind").and_then(Value::as_str), Some("record"));
    assert_eq!(c_ty.get("name").and_then(Value::as_str), Some("card"));
    assert_eq!(
        c_ty.get("args").and_then(Value::as_array).map(Vec::len),
        Some(0)
    );

    let f = &functions(document)[0];
    let signature = f.get("signature").expect("signature");
    let params = signature
        .get("params")
        .and_then(Value::as_array)
        .expect("params");
    assert_eq!(params[0].get("name").and_then(Value::as_str), Some("box"));
    assert_eq!(params[1].get("name").and_then(Value::as_str), Some("card"));
    assert_eq!(
        signature
            .get("result")
            .and_then(|t| t.get("name"))
            .and_then(Value::as_str),
        Some("box")
    );
    let args = f
        .get("arguments")
        .and_then(Value::as_array)
        .expect("arguments");
    assert_eq!(
        args[0]
            .get("type")
            .and_then(|t| t.get("name"))
            .and_then(Value::as_str),
        Some("box")
    );
    assert_eq!(
        args[1]
            .get("type")
            .and_then(|t| t.get("name"))
            .and_then(Value::as_str),
        Some("card")
    );
    let x_let = find_let_instruction(f, "x");
    assert_eq!(
        x_let
            .get("type")
            .and_then(|t| t.get("name"))
            .and_then(Value::as_str),
        Some("card")
    );
    let y_let = find_let_instruction(f, "y");
    assert_eq!(
        y_let
            .get("type")
            .and_then(|t| t.get("name"))
            .and_then(Value::as_str),
        Some("box")
    );
}

#[test]
fn record_alias_nested_in_container_types() {
    let outcome = assert_ok(
        r#"  record card { num: Int, tag: Bool }
  record box[t] { item: t }
  fn f (tup: (box<Int>, card), cb: fn (box<Int>) -> card) -> Unit effects none do
    ret unit
  end
  fn g [region rr] (allocator heap: Allocator, b: box<Int>) -> Int effects memory_mutate do
    region rr alloc heap do
      let r: borrow rr box<Int> = borrow rr b
      ret 1
    end
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let tup = &f
        .get("arguments")
        .and_then(Value::as_array)
        .expect("arguments")[0]
        .get("type")
        .expect("tup type");
    let elems = tup
        .get("elements")
        .and_then(Value::as_array)
        .expect("tuple elements");
    assert_eq!(elems[0].get("name").and_then(Value::as_str), Some("box"));
    assert_eq!(
        elems[0]
            .get("args")
            .and_then(Value::as_array)
            .map(|a| a[0].get("kind").and_then(Value::as_str)),
        Some(Some("i64"))
    );
    assert_eq!(elems[1].get("name").and_then(Value::as_str), Some("card"));
    let cb = &f
        .get("arguments")
        .and_then(Value::as_array)
        .expect("arguments")[1]
        .get("type")
        .expect("cb type");
    let fn_params = cb
        .get("params")
        .and_then(Value::as_array)
        .expect("fn params");
    assert_eq!(
        fn_params[0].get("name").and_then(Value::as_str),
        Some("box")
    );
    assert_eq!(
        cb.get("result")
            .and_then(|t| t.get("name"))
            .and_then(Value::as_str),
        Some("card")
    );
    let g = &functions(document)[1];
    let borrow_let = find_let_instruction(g, "r");
    let borrow_ty = borrow_let.get("type").expect("borrow type");
    assert_eq!(
        borrow_ty.get("kind").and_then(Value::as_str),
        Some("borrow")
    );
    assert_eq!(
        borrow_ty
            .get("target")
            .and_then(|t| t.get("name"))
            .and_then(Value::as_str),
        Some("box")
    );
    assert_eq!(
        borrow_ty
            .get("target")
            .and_then(|t| t.get("args"))
            .and_then(Value::as_array)
            .map(|a| a[0].get("kind").and_then(Value::as_str)),
        Some(Some("i64"))
    );
}

#[test]
fn inferred_types_and_inline_records_stay_structural() {
    let outcome = assert_ok(
        r#"  record card { num: Int, tag: Bool }
  fn f (p: card) -> Int effects none do
    let q = p
    let r: record { num: Int, tag: Bool } = { num: 1, tag: true }
    ret q.num add r.num
  end
  fn g (r: record { num: Int, tag: Bool }) -> Int effects none do
    ret r.num
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let q_let = find_let_instruction(f, "q");
    let q_ty = q_let.get("type").expect("q type");
    assert_eq!(q_ty.get("kind").and_then(Value::as_str), Some("record"));
    assert!(q_ty.get("name").is_none());
    assert!(q_ty.get("args").is_none());
    let r_lit = instructions(&blocks(region(f, 0))[0])
        .iter()
        .find(|i| i.get("kind").and_then(Value::as_str) == Some("record_literal"))
        .expect("record_literal");
    let r_ty = r_lit.get("type").expect("record_literal type");
    assert_eq!(r_ty.get("kind").and_then(Value::as_str), Some("record"));
    assert!(r_ty.get("name").is_none());
    assert!(r_ty.get("args").is_none());
    let g = &functions(document)[1];
    let g_arg_ty = g
        .get("arguments")
        .and_then(Value::as_array)
        .expect("arguments")[0]
        .get("type")
        .expect("arg type");
    assert_eq!(g_arg_ty.get("kind").and_then(Value::as_str), Some("record"));
    assert!(g_arg_ty.get("name").is_none());
    assert!(g_arg_ty.get("args").is_none());
}

#[test]
fn record_pattern_switch_arm_json_and_scrutinee_field() {
    let outcome = assert_ok(
        r#"  record card { num: Int, tag: Bool }
  fn num_field (c: card) -> Int effects none do
    ret match c { card { num: k, tag: _ } -> k }
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let entry_block = &blocks(region(f, 0))[0];
    let switch = entry_block.get("terminator").expect("switch");
    let arms = switch.get("arms").and_then(Value::as_array).expect("arms");
    assert_eq!(arms.len(), 1);
    let arm = &arms[0];
    assert_eq!(
        arm.get("pattern_kind").and_then(Value::as_str),
        Some("record")
    );
    assert_eq!(arm.get("record_name").and_then(Value::as_str), Some("card"));
    let fields = arm.get("fields").and_then(Value::as_array).expect("fields");
    assert_eq!(fields[0].get("name").and_then(Value::as_str), Some("num"));
    let num_pat = fields[0].get("pattern").expect("num pattern");
    assert_eq!(num_pat.get("kind").and_then(Value::as_str), Some("ident"));
    assert_eq!(num_pat.get("name").and_then(Value::as_str), Some("k"));
    assert_eq!(fields[1].get("name").and_then(Value::as_str), Some("tag"));
    assert_eq!(
        fields[1]
            .get("pattern")
            .and_then(|p| p.get("kind"))
            .and_then(Value::as_str),
        Some("wildcard")
    );
    let arm_block = &blocks(region(f, 0))[1];
    let arm_instrs = instructions(arm_block);
    let field_instr = arm_instrs
        .iter()
        .find(|i| i.get("kind").and_then(Value::as_str) == Some("scrutinee_field"))
        .expect("scrutinee_field");
    assert_eq!(
        field_instr.get("scrutinee").and_then(Value::as_str),
        Some("v0")
    );
    let path: Vec<&str> = field_instr
        .get("path")
        .and_then(Value::as_array)
        .expect("path")
        .iter()
        .map(|v| v.as_str().expect("path step"))
        .collect();
    assert_eq!(path, vec!["num"]);
    assert_eq!(
        field_instr
            .get("type")
            .and_then(|t| t.get("kind"))
            .and_then(Value::as_str),
        Some("i64")
    );
    assert!(!instruction_kinds(f).contains(&"field".to_string()));
}

#[test]
fn nested_record_pattern_binder_paths_accumulate() {
    let outcome = assert_ok(
        r#"  record inner { flag: Bool }
  record outer { inner: inner }
  fn pick (o: outer) -> Bool effects none do
    ret match o { outer { inner: inner { flag: b } } -> b }
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let mut fields: Vec<(Vec<String>, String)> = Vec::new();
    for region in f.get("regions").and_then(Value::as_array).expect("regions") {
        for block in blocks(region) {
            for instruction in instructions(block) {
                if instruction.get("kind").and_then(Value::as_str) == Some("scrutinee_field") {
                    let path = instruction
                        .get("path")
                        .and_then(Value::as_array)
                        .expect("path")
                        .iter()
                        .map(|step| step.as_str().expect("step").to_string())
                        .collect();
                    let ty = instruction
                        .get("type")
                        .and_then(|t| t.get("kind"))
                        .and_then(Value::as_str)
                        .expect("type kind")
                        .to_string();
                    fields.push((path, ty));
                }
            }
        }
    }
    assert_eq!(
        fields,
        vec![(
            vec!["inner".to_string(), "flag".to_string()],
            "bool".to_string()
        )]
    );
}

#[test]
fn record_pattern_inside_variant_payload_resets_scrutinee() {
    let outcome = assert_ok(
        r#"  record inner { flag: Bool }
  enum holder { some(inner), absent }
  record outer { choice: holder, num: Int }
  fn pick (o: outer) -> Bool effects none do
    ret match o { outer { choice: some(inner { flag: b }), num: _ } -> b, _ -> false }
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let mut fields: Vec<(Vec<String>, String, String)> = Vec::new();
    for region in f.get("regions").and_then(Value::as_array).expect("regions") {
        for block in blocks(region) {
            for instruction in instructions(block) {
                if instruction.get("kind").and_then(Value::as_str) == Some("scrutinee_field") {
                    fields.push((
                        string_array(instruction, "path"),
                        instruction
                            .get("scrutinee")
                            .and_then(Value::as_str)
                            .expect("scrutinee")
                            .to_string(),
                        instruction
                            .get("type")
                            .and_then(|t| t.get("kind"))
                            .and_then(Value::as_str)
                            .expect("type kind")
                            .to_string(),
                    ));
                }
            }
        }
    }
    assert_eq!(fields.len(), 2);
    assert_eq!(fields[0].0, vec!["choice".to_string()]);
    assert_eq!(fields[0].2, "enum");
    let payload = f
        .get("regions")
        .and_then(Value::as_array)
        .expect("regions")
        .iter()
        .flat_map(blocks)
        .flat_map(instructions)
        .find(|i| i.get("kind").and_then(Value::as_str) == Some("variant_payload"))
        .expect("variant_payload");
    let payload_id = payload.get("id").and_then(Value::as_str).expect("id");
    assert_eq!(payload.get("scrutinee").and_then(Value::as_str), Some("v1"));
    assert!(payload.get("name").is_none());
    assert_eq!(fields[1].0, vec!["flag".to_string()]);
    assert_eq!(fields[1].1, payload_id);
    assert_eq!(fields[1].2, "bool");
    let printed = assert_lossless_items(
        r#"  record inner { flag: Bool }
  enum holder { some(inner), absent }
  record outer { choice: holder, num: Int }
  fn pick (o: outer) -> Bool effects none do
    ret match o { outer { choice: some(inner { flag: b }), num: _ } -> b, _ -> false }
  end"#,
    );
    assert!(printed.contains("some(inner { flag: b })"));
}

fn string_array(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .expect("string array")
        .iter()
        .map(|item| item.as_str().expect("string item").to_string())
        .collect()
}

#[test]
fn refutable_record_arm_with_variant_subpattern_and_catchall() {
    let outcome = assert_ok(
        r#"  enum option { absent, some(Int) }
  record outer { choice: option, flag: Bool }
  fn inspect (o: outer) -> Int effects none do
    ret match o { outer { choice: some(n), flag: _ } -> n, _ -> 0 }
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let entry_block = &blocks(region(f, 0))[0];
    let switch = entry_block.get("terminator").expect("switch");
    assert!(switch.get("default").is_none());
    let arms = switch.get("arms").and_then(Value::as_array).expect("arms");
    assert_eq!(arms.len(), 2);
    let record_arm = &arms[0];
    assert_eq!(
        record_arm.get("pattern_kind").and_then(Value::as_str),
        Some("record")
    );
    let fields = record_arm
        .get("fields")
        .and_then(Value::as_array)
        .expect("fields");
    assert_eq!(fields.len(), 2);
    let choice_pat = fields[0].get("pattern").expect("choice pattern");
    assert_eq!(
        choice_pat.get("kind").and_then(Value::as_str),
        Some("variant")
    );
    assert_eq!(
        choice_pat.get("variant").and_then(Value::as_str),
        Some("some")
    );
    assert_eq!(
        choice_pat.get("payload_count").and_then(Value::as_i64),
        Some(1)
    );
    let payload = choice_pat
        .get("payload")
        .and_then(Value::as_array)
        .expect("payload");
    assert_eq!(payload.len(), 1);
    assert_eq!(
        payload[0].get("kind").and_then(Value::as_str),
        Some("ident")
    );
    assert_eq!(payload[0].get("name").and_then(Value::as_str), Some("n"));
    assert_eq!(
        arms[1].get("pattern_kind").and_then(Value::as_str),
        Some("wildcard")
    );
    let arm_block = &blocks(region(f, 0))[1];
    let arm_instrs = instructions(arm_block);
    let field_instr = arm_instrs
        .iter()
        .find(|i| i.get("kind").and_then(Value::as_str) == Some("scrutinee_field"))
        .expect("scrutinee_field");
    let field_path: Vec<&str> = field_instr
        .get("path")
        .and_then(Value::as_array)
        .expect("path")
        .iter()
        .map(|step| step.as_str().expect("step"))
        .collect();
    assert_eq!(field_path, vec!["choice"]);
    assert_eq!(
        field_instr
            .get("type")
            .and_then(|t| t.get("kind"))
            .and_then(Value::as_str),
        Some("enum")
    );
    let payload_instr = arm_instrs
        .iter()
        .find(|i| i.get("kind").and_then(Value::as_str) == Some("variant_payload"))
        .expect("variant_payload");
    assert_eq!(
        payload_instr.get("scrutinee").and_then(Value::as_str),
        field_instr.get("id").and_then(Value::as_str)
    );
    assert_eq!(payload_instr.get("name").and_then(Value::as_str), Some("n"));
}

#[test]
fn variant_payload_binder_name_present_for_binder_absent_for_wildcard() {
    let outcome = assert_ok(
        r#"  enum action { stop(Int), go }
  fn stop_value (a: action) -> Int effects none do
    ret match a { stop(n) -> n, go -> 0 }
  end
  fn stop_wild (a: action) -> Int effects none do
    ret match a { stop(_) -> 0, go -> 0 }
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let collect_payloads = |function: &Value| -> Vec<Value> {
        let mut out = Vec::new();
        for region in function
            .get("regions")
            .and_then(Value::as_array)
            .expect("regions")
        {
            for block in blocks(region) {
                for instruction in instructions(block) {
                    if instruction.get("kind").and_then(Value::as_str) == Some("variant_payload") {
                        out.push(instruction.clone());
                    }
                }
            }
        }
        out
    };
    let named = collect_payloads(&functions(document)[0]);
    assert_eq!(named.len(), 1);
    assert_eq!(named[0].get("name").and_then(Value::as_str), Some("n"));
    let unnamed = collect_payloads(&functions(document)[1]);
    assert_eq!(unnamed.len(), 1);
    assert!(unnamed[0].get("name").is_none());
}

#[test]
fn irrefutable_record_arm_with_trailing_arm_lowers_and_round_trips() {
    let items = r#"  record card { num: Int, tag: Bool }
  fn f (c: card) -> Int effects none do
    ret match c { card { num: k, tag: _ } -> k, _ -> 0 }
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let switch = blocks(region(f, 0))[0]
        .get("terminator")
        .expect("switch terminator");
    assert_eq!(switch.get("kind").and_then(Value::as_str), Some("switch"));
    let arms = switch.get("arms").and_then(Value::as_array).expect("arms");
    assert_eq!(arms.len(), 2);
    assert_eq!(
        arms[0].get("pattern_kind").and_then(Value::as_str),
        Some("record")
    );
    let fields = arms[0]
        .get("fields")
        .and_then(Value::as_array)
        .expect("record fields");
    assert_eq!(fields[0].get("name").and_then(Value::as_str), Some("num"));
    assert_eq!(fields[1].get("name").and_then(Value::as_str), Some("tag"));
    assert_eq!(
        arms[1].get("pattern_kind").and_then(Value::as_str),
        Some("wildcard")
    );
    let printed = assert_lossless_items(items);
    assert!(printed.contains("card { num: k, tag: _ } -> k, _ -> 0"));
}

#[test]
fn trait_signature_params_carry_names_and_types() {
    let outcome = assert_ok(
        r#"  trait stamp [t] do
    fn stamp (item: t) -> Text effects none
  end
  fn dummy () -> Unit effects none do
    ret unit
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let trait_decl = document
        .get("module")
        .and_then(|m| m.get("declarations"))
        .and_then(Value::as_array)
        .expect("declarations")
        .iter()
        .find(|d| d.get("kind").and_then(Value::as_str) == Some("trait"))
        .expect("trait declaration");
    let method = &trait_decl
        .get("methods")
        .and_then(Value::as_array)
        .expect("trait methods")[0];
    let params = method
        .get("signature")
        .and_then(|s| s.get("params"))
        .and_then(Value::as_array)
        .expect("signature params");
    assert_eq!(params.len(), 1);
    assert_eq!(params[0].get("name").and_then(Value::as_str), Some("item"));
    let ty = params[0].get("type").expect("param type");
    assert_eq!(ty.get("kind").and_then(Value::as_str), Some("param"));
    assert_eq!(ty.get("name").and_then(Value::as_str), Some("t"));
    let printed = tir_to_ans(document).expect("print");
    assert!(printed.contains("(item: t)"));
    assert!(!printed.contains("p0"));
}

#[test]
fn canonical_round_trip_trait_and_impl_param_names() {
    let printed = assert_lossless_items(
        r#"  trait stamp [t] do
    fn stamp (item: t) -> Text effects none
  end
  impl [t] stamp for t do
    fn stamp (item: t) -> Text effects none do
      ret "x"
    end
  end"#,
    );
    assert!(printed.contains("impl [t] stamp for t do"));
    assert!(printed.contains("fn stamp (item: t)"));
    assert!(!printed.contains("fn stamp [t]"));
}

#[test]
fn impl_method_generic_params_are_own_only() {
    let outcome = assert_ok(
        r#"  trait stamp [t] do
    fn plain (item: t) -> Text effects none
    fn generic (item: t) -> Text effects none
  end
  impl [t] stamp for t do
    fn plain (item: t) -> Text effects none do
      ret "x"
    end
    fn generic [u] (item: t) -> Text effects none do
      ret "x"
    end
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let decls = document
        .get("module")
        .and_then(|m| m.get("declarations"))
        .and_then(Value::as_array)
        .expect("declarations");
    let impl_decl = decls
        .iter()
        .find(|d| d.get("kind").and_then(Value::as_str) == Some("impl"))
        .expect("impl declaration");
    let impl_generics = impl_decl
        .get("generic_params")
        .and_then(Value::as_array)
        .expect("impl generic params");
    assert_eq!(impl_generics.len(), 1);
    assert_eq!(
        impl_generics[0].get("name").and_then(Value::as_str),
        Some("t")
    );
    let plain = &functions(document)[0];
    let plain_generics = plain
        .get("generic_params")
        .and_then(Value::as_array)
        .expect("plain generic params");
    assert!(plain_generics.is_empty());
    let generic = &functions(document)[1];
    let own = generic
        .get("generic_params")
        .and_then(Value::as_array)
        .expect("generic params");
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].get("name").and_then(Value::as_str), Some("u"));
}

#[test]
fn canonical_round_trip_impl_method_own_generic() {
    let printed = assert_lossless_items(
        r#"  trait stamp [t] do
    fn stamp (item: t) -> Text effects none
  end
  impl [t] stamp for t do
    fn stamp [u] (item: t) -> Text effects none do
      ret "x"
    end
  end"#,
    );
    assert!(printed.contains("impl [t] stamp for t do"));
    assert!(printed.contains("fn stamp [u] (item: t)"));
    assert!(!printed.contains("fn stamp [t]"));
}

#[test]
fn arguments_carry_modifiers() {
    let outcome = assert_ok(
        r#"  fn take (move v: linear Int, allocator a: Allocator, grant p: Text, n: Int) -> linear Int effects memory_mutate do
    ret v
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let args = functions(document)[0]
        .get("arguments")
        .and_then(Value::as_array)
        .expect("arguments");
    assert_eq!(args.len(), 4);
    assert_eq!(
        args[0].get("modifier").and_then(Value::as_str),
        Some("move")
    );
    assert_eq!(args[0].get("name").and_then(Value::as_str), Some("v"));
    assert_eq!(
        args[1].get("modifier").and_then(Value::as_str),
        Some("allocator")
    );
    assert_eq!(args[1].get("name").and_then(Value::as_str), Some("a"));
    assert_eq!(
        args[2].get("modifier").and_then(Value::as_str),
        Some("grant")
    );
    assert_eq!(args[2].get("name").and_then(Value::as_str), Some("p"));
    assert!(args[3].get("modifier").is_none());
    assert_eq!(args[3].get("name").and_then(Value::as_str), Some("n"));
}

#[test]
fn canonical_round_trip_argument_modifiers() {
    let printed = assert_lossless_items(
        r#"  fn take (move v: linear Int, allocator a: Allocator, grant p: Text, n: Int) -> linear Int effects memory_mutate do
    ret v
  end"#,
    );
    assert!(printed.contains("move v: linear Int"));
    assert!(printed.contains("allocator a: Allocator"));
    assert!(printed.contains("grant p: Text"));
}

#[test]
fn re_lower_preserves_specializations_for_generic_fn_and_impl() {
    let source = module(
        r#"  trait stamp [t] do
    fn stamp (item: t) -> Text effects none
  end
  impl [t] stamp for t do
    fn stamp [u] (item: t) -> Text effects none do
      ret "x"
    end
  end
  fn identity[t] (x: t) -> t effects none do
    ret x
  end
  fn take (move v: linear Int, allocator heap: Allocator) -> linear Int effects memory_mutate do
    let a: Int = identity(1)
    ret v
  end"#,
    );
    let first = lower_source("test.themis", &source, Some("test:spec"));
    assert!(
        first.ok,
        "first lowering failed: {:?}",
        first.internal_error
    );
    let printed = tir_to_ans(first.tir.as_ref().expect("tir")).expect("print");
    let second = lower_source("printed.themis", &printed, Some("test:spec"));
    assert!(
        second.ok,
        "re-lowering failed: {:?} {:?}",
        second.internal_error, second.diagnostics
    );
    assert_eq!(first.tir_json, second.tir_json);
    assert_eq!(first.digest, second.digest);
    let specializations = |outcome: &LowerOutcome| -> Value {
        outcome
            .tir
            .as_ref()
            .and_then(|d| d.get("module"))
            .and_then(|m| m.get("metadata"))
            .and_then(|m| m.get("specializations"))
            .cloned()
            .expect("specializations")
    };
    let before = specializations(&first);
    assert!(!before.as_array().expect("specs array").is_empty());
    assert_eq!(before, specializations(&second));
}

#[test]
fn canonical_round_trip_irrefutable_record_arm_with_trailing_arm() {
    let printed = assert_lossless_items(
        r#"  record card { num: Int, tag: Text }
  fn f (c: card) -> Int effects none do
    ret match c { card { num: k, tag: _ } -> k, _ -> 0 }
  end"#,
    );
    assert!(printed.contains("card { num: k, tag: _ } -> k, _ -> 0"));
}

#[test]
fn canonical_round_trip_nested_record_pattern_with_trailing_arm() {
    let printed = assert_lossless_items(
        r#"  record inner { flag: Bool }
  record card { inner: inner, num: Int }
  fn f (c: card) -> Int effects none do
    ret match c { card { inner: inner { flag: b }, num: k } -> if b then k else 0, _ -> 0 }
  end"#,
    );
    assert!(
        printed.contains("card { inner: inner { flag: b }, num: k } -> if b then k else 0, _ -> 0")
    );
}

#[test]
fn dispatch_callee_resolves_to_export_name() {
    let outcome = assert_ok(
        r#"  export version 1 fn target (n: Int) -> Int effects none do
    ret n
  end
  export version 2 fn other (n: Int) -> Int effects none do
    ret n add 1
  end
  fn caller (n: Int) -> Int effects none do
    ret dispatch other(n) add dispatch target(n)
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let exports = document
        .get("module")
        .and_then(|m| m.get("export_table"))
        .and_then(|t| t.get("exports"))
        .and_then(Value::as_array)
        .expect("exports");
    let export_names: HashSet<&str> = exports
        .iter()
        .filter_map(|e| e.get("export_name").and_then(Value::as_str))
        .collect();
    let caller = &functions(document)[2];
    let mut callees = Vec::new();
    for region in caller
        .get("regions")
        .and_then(Value::as_array)
        .expect("regions")
    {
        for block in blocks(region) {
            for instruction in instructions(block) {
                if instruction.get("kind").and_then(Value::as_str) == Some("dispatch") {
                    callees.push(
                        instruction
                            .get("callee")
                            .and_then(Value::as_str)
                            .expect("callee")
                            .to_string(),
                    );
                }
            }
        }
    }
    assert_eq!(callees.len(), 2);
    for callee in &callees {
        assert!(
            export_names.contains(callee.as_str()),
            "callee {:?}",
            callee
        );
    }
    assert!(callees.contains(&"target".to_string()));
    assert!(callees.contains(&"other".to_string()));
}

#[test]
fn canonical_round_trip_named_record_aliases() {
    let printed = assert_lossless_items(
        r#"  record card { num: Int, tag: Bool }
  record box[t] { item: t }
  record wrapper { b: box<Int>, c: card }
  fn f (b: box<Int>, p: card) -> box<Int> effects none do
    let x: card = p
    let y: box<Int> = b
    let z: box<Int> = { item: y.item add x.num }
    ret z
  end"#,
    );
    assert!(printed.contains("wrapper { b: box <Int>, c: card }"));
    assert!(printed.contains("p: card"));
    assert!(printed.contains("-> box <Int>"));
}

#[test]
fn canonical_round_trip_generic_record_specialization() {
    let printed = assert_lossless_items(
        r#"  record box[t] { item: t }
  fn identity[t] (x: t) -> t effects none do
    ret x
  end
  fn main () -> Int effects none do
    let b: box<Int> = { item: 1 }
    let c: box<Int> = identity(b)
    ret c.item
  end"#,
    );
    assert!(printed.contains("record box [t]"));
    let source = module(
        r#"  record box[t] { item: t }
  fn identity[t] (x: t) -> t effects none do
    ret x
  end
  fn main () -> Int effects none do
    let b: box<Int> = { item: 1 }
    let c: box<Int> = identity(b)
    ret c.item
  end"#,
    );
    let outcome = lower_source("test.themis", &source, Some("test:lossless"));
    assert!(outcome.ok, "{:?}", outcome.internal_error);
    let document = outcome.tir.as_ref().expect("tir");
    let specs = document
        .get("module")
        .and_then(|m| m.get("metadata"))
        .and_then(|m| m.get("specializations"))
        .and_then(Value::as_array)
        .expect("specializations");
    let record_spec = specs
        .iter()
        .find(|s| {
            s.get("identity")
                .and_then(Value::as_str)
                .map(|id| id.ends_with("record#0[i64]"))
                .unwrap_or(false)
        })
        .expect("record#0[i64] specialization");
    let type_args = record_spec
        .get("type_args")
        .and_then(Value::as_array)
        .expect("type_args");
    assert_eq!(type_args.len(), 1);
    assert_eq!(
        type_args[0].get("kind").and_then(Value::as_str),
        Some("i64")
    );
}

#[test]
fn canonical_round_trip_record_patterns() {
    let printed = assert_lossless_items(
        r#"  record inner { flag: Bool }
  record card { num: Int, tag: Bool, inner: inner }
  fn pick (c: card) -> Int effects none do
    ret match c { card { num: k, tag: _, inner: inner { flag: b } } -> if b then k else 0 }
  end"#,
    );
    assert!(printed.contains("card { num: k, tag: _, inner: inner { flag: b } }"));
}

#[test]
fn canonical_round_trip_refutable_record_arm_variant_subpattern() {
    let printed = assert_lossless_items(
        r#"  enum option { absent, some(Int) }
  record outer { choice: option, flag: Bool }
  fn inspect (o: outer) -> Int effects none do
    ret match o { outer { choice: some(n), flag: _ } -> n, _ -> 0 }
  end"#,
    );
    assert!(printed.contains("outer { choice: some(n), flag: _ }"));
}

#[test]
fn canonical_round_trip_variant_payload_binders() {
    let printed = assert_lossless_items(
        r#"  enum action { stop(Int), go }
  fn stop_value (a: action) -> Int effects none do
    ret match a { stop(n) -> n, go -> 0 }
  end
  fn stop_wild (a: action) -> Int effects none do
    ret match a { stop(_) -> 0, go -> 0 }
  end"#,
    );
    assert!(printed.contains("stop(n)"));
    assert!(printed.contains("stop(_)"));
}

#[test]
fn canonical_round_trip_if_match_let_mut_assign() {
    let printed = assert_lossless_items(
        r#"  enum opt { empty, full(Int) }
  fn choose (o: opt, x: Int) -> Int effects none do
    let mut y: Int = if x lt 0 then 0 else x
    y = y add 1
    ret match o { empty -> y, full(v) -> v add y }
  end"#,
    );
    assert!(printed.contains("let mut y: Int = if x lt 0 then 0 else x"));
    assert!(printed.contains("y = y add 1"));
    assert!(printed.contains("full(v)"));
}

#[test]
fn canonical_round_trip_scope_and_region() {
    let printed = assert_lossless_items(
        r#"  fn f (heap: Allocator) -> Int effects memory_mutate do
    scope s do
      let z: Int = 1
    end
    region rr alloc heap do
      let q: Int = 2
    end
    ret 3
  end"#,
    );
    assert!(printed.contains("scope s do"));
    assert!(printed.contains("region rr alloc heap do"));
}

#[test]
fn canonical_round_trip_export_dispatch_and_generic_fn() {
    let printed = assert_lossless_items(
        r#"  record box[t] { item: t }
  fn identity[t] (x: t) -> t effects none do
    ret x
  end
  export version 1 fn target (n: Int) -> Int effects none do
    ret n add 1
  end
  fn caller () -> Int effects none do
    let a: Int = target(4)
    let v: Int = identity(a)
    let b: box<Int> = { item: v }
    ret dispatch target(b.item)
  end"#,
    );
    assert!(printed.contains("export version 1 fn target"));
    assert!(printed.contains("dispatch target(b.item)"));
}

#[test]
fn canonical_round_trip_atomic_borrow_trait_const_and_literals() {
    let printed = assert_lossless_items(
        r#"  trait show do
    fn render (p0: Int) -> Int effects none
  end
  impl show for Int do
    fn render (x: Int) -> Int effects none do
      ret x
    end
  end
  capability cap_a
  grant cap_a at boundary edge
  const k: Int = 21 budget 100
  const greeting: Text = "hi" budget 100
  fn literals (raw: Bytes) -> Bool effects none do
    let f: Float = 1.5
    let s: Text = greeting
    ret s eq "hi"
  end
  fn atomics [region rr] (cell: atomic Int, heap: Allocator) -> Int effects memory_mutate do
    let old: Int = load seq cell
    let ok: Bool = cas seq cell old k
    let wrapped: atomic Int = atomic(old add 1)
    store seq cell k
    region rr alloc heap do
      let p: Int = load seq wrapped
      let b: borrow rr Int = borrow rr p
      ret if ok then k else old
    end
  end"#,
    );
    assert!(printed.contains("trait show do"));
    assert!(printed.contains("impl show for Int do"));
    assert!(printed.contains("const greeting: Text = \"hi\" budget 100"));
    assert!(printed.contains("let f: Float = 1.5"));
    assert!(printed.contains("let ok: Bool = cas seq cell old k"));
    assert!(printed.contains("let wrapped: atomic Int = atomic (old add 1)"));
    assert!(printed.contains("store seq cell k"));
    assert!(printed.contains("load seq wrapped"));
    assert!(printed.contains("borrow rr p"));
}

#[test]
fn record_alias_in_enum_variant_payload_and_impl_for_type() {
    let source_items = r#"  record box[t] { item: t }
  enum holder { empty, some(box<Int>) }
  trait show do
    fn render (p0: Int) -> Int effects none
  end
  impl show for box<Int> do
    fn render (x: Int) -> Int effects none do
      ret x
    end
  end
  fn id_holder (h: holder) -> holder effects none do
    ret h
  end"#;
    let outcome = assert_ok(source_items);
    let document = outcome.tir.as_ref().expect("tir");
    let decls = document
        .get("module")
        .and_then(|m| m.get("declarations"))
        .and_then(Value::as_array)
        .expect("declarations");
    let enum_decl = decls
        .iter()
        .find(|d| d.get("kind").and_then(Value::as_str) == Some("enum"))
        .expect("enum declaration");
    let variants = enum_decl
        .get("variants")
        .and_then(Value::as_array)
        .expect("variants");
    let some = variants
        .iter()
        .find(|v| v.get("name").and_then(Value::as_str) == Some("some"))
        .expect("some variant");
    let payload = some
        .get("payload")
        .and_then(Value::as_array)
        .expect("payload");
    assert_eq!(payload.len(), 1);
    let payload_ty = &payload[0];
    assert_eq!(
        payload_ty.get("kind").and_then(Value::as_str),
        Some("record")
    );
    assert_eq!(payload_ty.get("name").and_then(Value::as_str), Some("box"));
    let args = payload_ty
        .get("args")
        .and_then(Value::as_array)
        .expect("alias args");
    assert_eq!(args.len(), 1);
    assert_eq!(args[0].get("kind").and_then(Value::as_str), Some("i64"));
    let fields = payload_ty
        .get("fields")
        .and_then(Value::as_array)
        .expect("alias fields");
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].get("name").and_then(Value::as_str), Some("item"));

    let impl_decl = decls
        .iter()
        .find(|d| d.get("kind").and_then(Value::as_str) == Some("impl"))
        .expect("impl declaration");
    let for_type = impl_decl.get("for_type").expect("for_type");
    assert_eq!(for_type.get("kind").and_then(Value::as_str), Some("record"));
    assert_eq!(for_type.get("name").and_then(Value::as_str), Some("box"));
    let for_args = for_type
        .get("args")
        .and_then(Value::as_array)
        .expect("for_type args");
    assert_eq!(for_args.len(), 1);
    assert_eq!(for_args[0].get("kind").and_then(Value::as_str), Some("i64"));

    let printed = assert_lossless_items(source_items);
    assert!(printed.contains("some(box <Int>)"));
    assert!(printed.contains("impl show for box <Int> do"));
}

#[test]
fn tir_29_to_32_are_documented_unprintable_public_fn_without_export() {
    // TIR-29..TIR-32 are valid 0.0.6 documents, but each declares a function
    // with visibility "public" while module.export_table.exports is empty.
    // tir_to_ans keeps the printer invariant that public functions require an
    // export entry instead of inventing source, so all four fail with the
    // same documented error.
    let manifest = env!("CARGO_MANIFEST_DIR");
    for name in ["TIR-29.json", "TIR-30.json", "TIR-31.json", "TIR-32.json"] {
        let path = format!("{}/../../../spec/tir/fixtures/{}", manifest, name);
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {}", path, e));
        let document = parse_json_strict(&bytes).unwrap_or_else(|e| panic!("{} json: {}", name, e));
        let errors = validate_document(&document);
        assert!(errors.is_empty(), "{} invalid: {:?}", name, errors);
        let error = tir_to_ans(&document).expect_err("fixture has no printable export table");
        assert_eq!(
            error,
            "unrecognized TIR shape: function f0 has visibility \"public\" but no export entry",
            "{}",
            name
        );
    }
}

fn mutate_first_int_arm_value(value: &mut Value, new_value: i64) -> bool {
    match value {
        Value::Object(map) => {
            if map.get("pattern_kind").and_then(Value::as_str) == Some("int") {
                map.insert("value".to_string(), Value::Int(new_value));
                return true;
            }
            for child in map.values_mut() {
                if mutate_first_int_arm_value(child, new_value) {
                    return true;
                }
            }
            false
        }
        Value::Array(items) => {
            for child in items {
                if mutate_first_int_arm_value(child, new_value) {
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

#[test]
fn tir_to_ans_rejects_negative_int_pattern_as_unrecognized() {
    let outcome = assert_ok(
        r#"  fn f (n: Int) -> Int effects none do
    ret match n { 0 -> 1, _ -> 2 }
  end"#,
    );
    let mut document = outcome.tir.expect("tir document");
    assert!(mutate_first_int_arm_value(&mut document, -1));
    let errors = validate_document(&document);
    assert!(
        errors.is_empty(),
        "mutated document must be valid: {:?}",
        errors
    );
    let error = tir_to_ans(&document).expect_err("negative int pattern is unprintable");
    assert!(
        error.starts_with("unrecognized TIR shape: "),
        "unexpected error: {}",
        error
    );
    assert!(
        error.contains("negative integer"),
        "unexpected error: {}",
        error
    );
}

// ---------------------------------------------------------------------------
// Stage B (B4b): lower/print round trips on the typed Stage B model
// ---------------------------------------------------------------------------

fn instruction_of_kind<'a>(function: &'a Value, kind: &str) -> &'a Value {
    for region in function
        .get("regions")
        .and_then(Value::as_array)
        .expect("regions")
    {
        for block in blocks(region) {
            for instruction in instructions(block) {
                if instruction.get("kind").and_then(Value::as_str) == Some(kind) {
                    return instruction;
                }
            }
        }
    }
    panic!("no instruction of kind {:?}", kind);
}

fn module_value(document: &Value) -> &Value {
    document.get("module").expect("module")
}

#[test]
fn result_constructors_and_types_lower() {
    let outcome = assert_ok(
        r#"  fn f (x: Int) -> Result <Int, Text> effects none do
    let a: Result <Int, Text> = ok(x)
    let b: Result <Int, Text> = err("bad")
    ret a
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let kinds = instruction_kinds(f);
    assert!(kinds.contains(&"ok".to_string()));
    assert!(kinds.contains(&"err".to_string()));
    let sig = f.get("signature").expect("signature");
    assert_eq!(
        sig.get("result")
            .and_then(|r| r.get("kind"))
            .and_then(Value::as_str),
        Some("result")
    );
}

#[test]
fn option_constructors_and_none_lower() {
    let outcome = assert_ok(
        r#"  fn f (x: Int) -> Option <Int> effects none do
    let a: Option <Int> = some(x)
    let b: Option <Int> = none
    ret a
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let kinds = instruction_kinds(f);
    assert!(kinds.contains(&"some".to_string()));
    assert!(kinds.contains(&"none".to_string()));
}

#[test]
fn propagate_result_emits_relation_and_round_trips() {
    let printed = assert_round_trip(
        r#"  trait Convert [t] do
    fn convert_err () -> t effects none
  end
  impl Convert for Text do
    fn convert_err () -> Text effects none do
      ret "e"
    end
  end
  fn forward (res: Result <Int, Text>) -> Result <Int, Text> effects none do
    ret ok(res propagate)
  end"#,
    );
    assert!(printed.contains("res propagate"));
    let source = module(
        r#"  trait Convert [t] do
    fn convert_err () -> t effects none
  end
  impl Convert for Text do
    fn convert_err () -> Text effects none do
      ret "e"
    end
  end
  fn forward (res: Result <Int, Text>) -> Result <Int, Text> effects none do
    ret ok(res propagate)
  end"#,
    );
    let outcome = lower_source("test.themis", &source, Some("test:case"));
    let document = outcome.tir.as_ref().expect("tir");
    let forward = functions(document)
        .iter()
        .find(|f| f.get("display_name").and_then(Value::as_str) == Some("forward"))
        .expect("forward");
    let propagate = instruction_of_kind(forward, "propagate");
    assert_eq!(
        propagate
            .get("conversion_relation_id")
            .and_then(Value::as_str),
        Some("rel_Text_Text")
    );
    let relations = module_value(document)
        .get("conversion_relations")
        .and_then(Value::as_array)
        .expect("conversion_relations");
    assert!(relations
        .iter()
        .any(|r| r.get("id").and_then(Value::as_str) == Some("rel_Text_Text")));
}

#[test]
fn propagate_option_synthesizes_relation_and_round_trips() {
    let printed = assert_round_trip(
        r#"  fn opt_forward (opt: Option <Int>) -> Option <Int> effects none do
    let v: Int = opt propagate
    ret some(v)
  end"#,
    );
    assert!(printed.contains("opt propagate"));
    let source = module(
        r#"  fn opt_forward (opt: Option <Int>) -> Option <Int> effects none do
    let v: Int = opt propagate
    ret some(v)
  end"#,
    );
    let outcome = lower_source("test.themis", &source, Some("test:case"));
    let document = outcome.tir.as_ref().expect("tir");
    let propagate = instruction_of_kind(&functions(document)[0], "propagate");
    assert_eq!(
        propagate
            .get("conversion_relation_id")
            .and_then(Value::as_str),
        Some("rel_option_i64")
    );
    let relations = module_value(document)
        .get("conversion_relations")
        .and_then(Value::as_array)
        .expect("conversion_relations");
    assert!(relations
        .iter()
        .any(|r| r.get("id").and_then(Value::as_str) == Some("rel_option_i64")));
}

#[test]
fn convert_to_emits_convert_instruction_and_round_trips() {
    let items = r#"  trait Convert [t] do
    fn convert_err () -> t effects none
  end
  impl Convert for Text do
    fn convert_err () -> Text effects none do
      ret "e"
    end
  end
  fn to_text (msg: Text) -> Result <Int, Text> effects none do
    ret err(convert_to Text (msg))
  end"#;
    let printed = assert_round_trip(items);
    assert!(printed.contains("convert_to Text (msg)"));
    let source = module(items);
    let outcome = lower_source("test.themis", &source, Some("test:case"));
    let document = outcome.tir.as_ref().expect("tir");
    let f = functions(document)
        .iter()
        .find(|f| f.get("display_name").and_then(Value::as_str) == Some("to_text"))
        .expect("to_text");
    let convert = instruction_of_kind(f, "convert");
    assert_eq!(
        convert
            .get("conversion_relation_id")
            .and_then(Value::as_str),
        Some("rel_Text_Text")
    );
}

#[test]
fn panic_emits_runtime_check_and_termination_and_round_trips() {
    let items = r#"  fn boom (flag: Bool) -> Unit effects none do
    ret panic resource_exhaustion flag
  end"#;
    let printed = assert_round_trip(items);
    assert!(printed.contains("panic resource_exhaustion flag"));
    let source = module(items);
    let outcome = lower_source("test.themis", &source, Some("test:case"));
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let panic = instruction_of_kind(f, "panic");
    assert_eq!(
        panic.get("class").and_then(Value::as_str),
        Some("resource_exhaustion")
    );
    assert_eq!(
        panic.get("termination").and_then(Value::as_str),
        Some("abort")
    );
    let check_id = panic
        .get("runtime_check_id")
        .and_then(Value::as_str)
        .expect("runtime_check_id");
    let checks = module_value(document)
        .get("runtime_checks")
        .and_then(Value::as_array)
        .expect("runtime_checks");
    assert!(checks
        .iter()
        .any(|c| c.get("check_id").and_then(Value::as_str) == Some(check_id)));
    let ids = f
        .get("runtime_check_ids")
        .and_then(Value::as_array)
        .expect("runtime_check_ids");
    assert!(ids.iter().any(|id| id.as_str() == Some(check_id)));
}

#[test]
fn capability_class_grant_audit_and_attenuate_round_trip() {
    let items = r#"  capability net network
  grant net at boundary entry_main audit
  export version 1 fn entry (grant c: capability net) -> capability net effects network do
    ret c
  end
  fn narrow (c: capability net) -> capability net effects network do
    let local: capability net = attenuate c { read, call }
    ret local
  end"#;
    let printed = assert_round_trip(items);
    assert!(printed.contains("capability net network"));
    assert!(printed.contains("grant net at boundary entry_main audit"));
    assert!(printed.contains("attenuate c { read, call }"));
    let source = module(items);
    let outcome = lower_source("test.themis", &source, Some("test:case"));
    let document = outcome.tir.as_ref().expect("tir");
    let decls = module_value(document)
        .get("declarations")
        .and_then(Value::as_array)
        .expect("declarations");
    let capability = decls
        .iter()
        .find(|d| d.get("kind").and_then(Value::as_str) == Some("capability"))
        .expect("capability declaration");
    assert_eq!(
        capability.get("class").and_then(Value::as_str),
        Some("network")
    );
    let grant = decls
        .iter()
        .find(|d| d.get("kind").and_then(Value::as_str) == Some("grant"))
        .expect("grant declaration");
    assert_eq!(grant.get("audit").and_then(Value::as_bool), Some(true));
    let entry = functions(document)
        .iter()
        .find(|f| f.get("display_name").and_then(Value::as_str) == Some("entry"))
        .expect("entry");
    let grant_instr = instruction_of_kind(entry, "capability_grant");
    assert_eq!(
        grant_instr.get("boundary").and_then(Value::as_str),
        Some("entry_main")
    );
    let narrow = functions(document)
        .iter()
        .find(|f| f.get("display_name").and_then(Value::as_str) == Some("narrow"))
        .expect("narrow");
    let derive = instruction_of_kind(narrow, "capability_derive");
    assert_eq!(
        derive.get("capability").and_then(Value::as_str),
        Some("net")
    );
}

#[test]
fn derived_capability_is_revoked_at_scope_exit_after_consumption() {
    // The derived capability is moved into `use_cap` inside the scope; the
    // lexical scope exit then emits capability_revoke for the derived handle.
    let outcome = assert_ok(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn use_cap (move v: capability fs) -> capability fs effects none do
    ret v
  end
  fn run (c: capability fs) -> Int effects filesystem do
    let mut answer: Int = 0
    scope s do
      let d: capability fs = attenuate c { read }
      use_cap(move d)
      answer = 1
    end
    ret answer
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let run = functions(document)
        .iter()
        .find(|f| f.get("display_name").and_then(Value::as_str) == Some("run"))
        .expect("run");
    let derive = instruction_of_kind(run, "capability_derive");
    let derive_id = derive.get("id").and_then(Value::as_str).expect("derive id");
    let mut revoke_values = Vec::new();
    for region in run
        .get("regions")
        .and_then(Value::as_array)
        .expect("regions")
    {
        for block in blocks(region) {
            for instruction in instructions(block) {
                if instruction.get("kind").and_then(Value::as_str) == Some("capability_revoke") {
                    if let Some(value) = instruction.get("value").and_then(Value::as_str) {
                        revoke_values.push(value.to_string());
                    }
                }
            }
        }
    }
    assert!(
        revoke_values.iter().any(|value| value == derive_id),
        "the scope exit revokes the derived capability handle; revokes: {revoke_values:?}"
    );
}

#[test]
fn returned_derived_capability_is_transferred_not_revoked() {
    // Returning a derived capability transfers it to the caller; the callee
    // must not emit a capability_revoke for the returned handle.
    let outcome = assert_ok(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn narrow (c: capability fs) -> capability fs effects filesystem do
    let local: capability fs = attenuate c { read }
    ret local
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let narrow = functions(document)
        .iter()
        .find(|f| f.get("display_name").and_then(Value::as_str) == Some("narrow"))
        .expect("narrow");
    assert!(narrow.get("regions").is_some());
    for region in narrow
        .get("regions")
        .and_then(Value::as_array)
        .expect("regions")
    {
        for block in blocks(region) {
            for instruction in instructions(block) {
                assert_ne!(
                    instruction.get("kind").and_then(Value::as_str),
                    Some("capability_revoke"),
                    "a returned capability handle must remain live for the caller"
                );
            }
        }
    }
}

#[test]
fn returned_derived_capability_through_move_and_identity_call_is_not_revoked() {
    // A direct `ret move local` and a forwarding identity call both transfer
    // the same host handle to the caller. The callee must not revoke any
    // derived handle whose value escapes on either path.
    let outcome = assert_ok(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn identity (move v: capability fs) -> capability fs effects none do
    ret v
  end
  fn forward (c: capability fs) -> capability fs effects filesystem do
    let local: capability fs = attenuate c { read }
    ret identity(move local)
  end
  fn direct (c: capability fs) -> capability fs effects filesystem do
    let local: capability fs = attenuate c { read }
    ret move local
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    for name in ["forward", "direct"] {
        let function = functions(document)
            .iter()
            .find(|f| f.get("display_name").and_then(Value::as_str) == Some(name))
            .expect("function");
        for region in function
            .get("regions")
            .and_then(Value::as_array)
            .expect("regions")
        {
            for block in blocks(region) {
                for instruction in instructions(block) {
                    assert_ne!(
                        instruction.get("kind").and_then(Value::as_str),
                        Some("capability_revoke"),
                        "{name}: a returned capability handle must remain live for the caller"
                    );
                }
            }
        }
    }
}

#[test]
fn composite_capability_return_is_not_revoked() {
    // Returning a tuple or Option that carries a capability transfers the
    // handle to the caller. Revoking it at the callee exit would leave the
    // returned composite holding a dead handle.
    let outcome = assert_ok(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn make_tuple (c: capability fs) -> (capability fs, Int) effects filesystem do
    let d: capability fs = attenuate c { read }
    ret (move d, 1)
  end
  fn make_option (c: capability fs) -> Option <capability fs> effects filesystem do
    let d: capability fs = attenuate c { read }
    ret some(move d)
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    for name in ["make_tuple", "make_option"] {
        let function = functions(document)
            .iter()
            .find(|f| f.get("display_name").and_then(Value::as_str) == Some(name))
            .expect("function");
        for region in function
            .get("regions")
            .and_then(Value::as_array)
            .expect("regions")
        {
            for block in blocks(region) {
                for instruction in instructions(block) {
                    assert_ne!(
                        instruction.get("kind").and_then(Value::as_str),
                        Some("capability_revoke"),
                        "{name}: a returned composite keeps its capability handle live"
                    );
                }
            }
        }
    }
}

#[test]
fn call_returned_capability_is_not_auto_revoked() {
    // A capability returned from a call can alias a provisioned root grant or
    // an outer-owned handle; its provenance is not visible here, so automatic
    // revocation leaves it for program lifetime rather than risk killing a
    // root grant or a live composite handle.
    let outcome = assert_ok(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn make_cap (c: capability fs) -> capability fs effects filesystem do
    let d: capability fs = attenuate c { read }
    ret d
  end
  fn consume (c: capability fs) -> Int effects filesystem do
    make_cap(move c)
    ret 0
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let consume = functions(document)
        .iter()
        .find(|f| f.get("display_name").and_then(Value::as_str) == Some("consume"))
        .expect("consume");
    for region in consume
        .get("regions")
        .and_then(Value::as_array)
        .expect("regions")
    {
        for block in blocks(region) {
            for instruction in instructions(block) {
                assert_ne!(
                    instruction.get("kind").and_then(Value::as_str),
                    Some("capability_revoke"),
                    "a call-returned capability handle is not auto-revoked"
                );
            }
        }
    }
}

#[test]
fn root_grant_forwarded_through_call_is_not_revoked() {
    // Dropping the result of an identity call on a grant must not revoke the
    // process-wide provisioned root grant.
    let outcome = assert_ok(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn identity (move v: capability fs) -> capability fs effects none do
    ret v
  end
  export version 1 fn run (grant c: capability fs) -> Int effects none do
    identity(move c)
    ret 0
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let run = functions(document)
        .iter()
        .find(|f| f.get("display_name").and_then(Value::as_str) == Some("run"))
        .expect("run");
    for region in run
        .get("regions")
        .and_then(Value::as_array)
        .expect("regions")
    {
        for block in blocks(region) {
            for instruction in instructions(block) {
                assert_ne!(
                    instruction.get("kind").and_then(Value::as_str),
                    Some("capability_revoke"),
                    "the provisioned root grant must stay live"
                );
            }
        }
    }
}

#[test]
fn extracted_composite_capability_is_not_revoked() {
    // A handle extracted from a record, forwarded through a call and also
    // retained in the returned record must stay live.
    let outcome = assert_ok(
        r#"  capability fs filesystem
  grant fs at boundary main
  record box { cap: capability fs, n: Int }
  fn identity (move v: capability fs) -> capability fs effects none do
    ret v
  end
  fn keep (c: capability fs) -> box effects filesystem do
    let d: capability fs = attenuate c { read }
    let t: box = { cap: move d, n: 1 }
    let x: capability fs = t.cap
    identity(move x)
    ret t
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let keep = functions(document)
        .iter()
        .find(|f| f.get("display_name").and_then(Value::as_str) == Some("keep"))
        .expect("keep");
    for region in keep
        .get("regions")
        .and_then(Value::as_array)
        .expect("regions")
    {
        for block in blocks(region) {
            for instruction in instructions(block) {
                assert_ne!(
                    instruction.get("kind").and_then(Value::as_str),
                    Some("capability_revoke"),
                    "a capability carried by the returned record must stay live"
                );
            }
        }
    }
}

#[test]
fn branch_derived_capabilities_are_not_revoked_at_join() {
    // A handle created inside an if branch does not dominate the join block;
    // it must not be auto-revoked by the enclosing scope exit.
    let outcome = assert_ok(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn choose (c1: capability fs, c2: capability fs, b: Bool) -> Option <capability fs> effects filesystem do
    let x: capability fs = if b then attenuate c1 { read } else attenuate c2 { read }
    ret some(move x)
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let choose = functions(document)
        .iter()
        .find(|f| f.get("display_name").and_then(Value::as_str) == Some("choose"))
        .expect("choose");
    for region in choose
        .get("regions")
        .and_then(Value::as_array)
        .expect("regions")
    {
        for block in blocks(region) {
            for instruction in instructions(block) {
                assert_ne!(
                    instruction.get("kind").and_then(Value::as_str),
                    Some("capability_revoke"),
                    "branch-derived handles are opaque and not revoked at the join"
                );
            }
        }
    }
}

#[test]
fn region_and_arena_alloc_round_trip() {
    let items = r#"  fn region_use (heap: Allocator) -> Int effects memory_mutate do
    region rr alloc heap do
      let b: Int = alloc heap Int
      ret 1
    end
  end
  fn arena_use (heap: Allocator) -> Int effects memory_mutate do
    arena ar alloc heap do
      let c2: Int = alloc heap Int
      ret 1
    end
  end"#;
    let printed = assert_round_trip(items);
    assert!(printed.contains("region rr alloc heap do"));
    assert!(printed.contains("arena ar alloc heap do"));
    assert!(printed.contains("alloc heap Int"));
    let source = module(items);
    let outcome = lower_source("test.themis", &source, Some("test:case"));
    let document = outcome.tir.as_ref().expect("tir");
    let f = functions(document)
        .iter()
        .find(|f| f.get("display_name").and_then(Value::as_str) == Some("region_use"))
        .expect("region_use");
    let r_alloc = region(f, 1);
    assert_eq!(
        r_alloc.get("kind").and_then(Value::as_str),
        Some("region_alloc")
    );
    assert_eq!(r_alloc.get("name").and_then(Value::as_str), Some("rr"));
    assert_eq!(
        r_alloc.get("allocator").and_then(Value::as_str),
        Some("heap")
    );
    let alloc = instruction_of_kind(f, "alloc");
    assert_eq!(alloc.get("allocator").and_then(Value::as_str), Some("heap"));
    assert_eq!(alloc.get("region").and_then(Value::as_str), Some("rr"));
    let arena_fn = functions(document)
        .iter()
        .find(|f| f.get("display_name").and_then(Value::as_str) == Some("arena_use"))
        .expect("arena_use");
    let r_arena = region(arena_fn, 1);
    assert_eq!(r_arena.get("kind").and_then(Value::as_str), Some("arena"));
    assert_eq!(r_arena.get("name").and_then(Value::as_str), Some("ar"));
    assert_eq!(
        r_arena.get("allocator").and_then(Value::as_str),
        Some("heap")
    );
}

#[test]
fn structured_scope_task_and_checkpoint_round_trip() {
    let items = r#"  fn scoped (x: Int, cancel tok: Int) -> Int effects cancel, task_control do
    scope s0 collect_all timeout 250 milliseconds cancel tok do
      task t0 do
        checkpoint tok
      end
      join
    end
    ret x
  end"#;
    let printed = assert_round_trip(items);
    assert!(printed.contains("scope s0 collect_all timeout 250 milliseconds cancel tok do"));
    assert!(printed.contains("task t0 do"));
    assert!(printed.contains("checkpoint tok"));
    assert!(printed.contains("join"));
    let source = module(items);
    let outcome = lower_source("test.themis", &source, Some("test:case"));
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let scope = region(f, 1);
    assert_eq!(scope.get("kind").and_then(Value::as_str), Some("scope"));
    assert_eq!(
        scope.get("policy").and_then(Value::as_str),
        Some("collect_all")
    );
    assert_eq!(
        scope
            .get("timeout")
            .and_then(|t| t.get("value"))
            .and_then(Value::as_i64),
        Some(250)
    );
    assert_eq!(
        scope.get("cancel_token").and_then(Value::as_str),
        Some("tok")
    );
    let task = region(f, 2);
    assert_eq!(task.get("kind").and_then(Value::as_str), Some("task"));
    assert_eq!(task.get("name").and_then(Value::as_str), Some("t0"));
    assert_eq!(task.get("parent_scope").and_then(Value::as_str), Some("s0"));
    let kinds = instruction_kinds(f);
    for kind in ["task_spawn", "task_join", "scope_join", "cancel"] {
        assert!(kinds.contains(&kind.to_string()), "missing {}", kind);
    }
    let checkpoint = instruction_of_kind(f, "cancel");
    assert!(checkpoint
        .get("path_id")
        .and_then(Value::as_str)
        .expect("cancel path_id")
        .starts_with("p.f0."));
}

#[test]
fn sibling_tasks_spawn_overlap_and_join_at_scope_exit() {
    let items = r#"  fn run (cell: atomic Int, cancel tok: Int) -> Unit effects cancel, memory_mutate do
    scope s0 collect_all timeout 250 milliseconds cancel tok do
      task t1 do
        atomic seq store cell = 1
        ret unit
      end
      task t2 do
        atomic relaxed store cell = 2
        ret unit
      end
      join
    end
    ret unit
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    assert_eq!(
        region(f, 1).get("kind").and_then(Value::as_str),
        Some("scope")
    );
    let scope = region(f, 1);
    let kinds = region_instruction_kinds(scope);
    assert_eq!(
        kinds,
        vec![
            "task_spawn",
            "task_spawn",
            "task_join",
            "task_join",
            "scope_join"
        ]
    );
    assert_eq!(region_task_values(scope, "task_spawn"), vec!["t1", "t2"]);
    assert_eq!(region_task_values(scope, "task_join"), vec!["t1", "t2"]);
    assert_eq!(
        region(f, 2).get("kind").and_then(Value::as_str),
        Some("task")
    );
    assert_eq!(
        region(f, 3).get("kind").and_then(Value::as_str),
        Some("task")
    );
    for task_index in [2usize, 3usize] {
        let task = region(f, task_index);
        assert!(
            !region_instruction_kinds(task)
                .iter()
                .any(|kind| kind == "task_join"),
            "task region {} must not contain task_join",
            task_index
        );
    }
}

#[test]
fn parent_statement_between_tasks_keeps_source_order() {
    let items = r#"  fn run (cell: atomic Int, cancel tok: Int) -> Unit effects cancel, memory_mutate do
    scope s0 collect_all timeout 250 milliseconds cancel tok do
      task t1 do
        atomic seq store cell = 1
        ret unit
      end
      atomic seq store cell = 2
      task t2 do
        atomic seq store cell = 3
        ret unit
      end
      join
    end
    ret unit
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let scope = region(f, 1);
    let kinds = region_instruction_kinds(scope);
    assert_eq!(
        kinds,
        vec![
            "task_spawn",
            "const",
            "store_atomic",
            "task_spawn",
            "task_join",
            "task_join",
            "scope_join"
        ]
    );
    let scope_blocks = blocks(scope);
    let block_kinds: Vec<Vec<String>> = scope_blocks
        .iter()
        .map(|block| {
            instructions(block)
                .iter()
                .map(|instruction| {
                    instruction
                        .get("kind")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string()
                })
                .collect()
        })
        .collect();
    assert_eq!(block_kinds[0], vec!["task_spawn"]);
    assert_eq!(block_kinds[1], vec!["const", "store_atomic", "task_spawn"]);
    assert_eq!(block_kinds[2], vec!["task_join", "task_join", "scope_join"]);
}

#[test]
fn parent_statement_after_task_emitted_before_joins() {
    let items = r#"  fn run (cell: atomic Int, cancel tok: Int) -> Unit effects cancel, memory_mutate do
    scope s0 collect_all timeout 250 milliseconds cancel tok do
      task t1 do
        atomic seq store cell = 1
        ret unit
      end
      atomic seq store cell = 2
      join
    end
    ret unit
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let scope = region(f, 1);
    assert_eq!(
        region_instruction_kinds(scope),
        vec![
            "task_spawn",
            "const",
            "store_atomic",
            "task_join",
            "scope_join"
        ]
    );
}

#[test]
fn sibling_join_order_matches_spawn_order_with_three_tasks() {
    let items = r#"  fn run (cell: atomic Int, cancel tok: Int) -> Unit effects cancel, memory_mutate do
    scope s0 collect_all timeout 250 milliseconds cancel tok do
      task t1 do
        atomic seq store cell = 1
        ret unit
      end
      task t2 do
        atomic seq store cell = 2
        ret unit
      end
      task t3 do
        atomic seq store cell = 3
        ret unit
      end
      join
    end
    ret unit
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let scope = region(f, 1);
    assert_eq!(
        region_instruction_kinds(scope),
        vec![
            "task_spawn",
            "task_spawn",
            "task_spawn",
            "task_join",
            "task_join",
            "task_join",
            "scope_join"
        ]
    );
    assert_eq!(
        region_task_values(scope, "task_spawn"),
        vec!["t1", "t2", "t3"]
    );
    assert_eq!(
        region_task_values(scope, "task_join"),
        vec!["t1", "t2", "t3"]
    );
}

#[test]
fn structured_scope_task_join_round_trip_order() {
    let items = r#"  fn scoped (cell: atomic Int, cancel tok: Int) -> Unit effects cancel, memory_mutate do
    scope s0 collect_all timeout 250 milliseconds cancel tok do
      task t1 do
        store seq cell 1
        ret unit
      end
      store seq cell 2
      task t2 do
        store relaxed cell 3
        ret unit
      end
      join
    end
    ret unit
  end"#;
    let printed = assert_round_trip(items);
    let t1 = printed.find("task t1 do").expect("task t1");
    let t1_end = t1 + printed[t1..].find("end").expect("task t1 end");
    let store = printed.find("store seq cell 2").expect("parent store seq");
    let t2 = printed.find("task t2 do").expect("task t2");
    let t2_end = t2 + printed[t2..].find("end").expect("task t2 end");
    let join = t2_end + printed[t2_end..].find("join").expect("scope join");
    assert!(t1 < t1_end && t1_end < store);
    assert!(store < t2 && t2 < t2_end && t2_end < join);
    let close = join + printed[join..].find("end").expect("scope end");
    assert!(join < close);
}

#[test]
fn nested_scope_joins_at_its_own_exit() {
    let items = r#"  fn run (cell: atomic Int, cancel tok: Int, cancel inner_tok: Int) -> Unit effects cancel, memory_mutate do
    scope outer collect_all timeout 250 milliseconds cancel tok do
      task t1 do
        atomic seq store cell = 1
        ret unit
      end
      scope inner collect_all timeout 250 milliseconds cancel inner_tok do
        task t2 do
          atomic seq store cell = 2
          ret unit
        end
        join
      end
      join
    end
    ret unit
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let regions = f.get("regions").and_then(Value::as_array).expect("regions");
    let scope_by_name = |name: &str| -> &Value {
        regions
            .iter()
            .find(|r| {
                r.get("kind").and_then(Value::as_str) == Some("scope")
                    && r.get("blocks")
                        .and_then(Value::as_array)
                        .and_then(|bs| bs.first())
                        .and_then(|b| b.get("scope_name"))
                        .and_then(Value::as_str)
                        == Some(name)
            })
            .unwrap_or_else(|| panic!("scope region {}", name))
    };
    let outer = scope_by_name("outer");
    let inner = scope_by_name("inner");
    assert_eq!(
        region_instruction_kinds(outer),
        vec!["task_spawn", "task_join", "scope_join"]
    );
    assert_eq!(region_task_values(outer, "task_join"), vec!["t1"]);
    assert_eq!(
        region_instruction_kinds(inner),
        vec!["task_spawn", "task_join", "scope_join"]
    );
    assert_eq!(region_task_values(inner, "task_join"), vec!["t2"]);
    let outer_values = region_task_values(outer, "task_join");
    let inner_values = region_task_values(inner, "task_join");
    assert!(!outer_values.contains(&"t2".to_string()));
    assert!(!inner_values.contains(&"t1".to_string()));
}

#[test]
fn scope_ret_before_join_emits_task_and_scope_joins() {
    let items = r#"  fn f (cancel tok: CancelToken) -> Unit effects cancel, task_control do
    scope s fail_fast timeout 1 milliseconds cancel tok do
      task t1 do
        ret unit
      end
      ret unit
      join
    end
    ret unit
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let scope = region(f, 1);
    let kinds: Vec<String> = region_instruction_kinds(scope)
        .into_iter()
        .filter(|kind| matches!(kind.as_str(), "task_spawn" | "task_join" | "scope_join"))
        .collect();
    assert_eq!(kinds, vec!["task_spawn", "task_join", "scope_join"]);
    assert_eq!(region_task_values(scope, "task_join"), vec!["t1"]);
    let return_block = blocks(scope)
        .iter()
        .find(|block| {
            block
                .get("terminator")
                .and_then(|term| term.get("kind"))
                .and_then(Value::as_str)
                == Some("return")
        })
        .expect("return block");
    let return_kinds: Vec<String> = instructions(return_block)
        .iter()
        .map(|instr| {
            instr
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        })
        .collect();
    let tail: Vec<&str> = return_kinds
        .iter()
        .rev()
        .take(2)
        .rev()
        .map(String::as_str)
        .collect();
    assert_eq!(tail, vec!["task_join", "scope_join"]);
    let scope_join = instructions(return_block)
        .iter()
        .find(|instr| instr.get("kind").and_then(Value::as_str) == Some("scope_join"))
        .expect("scope_join");
    assert_eq!(scope_join.get("scope").and_then(Value::as_str), Some("s"));
}

#[test]
fn scope_ret_before_join_without_tasks_emits_scope_join() {
    let items = r#"  fn f (cancel tok: CancelToken) -> Unit effects cancel do
    scope s fail_fast timeout 1 milliseconds cancel tok do
      ret unit
      join
    end
    ret unit
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let scope = region(f, 1);
    let kinds = region_instruction_kinds(scope);
    assert_eq!(kinds.last().map(String::as_str), Some("scope_join"));
    let return_block = blocks(scope)
        .iter()
        .find(|block| {
            block
                .get("terminator")
                .and_then(|term| term.get("kind"))
                .and_then(Value::as_str)
                == Some("return")
        })
        .expect("return block");
    assert_eq!(
        instructions(return_block)
            .iter()
            .filter(|instr| instr.get("kind").and_then(Value::as_str) == Some("scope_join"))
            .count(),
        1
    );
}

#[test]
fn scope_ret_before_join_round_trips() {
    let printed = assert_round_trip(
        r#"  fn f (cancel tok: CancelToken) -> Unit effects cancel, task_control do
    scope s fail_fast timeout 1 milliseconds cancel tok do
      task t1 do
        ret unit
      end
      ret unit
      join
    end
    ret unit
  end"#,
    );
    let join = printed.rfind("join").expect("join");
    let ret = printed[..join].rfind("ret unit").expect("ret unit");
    let task_ret = printed.find("ret unit").expect("task ret");
    assert!(task_ret < ret && ret < join);
}

#[test]
fn nested_scope_same_source_cancel_token_derives_unique_token() {
    let items = r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    scope outer fail_fast timeout 1 milliseconds cancel tok do
      scope inner fail_fast timeout 1 milliseconds cancel tok do
        join
      end
      join
    end
    ret unit
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let outer = region(f, 1);
    let inner = region(f, 2);
    assert_eq!(
        outer.get("cancel_token").and_then(Value::as_str),
        Some("tok")
    );
    assert_eq!(
        inner.get("cancel_token").and_then(Value::as_str),
        Some("tok_2")
    );
    let printed = assert_round_trip(items);
    assert!(printed.contains("scope inner fail_fast timeout 1 milliseconds cancel tok_2 do"));
}

#[test]
fn nested_scope_checkpoint_uses_derived_token() {
    let items = r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    scope outer fail_fast timeout 1 milliseconds cancel tok do
      checkpoint tok
      scope inner fail_fast timeout 1 milliseconds cancel tok do
        checkpoint tok
        join
      end
      checkpoint tok
      join
    end
    ret unit
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let outer = region(f, 1);
    let inner = region(f, 2);
    let cancel_tokens = |scope: &Value| -> Vec<String> {
        blocks(scope)
            .iter()
            .flat_map(|block| instructions(block).iter())
            .filter(|instr| instr.get("kind").and_then(Value::as_str) == Some("cancel"))
            .map(|instr| {
                instr
                    .get("token")
                    .and_then(Value::as_str)
                    .expect("cancel token")
                    .to_string()
            })
            .collect()
    };
    assert_eq!(cancel_tokens(outer), vec!["tok", "tok"]);
    assert_eq!(cancel_tokens(inner), vec!["tok_2"]);
    let printed = assert_round_trip(items);
    assert!(printed.contains("checkpoint tok_2"));
}

#[test]
fn legacy_scope_round_trip_keeps_legacy_form() {
    let printed = assert_round_trip(
        r#"  fn f () -> Int effects none do
    scope s do
      let z: Int = 1
    end
    ret 2
  end"#,
    );
    assert!(printed.contains("scope s do"));
}

#[test]
fn atomic_two_tier_lowering_round_trips() {
    let items = r#"  fn atom (cell: atomic Int) -> Int effects memory_mutate do
    store seq cell 1
    let old: Int = load relaxed cell
    let okv: Bool = cas seq cell old 2
    ret old
  end"#;
    let printed = assert_round_trip(items);
    assert!(printed.contains("store seq cell 1"));
    assert!(printed.contains("load relaxed cell"));
    assert!(printed.contains("cas seq cell old 2"));
    let source = module(items);
    let outcome = lower_source("test.themis", &source, Some("test:case"));
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    assert_eq!(
        instruction_of_kind(f, "load_atomic")
            .get("tier")
            .and_then(Value::as_str),
        Some("relaxed")
    );
    assert_eq!(
        instruction_of_kind(f, "store_atomic")
            .get("tier")
            .and_then(Value::as_str),
        Some("seq")
    );
    assert_eq!(
        instruction_of_kind(f, "cas")
            .get("tier")
            .and_then(Value::as_str),
        Some("seq")
    );
}

#[test]
fn effect_set_and_lifetime_params_lower_and_round_trip() {
    let items = r#"  fn keep [region r] (p: borrow r Int) -> borrow r Int effects network, cancel do
    ret p
  end"#;
    let printed = assert_round_trip(items);
    assert!(printed.contains("fn keep [region r]"));
    assert!(printed.contains("effects network, cancel"));
    let source = module(items);
    let outcome = lower_source("test.themis", &source, Some("test:case"));
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let lifetime = f
        .get("lifetime_params")
        .and_then(Value::as_array)
        .expect("lifetime_params");
    assert_eq!(lifetime.len(), 1);
    assert_eq!(lifetime[0].as_str(), Some("r"));
    let effects = f.get("effects").and_then(Value::as_array).expect("effects");
    assert!(effects.iter().any(|e| e.as_str() == Some("network")));
}

#[test]
fn low_level_marker_and_termination_clause_round_trip() {
    let source = "module t id \"themis.test.lower\" generation 1 aliasing tree_borrows termination abort do\n  fn f () -> Int effects none do\n    ret 1\n  end\n  low_level do\n    fn raw (x: Int) -> Int effects none do\n      ret x\n    end\n  end\nend\n";
    let outcome = lower_source("test.themis", source, Some("test:case"));
    assert!(outcome.ok, "diagnostics: {:?}", outcome.diagnostics);
    let document = outcome.tir.as_ref().expect("tir");
    let module = module_value(document);
    assert_eq!(module.get("low_level").and_then(Value::as_bool), Some(true));
    assert_eq!(
        module.get("termination").and_then(Value::as_str),
        Some("abort")
    );
    let printed = assert_canonical_round_trip(source);
    assert!(printed.contains("termination abort"));
    assert!(printed.contains("low_level do"));
}

#[test]
fn match_on_result_lowers_to_result_switch_with_failure_path() {
    let source = module(
        r#"  fn f (r: Result <Int, Text>) -> Int effects none do
    ret match r { ok(x) -> x, err(e) -> 0 }
  end"#,
    );
    let outcome = assert_ok(
        r#"  fn f (r: Result <Int, Text>) -> Int effects none do
    ret match r { ok(x) -> x, err(e) -> 0 }
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let term = &blocks(region(f, 0))[0]
        .get("terminator")
        .expect("terminator");
    let arms = term.get("arms").and_then(Value::as_array).expect("arms");
    assert_eq!(
        arms[0].get("pattern_kind").and_then(Value::as_str),
        Some("ok")
    );
    assert_eq!(arms[0].get("binding").and_then(Value::as_str), Some("x"));
    assert_eq!(
        arms[1].get("pattern_kind").and_then(Value::as_str),
        Some("err")
    );
    let failure = arms[1].get("failure_path").expect("failure_path");
    assert!(failure.get("node").and_then(Value::as_str).is_some());
    assert!(failure
        .get("conversion_relation_id")
        .and_then(Value::as_str)
        .is_some());
    assert!(instruction_kinds(f).contains(&"payload".to_string()));
    let _ = source;
}

#[test]
fn negative_convert_to_missing_relation_is_typeck_error() {
    let source = module(
        r#"  fn to_int (msg: Text) -> Result <Int, Int> effects none do
    ret err(convert_to Int (msg))
  end"#,
    );
    let outcome = lower_source("test.themis", &source, Some("test:case"));
    assert!(!outcome.ok);
    assert!(outcome.tir.is_none());
    assert!(outcome
        .diagnostics
        .iter()
        .any(|d| d.code == "ERR-CONVERSION-MISSING"));
}

#[test]
fn negative_alloc_outside_region_is_typeck_error() {
    let source = module(
        r#"  fn f (heap: Allocator) -> Int effects memory_mutate do
    let a: Int = alloc heap Int
    ret a
  end"#,
    );
    let outcome = lower_source("test.themis", &source, Some("test:case"));
    assert!(!outcome.ok);
    assert!(outcome.tir.is_none());
    assert!(outcome
        .diagnostics
        .iter()
        .any(|d| d.code == "RGN-ALLOCATOR-MISMATCH"));
}

// ---- schema 0.0.7 lowering groups ---------------------------------------

#[test]
fn result_match_lowers_payload_binding_and_failure_path() {
    let items = r#"  fn f (r: Result <Int, Text>) -> Result <Int, Text> effects none do
    ret match r { ok(v) -> ok(v), err(e) -> err(e) }
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let term = &blocks(region(f, 0))[0].get("terminator").expect("term");
    let arms = term.get("arms").and_then(Value::as_array).expect("arms");
    assert_eq!(
        arms[0].get("pattern_kind").and_then(Value::as_str),
        Some("ok")
    );
    assert_eq!(arms[0].get("binding").and_then(Value::as_str), Some("v"));
    assert_eq!(
        arms[1].get("pattern_kind").and_then(Value::as_str),
        Some("err")
    );
    assert_eq!(arms[1].get("binding").and_then(Value::as_str), Some("e"));
    let failure = arms[1].get("failure_path").expect("failure_path");
    assert_eq!(
        failure.get("category").and_then(Value::as_str),
        Some("result_failure_return")
    );
    assert_eq!(
        failure.get("exit_kind").and_then(Value::as_str),
        Some("return_error")
    );
    let node = failure.get("node").and_then(Value::as_str).expect("node");
    let path_id = failure
        .get("path_id")
        .and_then(Value::as_str)
        .expect("path_id");
    let relation = failure
        .get("conversion_relation_id")
        .and_then(Value::as_str)
        .expect("relation");
    let node_instr = instructions(&blocks(region(f, 0))[1])
        .iter()
        .chain(instructions(&blocks(region(f, 0))[2]).iter())
        .find(|i| i.get("id").and_then(Value::as_str) == Some(node))
        .expect("node instruction");
    assert!(matches!(
        node_instr.get("kind").and_then(Value::as_str),
        Some("convert" | "propagate")
    ));
    assert_eq!(
        node_instr.get("path_id").and_then(Value::as_str),
        Some(path_id)
    );
    assert_eq!(
        node_instr
            .get("conversion_relation_id")
            .and_then(Value::as_str),
        Some(relation)
    );
    let payloads: Vec<&Value> = instructions(&blocks(region(f, 0))[1])
        .iter()
        .chain(instructions(&blocks(region(f, 0))[2]).iter())
        .filter(|i| i.get("kind").and_then(Value::as_str) == Some("payload"))
        .collect();
    assert_eq!(payloads.len(), 2);
    assert!(payloads
        .iter()
        .any(|p| p.get("name").and_then(Value::as_str) == Some("v")
            && p.get("case").and_then(Value::as_str) == Some("ok")));
    assert!(payloads
        .iter()
        .any(|p| p.get("name").and_then(Value::as_str) == Some("e")
            && p.get("case").and_then(Value::as_str) == Some("err")));
}

#[test]
fn option_match_lowers_some_and_none_arms_with_failure_path() {
    let items = r#"  fn f (o: Option <Int>) -> Option <Int> effects none do
    ret match o { some(x) -> some(x), none -> none }
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let term = &blocks(region(f, 0))[0].get("terminator").expect("term");
    let arms = term.get("arms").and_then(Value::as_array).expect("arms");
    assert_eq!(
        arms[0].get("pattern_kind").and_then(Value::as_str),
        Some("some")
    );
    assert_eq!(
        arms[1].get("pattern_kind").and_then(Value::as_str),
        Some("none")
    );
    let failure = arms[1].get("failure_path").expect("failure_path");
    assert!(failure.get("node").and_then(Value::as_str).is_some());
    assert!(failure
        .get("conversion_relation_id")
        .and_then(Value::as_str)
        .is_some());
}

#[test]
fn result_match_with_body_convert_pairs_arm_and_node_path_id() {
    let items = r#"  trait Convert [t] do
    fn convert_err () -> t effects none
  end
  impl Convert for Text do
    fn convert_err () -> Int effects none do
      ret 1
    end
  end
  fn f (r: Result <Int, Text>) -> Result <Int, Int> effects none do
    ret match r { ok(v) -> ok(v), err(e) -> err(convert_to Int (e)) }
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[1];
    let term = &blocks(region(f, 0))[0].get("terminator").expect("term");
    let arms = term.get("arms").and_then(Value::as_array).expect("arms");
    let failure = arms[1].get("failure_path").expect("failure_path");
    let node = failure.get("node").and_then(Value::as_str).expect("node");
    let arm_block = arms[1]
        .get("target")
        .and_then(Value::as_str)
        .expect("target");
    let converted = instructions(&blocks(region(f, 0))[0])
        .iter()
        .chain(
            blocks(region(f, 0))
                .iter()
                .find(|b| b.get("id").and_then(Value::as_str) == Some(arm_block))
                .map(|b| instructions(b))
                .expect("arm block")
                .iter(),
        )
        .find(|i| i.get("id").and_then(Value::as_str) == Some(node))
        .expect("convert node");
    assert_eq!(
        converted.get("kind").and_then(Value::as_str),
        Some("convert")
    );
    assert_eq!(
        converted.get("path_id").and_then(Value::as_str),
        failure.get("path_id").and_then(Value::as_str)
    );
}

#[test]
fn propagate_with_declared_relation_converting_error_type_lowers_and_validates() {
    let items = r#"  trait Convert [t] do
    fn convert_err () -> t effects none
  end
  impl Convert for Text do
    fn convert_err () -> Int effects none do
      ret 1
    end
  end
  fn f (r: Result <Int, Text>) -> Result <Int, Int> effects none do
    let v: Int = r propagate
    ret ok(v)
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[1];
    let instr = instructions(&blocks(region(f, 0))[0])
        .iter()
        .find(|i| i.get("kind").and_then(Value::as_str) == Some("propagate"))
        .expect("propagate");
    assert!(instr.get("path_id").and_then(Value::as_str).is_some());
    assert_eq!(
        instr.get("conversion_relation_id").and_then(Value::as_str),
        Some("rel_Text_Int")
    );
}

#[test]
fn region_block_borrow_lowers_and_validates() {
    let items = r#"  fn f (a: Allocator, x: Int) -> Int effects none do
    arena rr alloc a do
      let p: borrow rr Int = borrow rr x
    end
    ret 0
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let regions = f.get("regions").and_then(Value::as_array).expect("regions");
    let borrow = regions
        .iter()
        .flat_map(|r| blocks(r))
        .flat_map(|b| instructions(b))
        .find(|i| i.get("kind").and_then(Value::as_str) == Some("borrow"))
        .expect("borrow instruction");
    assert_eq!(borrow.get("region").and_then(Value::as_str), Some("rr"));
}

#[test]
fn function_coverage_carries_effects_capabilities_and_regions_triple() {
    let items = r#"  fn f (x: Int) -> Int effects none do
    ret x
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let coverage = functions(document)[0]
        .get("coverage")
        .and_then(Value::as_object)
        .expect("coverage");
    assert_eq!(
        coverage.get("effects").and_then(Value::as_str),
        Some("absent")
    );
    assert_eq!(
        coverage.get("capabilities").and_then(Value::as_str),
        Some("absent")
    );
    assert_eq!(
        coverage.get("regions").and_then(Value::as_str),
        Some("absent")
    );
}

#[test]
fn dispatch_function_coverage_is_incomplete() {
    let items = r#"  export version 1 fn target (n: Int) -> Int effects none do
    ret n add 1
  end
  fn caller () -> Int effects none do
    ret dispatch target(4)
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let caller = &functions(document)[1];
    let coverage = caller
        .get("coverage")
        .and_then(Value::as_object)
        .expect("coverage");
    assert_eq!(
        coverage.get("effects").and_then(Value::as_str),
        Some("incomplete")
    );
    assert_eq!(
        coverage.get("capabilities").and_then(Value::as_str),
        Some("incomplete")
    );
}

#[test]
fn low_level_function_is_lowered_with_marker_and_incomplete_coverage() {
    let items = r#"  fn top (x: Int) -> Int effects none do
    ret x add 1
  end
  low_level do
    fn raw (x: Int) -> Int effects none do
      ret x
    end
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let raw = functions(document)
        .iter()
        .find(|f| f.get("display_name").and_then(Value::as_str) == Some("raw"))
        .expect("low_level function present in module.functions");
    assert_eq!(raw.get("low_level").and_then(Value::as_bool), Some(true));
    let coverage = raw
        .get("coverage")
        .and_then(Value::as_object)
        .expect("coverage");
    for field in ["effects", "capabilities", "regions"] {
        assert_eq!(
            coverage.get(field).and_then(Value::as_str),
            Some("incomplete")
        );
    }
    let declarations = document
        .get("module")
        .and_then(|m| m.get("declarations"))
        .and_then(Value::as_array)
        .expect("declarations");
    let raw_decl = declarations
        .iter()
        .find(|d| d.get("name").and_then(Value::as_str) == Some("raw"))
        .expect("fn declaration for low_level function");
    assert_eq!(
        raw_decl.get("function_id").and_then(Value::as_str),
        raw.get("id").and_then(Value::as_str)
    );
    let module = module_value(document);
    assert_eq!(module.get("low_level").and_then(Value::as_bool), Some(true));
}

#[test]
fn low_level_only_module_lowers() {
    let items = r#"  low_level do
    fn raw (x: Int) -> Int effects none do
      ret x
    end
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    assert_eq!(functions(document).len(), 1);
    assert_eq!(
        functions(document)[0]
            .get("low_level")
            .and_then(Value::as_bool),
        Some(true)
    );
}

#[test]
fn result_option_match_print_round_trip_is_byte_identical() {
    let items = r#"  fn both (r: Result <Int, Text>, o: Option <Int>) -> Int effects none do
    let a: Int = match r { ok(v) -> v, err(e) -> 0 }
    ret match o { some(x) -> x, none -> a }
  end"#;
    let printed = assert_round_trip(items);
    assert!(printed.contains("ok(v)"));
    assert!(printed.contains("err(e)"));
    assert!(printed.contains("some(x)"));
    assert!(printed.contains("none"));
}

#[test]
fn low_level_block_print_round_trip_is_byte_identical() {
    let items = r#"  fn top (x: Int) -> Int effects none do
    ret x
  end
  low_level do
    fn raw (x: Int) -> Int effects none do
      ret x add 1
    end
    export version 1 fn raw_export () -> Int effects none do
      ret 7
    end
  end"#;
    let printed = assert_round_trip(items);
    assert!(printed.contains("low_level do"));
    assert!(printed.contains("fn raw (x: Int) -> Int effects none do"));
    assert!(printed.contains("export version 1 fn raw_export () -> Int effects none do"));
}

#[test]
fn region_block_borrow_print_round_trip_is_byte_identical() {
    let items = r#"  fn f (a: Allocator, x: Int) -> Int effects none do
    region rr alloc a do
      let p: borrow rr Int = borrow rr x
    end
    ret 0
  end"#;
    let printed = assert_round_trip(items);
    assert!(printed.contains("borrow rr x"));
}

#[test]
fn scope_ret_mid_block_emits_joins_before_return() {
    let items = r#"  fn f (cancel tok: CancelToken) -> Unit effects cancel, task_control do
    let mut other: Int = 0
    scope s fail_fast timeout 1 milliseconds cancel tok do
      task t1 do
        ret unit
      end
      ret unit
      other = 2
      join
    end
    ret unit
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let regions = f.get("regions").and_then(Value::as_array).expect("regions");
    let scope = regions
        .iter()
        .find(|region| {
            blocks(region)
                .first()
                .and_then(|block| block.get("scope_name"))
                .and_then(Value::as_str)
                == Some("s")
        })
        .expect("scope s region");
    let scope_blocks = blocks(scope);
    // Statements after the mid-block `ret` are dead and no longer lowered:
    // the scope region holds only the entry block and the return block.
    assert_eq!(
        scope_blocks.len(),
        2,
        "dead block after return must not exist"
    );
    let return_index = scope_blocks
        .iter()
        .position(|block| {
            block
                .get("terminator")
                .and_then(|term| term.get("kind"))
                .and_then(Value::as_str)
                == Some("return")
        })
        .expect("return block");
    let return_block = &scope_blocks[return_index];
    let joins: Vec<String> = instructions(return_block)
        .iter()
        .filter_map(|instr| {
            let kind = instr.get("kind").and_then(Value::as_str)?;
            if kind == "task_join" || kind == "scope_join" {
                Some(kind.to_string())
            } else {
                None
            }
        })
        .collect();
    assert_eq!(joins, vec!["task_join", "scope_join"]);
    let return_task_join = instructions(return_block)
        .iter()
        .find(|instr| instr.get("kind").and_then(Value::as_str) == Some("task_join"))
        .expect("return block task_join");
    assert_eq!(
        return_task_join.get("task").and_then(Value::as_str),
        Some("t1")
    );
    let return_scope_join = instructions(return_block)
        .iter()
        .find(|instr| instr.get("kind").and_then(Value::as_str) == Some("scope_join"))
        .expect("return block scope_join");
    assert_eq!(
        return_scope_join.get("scope").and_then(Value::as_str),
        Some("s")
    );
    assert_eq!(return_index, 1, "return block follows the entry block");
    let let_other = scope_blocks.iter().flat_map(instructions).any(|instr| {
        instr.get("kind").and_then(Value::as_str) == Some("let")
            && instr.get("name").and_then(Value::as_str) == Some("other")
    });
    assert!(!let_other, "dead statement after ret must not be lowered");
    let scope_joins = scope_blocks
        .iter()
        .flat_map(instructions)
        .filter(|instr| instr.get("kind").and_then(Value::as_str) == Some("scope_join"))
        .count();
    assert_eq!(scope_joins, 1, "no duplicate scope_join in a dead block");
    let task_joins = scope_blocks
        .iter()
        .flat_map(instructions)
        .filter(|instr| instr.get("kind").and_then(Value::as_str) == Some("task_join"))
        .count();
    assert_eq!(task_joins, 1, "no duplicate task_join in a dead block");
}

#[test]
fn nested_scope_ret_mid_block_emits_inner_then_outer_joins() {
    let items = r#"  fn f (cancel tok: CancelToken, cancel inner_tok: CancelToken) -> Unit effects cancel, task_control do
    let mut other: Int = 0
    scope outer fail_fast timeout 1 milliseconds cancel tok do
      task t1 do
        ret unit
      end
      scope inner fail_fast timeout 1 milliseconds cancel inner_tok do
        task t2 do
          ret unit
        end
        ret unit
        other = 2
        join
      end
      join
    end
    ret unit
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let regions = f.get("regions").and_then(Value::as_array).expect("regions");
    let inner = regions
        .iter()
        .find(|region| {
            blocks(region)
                .first()
                .and_then(|block| block.get("scope_name"))
                .and_then(Value::as_str)
                == Some("inner")
        })
        .expect("inner scope region");
    let return_block = blocks(inner)
        .iter()
        .find(|block| {
            block
                .get("terminator")
                .and_then(|term| term.get("kind"))
                .and_then(Value::as_str)
                == Some("return")
        })
        .expect("inner return block");
    let joins: Vec<String> = instructions(return_block)
        .iter()
        .filter_map(|instr| {
            let kind = instr.get("kind").and_then(Value::as_str)?;
            match kind {
                "task_join" => instr
                    .get("task")
                    .and_then(Value::as_str)
                    .map(|task| format!("task_join:{}", task)),
                "scope_join" => instr
                    .get("scope")
                    .and_then(Value::as_str)
                    .map(|scope| format!("scope_join:{}", scope)),
                _ => None,
            }
        })
        .collect();
    assert_eq!(
        joins,
        vec![
            "task_join:t2",
            "scope_join:inner",
            "task_join:t1",
            "scope_join:outer",
        ]
    );
    let outer_scope_names = 1usize;
    let outer_scope_joins = regions
        .iter()
        .flat_map(blocks)
        .flat_map(instructions)
        .filter(|instr| {
            instr.get("kind").and_then(Value::as_str) == Some("scope_join")
                && instr.get("scope").and_then(Value::as_str) == Some("outer")
        })
        .count();
    assert_eq!(
        outer_scope_joins, outer_scope_names,
        "no duplicate scope_join for outer"
    );
    let inner_scope_joins = regions
        .iter()
        .flat_map(blocks)
        .flat_map(instructions)
        .filter(|instr| {
            instr.get("kind").and_then(Value::as_str) == Some("scope_join")
                && instr.get("scope").and_then(Value::as_str) == Some("inner")
        })
        .count();
    assert_eq!(inner_scope_joins, 1, "no duplicate scope_join for inner");
}

#[test]
fn task_body_ret_unit_in_int_fn_lowers_and_validates() {
    let items = r#"  fn f (cancel tok: CancelToken) -> Int effects cancel, task_control do
    scope s fail_fast timeout 1 milliseconds cancel tok do
      task t1 do
        ret unit
      end
      join
    end
    ret 1
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let regions = f.get("regions").and_then(Value::as_array).expect("regions");
    let task = regions
        .iter()
        .find(|region| region.get("kind").and_then(Value::as_str) == Some("task"))
        .expect("task region");
    let kinds = region_instruction_kinds(task);
    assert!(!kinds.iter().any(|kind| kind == "task_join"));
    assert!(!kinds.iter().any(|kind| kind == "scope_join"));
}

#[test]
fn scope_ret_mid_block_without_tasks_still_emits_scope_join() {
    let items = r#"  fn f (cancel tok: CancelToken) -> Unit effects cancel do
    scope s fail_fast timeout 1 milliseconds cancel tok do
      ret unit
      let dead: Int = 5
      join
    end
    ret unit
  end"#;
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let f = &functions(document)[0];
    let scope = region(f, 1);
    let return_block = blocks(scope)
        .iter()
        .find(|block| {
            block
                .get("terminator")
                .and_then(|term| term.get("kind"))
                .and_then(Value::as_str)
                == Some("return")
        })
        .expect("return block");
    let join_kinds: Vec<String> = instructions(return_block)
        .iter()
        .filter_map(|instr| {
            let kind = instr.get("kind").and_then(Value::as_str)?;
            if kind == "task_join" || kind == "scope_join" {
                Some(kind.to_string())
            } else {
                None
            }
        })
        .collect();
    assert_eq!(join_kinds, vec!["scope_join"]);
    let last = instructions(return_block)
        .last()
        .and_then(|instr| instr.get("kind"))
        .and_then(Value::as_str);
    assert_eq!(last, Some("scope_join"));
    assert_eq!(region_task_values(scope, "task_join"), Vec::<String>::new());
}

fn scope_region_by_name<'a>(function: &'a Value, scope_name: &str) -> Option<&'a Value> {
    function
        .get("regions")
        .and_then(Value::as_array)?
        .iter()
        .find(|region| {
            region.get("kind").and_then(Value::as_str) == Some("scope")
                && blocks(region)
                    .first()
                    .and_then(|block| block.get("scope_name"))
                    .and_then(Value::as_str)
                    == Some(scope_name)
        })
}

fn join_pairs(block: &Value) -> Vec<String> {
    instructions(block)
        .iter()
        .filter_map(|instr| {
            let kind = instr.get("kind").and_then(Value::as_str)?;
            match kind {
                "task_join" => instr
                    .get("task")
                    .and_then(Value::as_str)
                    .map(|task| format!("task_join:{}", task)),
                "scope_join" => instr
                    .get("scope")
                    .and_then(Value::as_str)
                    .map(|scope| format!("scope_join:{}", scope)),
                _ => None,
            }
        })
        .collect()
}

fn scope_ret_then_stmt_items() -> &'static str {
    r#"  fn f (cancel tok: CancelToken) -> Unit effects cancel, task_control do
    let mut other: Int = 0
    scope s fail_fast timeout 1 milliseconds cancel tok do
      task t1 do
        ret unit
      end
      ret unit
      other = 2
      join
    end
    ret unit
  end"#
}

#[test]
fn scope_ret_then_stmt_print_round_trip_is_byte_identical() {
    let printed = assert_round_trip(scope_ret_then_stmt_items());
    assert!(printed.contains("ret unit"));
    let outcome = assert_ok(scope_ret_then_stmt_items());
    let document = outcome.tir.as_ref().expect("tir");
    let function = &functions(document)[0];
    let scope = scope_region_by_name(function, "s").expect("scope s");
    assert_eq!(blocks(scope).len(), 2);
    let scope_joins = blocks(scope)
        .iter()
        .flat_map(instructions)
        .filter(|instr| instr.get("kind").and_then(Value::as_str) == Some("scope_join"))
        .count();
    assert_eq!(scope_joins, 1);
    let task_joins = blocks(scope)
        .iter()
        .flat_map(instructions)
        .filter(|instr| instr.get("kind").and_then(Value::as_str) == Some("task_join"))
        .count();
    assert_eq!(task_joins, 1);
}

fn nested_ret_mid_items() -> &'static str {
    r#"  fn f (cancel tok: CancelToken, cancel inner_tok: CancelToken) -> Unit effects cancel, task_control do
    let mut other: Int = 0
    scope outer fail_fast timeout 1 milliseconds cancel tok do
      task t1 do
        ret unit
      end
      scope inner fail_fast timeout 1 milliseconds cancel inner_tok do
        task t2 do
          ret unit
        end
        ret unit
        other = 2
        join
      end
      join
    end
    ret unit
  end"#
}

#[test]
fn nested_scope_ret_mid_print_round_trip_is_byte_identical() {
    let printed = assert_round_trip(nested_ret_mid_items());
    assert!(printed.contains("scope inner"));
}

fn task_scope_ret_dead_items() -> &'static str {
    r#"  fn run (cancel tok: CancelToken, cancel tok2: CancelToken) -> Unit effects cancel, task_control do
    let mut other: Int = 0
    scope s fail_fast timeout 1 milliseconds cancel tok do
      task t1 do
        scope inner fail_fast timeout 1 milliseconds cancel tok2 do
          task t2 do
            ret unit
          end
          ret unit
          other = 2
          join
        end
        ret unit
      end
      ret unit
      join
    end
    ret unit
  end"#
}

#[test]
fn task_scope_ret_dead_print_round_trip_is_byte_identical() {
    assert_round_trip(task_scope_ret_dead_items());
}

#[test]
fn task_scope_ret_dead_lowers_joins_on_task_unreachable_exit() {
    let outcome = assert_ok(task_scope_ret_dead_items());
    let document = outcome.tir.as_ref().expect("tir");
    let function = &functions(document)[0];
    let inner = scope_region_by_name(function, "inner").expect("scope inner");
    assert_eq!(blocks(inner).len(), 2, "no dead block in inner scope");
    let inner_exit = blocks(inner)
        .iter()
        .find(|block| {
            block
                .get("terminator")
                .and_then(|term| term.get("kind"))
                .and_then(Value::as_str)
                == Some("unreachable")
        })
        .expect("inner unreachable exit block");
    assert_eq!(
        join_pairs(inner_exit),
        vec!["task_join:t2", "scope_join:inner"]
    );
    let outer = scope_region_by_name(function, "s").expect("scope s");
    assert_eq!(blocks(outer).len(), 2, "no dead block in outer scope");
    let outer_exit = blocks(outer)
        .iter()
        .find(|block| {
            block
                .get("terminator")
                .and_then(|term| term.get("kind"))
                .and_then(Value::as_str)
                == Some("return")
        })
        .expect("outer return exit block");
    assert_eq!(join_pairs(outer_exit), vec!["task_join:t1", "scope_join:s"]);
    let dead_other = blocks(inner)
        .iter()
        .chain(blocks(outer).iter())
        .flat_map(instructions)
        .any(|instr| {
            instr.get("kind").and_then(Value::as_str) == Some("let")
                && instr.get("name").and_then(Value::as_str) == Some("other")
        });
    assert!(!dead_other, "dead statement after ret must not be lowered");
}

fn sibling_inner_scope_ret_items() -> &'static str {
    r#"  fn run (cancel tok: CancelToken) -> Unit effects cancel do
    let mut other: Int = 0
    scope outer fail_fast timeout 10 milliseconds cancel tok do
      task t1 do
        ret unit
      end
      scope inner fail_fast timeout 10 milliseconds cancel tok do
        task t2 do
          ret unit
        end
        ret unit
        other = 2
        join
      end
      ret unit
      join
    end
    ret unit
  end"#
}

#[test]
fn sibling_inner_scope_ret_print_round_trip_is_byte_identical() {
    assert_round_trip(sibling_inner_scope_ret_items());
}

#[test]
fn sibling_inner_scope_ret_no_duplicate_scope_join_in_dead_block() {
    let outcome = assert_ok(sibling_inner_scope_ret_items());
    let document = outcome.tir.as_ref().expect("tir");
    let function = &functions(document)[0];
    let regions = function
        .get("regions")
        .and_then(Value::as_array)
        .expect("regions");
    let count_join = |kind: &str, field: &str, name: &str| -> usize {
        regions
            .iter()
            .flat_map(blocks)
            .flat_map(instructions)
            .filter(|instr| {
                instr.get("kind").and_then(Value::as_str) == Some(kind)
                    && instr.get(field).and_then(Value::as_str) == Some(name)
            })
            .count()
    };
    assert_eq!(count_join("scope_join", "scope", "outer"), 1);
    assert_eq!(count_join("scope_join", "scope", "inner"), 1);
    assert_eq!(count_join("task_join", "task", "t1"), 1);
    assert_eq!(count_join("task_join", "task", "t2"), 1);

    let inner = scope_region_by_name(function, "inner").expect("scope inner");
    let inner_exit = blocks(inner)
        .iter()
        .find(|block| {
            block
                .get("terminator")
                .and_then(|term| term.get("kind"))
                .and_then(Value::as_str)
                == Some("return")
        })
        .expect("inner return block");
    assert_eq!(
        join_pairs(inner_exit),
        vec![
            "task_join:t2",
            "scope_join:inner",
            "task_join:t1",
            "scope_join:outer",
        ]
    );

    let outer = scope_region_by_name(function, "outer").expect("scope outer");
    assert_eq!(blocks(outer).len(), 3);
    for block in blocks(outer) {
        assert!(join_pairs(block).is_empty(), "outer scope has dead joins");
        let dead_other = instructions(block).iter().any(|instr| {
            instr.get("kind").and_then(Value::as_str) == Some("let")
                && instr.get("name").and_then(Value::as_str) == Some("other")
        });
        assert!(!dead_other, "outer scope has dead let other");
    }

    let body = region(function, 0);
    assert_eq!(blocks(body).len(), 2);
    let dead_continuation = &blocks(body)[1];
    assert_eq!(
        dead_continuation
            .get("terminator")
            .and_then(|term| term.get("kind"))
            .and_then(Value::as_str),
        Some("unreachable")
    );
    assert!(
        instructions(dead_continuation).is_empty(),
        "dead function continuation must have no instructions"
    );
    let let_other_count = blocks(body)
        .iter()
        .flat_map(instructions)
        .filter(|instr| {
            instr.get("kind").and_then(Value::as_str) == Some("let")
                && instr.get("name").and_then(Value::as_str) == Some("other")
        })
        .count();
    assert_eq!(let_other_count, 1, "only the initial let other is lowered");
}

// ---------------------------------------------------------------------------
// DB-0.1 5.2 checked i64 arithmetic (VM-07) and call depth (VM-08)
// ---------------------------------------------------------------------------

fn module_checks(document: &Value) -> Vec<Value> {
    module_value(document)
        .get("runtime_checks")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

#[test]
fn db01_checked_binops_emit_overflow_runtime_checks() {
    let outcome = assert_ok(
        r#"  fn f (a: Int, b: Int) -> Int effects none do
    let c: Int = a add b
    let d: Int = c sub b
    let e: Int = d mul b
    ret e
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let checks = module_checks(document);
    let overflow: Vec<&Value> = checks
        .iter()
        .filter(|c| c.get("check_kind").and_then(Value::as_str) == Some("overflow"))
        .collect();
    assert_eq!(overflow.len(), 3, "one overflow check per i64 add/sub/mul");
    let f = &functions(document)[0];
    let ids = f
        .get("runtime_check_ids")
        .and_then(Value::as_array)
        .expect("runtime_check_ids");
    let binops: Vec<&Value> = blocks(region(f, 0))
        .iter()
        .flat_map(instructions)
        .filter(|i| i.get("kind").and_then(Value::as_str) == Some("binop"))
        .collect();
    assert_eq!(binops.len(), 3);
    for (check, binop) in overflow.iter().zip(binops.iter()) {
        let check_id = check.get("check_id").and_then(Value::as_str).unwrap();
        assert!(check_id.starts_with("rc.f0.b0."), "check_id {}", check_id);
        assert_eq!(
            check.get("failure_behavior").and_then(Value::as_str),
            Some("trap")
        );
        assert_eq!(check.get("mandatory").and_then(Value::as_bool), Some(true));
        assert_eq!(
            check.get("policy_selected").and_then(Value::as_bool),
            Some(false)
        );
        assert_eq!(check.get("removable_under"), Some(&Value::Null));
        let point = check.get("program_point").unwrap();
        assert_eq!(point.get("function").and_then(Value::as_str), Some("f0"));
        assert_eq!(point.get("block").and_then(Value::as_str), Some("b0"));
        assert_eq!(
            point.get("instruction").and_then(Value::as_str),
            binop.get("id").and_then(Value::as_str)
        );
        let condition = check.get("condition").and_then(Value::as_str).unwrap();
        assert!(!condition.is_empty());
        let inputs = check.get("inputs").and_then(Value::as_array).unwrap();
        assert_eq!(inputs.len(), 2);
        let operands = binop.get("operands").and_then(Value::as_array).unwrap();
        for (input, operand) in inputs.iter().zip(operands.iter()) {
            assert_eq!(input.get("role").and_then(Value::as_str), Some("operand"));
            assert_eq!(input.get("value"), Some(operand));
        }
        assert!(ids.iter().any(|id| id.as_str() == Some(check_id)));
    }
}

#[test]
fn db01_every_function_emits_entry_depth_check() {
    let outcome = assert_ok(
        r#"  fn helper (x: Int) -> Int effects none do
    ret x
  end
  fn f (a: Int) -> Int effects none do
    ret helper(a)
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let checks = module_checks(document);
    let depth: Vec<&Value> = checks
        .iter()
        .filter(|c| c.get("check_kind").and_then(Value::as_str) == Some("resource_quota"))
        .collect();
    assert_eq!(depth.len(), 2, "one depth check per function");
    for (index, check) in depth.iter().enumerate() {
        let f = &functions(document)[index];
        let fn_id = f.get("id").and_then(Value::as_str).unwrap();
        let point = check.get("program_point").unwrap();
        assert_eq!(point.get("function").and_then(Value::as_str), Some(fn_id));
        assert_eq!(point.get("block").and_then(Value::as_str), Some("b0"));
        assert!(point.get("instruction").is_none());
        assert_eq!(
            check.get("failure_behavior").and_then(Value::as_str),
            Some("panic_record")
        );
        assert_eq!(check.get("mandatory").and_then(Value::as_bool), Some(true));
        let check_id = check.get("check_id").and_then(Value::as_str).unwrap();
        let ids = f
            .get("runtime_check_ids")
            .and_then(Value::as_array)
            .expect("runtime_check_ids");
        assert!(ids.iter().any(|id| id.as_str() == Some(check_id)));
    }
}

#[test]
fn db01_float_arithmetic_emits_no_overflow_check() {
    let outcome = assert_ok(
        r#"  fn f (a: Float, b: Float) -> Float effects none do
    ret a add b
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let checks = module_checks(document);
    assert!(checks
        .iter()
        .all(|c| c.get("check_kind").and_then(Value::as_str) != Some("overflow")));
    assert_eq!(checks.len(), 1, "only the depth check");
}

#[test]
fn db01_comparison_binops_emit_no_overflow_check() {
    let outcome = assert_ok(
        r#"  fn f (a: Int, b: Int) -> Bool effects none do
    let c: Bool = a lt b
    ret c
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let checks = module_checks(document);
    assert!(checks
        .iter()
        .all(|c| c.get("check_kind").and_then(Value::as_str) != Some("overflow")));
    assert_eq!(checks.len(), 1, "only the depth check");
}

#[test]
fn db01_checked_binops_runtime_checks_round_trip_identically() {
    let items = r#"  fn f (a: Int, b: Int) -> Int effects none do
    let c: Int = a add b
    let d: Int = c mul b
    ret d
  end"#;
    assert_round_trip(items);
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    assert_eq!(module_checks(document).len(), 3, "depth + add + mul");
}

#[test]
fn db01_depth_check_id_is_deterministic_and_unique() {
    let items = r#"  fn f (a: Int) -> Int effects none do
    let b: Int = a add 1
    ret b
  end"#;
    let first = assert_ok(items);
    let second = assert_ok(items);
    assert_eq!(first.tir_json, second.tir_json);
    let document = first.tir.as_ref().expect("tir");
    let ids: Vec<String> = module_checks(document)
        .iter()
        .map(|c| {
            c.get("check_id")
                .and_then(Value::as_str)
                .unwrap()
                .to_string()
        })
        .collect();
    let unique: HashSet<&String> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len());
    assert_eq!(
        ids,
        vec!["rc.f0.b0.0".to_string(), "rc.f0.b0.1".to_string()]
    );
}

#[test]
fn grant_parameter_lowering_and_round_trip() {
    let items = r#"  capability net network
  grant net at boundary main audit
  export version 1 fn op (grant c: capability net, n: Int) -> Int effects network do
    ret n
  end
  export version 1 fn entry (grant c: capability net) -> Int effects network do
    ret op(7)
  end"#;
    let printed = assert_round_trip(items);
    assert!(printed.contains("(grant c: capability net, n: Int)"));
    assert!(printed.contains("ret op(7)"));
    let outcome = assert_ok(items);
    let document = outcome.tir.as_ref().expect("tir");
    let op = functions(document)
        .iter()
        .find(|f| f.get("display_name").and_then(Value::as_str) == Some("op"))
        .expect("op");
    let op_args = op
        .get("arguments")
        .and_then(Value::as_array)
        .expect("op arguments");
    assert_eq!(op_args.len(), 2);
    assert_eq!(
        op_args[0].get("modifier").and_then(Value::as_str),
        Some("grant")
    );
    assert_eq!(op_args[0].get("name").and_then(Value::as_str), Some("c"));
    let op_arg_id = op_args[0]
        .get("id")
        .and_then(Value::as_str)
        .expect("op arg id");
    let op_grant = instruction_of_kind(op, "capability_grant");
    let op_grant_id = op_grant
        .get("id")
        .and_then(Value::as_str)
        .expect("grant id");
    assert_ne!(op_grant_id, op_arg_id);
    assert_eq!(
        op_grant.get("boundary").and_then(Value::as_str),
        Some("main")
    );
    assert_eq!(
        op_grant.get("capability").and_then(Value::as_str),
        Some("net")
    );
    let op_term = blocks(region(op, 0))[0]
        .get("terminator")
        .expect("terminator");
    assert_eq!(
        op_term.get("value").and_then(Value::as_str),
        op_args[1].get("id").and_then(Value::as_str)
    );
    let entry = functions(document)
        .iter()
        .find(|f| f.get("display_name").and_then(Value::as_str) == Some("entry"))
        .expect("entry");
    let entry_args = entry
        .get("arguments")
        .and_then(Value::as_array)
        .expect("entry arguments");
    assert_eq!(entry_args.len(), 1);
    let entry_grant = instruction_of_kind(entry, "capability_grant");
    let entry_grant_id = entry_grant
        .get("id")
        .and_then(Value::as_str)
        .expect("entry grant id");
    let call = instruction_of_kind(entry, "call");
    let call_args = call
        .get("arguments")
        .and_then(Value::as_array)
        .expect("call arguments");
    assert_eq!(call_args.len(), 2);
    assert_eq!(call_args[0].as_str(), Some(entry_grant_id));
    let seven = instruction_of_kind(entry, "const");
    assert_eq!(seven.get("value").and_then(Value::as_i64), Some(7));
    assert_eq!(
        call_args[1].as_str(),
        seven.get("id").and_then(Value::as_str)
    );
}

#[test]
fn requires_annotation_lowers_into_grant_argument() {
    let outcome = assert_ok(
        r#"  capability net_cap network
  grant net_cap at boundary main
  export version 1 fn send (grant c: capability net_cap requires write, read) -> Int effects network do
    ret 0
  end
  export version 1 fn receive (grant c: capability net_cap requires read) -> Int effects network do
    ret 1
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let send = &functions(document)[0];
    let arguments = send
        .get("arguments")
        .and_then(Value::as_array)
        .expect("arguments");
    let grant = &arguments[0];
    assert_eq!(
        grant.get("modifier").and_then(Value::as_str),
        Some("grant"),
        "first argument is the grant capability parameter"
    );
    assert_eq!(
        grant.get("requires"),
        Some(&Value::Array(vec![
            Value::String("read".to_string()),
            Value::String("write".to_string()),
        ])),
        "requires list is recorded in canonical right order"
    );
    let receive = &functions(document)[1];
    let receive_args = receive
        .get("arguments")
        .and_then(Value::as_array)
        .expect("arguments");
    assert_eq!(
        receive_args[0].get("requires"),
        Some(&Value::Array(vec![Value::String("read".to_string())]))
    );
    // A grant argument without the annotation has no requires field.
    let plain = assert_ok(
        r#"  capability net_cap network
  grant net_cap at boundary main
  export version 1 fn send_plain (grant c: capability net_cap) -> Int effects network do
    ret 0
  end"#,
    );
    let plain_doc = plain.tir.as_ref().expect("tir");
    let plain_args = functions(plain_doc)[0]
        .get("arguments")
        .and_then(Value::as_array)
        .expect("arguments");
    assert!(plain_args[0].get("requires").is_none());
}

#[test]
fn bytes_conversion_primitives_and_equality_lower_to_tir() {
    let outcome = assert_ok(
        r#"  fn bytes_ops (t: Text, raw: Bytes, allocator heap: Allocator) -> Bool effects memory_mutate do
    region rr alloc heap do
      let b: Bytes = bytes_from_text(t, heap)
      let s: Text = text_from_bytes(raw, heap)
      let c: Bytes = bytes_concat(b, bytes_from_text(s, heap), heap)
      let same: Bool = b eq b
      let diff: Bool = b ne c
      ret same and diff
    end
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    assert_eq!(schema_version(document), "0.0.9");
    let function = &functions(document)[0];
    let kinds = instruction_kinds(function);
    assert!(
        kinds.contains(&"bytes_from_text".to_string()),
        "{:?}",
        kinds
    );
    assert!(
        kinds.contains(&"text_from_bytes".to_string()),
        "{:?}",
        kinds
    );
    assert!(kinds.contains(&"bytes_eq".to_string()), "{:?}", kinds);
    // Bytes equality carries the eq/ne op; the allocating conversions carry the
    // explicit allocator identifier and the enclosing region name.
    let mut eq_ops = Vec::new();
    let mut conversion_regions = Vec::new();
    for function_region in function
        .get("regions")
        .and_then(Value::as_array)
        .expect("regions")
    {
        for block in blocks(function_region) {
            for instr in instructions(block) {
                match instr.get("kind").and_then(Value::as_str) {
                    Some("bytes_eq") => eq_ops.push(
                        instr
                            .get("op")
                            .and_then(Value::as_str)
                            .expect("bytes_eq op")
                            .to_string(),
                    ),
                    Some("bytes_from_text") | Some("text_from_bytes") => {
                        assert_eq!(instr.get("allocator").and_then(Value::as_str), Some("heap"));
                        conversion_regions.push(
                            instr
                                .get("region")
                                .and_then(Value::as_str)
                                .expect("region")
                                .to_string(),
                        );
                    }
                    _ => {}
                }
            }
        }
    }
    eq_ops.sort();
    assert_eq!(eq_ops, vec!["eq".to_string(), "ne".to_string()]);
    assert!(!conversion_regions.is_empty());
    assert!(conversion_regions.iter().all(|name| name == "rr"));
}

#[test]
fn function_value_and_indirect_call_lower_to_tir() {
    let outcome = assert_ok(
        r#"  fn add_one (x: Int) -> Int effects none do
    ret x add 1
  end
  fn apply (g: fn (Int) -> Int, x: Int) -> Int effects none do
    ret g(x)
  end
  fn driver (x: Int) -> Int effects none do
    let h: fn (Int) -> Int = add_one
    let a: Int = apply(h, x)
    let b: Int = h(x)
    ret a add b
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let driver = &functions(document)[2];
    let kinds = instruction_kinds(driver);
    assert!(kinds.contains(&"fn_ref".to_string()), "{:?}", kinds);
    assert!(kinds.contains(&"call_indirect".to_string()), "{:?}", kinds);
    for block in blocks(region(driver, 0)) {
        for instr in instructions(block) {
            if instr.get("kind").and_then(Value::as_str) == Some("fn_ref") {
                assert_eq!(instr.get("symbol").and_then(Value::as_str), Some("f0"));
                assert_eq!(
                    instr
                        .get("type")
                        .and_then(|ty| ty.get("kind"))
                        .and_then(Value::as_str),
                    Some("fn")
                );
            }
            if instr.get("kind").and_then(Value::as_str) == Some("call_indirect") {
                assert!(instr.get("callee").is_some());
                assert!(instr.get("arguments").is_some());
            }
        }
    }
    // The parameter of fn type in `apply` is an ordinary fn-typed argument.
    let apply = &functions(document)[1];
    let apply_args = apply
        .get("arguments")
        .and_then(Value::as_array)
        .expect("arguments");
    assert_eq!(
        apply_args[0]
            .get("type")
            .and_then(|ty| ty.get("kind"))
            .and_then(Value::as_str),
        Some("fn")
    );
}

#[test]
fn explicit_allocator_parameter_is_recorded_for_region_allocation() {
    // The lowerer records the explicit allocator identifier and the enclosing
    // region; LLVM lowering resolves the explicit allocator handle first so the
    // allocated Text outlives the lexical region block.
    let outcome = assert_ok(
        r#"  export version 1 fn joined (a: Text, b: Text, allocator heap: Allocator) -> Text effects memory_mutate do
    region rj alloc heap do
      ret text_concat(a, b, heap)
    end
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let function = &functions(document)[0];
    let mut found = false;
    for block in blocks(region(function, 1)) {
        for instr in instructions(block) {
            if instr.get("kind").and_then(Value::as_str) == Some("text_concat") {
                assert_eq!(instr.get("allocator").and_then(Value::as_str), Some("heap"));
                assert_eq!(instr.get("region").and_then(Value::as_str), Some("rj"));
                found = true;
            }
        }
    }
    assert!(found, "text_concat must be lowered in the region block");
}

#[test]
fn byte_text_lowers_with_explicit_allocator_and_region() {
    let outcome = assert_ok(
        r#"  fn one_byte (n: Int, allocator heap: Allocator) -> Text effects memory_mutate do
    region rr alloc heap do
      let t: Option<Text> = byte_text(n, heap)
      ret match t { some(x) -> x, none -> "?" }
    end
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let function = &functions(document)[0];
    let mut found = false;
    for function_region in function
        .get("regions")
        .and_then(Value::as_array)
        .expect("regions")
    {
        for block in blocks(function_region) {
            for instr in instructions(block) {
                if instr.get("kind").and_then(Value::as_str) == Some("byte_text") {
                    assert_eq!(instr.get("allocator").and_then(Value::as_str), Some("heap"));
                    assert_eq!(instr.get("region").and_then(Value::as_str), Some("rr"));
                    assert_eq!(instr.get("n").and_then(Value::as_str), Some("v0"));
                    found = true;
                }
            }
        }
    }
    assert!(found, "byte_text instruction must be emitted");
}

// ---------------------------------------------------------------------------
// Post-V1 language syntax: conservative lowering behavior.
//
// `secret`/`refine` type wrappers erase to their base type and `declassify` is
// a runtime identity, so simple programs using them still lower. Handler
// expressions, perform/resume, detached tasks, user effect declarations,
// dependent functions and `impl special` have no V1 TIR representation and
// must fail with a clear "unsupported post-V1 construct" error rather than
// silently dropping their semantics.
// ---------------------------------------------------------------------------

fn post_v1_error(items: &str) -> String {
    let source = module(items);
    let outcome = lower_source("test.themis", &source, Some("test:post-v1"));
    assert!(
        !outcome.ok,
        "expected post-V1 construct to be rejected by V1 TIR lowering"
    );
    match outcome.internal_error {
        Some(message) => message,
        None => panic!(
            "expected a clear unsupported-construct internal error, got diagnostics: {:?}",
            outcome
                .diagnostics
                .iter()
                .map(|diagnostic| diagnostic.rendered.clone())
                .collect::<Vec<_>>()
        ),
    }
}

#[test]
fn post_v1_secret_refined_and_declassify_lower_erased() {
    let outcome = assert_ok(
        r#"  fn keep (x: secret Int, y: refine Int where it ge 0) -> Int effects none do
    let z: secret Int = declassify x
    ret declassify z
  end"#,
    );
    let document = outcome.tir.as_ref().expect("tir");
    let function = &functions(document)[0];
    let params = function
        .get("signature")
        .and_then(|signature| signature.get("params"))
        .and_then(Value::as_array)
        .expect("params");
    assert_eq!(params.len(), 2);
    for param in params {
        assert_eq!(
            param.get("kind").and_then(Value::as_str),
            Some("i64"),
            "secret/refine wrappers must erase to the base i64 type"
        );
    }
}

#[test]
fn post_v1_handler_expression_is_rejected_by_lowering() {
    let message = post_v1_error(
        r#"  fn f (x: Int) -> Int effects none do
    let r: Int = handler x with { return v -> 42 }
    ret r
  end"#,
    );
    assert!(
        message.contains("unsupported post-V1 construct"),
        "unexpected message: {message}"
    );
    assert!(message.contains("handler expression"), "message: {message}");
}

#[test]
fn post_v1_perform_and_resume_are_rejected_by_lowering() {
    let perform = post_v1_error(
        r#"  fn f () -> Int effects none do
    let r: Int = perform get()
    ret r
  end"#,
    );
    assert!(
        perform.contains("unsupported post-V1 construct") && perform.contains("perform"),
        "message: {perform}"
    );
    let resume = post_v1_error(
        r#"  fn f (x: Int) -> Int effects none do
    let r: Int = resume(x)
    ret r
  end"#,
    );
    assert!(
        resume.contains("unsupported post-V1 construct") && resume.contains("resume"),
        "message: {resume}"
    );
}

#[test]
fn post_v1_detached_task_is_rejected_by_lowering() {
    let message = post_v1_error(
        r#"  fn f () -> Unit effects none do
    detached task bg do
      ret unit
    end
    ret unit
  end"#,
    );
    assert!(
        message.contains("unsupported post-V1 construct") && message.contains("detached task"),
        "message: {message}"
    );
}

#[test]
fn post_v1_effect_declaration_is_rejected_by_lowering() {
    let message = post_v1_error(
        r#"  effect State do
    fn get () -> Int effects none
  end
  fn f () -> Int effects none do
    ret 1
  end"#,
    );
    assert!(
        message.contains("unsupported post-V1 construct")
            && message.contains("user-defined effect declaration"),
        "message: {message}"
    );
}

#[test]
fn post_v1_dependent_fn_and_special_impl_are_rejected_by_lowering() {
    let dependent = post_v1_error(
        r#"  dependent fn keep (n: Int) -> Int effects none do
    ret n
  end"#,
    );
    assert!(
        dependent.contains("unsupported post-V1 construct") && dependent.contains("dependent fn"),
        "message: {dependent}"
    );
    let special = post_v1_error(
        r#"  trait Show [t] do
    fn show (x: t) -> Int effects none
  end
  impl special [t] Show for t do
    fn show (x: t) -> Int effects none do
      ret 1
    end
  end"#,
    );
    assert!(
        special.contains("unsupported post-V1 construct") && special.contains("impl special"),
        "message: {special}"
    );
}

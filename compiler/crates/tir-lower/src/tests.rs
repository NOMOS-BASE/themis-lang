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
    assert_eq!(schema_version(document), "0.0.2");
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
    fn render (x: Int) -> Int effects none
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
  fn f (cell: atomic Int, tok: linear Int, allocator heap: Allocator) -> Int effects state do
    store seq cell 1
    let old: Int = load seq cell
    let ok: Bool = cas seq cell old 2
    let a: atomic Int = atomic(old add 1)
    region rr alloc heap do
      let p: pt = { x: 1, y: 2 }
      let b: borrow rr pt = borrow rr p
      let bm: borrow rr mut pt = borrow rr mut p
      ret 1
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
        r#"  fn f (cell: atomic Int) -> Int effects state do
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
        r#"  fn f (allocator heap: Allocator) -> Int effects state do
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
        r#"  fn f () -> Unit effects io do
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
    fn render (x: Int) -> Int effects none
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
    assert!(printed.contains("record { x: Int, y: Int }"));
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
    assert!(printed.contains("full(w0)"));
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
    assert!(printed.contains("let mut y: Int = if p0 lt 0 then 0 else p0"));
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
        r#"  fn f (allocator heap: Allocator) -> Int effects state do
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
        r#"  fn f () -> Unit effects io do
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
        r#"  fn f (cell: atomic Int, tok: linear Int, allocator heap: Allocator) -> Int effects state do
    store seq cell 1
    let old: Int = load seq cell
    let ok: Bool = cas seq cell old 2
    let a: atomic Int = atomic(old add 1)
    region rr alloc heap do
      let p: Int = 2
      let b: borrow rr Int = borrow rr p
      ret 1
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
    fn render (x: Int) -> Int effects none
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

// SPDX-License-Identifier: Apache-2.0

use std::collections::HashSet;

use themis_parser::{collect_symbols, parse_module, SymbolKind};
use themis_tir::{parse_json_strict, validate_document, Value};

use crate::{lower_source, LowerOutcome};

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

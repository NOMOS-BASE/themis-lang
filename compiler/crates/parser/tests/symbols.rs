// SPDX-License-Identifier: Apache-2.0

//! Symbol table tests: declaration kinds, deterministic structural-path IDs
//! and span independence. The ID scheme is a chosen deterministic scheme (the
//! spec has no normative derivation yet); see `symbols.rs` module docs.

mod common;

use common::{c2_modules, task_files};
use themis_parser::{parse_module, Symbol, SymbolKind};

const SOURCE: &str = "module demo id \"themis.demo.core\" generation 1 aliasing tree_borrows do
  record point { x: Int, y: Int }
  enum verdict { ok(Int), skip }
  trait scorer [t] do
    fn score (item: t) -> Int effects none
  end
  impl [t] scorer for point do
    fn score (item: point) -> Int effects none do
      ret 1
    end
  end
  capability cap
  grant cap at boundary bnd
  const limit: Int = 1 budget 2
  fn helper [t: Show] (a: Int, b: t) -> Int effects none do
    let x = 1
    scope s do
      let y = x
    end
    ret y
  end
  export version 1 fn main () -> Int effects none do
    ret 0
  end
  export version 1 capability exported
end
";

fn symbols_of(source: &str) -> Vec<Symbol> {
    let result = parse_module(source.as_bytes(), "main");
    assert!(result.ok, "diagnostics: {:?}", result.diagnostics);
    result.symbols
}

fn view(symbols: &[Symbol]) -> Vec<(String, String, String, Option<String>)> {
    symbols
        .iter()
        .map(|symbol| {
            (
                symbol.id.clone(),
                symbol.kind.as_str().to_string(),
                symbol.name.clone(),
                symbol.parent.clone(),
            )
        })
        .collect()
}

#[test]
fn symbols_basic_kinds() {
    let symbols = symbols_of(SOURCE);
    let expected: Vec<(String, String, String, Option<String>)> = vec![
        (
            "themis.demo.core".into(),
            "module".into(),
            "demo".into(),
            None,
        ),
        (
            "themis.demo.core/record#0".into(),
            "record".into(),
            "point".into(),
            Some("themis.demo.core".into()),
        ),
        (
            "themis.demo.core/record#0/field#0".into(),
            "field".into(),
            "x".into(),
            Some("themis.demo.core/record#0".into()),
        ),
        (
            "themis.demo.core/record#0/field#1".into(),
            "field".into(),
            "y".into(),
            Some("themis.demo.core/record#0".into()),
        ),
        (
            "themis.demo.core/enum#0".into(),
            "enum".into(),
            "verdict".into(),
            Some("themis.demo.core".into()),
        ),
        (
            "themis.demo.core/enum#0/variant#0".into(),
            "variant".into(),
            "ok".into(),
            Some("themis.demo.core/enum#0".into()),
        ),
        (
            "themis.demo.core/enum#0/variant#1".into(),
            "variant".into(),
            "skip".into(),
            Some("themis.demo.core/enum#0".into()),
        ),
        (
            "themis.demo.core/trait#0".into(),
            "trait".into(),
            "scorer".into(),
            Some("themis.demo.core".into()),
        ),
        (
            "themis.demo.core/trait#0/generic_param#0".into(),
            "generic_param".into(),
            "t".into(),
            Some("themis.demo.core/trait#0".into()),
        ),
        (
            "themis.demo.core/trait#0/fn#0".into(),
            "fn".into(),
            "score".into(),
            Some("themis.demo.core/trait#0".into()),
        ),
        (
            "themis.demo.core/trait#0/fn#0/param#0".into(),
            "param".into(),
            "item".into(),
            Some("themis.demo.core/trait#0/fn#0".into()),
        ),
        (
            "themis.demo.core/impl#0".into(),
            "impl".into(),
            "scorer".into(),
            Some("themis.demo.core".into()),
        ),
        (
            "themis.demo.core/impl#0/generic_param#0".into(),
            "generic_param".into(),
            "t".into(),
            Some("themis.demo.core/impl#0".into()),
        ),
        (
            "themis.demo.core/impl#0/fn#0".into(),
            "fn".into(),
            "score".into(),
            Some("themis.demo.core/impl#0".into()),
        ),
        (
            "themis.demo.core/impl#0/fn#0/param#0".into(),
            "param".into(),
            "item".into(),
            Some("themis.demo.core/impl#0/fn#0".into()),
        ),
        (
            "themis.demo.core/capability#0".into(),
            "capability".into(),
            "cap".into(),
            Some("themis.demo.core".into()),
        ),
        (
            "themis.demo.core/grant#0".into(),
            "grant".into(),
            "cap".into(),
            Some("themis.demo.core".into()),
        ),
        (
            "themis.demo.core/const#0".into(),
            "const".into(),
            "limit".into(),
            Some("themis.demo.core".into()),
        ),
        (
            "themis.demo.core/fn#0".into(),
            "fn".into(),
            "helper".into(),
            Some("themis.demo.core".into()),
        ),
        (
            "themis.demo.core/fn#0/generic_param#0".into(),
            "generic_param".into(),
            "t".into(),
            Some("themis.demo.core/fn#0".into()),
        ),
        (
            "themis.demo.core/fn#0/param#0".into(),
            "param".into(),
            "a".into(),
            Some("themis.demo.core/fn#0".into()),
        ),
        (
            "themis.demo.core/fn#0/param#1".into(),
            "param".into(),
            "b".into(),
            Some("themis.demo.core/fn#0".into()),
        ),
        (
            "themis.demo.core/fn#0/local#0".into(),
            "local".into(),
            "x".into(),
            Some("themis.demo.core/fn#0".into()),
        ),
        (
            "themis.demo.core/fn#0/local#1".into(),
            "local".into(),
            "y".into(),
            Some("themis.demo.core/fn#0".into()),
        ),
        (
            "themis.demo.core/fn#1".into(),
            "fn".into(),
            "main".into(),
            Some("themis.demo.core".into()),
        ),
        (
            "themis.demo.core/capability#1".into(),
            "capability".into(),
            "exported".into(),
            Some("themis.demo.core".into()),
        ),
    ];
    assert_eq!(view(&symbols), expected);
    assert_eq!(symbols.len(), 26);
    for symbol in &symbols {
        common::assert_span_valid(&symbol.span);
    }
    println!("symbols: 26/26 expected declarations, export unwraps into fn#1 and capability#1");
}

#[test]
fn symbols_stable_ids_two_parses() {
    let first = symbols_of(SOURCE);
    let second = symbols_of(SOURCE);
    assert_eq!(first, second);

    // Blank lines only: no token spelling changes, IDs must be identical even
    // though every span line number changes.
    let spaced = format!("{}\n", SOURCE.lines().collect::<Vec<_>>().join("\n\n"));
    let reformatted = symbols_of(&spaced);
    let ids = |symbols: &[Symbol]| -> Vec<String> {
        symbols.iter().map(|symbol| symbol.id.clone()).collect()
    };
    assert_eq!(ids(&first), ids(&reformatted));
    assert!(
        first[1].span.start_line != reformatted[1].span.start_line,
        "reformatting must move spans"
    );
    println!("symbols stable: 26/26 IDs identical across two parses and line shifts");
}

#[test]
fn symbols_module_id_uses_string_value() {
    let symbols = symbols_of(SOURCE);
    let root = &symbols[0];
    assert_eq!(root.kind, SymbolKind::Module);
    assert_eq!(root.id, "themis.demo.core");
    assert_eq!(root.name, "demo");
    assert_eq!(root.parent, None);
}

#[test]
fn symbols_module_id_decodes_escape() {
    let source = "module m id \"themisu{2E}core\" generation 1 aliasing tree_borrows do\nend\n";
    let result = parse_module(source.as_bytes(), "main");
    assert!(result.ok, "diagnostics: {:?}", result.diagnostics);
    assert_eq!(result.symbols[0].id, "themis.core");
}

#[test]
fn symbols_nested_scopes_local_order() {
    let source = "module m id \"m.core\" generation 1 aliasing tree_borrows do
  fn f (a: Int) -> Int effects none do
    let first = 1
    scope s do
      let second = 2
      region r alloc heap do
        let third = 3
      end
    end
    let fourth = 4
    ret first
  end
end
";
    let symbols = symbols_of(source);
    let locals: Vec<&Symbol> = symbols
        .iter()
        .filter(|symbol| symbol.kind == SymbolKind::Local)
        .collect();
    let names: Vec<&str> = locals.iter().map(|symbol| symbol.name.as_str()).collect();
    assert_eq!(names, vec!["first", "second", "third", "fourth"]);
    let ids: Vec<&str> = locals.iter().map(|symbol| symbol.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "m.core/fn#0/local#0",
            "m.core/fn#0/local#1",
            "m.core/fn#0/local#2",
            "m.core/fn#0/local#3",
        ]
    );
}

#[test]
fn symbols_golden_unique_ids_and_counts() {
    let mut checked = 0usize;
    for task in task_files("full") {
        for module in c2_modules(&task) {
            let result = parse_module(module.source.as_bytes(), &module.name);
            assert!(result.ok, "{} {} failed", module.task, module.name);
            assert!(!result.symbols.is_empty());
            let mut ids: Vec<&str> = result
                .symbols
                .iter()
                .map(|symbol| symbol.id.as_str())
                .collect();
            ids.sort_unstable();
            let total = ids.len();
            ids.dedup();
            assert_eq!(
                ids.len(),
                total,
                "duplicate symbol id in {} {}",
                module.task,
                module.name
            );
            // A second parse yields exactly the same symbol list.
            let again = parse_module(module.source.as_bytes(), &module.name);
            assert_eq!(result.symbols, again.symbols);
            checked += 1;
        }
    }
    assert_eq!(checked, 120);
    println!("symbols golden: 120/120 full C2 modules, all IDs unique and stable");
}

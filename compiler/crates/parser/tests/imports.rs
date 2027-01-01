// SPDX-License-Identifier: Apache-2.0

//! Parser/canonical tests for the import surface:
//! `import "STABLE.MODULE.ID" as alias`, qualified names in type/pattern
//! positions and `export version N record|enum`. `import` and `as` stay
//! contextual identifiers, so V1 sources that use them as names still parse.

use themis_parser::{
    canonical_text, parse_module, string_literal_value, Exportable, Item, Pattern, Type,
};

fn parse_ok(source: &str) -> themis_parser::Module {
    let result = parse_module(source.as_bytes(), "test");
    assert!(
        result.ok,
        "expected parse ok, diagnostics: {:?}",
        result.diagnostics
    );
    result.module.expect("module")
}

fn parse_err(source: &str) -> Vec<themis_parser::Diagnostic> {
    let result = parse_module(source.as_bytes(), "test");
    assert!(!result.ok, "expected parse failure");
    assert!(result.diagnostics.len() == 1, "one fail-fast diagnostic");
    result.diagnostics
}

const IMPORT_SOURCE: &str = r#"module app id "m.app" generation 1 aliasing tree_borrows do
  import "m.core" as core
  import "m.audit" as ledger
  export version 1 record widget { value: Int }
  export version 1 enum kind { ready, busy(Int) }
  export version 1 capability audit_cap filesystem
  grant ledger.audit_cap at boundary main
  export version 1 fn make (n: Int, w: core.widget, grant c: capability ledger.audit_cap) -> ledger.kind effects none do
    let k: ledger.kind = ledger.kind.ready
    let v: Int = match w { core.widget { value: v } -> v }
    ret ledger.kind.busy(core.make_widget(v))
  end
end
"#;

#[test]
fn parses_imports_qualified_names_and_exported_types() {
    let module = parse_ok(IMPORT_SOURCE);
    assert_eq!(module.imports.len(), 2);
    assert_eq!(string_literal_value(&module.imports[0].module_id.name), "m.core");
    assert_eq!(module.imports[0].alias.name, "core");
    assert_eq!(string_literal_value(&module.imports[1].module_id.name), "m.audit");
    assert_eq!(module.imports[1].alias.name, "ledger");

    let mut exported_records = 0;
    let mut exported_enums = 0;
    for item in &module.items {
        if let Item::Export(export) = item {
            match &export.declaration {
                Exportable::Record(record) => {
                    assert_eq!(record.name.name, "widget");
                    exported_records += 1;
                }
                Exportable::Enum(enumeration) => {
                    assert_eq!(enumeration.name.name, "kind");
                    exported_enums += 1;
                }
                _ => {}
            }
        }
    }
    assert_eq!(exported_records, 1);
    assert_eq!(exported_enums, 1);

    // Qualified names are parsed in type positions (`core.widget`,
    // `ledger.audit_cap`), pattern positions (`core.widget { .. }`) and
    // expression positions (`ledger.kind.ready`, `core.make_widget(..)`).
    let mut saw_qualified_param = false;
    let mut saw_qualified_pattern = false;
    let mut saw_qualified_expr = false;
    for item in &module.items {
        if let Item::Export(export) = item {
            if let Exportable::Fn(function) = &export.declaration {
                for param in &function.params {
                    if let Type::Named { name, .. } = &param.ty {
                        assert!(
                            !name.name.contains('.') || name.name == "core.widget",
                            "unexpected qualified type {}",
                            name.name
                        );
                        if name.name == "core.widget" {
                            saw_qualified_param = true;
                        }
                    }
                }
                for stmt in &function.body {
                    if let themis_parser::Stmt::Let { ty, value, .. } = stmt {
                        if let Some(Type::Named { name, .. }) = ty {
                            if name.name == "ledger.kind" {
                                saw_qualified_expr = true;
                            }
                        }
                        if let themis_parser::Expr {
                            kind: themis_parser::ExprKind::Match { arms, .. },
                            ..
                        } = value
                        {
                            for arm in arms {
                                if let Pattern::Record { name, .. } = &arm.pattern {
                                    if name.name == "core.widget" {
                                        saw_qualified_pattern = true;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(saw_qualified_param, "qualified parameter type");
    assert!(saw_qualified_pattern, "qualified record pattern");
    assert!(saw_qualified_expr, "qualified type annotation");
}

#[test]
fn canonical_text_preserves_imports_and_is_idempotent() {
    let module = parse_ok(IMPORT_SOURCE);
    let first = canonical_text(&module);
    // Imports are printed, one per line, after `do` and before every item.
    let lines: Vec<&str> = first.lines().collect();
    assert_eq!(
        lines[1],
        "  import \"m.core\" as core",
        "canonical text: {}",
        first
    );
    assert_eq!(
        lines[2],
        "  import \"m.audit\" as ledger",
        "canonical text: {}",
        first
    );
    assert_eq!(
        lines[3],
        "  export version 1 record widget { value: Int }",
        "canonical text: {}",
        first
    );
    assert_eq!(
        lines[4],
        "  export version 1 enum kind { ready, busy(Int) }",
        "canonical text: {}",
        first
    );
    // Round-trip: the canonical text parses and prints identically.
    let reparsed = parse_ok(&first);
    assert_eq!(reparsed.imports.len(), 2);
    assert_eq!(canonical_text(&reparsed), first);
}

#[test]
fn v1_sources_may_still_use_import_and_as_as_identifiers() {
    let source = r#"module m id "m.v1" generation 1 aliasing tree_borrows do
  fn import (as: Int) -> Int effects none do
    let import: Int = as add 1
    ret import
  end
end
"#;
    let module = parse_ok(source);
    assert!(module.imports.is_empty());
    let canonical = canonical_text(&module);
    assert!(canonical.contains("fn import (as: Int) -> Int"));
    assert!(canonical.contains("let import: Int = as add 1"));
    let reparsed = parse_ok(&canonical);
    assert_eq!(canonical_text(&reparsed), canonical);
}

#[test]
fn import_after_an_item_is_rejected() {
    let source = r#"module m id "m.app" generation 1 aliasing tree_borrows do
  fn helper () -> Int effects none do
    ret 1
  end
  import "m.core" as core
end
"#;
    let diagnostics = parse_err(source);
    assert_eq!(diagnostics[0].code, "SYN-UNEXPECTED-TOKEN");
    assert!(
        diagnostics[0]
            .constraints
            .iter()
            .any(|constraint| constraint.contains("top of the module body")),
        "diagnostics: {:?}",
        diagnostics
    );
}

#[test]
fn import_requires_as_and_a_string_module_id() {
    let no_as = "module m id \"m.app\" generation 1 aliasing tree_borrows do\n  import \"m.core\"\nend\n";
    let diagnostics = parse_err(no_as);
    assert_eq!(diagnostics[0].code, "SYN-EXPECTED-KEYWORD");
    assert_eq!(diagnostics[0].expected, vec!["as".to_string()]);

    let no_string =
        "module m id \"m.app\" generation 1 aliasing tree_borrows do\n  import core as x\nend\n";
    let diagnostics = parse_err(no_string);
    assert_eq!(diagnostics[0].code, "SYN-EXPECTED-TOKEN");
    assert_eq!(diagnostics[0].expected, vec!["STRING".to_string()]);
}

#[test]
fn dangling_dot_in_qualified_name_is_rejected() {
    let source =
        "module m id \"m.app\" generation 1 aliasing tree_borrows do\n  fn f (x: core.) -> Int effects none do\n    ret 0\n  end\nend\n";
    let diagnostics = parse_err(source);
    assert_eq!(diagnostics[0].code, "SYN-EXPECTED-TOKEN");
}

#[test]
fn export_accepts_only_v1_exportables_plus_record_and_enum() {
    let source = "module m id \"m.t\" generation 1 aliasing tree_borrows do\n  export version 1 trait t do end\nend\n";
    let result = parse_module(source.as_bytes(), "test");
    assert!(!result.ok);
}

#[test]
fn import_alias_must_be_a_plain_identifier() {
    // `audit` is a legacy keyword accepted as a V1 identifier, but it cannot
    // name a type in every qualified position, so an import alias may not be a
    // legacy keyword.
    let source = "module m id \"m.app\" generation 1 aliasing tree_borrows do\n  import \"m.core\" as audit\nend\n";
    let diagnostics = parse_err(source);
    assert_eq!(diagnostics[0].code, "SYN-EXPECTED-TOKEN");
    assert_eq!(diagnostics[0].expected, vec!["IDENT".to_string()]);
}

// SPDX-License-Identifier: Apache-2.0

//! Determinism, single-parse ambiguity probes and the LALR-clean observation
//! of `spec/grammar/conformance.json`. The two probes are the store and cas
//! operand forms from the Stage 0 `GX-CON-AMB-01` suite; each must yield
//! exactly one parse shape.

mod common;

use std::fs;

use common::{c2_modules, repo_root, tasks_dir};
use themis_parser::json::{parse as parse_json, Json};
use themis_parser::{parse_module, BinOp, ExprKind, Item, Module, Stmt, Tier, Type};

fn probe_module(id: &str, statement: &str) -> String {
    format!(
        "module probe id \"{}\" generation 1 aliasing tree_borrows do\n  fn f (h: Int) -> Int effects none do\n    {}\n  end\nend\n",
        id, statement
    )
}

fn parse_probe(id: &str, statement: &str) -> Module {
    let source = probe_module(id, statement);
    let result = parse_module(source.as_bytes(), "main");
    assert!(
        result.ok,
        "probe `{}` must parse, diagnostics: {:?}",
        statement, result.diagnostics
    );
    result.module.expect("module")
}

fn body_expr(module: &Module) -> &themis_parser::Expr {
    let item = module.items.first().expect("one item");
    let body = match item {
        Item::Fn(function) => &function.body,
        other => panic!("unexpected item {:?}", other),
    };
    assert_eq!(body.len(), 1, "probe is exactly one statement");
    match &body[0] {
        Stmt::Expr { expr, .. } => expr,
        other => panic!("probe statement must be an expression, got {:?}", other),
    }
}

#[test]
fn ambiguity_probe_store_seq_h_1_add_2() {
    let module = parse_probe("probe.store", "store seq h 1 add 2");
    let expr = body_expr(&module);
    match &expr.kind {
        ExprKind::BinOp { op, lhs, rhs } => {
            assert_eq!(*op, BinOp::Add);
            // `store seq h 1` is the left operand: the store operand is an
            // atom, so `add 2` attaches to the whole store kernel.
            match &lhs.kind {
                ExprKind::Store {
                    tier, place, value, ..
                } => {
                    assert_eq!(*tier, Tier::Seq);
                    assert_eq!(place.parts.len(), 1);
                    assert_eq!(place.parts[0].name, "h");
                    assert!(matches!(&value.kind, ExprKind::Int { text } if text == "1"));
                }
                other => panic!("expected store on the left, got {:?}", other),
            }
            assert!(matches!(&rhs.kind, ExprKind::Int { text } if text == "2"));
        }
        other => panic!("probe must parse as one add expression, got {:?}", other),
    }
    let again = parse_probe("probe.store", "store seq h 1 add 2");
    assert_eq!(format!("{:?}", module), format!("{:?}", again));
    println!("probe store seq h 1 add 2: exactly 1 parse ((store seq h 1) add 2)");
}

#[test]
fn ambiguity_probe_cas_seq_h_0_1_add_2() {
    let module = parse_probe("probe.cas", "cas seq h 0 1 add 2");
    let expr = body_expr(&module);
    match &expr.kind {
        ExprKind::BinOp { op, lhs, rhs } => {
            assert_eq!(*op, BinOp::Add);
            match &lhs.kind {
                ExprKind::Cas {
                    tier,
                    place,
                    expected,
                    desired,
                    ..
                } => {
                    assert_eq!(*tier, Tier::Seq);
                    assert_eq!(place.parts[0].name, "h");
                    assert!(matches!(&expected.kind, ExprKind::Int { text } if text == "0"));
                    assert!(matches!(&desired.kind, ExprKind::Int { text } if text == "1"));
                }
                other => panic!("expected cas on the left, got {:?}", other),
            }
            assert!(matches!(&rhs.kind, ExprKind::Int { text } if text == "2"));
        }
        other => panic!("probe must parse as one add expression, got {:?}", other),
    }
    let again = parse_probe("probe.cas", "cas seq h 0 1 add 2");
    assert_eq!(format!("{:?}", module), format!("{:?}", again));
    println!("probe cas seq h 0 1 add 2: exactly 1 parse ((cas seq h 0 1) add 2)");
}

fn num_text(value: &Json) -> Option<&str> {
    match value {
        Json::Num(text) => Some(text),
        _ => None,
    }
}

#[test]
fn conformance_ambiguity_clean() {
    let path = repo_root().join("spec/grammar/conformance.json");
    let json = parse_json(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(json.get("candidate").and_then(Json::as_str), Some("C2"));
    let results = json.get("results_stage0_C2").expect("results_stage0_C2");
    assert_eq!(
        results.get("ambiguity_clean").and_then(Json::as_bool),
        Some(true)
    );
    assert_eq!(
        results.get("lalr_clean").and_then(Json::as_bool),
        Some(true)
    );
    assert_eq!(
        results.get("earley_store_cas_probes").and_then(num_text),
        Some("2")
    );
    assert_eq!(
        results.get("tree_determinism").and_then(num_text),
        Some("120")
    );
    println!("conformance.json: ambiguity_clean true, earley_store_cas_probes 2, lalr_clean true");
}

#[test]
fn determinism_two_parses_identical() {
    let mut checked = 0usize;
    for task in [
        tasks_dir("full").join("T1-W1.json"),
        tasks_dir("full").join("T4-W1.json"),
    ] {
        for module in c2_modules(&task) {
            let first = parse_module(module.source.as_bytes(), &module.name);
            let second = parse_module(module.source.as_bytes(), &module.name);
            assert!(first.ok);
            assert_eq!(
                format!("{:?}", first.module),
                format!("{:?}", second.module)
            );
            assert_eq!(first.symbols, second.symbols);
            assert_eq!(first.diagnostics, second.diagnostics);
            checked += 1;
        }
    }
    assert_eq!(checked, 3, "T1-W1 one module + T4-W1 main and lib");
    println!(
        "determinism: {}/3 sampled modules identical across two parses",
        checked
    );
}

#[test]
fn tuple_and_function_types_parse() {
    let source = "module m id \"m.core\" generation 1 aliasing tree_borrows do\n  fn f (p: (Int, Bool), cb: fn (Int, Text) -> Bool) -> record { a: Int } effects none do\n    ret { a: 1 }\n  end\nend\n";
    let result = parse_module(source.as_bytes(), "main");
    assert!(result.ok, "diagnostics: {:?}", result.diagnostics);
    let module = result.module.unwrap();
    match &module.items[0] {
        Item::Fn(function) => {
            assert!(matches!(function.params[0].ty, Type::Tuple { .. }));
            assert!(matches!(function.params[1].ty, Type::Fn { .. }));
            assert!(matches!(function.ret, Type::Record { .. }));
        }
        other => panic!("unexpected item {:?}", other),
    }
}

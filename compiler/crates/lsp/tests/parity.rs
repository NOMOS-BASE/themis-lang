// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Parity between `themis_lsp::diagnostic_to_lsp` and `themis_diag_adapt::to_lsp`.
//!
//! The typeck source filename is set to `file:///tmp/themis-lsp-parity.themis`
//! so `span.file` is already a `file://` URI. This lets `path_to_uri` stay
//! idempotent and match `diag-adapt::to_lsp`'s verbatim `location.uri`.

use themis_diag_adapt;
use themis_tir::{parse_json_strict, Value};
use themis_typeck::check_sources_with_profile;

const FILE_URI: &str = "file:///tmp/themis-lsp-parity.themis";

fn module(items: &str) -> String {
    format!(
        "module t id \"themis.test.m\" generation 1 aliasing tree_borrows do\n{}\nend\n",
        items
    )
}

fn check_program(items: &str) -> Vec<themis_typeck::Diagnostic> {
    let src = module(items);
    let result = check_sources_with_profile(&[(FILE_URI.to_string(), src)], None);
    assert!(
        !result.diagnostics.is_empty(),
        "expected diagnostics, got none"
    );
    result.diagnostics
}

fn assert_diag_matches_adapt(diag: &themis_typeck::Diagnostic) {
    let env: Value = parse_json_strict(diag.to_json().as_bytes()).unwrap();
    let adapted = themis_diag_adapt::Diagnostic::from_json(&env)
        .expect("from_json accepts parser diagnostic");
    let expected = themis_diag_adapt::to_lsp(&adapted);
    let actual = themis_lsp::diagnostic_to_lsp(diag);
    assert_eq!(actual, expected, "diag {} parity mismatch", diag.code);
    themis_diag_adapt::unproject_lsp(&actual)
        .expect("LSP diagnostic reconstructs losslessly to diag-adapt Diagnostic");
}

fn assert_code_and_parity(items: &str, expected_code: &str) -> Vec<themis_typeck::Diagnostic> {
    let diagnostics = check_program(items);
    assert!(
        diagnostics.iter().any(|d| d.code == expected_code),
        "expected code {expected_code}, got {:?}",
        diagnostics
            .iter()
            .map(|d| d.code.clone())
            .collect::<Vec<_>>()
    );
    for diag in &diagnostics {
        assert_diag_matches_adapt(diag);
    }
    diagnostics
}

#[test]
fn parity_syntax_atomic_tier_invalid() {
    assert_code_and_parity(
        r#"  fn f (cell: atomic Int) -> Int effects none do
    let old: Int = atomic acquire load cell
    ret old
  end"#,
        "SYN-ATOMIC-TIER-INVALID",
    );
}

#[test]
fn parity_type_mismatch() {
    assert_code_and_parity(
        r#"  fn f () -> Int effects none do
    let x: Int = true
    ret x
  end"#,
        "TYP-MISMATCH",
    );
}

#[test]
fn parity_type_duplicate_decl_related() {
    let diagnostics = assert_code_and_parity(
        r#"  fn same () -> Int effects none do
    ret 1
  end
  fn same () -> Int effects none do
    ret 2
  end"#,
        "TYP-DUPLICATE-DECL",
    );
    let dup = diagnostics
        .iter()
        .find(|d| d.code == "TYP-DUPLICATE-DECL")
        .expect("duplicate decl diagnostic");
    assert!(
        !dup.related.is_empty(),
        "expected at least one related span"
    );
    let actual = themis_lsp::diagnostic_to_lsp(dup);
    let related = actual
        .get("relatedInformation")
        .and_then(Value::as_array)
        .expect("relatedInformation emitted");
    assert_eq!(related.len(), dup.related.len());
    assert_eq!(
        related[0]
            .get("location")
            .and_then(|l| l.get("uri"))
            .and_then(Value::as_str),
        Some(FILE_URI)
    );
}

#[test]
fn parity_unknown_name() {
    assert_code_and_parity(
        r#"  fn f () -> Int effects none do
    ret missing
  end"#,
        "TYP-UNKNOWN-NAME",
    );
}

#[test]
fn parity_use_after_move() {
    assert_code_and_parity(
        r#"  record pt { x: Int, y: Int }
  fn f (p: pt) -> Int effects none do
    let q: pt = move p
    ret p.x
  end"#,
        "OWN-USE-AFTER-MOVE",
    );
}

#[test]
fn parity_mutable_alias() {
    assert_code_and_parity(
        r#"  record pt { x: Int, y: Int }
  fn take_m (b: borrow static mut pt) -> Int effects none do
    ret 1
  end
  fn f (p: pt) -> Int effects none do
    let b1: borrow static mut pt = borrow static mut p
    let b2: borrow static mut pt = borrow static mut p
    let n: Int = take_m(b1)
    ret n
  end"#,
        "BRW-MUTABLE-ALIAS",
    );
}

#[test]
fn parity_effect_outside_set() {
    assert_code_and_parity(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn callee (move c: capability fs) -> capability fs effects filesystem do
    ret c
  end
  fn caller (c: capability fs) -> capability fs effects none do
    ret callee(move c)
  end"#,
        "EFX-OUTSIDE-SET",
    );
}

#[test]
fn parity_capability_absent() {
    assert_code_and_parity(
        r#"  capability net network
  grant net at boundary main
  fn fetch () -> Int effects network do
    ret 1
  end"#,
        "CAP-ABSENT",
    );
}

#[test]
fn parity_error_propagate_operand() {
    assert_code_and_parity(
        r#"  fn f (x: Int) -> Int effects none do
    ret x propagate
  end"#,
        "ERR-PROPAGATE-OPERAND",
    );
}

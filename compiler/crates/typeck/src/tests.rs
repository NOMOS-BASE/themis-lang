// SPDX-License-Identifier: Apache-2.0

use crate::{check_source, document_json, type_text, CheckResult, Prim, Ty};

pub(crate) fn module(items: &str) -> String {
    format!(
        "module t id \"themis.test.m\" generation 1 aliasing tree_borrows do\n{}\nend\n",
        items
    )
}

pub(crate) fn check(src: &str) -> CheckResult {
    check_source("test.themis", src)
}

pub(crate) fn assert_code(items: &str, code: &str) {
    let src = module(items);
    let r = check(&src);
    assert!(!r.ok);
    assert!(
        r.diagnostics.iter().any(|d| d.code == code),
        "expected {} got {:?}",
        code,
        r.diagnostic_codes
    );
    for d in &r.diagnostics {
        assert_eq!(d.category, "type");
        assert_eq!(d.schema_version, "1.1");
        assert_eq!(d.severity, "error");
        assert!(!d.expected.is_empty() && !d.actual.is_empty() && !d.constraints.is_empty());
        assert!(d.rendered.starts_with("line ") && d.rendered.is_ascii());
    }
    assert!(r.diagnostic_codes.contains(&code.to_string()));
    assert!(r.diagnostic_codes.windows(2).all(|w| w[0] < w[1]));
}

#[allow(dead_code)]
pub(crate) fn assert_ok(src: &str) {
    let r = check(src);
    assert!(
        r.ok,
        "expected ok, got {:?}",
        r.diagnostics
            .iter()
            .map(|d| d.rendered.clone())
            .collect::<Vec<_>>()
    );
    assert!(r.diagnostics.is_empty() && r.diagnostic_codes.is_empty());
    assert_eq!(r.modules.len(), 1);
    assert_eq!(r.modules[0].module_id, "themis.test.m");
    assert_eq!(r.modules[0].module_name, "t");
    assert_eq!(r.modules[0].generation_id, "1");
}

#[test]
fn typ_unknown_name_diagnostic() {
    assert_code(
        "  fn f () -> Int effects none do
    ret missing
  end",
        "TYP-UNKNOWN-NAME",
    );
}

#[test]
fn typ_unknown_type_diagnostic() {
    assert_code(
        "  fn f (x: ghost) -> Int effects none do
    ret 1
  end",
        "TYP-UNKNOWN-TYPE",
    );
}

#[test]
fn typ_arity_mismatch_diagnostic() {
    assert_code(
        "  fn g (a: Int) -> Int effects none do
    ret a
  end
  fn f () -> Int effects none do
    ret g(1, 2)
  end",
        "TYP-ARITY-MISMATCH",
    );
}

#[test]
fn typ_mismatch_diagnostic() {
    assert_code(
        "  fn f () -> Int effects none do
    let x: Int = true
    ret x
  end",
        "TYP-MISMATCH",
    );
}

#[test]
fn typ_conflicting_inference_diagnostic() {
    assert_code(
        "  fn pair[t] (a: t, b: t) -> t effects none do
    ret a
  end
  fn f () -> Int effects none do
    ret pair(1, true)
  end",
        "TYP-CONFLICTING-INFERENCE",
    );
}

#[test]
fn typ_unresolved_inference_diagnostic() {
    assert_code(
        "  fn f () -> Int effects none do
    let ys = array()
    ret 1
  end",
        "TYP-UNRESOLVED-INFERENCE",
    );
}

#[test]
fn typ_duplicate_decl_diagnostic() {
    let src = module(
        "  fn same () -> Int effects none do
    ret 1
  end
  fn same () -> Int effects none do
    ret 2
  end",
    );
    let r = check(&src);
    assert!(!r.ok);
    let d = r
        .diagnostics
        .iter()
        .find(|d| d.code == "TYP-DUPLICATE-DECL")
        .expect("duplicate decl diagnostic");
    assert_eq!(d.related.len(), 1);
    assert_eq!(d.span.file, "test.themis");
}

#[test]
fn typ_unknown_field_diagnostic() {
    assert_code(
        "  record r { a: Int }
  fn f (x: r) -> Int effects none do
    ret x.b
  end",
        "TYP-UNKNOWN-FIELD",
    );
}

#[test]
fn typ_missing_field_diagnostic() {
    assert_code(
        "  record r { a: Int, b: Int }
  fn f () -> Int effects none do
    let x: r = { a: 1 }
    ret x.a
  end",
        "TYP-MISSING-FIELD",
    );
}

#[test]
fn typ_return_mismatch_diagnostic() {
    assert_code(
        "  fn f () -> Int effects none do
    ret true
  end",
        "TYP-RETURN-MISMATCH",
    );
}

#[test]
fn typ_not_callable_diagnostic() {
    assert_code(
        "  fn f () -> Int effects none do
    let x: Int = 1
    ret x(1)
  end",
        "TYP-NOT-CALLABLE",
    );
}

#[test]
fn typ_operator_mismatch_diagnostic() {
    assert_code(
        "  fn f () -> Int effects none do
    ret true add 1
  end",
        "TYP-OPERATOR-MISMATCH",
    );
}

#[test]
fn typ_pattern_mismatch_diagnostic() {
    assert_code(
        "  fn f (n: Int) -> Int effects none do
    ret match n { true -> 1, _ -> 0 }
  end",
        "TYP-PATTERN-MISMATCH",
    );
}

#[test]
fn typ_non_exhaustive_match_diagnostic() {
    assert_code(
        "  enum e { a, b }
  fn f (x: e) -> Int effects none do
    ret match x { a -> 1 }
  end",
        "TYP-NON-EXHAUSTIVE-MATCH",
    );
}

#[test]
fn typ_immutable_assign_diagnostic() {
    assert_code(
        "  fn f () -> Int effects none do
    let x = 1
    x = 2
    ret x
  end",
        "TYP-IMMUTABLE-ASSIGN",
    );
}

#[test]
fn typ_trait_bound_not_satisfied_diagnostic() {
    assert_code(
        "  fn f [t: ghost] (x: t) -> t effects none do
    ret x
  end",
        "TYP-TRAIT-BOUND-NOT-SATISFIED",
    );
}

#[test]
fn typ_export_invalid_diagnostic() {
    assert_code(
        "  export version 0 fn f () -> Int effects none do
    ret 1
  end",
        "TYP-EXPORT-INVALID",
    );
}

#[test]
fn typ_array_size_diagnostic() {
    assert_code(
        "  fn f (xs: array Int 0) -> Int effects none do
    ret 1
  end",
        "TYP-ARRAY-SIZE",
    );
}

#[test]
fn typ_impl_signature_mismatch_diagnostic() {
    assert_code(
        "  trait m [t] do
    fn go (x: t) -> Int effects none
  end
  impl [t] m for t do
    fn go (x: t) -> Text effects none do
      ret \"x\"
    end
  end",
        "TYP-IMPL-SIGNATURE-MISMATCH",
    );
}

#[test]
fn typ_not_constant_diagnostic() {
    assert_code(
        "  fn mk () -> Int effects none do
    ret 1
  end
  const c: Int = mk() budget 10",
        "TYP-NOT-CONSTANT",
    );
}

#[test]
fn determinism_json_byte_identical() {
    let bad = module(
        "  fn a () -> Int effects none do
    ret true
  end
  fn b () -> Int effects none do
    let x: r = { a: 1 }
    ret 1
  end",
    );
    let a = check(&bad);
    let b = check(&bad);
    assert_eq!(document_json(&a), document_json(&b));

    let ok_src = module(
        "  fn f () -> Int effects none do
    ret 1
  end",
    );
    let a = check(&ok_src);
    let b = check(&ok_src);
    let json = document_json(&a);
    assert_eq!(json, document_json(&b));
    assert!(json.starts_with("{\"compile_time_budgets\":{"));
    assert!(json.contains(
        "\"modules\":[{\"generation_id\":\"1\",\"module_id\":\"themis.test.m\",\"module_name\":\"t\"}]"
    ));
    assert!(json.ends_with("\"ok\":true,\"schema_version\":\"1.1\",\"specializations\":[]}"));
}

#[test]
fn document_json_has_alphabetical_keys() {
    let src = module(
        "  fn f () -> Int effects none do
    ret 1
  end",
    );
    let json = document_json(&check(&src));
    let idx_budgets = json.find("\"compile_time_budgets\"").unwrap();
    let idx0 = json.find("\"diagnostic_codes\"").unwrap();
    let idx1 = json.find("\"diagnostics\"").unwrap();
    let idx2 = json.find("\"modules\"").unwrap();
    let idx_caps = json.find("\"monomorphization_caps\"").unwrap();
    let idx3 = json.find("\"ok\"").unwrap();
    let idx4 = json.find("\"schema_version\"").unwrap();
    let idx_specs = json.find("\"specializations\"").unwrap();
    assert!(
        idx_budgets < idx0
            && idx0 < idx1
            && idx1 < idx2
            && idx2 < idx_caps
            && idx_caps < idx3
            && idx3 < idx4
            && idx4 < idx_specs
    );
}

#[test]
fn parse_failure_passthrough() {
    let r = check_source("bad.themis", "module broken\n");
    assert!(!r.ok);
    assert!(!r.diagnostics.is_empty());
    assert!(r
        .diagnostics
        .iter()
        .all(|d| d.code.starts_with("SYN-") && !d.code.starts_with("TYP-")));
    assert!(r.modules.is_empty());
}

#[test]
fn registry_lists_exactly_20_type_codes() {
    let mut codes: Vec<&str> = crate::diag::ALL_CODES.to_vec();
    codes.sort();
    let mut expected = vec![
        "TYP-ARITY-MISMATCH",
        "TYP-ARRAY-SIZE",
        "TYP-CONFLICTING-INFERENCE",
        "TYP-DUPLICATE-DECL",
        "TYP-EXPORT-INVALID",
        "TYP-IMMUTABLE-ASSIGN",
        "TYP-IMPL-SIGNATURE-MISMATCH",
        "TYP-MISMATCH",
        "TYP-MISSING-FIELD",
        "TYP-NON-EXHAUSTIVE-MATCH",
        "TYP-NOT-CALLABLE",
        "TYP-NOT-CONSTANT",
        "TYP-OPERATOR-MISMATCH",
        "TYP-PATTERN-MISMATCH",
        "TYP-RETURN-MISMATCH",
        "TYP-TRAIT-BOUND-NOT-SATISFIED",
        "TYP-UNKNOWN-FIELD",
        "TYP-UNKNOWN-NAME",
        "TYP-UNKNOWN-TYPE",
        "TYP-UNRESOLVED-INFERENCE",
    ];
    expected.sort();
    assert_eq!(codes.len(), 20);
    assert_eq!(codes, expected);
}

#[test]
fn type_text_canonical_forms() {
    let int = Ty::Prim(Prim::Int);
    let bool_ty = Ty::Prim(Prim::Bool);
    assert_eq!(type_text(&int), "Int");
    assert_eq!(
        type_text(&Ty::Enum {
            name: "e".into(),
            args: vec![int.clone(), bool_ty.clone()]
        }),
        "e<Int,Bool>"
    );
    assert_eq!(
        type_text(&Ty::Enum {
            name: "e".into(),
            args: vec![]
        }),
        "e"
    );
    assert_eq!(
        type_text(&Ty::Tuple(vec![int.clone(), bool_ty.clone()])),
        "(Int,Bool)"
    );
    assert_eq!(
        type_text(&Ty::Record(vec![
            ("a".into(), int.clone()),
            ("b".into(), bool_ty.clone())
        ])),
        "record { a: Int, b: Bool }"
    );
    assert_eq!(
        type_text(&Ty::Array(Box::new(int.clone()), 4)),
        "array Int 4"
    );
    assert_eq!(type_text(&Ty::Slice(Box::new(int.clone()))), "slice Int");
    assert_eq!(type_text(&Ty::Linear(Box::new(int.clone()))), "linear Int");
    assert_eq!(type_text(&Ty::Atomic(Box::new(int.clone()))), "atomic Int");
    assert_eq!(
        type_text(&Ty::Borrow {
            region: "r".into(),
            mutable: false,
            target: Box::new(int.clone())
        }),
        "borrow r Int"
    );
    assert_eq!(
        type_text(&Ty::Borrow {
            region: "r".into(),
            mutable: true,
            target: Box::new(int.clone())
        }),
        "borrow r mut Int"
    );
    assert_eq!(
        type_text(&Ty::Fn {
            params: vec![int.clone(), bool_ty],
            ret: Box::new(int.clone())
        }),
        "fn (Int,Bool) -> Int"
    );
    assert_eq!(
        type_text(&Ty::Fn {
            params: vec![],
            ret: Box::new(Ty::Prim(Prim::Unit))
        }),
        "fn () -> Unit"
    );
}

#[test]
fn diagnostics_sorted_by_span_and_code() {
    let src = module(
        "  fn a () -> Int effects none do
    ret true
  end
  fn b () -> Int effects none do
    ret false
  end",
    );
    let r = check(&src);
    assert!(!r.ok);
    assert!(r.diagnostics.windows(2).all(|w| {
        (w[0].span.start_byte, w[0].span.end_byte, &w[0].code)
            <= (w[1].span.start_byte, w[1].span.end_byte, &w[1].code)
    }));
    for i in 0..r.diagnostics.len() {
        for j in (i + 1)..r.diagnostics.len() {
            assert_ne!(r.diagnostics[i], r.diagnostics[j]);
        }
    }
}

#[test]
fn record_param_accepts_record_literal() {
    let src = module(
        "  record box[t] { item: t }
  fn get[t] (b: box<t>) -> t effects none do
    ret b.item
  end
  fn main () -> Int effects none do
    ret get({ item: 1 })
  end",
    );
    assert_ok(&src);
}

#[test]
fn record_param_rejects_wrong_field_type() {
    assert_code(
        "  record box[t] { item: t }
  fn get[t] (b: box<t>) -> t effects none do
    ret b.item
  end
  fn main () -> Int effects none do
    let x: Int = get({ item: true })
    ret x
  end",
        "TYP-MISMATCH",
    );
}

#[test]
fn record_param_nested_record_literal() {
    let src = module(
        "  record box[t] { item: t }
  fn get[t] (b: box<t>) -> t effects none do
    ret b.item
  end
  fn main () -> box<Int> effects none do
    ret get({ item: { item: 2 } })
  end",
    );
    assert_ok(&src);
}

#[test]
fn record_param_conflicting_inference_preserved() {
    assert_code(
        "  fn pick[t] (a: t, b: t) -> t effects none do
    ret a
  end
  fn main () -> Int effects none do
    ret pick(1, true)
  end",
        "TYP-CONFLICTING-INFERENCE",
    );
}

#[test]
fn record_param_bound_structured_conflict() {
    assert_code(
        "  record box[t] { item: t }
  fn pick[t] (a: t, b: box<t>) -> t effects none do
    ret a
  end
  fn main () -> Int effects none do
    let bb: box<Bool> = { item: true }
    ret pick(1, bb)
  end",
        "TYP-CONFLICTING-INFERENCE",
    );
}

#[test]
fn record_pattern_structural_same_shape_accepted() {
    let src = module(
        "  record a { x: Int }
  record b { x: Int }
  fn f (p: a) -> Int effects none do
    ret match p { b { x: q } -> q, _ -> 0 }
  end",
    );
    assert_ok(&src);
}

#[test]
fn record_pattern_foreign_field_pattern_mismatch() {
    assert_code(
        "  record a { x: Int }
  record c { y: Int }
  fn f (p: a) -> Int effects none do
    ret match p { c { y: q } -> q, _ -> 0 }
  end",
        "TYP-PATTERN-MISMATCH",
    );
}

#[test]
fn record_pattern_field_absent_on_scrutinee_mismatch() {
    assert_code(
        "  record a { x: Int }
  record d { x: Int, extra: Int }
  fn f (p: a) -> Int effects none do
    ret match p { d { extra: q } -> q, _ -> 0 }
  end",
        "TYP-PATTERN-MISMATCH",
    );
}

#[test]
fn record_pattern_undeclared_record_name_mismatch() {
    assert_code(
        "  record a { x: Int }
  fn f (p: a) -> Int effects none do
    ret match p { e { x: q } -> q, _ -> 0 }
  end",
        "TYP-PATTERN-MISMATCH",
    );
}

#[test]
fn record_pattern_irrefutable_ident_exhaustive() {
    let src = module(
        "  record rec { x: Int }
  fn f (p: rec) -> Int effects none do
    ret match p { rec { x: q } -> q }
  end",
    );
    assert_ok(&src);
}

#[test]
fn record_pattern_refutable_literal_non_exhaustive() {
    assert_code(
        "  record rec { x: Int }
  fn f (p: rec) -> Int effects none do
    ret match p { rec { x: 1 } -> 1 }
  end",
        "TYP-NON-EXHAUSTIVE-MATCH",
    );
}

#[test]
fn record_pattern_enum_field_variant_non_exhaustive() {
    assert_code(
        "  enum e { a, b }
  record rec { y: e }
  fn f (p: rec) -> Int effects none do
    ret match p { rec { y: a } -> 1 }
  end",
        "TYP-NON-EXHAUSTIVE-MATCH",
    );
}

#[test]
fn trait_two_generic_params_arity_mismatch() {
    let src = module(
        "  trait conv [t, u] do
    fn go (x: t) -> u effects none
  end",
    );
    let r = check(&src);
    assert!(!r.ok);
    assert!(
        r.diagnostic_codes
            .contains(&"TYP-ARITY-MISMATCH".to_string()),
        "got {:?}",
        r.diagnostic_codes
    );
    let d = r
        .diagnostics
        .iter()
        .find(|d| d.code == "TYP-ARITY-MISMATCH")
        .expect("arity diagnostic");
    assert!(
        d.expected
            .iter()
            .any(|e| e.contains("[] or [one generic parameter]")),
        "expected was {:?}",
        d.expected
    );
    assert!(d.constraints.iter().any(|c| {
        c == "V1 trait accepts at most one generic parameter (impl has a single for_type)"
    }));
}

#[test]
fn trait_two_generic_params_impl_only_arity() {
    let src = module(
        "  trait conv [t, u] do
    fn go (x: t) -> u effects none
  end
  impl conv for Int do
    fn go (x: Int) -> Text effects none do
      ret \"s\"
    end
  end",
    );
    let r = check(&src);
    assert!(!r.ok);
    assert!(
        r.diagnostic_codes
            .contains(&"TYP-ARITY-MISMATCH".to_string()),
        "got {:?}",
        r.diagnostic_codes
    );
    assert!(
        !r.diagnostic_codes
            .contains(&"TYP-IMPL-SIGNATURE-MISMATCH".to_string()),
        "got {:?}",
        r.diagnostic_codes
    );
}

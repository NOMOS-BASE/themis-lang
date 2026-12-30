// SPDX-License-Identifier: Apache-2.0

//! Stage B WP-09 (B8) tests: Result/Option carriers and constructors, O-07
//! propagation with fixed match desugaring, O-08 declared conversion
//! relations, O-09 closed panic classification and live-linear/capability
//! rejection, and D-16 failure-path records in the typed model.

use themis_parser::parse_module;

use crate::tests::{assert_ok, check, module};
use crate::{check_module_typed, type_text, Ty, TypedExprExt, TypedModule};

fn assert_error_code(items: &str, code: &str) {
    let src = module(items);
    let r = check(&src);
    assert!(!r.ok, "expected rejection with {}", code);
    let found = r.diagnostics.iter().find(|d| d.code == code);
    assert!(
        found.is_some(),
        "expected {} got {:?}",
        code,
        r.diagnostic_codes
    );
    let d = found.expect("diagnostic");
    assert_eq!(d.category, "error");
    assert_eq!(d.schema_version, "1.2");
    assert_eq!(d.severity, "error");
    assert!(!d.expected.is_empty() && !d.actual.is_empty() && !d.constraints.is_empty());
    assert!(d.rendered.starts_with("line ") && d.rendered.is_ascii());
    assert!(r.diagnostic_codes.contains(&code.to_string()));
    assert!(r.diagnostic_codes.windows(2).all(|w| w[0] < w[1]));
}

fn parsed(items: &str) -> themis_parser::Module {
    let src = module(items);
    let p = parse_module(src.as_bytes(), "test.themis");
    assert!(p.ok, "parse diagnostics: {:?}", p.diagnostics);
    p.module.expect("module")
}

fn typed_ok(items: &str) -> TypedModule {
    let ast = parsed(items);
    let checked = check_module_typed(&ast);
    assert!(
        checked.result.ok,
        "expected ok, diagnostics: {:?}",
        checked
            .result
            .diagnostics
            .iter()
            .map(|d| d.rendered.clone())
            .collect::<Vec<_>>()
    );
    checked.typed.expect("typed module")
}

fn convert_interface_text_to_int() -> &'static str {
    r#"  trait Convert [t] do
    fn convert_err () -> t effects none
  end
  impl Convert for Text do
    fn convert_err () -> Int effects none do
      ret 1
    end
  end"#
}

fn convert_interface_text_to_text() -> &'static str {
    r#"  trait Convert [t] do
    fn convert_err () -> t effects none
  end
  impl Convert for Text do
    fn convert_err () -> Text effects none do
      ret "e"
    end
  end"#
}

// ---------------------------------------------------------------------------
// Positive cases
// ---------------------------------------------------------------------------

#[test]
fn positive_result_match_exhaustive() {
    assert_ok(&module(
        r#"  fn f (r: Result <Int, Text>) -> Int effects none do
    ret match r { ok(x) -> x, err(e) -> 0 }
  end"#,
    ));
}

#[test]
fn positive_result_match_typed_patterns() {
    let t = typed_ok(
        r#"  fn f (r: Result <Int, Text>) -> Int effects none do
    ret match r { ok(x) -> x, err(e) -> 0 }
  end"#,
    );
    let func = &t.functions[0];
    assert_eq!(type_text(&func.ret), "Int");
    let body_stmt = &func.body.stmts[0];
    let crate::TypedStmtKind::Ret { value } = &body_stmt.kind else {
        panic!("expected ret");
    };
    let crate::TypedExprKind::Match { arms, .. } = &value.kind else {
        panic!("expected match");
    };
    assert_eq!(arms.len(), 2);
    assert_eq!(type_text(&arms[0].pattern.ty), "Result<Int,Text>");
    assert_eq!(type_text(&arms[1].pattern.ty), "Result<Int,Text>");
    // The failure arm (err) carries a D-16 failure-path record; the success
    // arm does not.
    assert!(arms[0].failure_path.is_none());
    let failure = arms[1].failure_path.as_ref().expect("err failure path");
    assert_eq!(failure.category, "result_failure_return");
    assert_eq!(failure.exit_kind, "return_error");
    assert_eq!(failure.branch, "err");
    assert!(failure.path_id.starts_with("p.arm."));
    assert_eq!(t.error_path_coverage.marker, "present");
    assert!(t.error_path_coverage.path_ids.contains(&failure.path_id));
}

#[test]
fn positive_option_match_exhaustive() {
    assert_ok(&module(
        r#"  fn f (o: Option <Int>) -> Int effects none do
    ret match o { some(x) -> x, none -> 0 }
  end"#,
    ));
}

#[test]
fn positive_option_match_none_failure_path_typed() {
    let t = typed_ok(
        r#"  fn f (o: Option <Int>) -> Int effects none do
    ret match o { some(x) -> x, none -> 0 }
  end"#,
    );
    let func = &t.functions[0];
    let crate::TypedStmtKind::Ret { value } = &func.body.stmts[0].kind else {
        panic!("expected ret");
    };
    let crate::TypedExprKind::Match { arms, .. } = &value.kind else {
        panic!("expected match");
    };
    let failure = arms[1].failure_path.as_ref().expect("none failure path");
    assert_eq!(failure.branch, "none");
    assert_eq!(failure.category, "result_failure_return");
    assert!(failure.conversion_relation_id.is_none());
}

#[test]
fn positive_propagate_result_same_type() {
    let items = format!(
        "{}\n  fn f (r: Result <Int, Text>) -> Result <Int, Text> effects none do\n    ret ok(r propagate)\n  end",
        convert_interface_text_to_text()
    );
    assert_ok(&module(&items));
    let t = typed_ok(&items);
    assert_eq!(t.conversion_relations.len(), 1);
    let relation = &t.conversion_relations[0];
    assert_eq!(relation.id, "rel_Text_Text");
    assert_eq!(type_text(&relation.from), "Text");
    assert_eq!(type_text(&relation.to), "Text");
    assert_eq!(t.propagations.len(), 1);
    let prop = &t.propagations[0];
    assert_eq!(type_text(&prop.operand_ty), "Result<Int,Text>");
    assert_eq!(type_text(&prop.success_ty), "Int");
    assert_eq!(
        prop.conversion_relation_id.as_deref(),
        Some("rel_Text_Text")
    );
    assert_eq!(prop.conversion_node_count, 1);
    assert_eq!(prop.desugar_success_pattern, "ok");
    assert_eq!(prop.desugar_failure_pattern, "err");
    assert!(prop.path_id.starts_with("p.prop."));
    // The typed expression preserves the extension and desugaring fields.
    let func = t.functions.iter().find(|f| f.name == "f").expect("fn f");
    let crate::TypedStmtKind::Ret { value } = &func.body.stmts[0].kind else {
        panic!("expected ret");
    };
    let crate::TypedExprKind::Call { args, .. } = &value.kind else {
        panic!("expected ok(...)");
    };
    let ext = args[0].ext.as_ref().expect("propagate ext");
    match ext {
        TypedExprExt::Propagate {
            conversion_relation_id,
            conversion_node_count,
            failure_path_id,
            ..
        } => {
            assert_eq!(conversion_relation_id.as_deref(), Some("rel_Text_Text"));
            assert_eq!(*conversion_node_count, 1);
            assert!(failure_path_id.starts_with("p.prop."));
        }
        other => panic!("unexpected ext {:?}", other),
    }
    assert!(t
        .failure_paths
        .iter()
        .any(|p| p.conversion_relation_id.as_deref() == Some("rel_Text_Text")));
}

#[test]
fn positive_propagate_option() {
    let items = r#"  fn f (o: Option <Int>) -> Option <Int> effects none do
    let v: Int = o propagate
    ret some(v)
  end"#;
    assert_ok(&module(items));
    let t = typed_ok(items);
    assert_eq!(t.propagations.len(), 1);
    let prop = &t.propagations[0];
    assert_eq!(type_text(&prop.operand_ty), "Option<Int>");
    assert_eq!(type_text(&prop.success_ty), "Int");
    assert!(prop.conversion_relation_id.is_none());
    assert_eq!(prop.desugar_success_pattern, "some");
    assert_eq!(prop.desugar_failure_pattern, "none");
    assert!(t
        .failure_paths
        .iter()
        .any(|p| p.branch == "none" && p.category == "result_failure_return"));
}

#[test]
fn positive_convert_declared_relation() {
    let items = format!(
        "{}\n  fn to_int (msg: Text) -> Result <Int, Int> effects none do\n    ret err(convert_to Int (msg))\n  end",
        convert_interface_text_to_int()
    );
    assert_ok(&module(&items));
    let t = typed_ok(&items);
    assert_eq!(t.conversions.len(), 1);
    let conversion = &t.conversions[0];
    assert_eq!(type_text(&conversion.operand_ty), "Text");
    assert_eq!(type_text(&conversion.target_ty), "Int");
    assert_eq!(conversion.conversion_relation_id, "rel_Text_Int");
    assert_eq!(conversion.conversion_node_count, 1);
    let func = t
        .functions
        .iter()
        .find(|f| f.name == "to_int")
        .expect("fn to_int");
    let crate::TypedStmtKind::Ret { value } = &func.body.stmts[0].kind else {
        panic!("expected ret");
    };
    let crate::TypedExprKind::Call { args, .. } = &value.kind else {
        panic!("expected err(...)");
    };
    match args[0].ext.as_ref().expect("convert ext") {
        TypedExprExt::ConvertTo {
            target,
            conversion_relation_id,
            conversion_node_count,
            ..
        } => {
            assert_eq!(type_text(target), "Int");
            assert_eq!(conversion_relation_id, "rel_Text_Int");
            assert_eq!(*conversion_node_count, 1);
        }
        other => panic!("unexpected ext {:?}", other),
    }
}

#[test]
fn positive_constructors_ok_err_some_none_typed() {
    let items = r#"  fn f (x: Int) -> Int effects none do
    let a: Result <Int, Text> = ok(x)
    let b: Result <Int, Text> = err("bad")
    let c: Option <Int> = some(x)
    let d: Option <Int> = none
    ret match c { some(v) -> v, none -> 0 }
  end"#;
    assert_ok(&module(items));
    let t = typed_ok(items);
    let names: Vec<String> = t
        .carrier_constructors
        .iter()
        .map(|c| c.constructor.clone())
        .collect();
    assert_eq!(names, vec!["ok", "err", "some", "none"]);
    assert_eq!(
        type_text(&t.carrier_constructors[0].carrier_ty),
        "Result<Int,Text>"
    );
    assert_eq!(
        type_text(&t.carrier_constructors[1].carrier_ty),
        "Result<Int,Text>"
    );
    assert_eq!(
        type_text(&t.carrier_constructors[2].carrier_ty),
        "Option<Int>"
    );
    assert_eq!(
        type_text(&t.carrier_constructors[3].carrier_ty),
        "Option<Int>"
    );
}

#[test]
fn positive_panic_three_classes_no_live_linear() {
    for class in [
        "invariant_violation",
        "resource_exhaustion",
        "explicit_abort",
    ] {
        let items = format!(
            "  fn f (x: Int) -> Int effects none do\n    panic {} x\n  end",
            class
        );
        assert_ok(&module(&items));
        let t = typed_ok(&items);
        assert_eq!(t.panic_sites.len(), 1);
        let site = &t.panic_sites[0];
        assert_eq!(site.class, class);
        assert_eq!(site.termination, "abort");
        assert!(site.live_linear.is_empty());
        assert!(site.live_capability.is_empty());
        assert!(site.runtime_check_id.starts_with("rc_"));
        assert!(site.path_id.starts_with("p.panic."));
        assert_eq!(site.function, "f");
        assert!(t.failure_paths.iter().any(|path| {
            path.category == "abnormal_termination"
                && path.exit_kind == "panic_abort"
                && path.path_id == site.path_id
        }));
        assert_eq!(t.error_path_coverage.abnormal_termination_paths, 1);
    }
}

#[test]
fn positive_panic_unwind_declared_boundary() {
    let src = "module t id \"themis.test.m\" generation 1 aliasing tree_borrows termination unwind do\n  fn f (x: Int) -> Int effects none do\n    panic invariant_violation x\n  end\nend\n";
    let r = check(src);
    assert!(r.ok, "expected ok, got {:?}", r.diagnostic_codes);
    let ast = parse_module(src.as_bytes(), "test.themis")
        .module
        .expect("module");
    let checked = check_module_typed(&ast);
    let t = checked.typed.expect("typed");
    assert_eq!(t.panic_sites.len(), 1);
    assert_eq!(t.panic_sites[0].termination, "unwind");
    assert!(t.failure_paths.iter().any(|path| {
        path.category == "abnormal_termination" && path.exit_kind == "panic_unwind"
    }));
}

#[test]
fn positive_error_path_coverage_lists_uncovered_paths() {
    let items = format!(
        "{}\n  fn f (r: Result <Int, Text>) -> Result <Int, Text> effects none do\n    ret ok(r propagate)\n  end",
        convert_interface_text_to_text()
    );
    let t = typed_ok(&items);
    let coverage = &t.error_path_coverage;
    assert_eq!(coverage.marker, "present");
    assert!(!coverage.path_ids.is_empty());
    assert!(coverage.covered_path_ids.is_empty());
    assert_eq!(coverage.uncovered_path_ids, coverage.path_ids);
    assert!(coverage.propagation_failure_edges == 1);
}

// ---------------------------------------------------------------------------
// Negative cases
// ---------------------------------------------------------------------------

#[test]
fn negative_propagate_on_int_operand() {
    assert_error_code(
        r#"  fn f (x: Int) -> Int effects none do
    ret x propagate
  end"#,
        "ERR-PROPAGATE-OPERAND",
    );
}

#[test]
fn negative_propagate_custom_type_operand() {
    assert_error_code(
        r#"  record Box { n: Int }
  fn f (x: Box) -> Int effects none do
    ret x propagate
  end"#,
        "ERR-PROPAGATE-OPERAND",
    );
}

#[test]
fn negative_propagate_result_in_int_function() {
    assert_error_code(
        r#"  fn f (r: Result <Int, Text>) -> Int effects none do
    ret r propagate
  end"#,
        "ERR-PROPAGATE-RETURN-MISMATCH",
    );
}

#[test]
fn negative_propagate_result_in_option_function() {
    let items = format!(
        "{}\n  fn f (r: Result <Int, Text>) -> Option <Int> effects none do\n    ret some(r propagate)\n  end",
        convert_interface_text_to_text()
    );
    assert_error_code(&items, "ERR-PROPAGATE-RETURN-MISMATCH");
}

#[test]
fn negative_propagate_option_in_result_function() {
    assert_error_code(
        r#"  fn f (o: Option <Int>) -> Result <Int, Text> effects none do
    ret ok(o propagate)
  end"#,
        "ERR-PROPAGATE-RETURN-MISMATCH",
    );
}

#[test]
fn negative_propagate_option_element_mismatch() {
    assert_error_code(
        r#"  fn f (o: Option <Int>) -> Option <Text> effects none do
    let v: Int = o propagate
    ret some(1)
  end"#,
        "ERR-PROPAGATE-RETURN-MISMATCH",
    );
}

#[test]
fn negative_conversion_missing_relation() {
    let items = r#"  trait Convert [t] do
    fn convert_err () -> t effects none
  end
  fn to_int (msg: Text) -> Result <Int, Int> effects none do
    ret err(convert_to Int (msg))
  end"#;
    let src = module(items);
    let r = check(&src);
    assert_error_code(items, "ERR-CONVERSION-MISSING");
    let d = r
        .diagnostics
        .iter()
        .find(|d| d.code == "ERR-CONVERSION-MISSING")
        .expect("missing diag");
    assert!(d.actual.contains("Text") && d.actual.contains("Int"));
    assert!(d.actual.contains("conversion site"));
}

#[test]
fn negative_conversion_overlapping_relations() {
    let items = r#"  trait Convert [t] do
    fn convert_err () -> t effects none
  end
  impl Convert for Text do
    fn convert_err () -> Int effects none do
      ret 1
    end
  end
  impl Convert for Text do
    fn convert_err () -> Int effects none do
      ret 2
    end
  end
  fn to_int (msg: Text) -> Result <Int, Int> effects none do
    ret err(convert_to Int (msg))
  end"#;
    assert_error_code(items, "ERR-CONVERSION-AMBIGUOUS");
}

#[test]
fn negative_conversion_transitive_chain() {
    let items = r#"  trait Convert [t] do
    fn convert_err () -> t effects none
  end
  impl Convert for Text do
    fn convert_err () -> Int effects none do
      ret 1
    end
  end
  impl Convert for Int do
    fn convert_err () -> Bool effects none do
      ret true
    end
  end
  fn to_bool (msg: Text) -> Result <Int, Bool> effects none do
    ret err(convert_to Bool (msg))
  end"#;
    assert_error_code(items, "ERR-CONVERSION-CHAIN");
}

#[test]
fn negative_conversion_blanket_impl() {
    let items = r#"  trait Convert [t] do
    fn convert_err () -> t effects none
  end
  impl [x] Convert for x do
    fn convert_err () -> x effects none do
      ret x
    end
  end"#;
    assert_error_code(items, "ERR-CONVERSION-BLANKET");
}

#[test]
fn conversion_blanket_message_has_no_debug_or_path() {
    let items = r#"  trait Convert [t] do
    fn convert_err () -> t effects none
  end
  impl [t] Convert for t do
    fn convert_err () -> t effects none do
      ret t
    end
  end"#;
    let src = module(items);
    let r = check(&src);
    let d = r
        .diagnostics
        .iter()
        .find(|d| d.code == "ERR-CONVERSION-BLANKET")
        .expect("ERR-CONVERSION-BLANKET diagnostic");
    assert_eq!(d.actual, "generic impl Convert for t");
    for text in [&d.actual, &d.rendered] {
        assert!(text.is_ascii(), "non-ascii diagnostic: {}", text);
        assert!(!text.contains("Span {"), "Debug span leaked: {}", text);
        assert!(!text.contains("file:"), "file path leaked: {}", text);
        assert!(!text.contains("\"/Users"), "absolute path leaked: {}", text);
    }
}

#[test]
fn negative_conversion_not_failure_path_carrier() {
    let items = format!(
        "{}\n  fn bad (o: Option <Text>) -> Int effects none do\n    ret convert_to Int (o)\n  end",
        convert_interface_text_to_int()
    );
    assert_error_code(&items, "ERR-CONVERSION-NOT-FAILURE-PATH");
}

#[test]
fn negative_panic_with_live_linear() {
    assert_error_code(
        r#"  fn f (x: linear Int) -> Int effects none do
    panic invariant_violation 1
  end"#,
        "ERR-PANIC-LIVE-LINEAR",
    );
}

#[test]
fn negative_panic_with_live_linear_through_branch() {
    assert_error_code(
        r#"  fn f (c: Bool, x: linear Int) -> Int effects none do
    ret match c { true -> panic invariant_violation 1, false -> 0 }
  end"#,
        "ERR-PANIC-LIVE-LINEAR",
    );
}

#[test]
fn negative_panic_with_live_capability() {
    assert_error_code(
        r#"  capability fs filesystem
  grant fs at boundary main
  fn f (c: capability fs) -> Int effects none do
    panic explicit_abort 1
  end"#,
        "ERR-PANIC-LIVE-CAPABILITY",
    );
}

#[test]
fn negative_panic_invalid_class_parser() {
    let src = module(
        r#"  fn f (x: Int) -> Int effects none do
    panic fourth_class x
  end"#,
    );
    let p = parse_module(src.as_bytes(), "test.themis");
    assert!(!p.ok, "expected parse rejection");
    assert!(
        p.diagnostics
            .iter()
            .any(|d| d.code == "SYN-INVALID-PANIC-CLASS"),
        "got {:?}",
        p.diagnostics
            .iter()
            .map(|d| d.code.clone())
            .collect::<Vec<_>>()
    );
}

#[test]
fn negative_panic_missing_class_parser() {
    let src = module("  fn f (x: Int) -> Int effects none do\n    panic x\n  end");
    let p = parse_module(src.as_bytes(), "test.themis");
    assert!(!p.ok, "expected parse rejection");
    assert!(p
        .diagnostics
        .iter()
        .any(|d| d.code == "SYN-INVALID-PANIC-CLASS"));
}

#[test]
fn negative_result_match_non_exhaustive() {
    let src = module(
        r#"  fn f (r: Result <Int, Text>) -> Int effects none do
    ret match r { ok(x) -> x }
  end"#,
    );
    let r = check(&src);
    assert!(!r.ok);
    assert!(
        r.diagnostic_codes
            .contains(&"TYP-NON-EXHAUSTIVE-MATCH".to_string()),
        "got {:?}",
        r.diagnostic_codes
    );
    let d = r
        .diagnostics
        .iter()
        .find(|d| d.code == "TYP-NON-EXHAUSTIVE-MATCH")
        .expect("non-exhaustive");
    assert!(d.actual.contains("err"), "actual was {:?}", d.actual);
}

#[test]
fn negative_option_match_non_exhaustive() {
    let src = module(
        r#"  fn f (o: Option <Int>) -> Int effects none do
    ret match o { some(x) -> x }
  end"#,
    );
    let r = check(&src);
    assert!(!r.ok);
    assert!(
        r.diagnostic_codes
            .contains(&"TYP-NON-EXHAUSTIVE-MATCH".to_string()),
        "got {:?}",
        r.diagnostic_codes
    );
    let d = r
        .diagnostics
        .iter()
        .find(|d| d.code == "TYP-NON-EXHAUSTIVE-MATCH")
        .expect("non-exhaustive");
    assert!(d.actual.contains("none"), "actual was {:?}", d.actual);
}

#[test]
fn negative_plain_return_mismatch() {
    let src = module(
        r#"  fn f () -> Int effects none do
    ret true
  end"#,
    );
    let r = check(&src);
    assert!(!r.ok);
    assert!(r
        .diagnostic_codes
        .contains(&"TYP-RETURN-MISMATCH".to_string()));
}

#[test]
fn negative_result_arity_mismatch() {
    let src = module(
        r#"  fn f (r: Result <Int>) -> Int effects none do
    ret 0
  end"#,
    );
    let r = check(&src);
    assert!(!r.ok);
    assert!(r
        .diagnostic_codes
        .contains(&"TYP-ARITY-MISMATCH".to_string()));
}

#[test]
fn negative_option_pattern_wrong_variant() {
    let src = module(
        r#"  fn f (o: Option <Int>) -> Int effects none do
    ret match o { some(x) -> x, err(e) -> 0 }
  end"#,
    );
    let r = check(&src);
    assert!(!r.ok);
    assert!(r
        .diagnostic_codes
        .contains(&"TYP-PATTERN-MISMATCH".to_string()));
}

#[test]
fn negative_panic_through_result_constructor_type_mismatch() {
    // Panic yields Unit and cannot flow through the Result/Option carrier.
    let src = module(
        r#"  fn f () -> Result <Unit, Int> effects none do
    ret ok(panic invariant_violation 1)
  end"#,
    );
    let r = check(&src);
    assert!(!r.ok, "panic must not be carried on the Result channel");
    assert!(
        r.diagnostic_codes
            .iter()
            .any(|code| code == "TYP-MISMATCH" || code == "ERR-PANIC-LIVE-LINEAR"),
        "got {:?}",
        r.diagnostic_codes
    );
}

#[test]
fn negative_panic_boundary_mix_across_modules() {
    let main_src = "module a id \"themis.test.a\" generation 1 aliasing tree_borrows termination unwind do\n  fn f (x: Int) -> Int effects none do\n    panic invariant_violation x\n  end\nend\n";
    let other_src = "module b id \"themis.test.b\" generation 1 aliasing tree_borrows do\n  fn g (x: Int) -> Int effects none do\n    ret x\n  end\nend\n";
    let r = crate::check_sources(&[
        ("a.themis".to_string(), main_src.to_string()),
        ("b.themis".to_string(), other_src.to_string()),
    ]);
    assert!(!r.ok);
    assert!(
        r.diagnostic_codes
            .contains(&"ERR-PANIC-BOUNDARY-MIX".to_string()),
        "got {:?}",
        r.diagnostic_codes
    );
}

#[test]
fn positive_result_ok_err_constructor_reverse_inference() {
    // ok/err constructors infer their carrier from the expected annotation.
    let t = typed_ok(
        r#"  fn f () -> Result <Int, Text> effects none do
    ret ok(1)
  end"#,
    );
    assert_eq!(type_text(&t.functions[0].ret), "Result<Int,Text>");
    assert_eq!(
        type_text(&t.carrier_constructors[0].carrier_ty),
        "Result<Int,Text>"
    );
}

#[test]
fn positive_convert_result_error_same_pair_metadata() {
    let items = format!(
        "{}\n  fn f (r: Result <Int, Text>) -> Result <Int, Int> effects none do\n    ret match r {{ ok(v) -> ok(v), err(e) -> err(convert_to Int (e)) }}\n  end",
        convert_interface_text_to_int()
    );
    assert_ok(&module(&items));
    let t = typed_ok(&items);
    // The explicit match failure arm records the conversion relation id.
    let failure = t
        .failure_paths
        .iter()
        .find(|p| p.arm_span.is_some() && p.branch == "err")
        .expect("err failure path");
    assert_eq!(
        failure.conversion_relation_id.as_deref(),
        Some("rel_Text_Int")
    );
}

#[test]
fn positive_propagate_result_with_conversion_and_relation_lookup_is_direct_only() {
    let items = format!(
        "{}\n  fn f (r: Result <Int, Text>) -> Result <Int, Int> effects none do\n    ret ok(r propagate)\n  end",
        convert_interface_text_to_int()
    );
    assert_ok(&module(&items));
    let t = typed_ok(&items);
    assert_eq!(
        t.propagations[0].conversion_relation_id.as_deref(),
        Some("rel_Text_Int")
    );
}

#[test]
fn negative_propagate_result_requires_declared_relation() {
    // Even a same-type Result propagation needs one declared relation.
    let items = r#"  trait Convert [t] do
    fn convert_err () -> t effects none
  end
  fn f (r: Result <Int, Text>) -> Result <Int, Text> effects none do
    ret ok(r propagate)
  end"#;
    assert_error_code(items, "ERR-CONVERSION-MISSING");
}

#[test]
fn negative_option_propagate_still_function_return_mismatch_when_result() {
    let items = r#"  fn f (o: Option <Int>) -> Result <Int, Int> effects none do
    ret ok(o propagate)
  end"#;
    assert_error_code(items, "ERR-PROPAGATE-RETURN-MISMATCH");
    let _ = Ty::Prim(crate::Prim::Int);
}

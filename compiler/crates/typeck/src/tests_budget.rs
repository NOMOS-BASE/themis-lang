// SPDX-License-Identifier: Apache-2.0

use themis_parser::Diagnostic;

use crate::tests::module;
use crate::{check_source, check_source_with_profile, check_sources_with_profile, document_json};

fn check_profile(items: &str, profile: &str) -> crate::CheckResult {
    let src = module(items);
    check_source_with_profile("test.themis", &src, Some(("build.json", profile)))
}

fn find<'a>(result: &'a crate::CheckResult, code: &str) -> &'a Diagnostic {
    result
        .diagnostics
        .iter()
        .find(|d| d.code == code)
        .unwrap_or_else(|| panic!("expected {} got {:?}", code, result.diagnostic_codes))
}

fn has_constraint(diag: &Diagnostic, expected: &str) -> bool {
    diag.constraints.iter().any(|c| c == expected)
}

fn chain_source(count: usize) -> String {
    let mut items = String::new();
    for index in 0..count {
        if index + 1 < count {
            items.push_str(&format!("  record r{} {{ next: r{} }}\n", index, index + 1));
        } else {
            items.push_str(&format!("  record r{} {{ value: Int }}\n", index));
        }
    }
    items.push_str("  fn f (x: r0) -> Int effects none do\n    ret 1\n  end\n");
    module(&items)
}

#[test]
fn budget_depth_profile_limit_two_chain_of_four() {
    let source = module(
        "  record r0 { next: r1 }
  record r1 { next: r2 }
  record r2 { next: r3 }
  record r3 { value: Int }
  fn f (p: r0) -> Int effects none do
    ret 1
  end",
    );
    let result = check_source_with_profile(
        "test.themis",
        &source,
        Some((
            "build.json",
            "{\"compile_time_budgets\":{\"recursion_depth\":2}}",
        )),
    );
    assert!(!result.ok);
    let diag = find(&result, "BUDGET-DEPTH-LIMIT");
    assert_eq!(diag.category, "budget");
    assert!(has_constraint(diag, "budget_kind=recursion_depth"));
    assert!(has_constraint(diag, "limit=2"));
    assert!(has_constraint(diag, "count=3"));
}

#[test]
fn budget_depth_default_boundary_128_pass_129_fail() {
    let pass = check_source("test.themis", &chain_source(129));
    assert!(
        pass.ok,
        "expected 129-record chain to pass, got {:?}",
        pass.diagnostic_codes
    );
    let fail = check_source("test.themis", &chain_source(130));
    assert!(!fail.ok);
    let diag = find(&fail, "BUDGET-DEPTH-LIMIT");
    assert!(has_constraint(diag, "budget_kind=recursion_depth"));
    assert!(has_constraint(diag, "limit=128"));
    assert!(has_constraint(diag, "count=129"));
}

#[test]
fn budget_type_length_two_fails_three_passes() {
    let source = module(
        "  record pair { a: Int, b: Int }
  fn f (p: pair) -> Int effects none do
    ret p.a
  end",
    );
    let fail = check_source_with_profile(
        "test.themis",
        &source,
        Some((
            "build.json",
            "{\"compile_time_budgets\":{\"type_length\":2}}",
        )),
    );
    assert!(!fail.ok);
    let diag = find(&fail, "BUDGET-TYPE-LENGTH-LIMIT");
    assert_eq!(diag.category, "budget");
    assert!(has_constraint(diag, "budget_kind=type_length"));
    assert!(has_constraint(diag, "limit=2"));
    assert!(has_constraint(diag, "count=3"));

    let pass = check_source_with_profile(
        "test.themis",
        &source,
        Some((
            "build.json",
            "{\"compile_time_budgets\":{\"type_length\":3}}",
        )),
    );
    assert!(
        pass.ok,
        "expected type_length 3 to pass, got {:?}",
        pass.diagnostic_codes
    );
}

#[test]
fn budget_fuel_declared_five_counts_six() {
    let result = check_profile("  const c: Int = 1 add 2 add 3 add 4 budget 5", "{}");
    assert!(!result.ok);
    let diag = find(&result, "BUDGET-FUEL-LIMIT");
    assert_eq!(diag.category, "budget");
    assert!(has_constraint(diag, "budget_kind=const_eval_fuel"));
    assert!(has_constraint(diag, "limit=5"));
    assert!(has_constraint(diag, "count=6"));
    assert!(has_constraint(diag, "declared=5"));
}

#[test]
fn budget_fuel_global_profile_caps_declared_100() {
    let result = check_profile(
        "  const c: Int = 1 add 2 add 3 budget 100",
        "{\"compile_time_budgets\":{\"const_eval_fuel\":3}}",
    );
    assert!(!result.ok);
    let diag = find(&result, "BUDGET-FUEL-LIMIT");
    assert!(has_constraint(diag, "budget_kind=const_eval_fuel"));
    assert!(has_constraint(diag, "limit=3"));
    assert!(has_constraint(diag, "declared=100"));
}

#[test]
fn budget_const_cycle_names_a_b_a() {
    let result = check_profile(
        "  const a: Int = b budget 100
  const b: Int = a budget 100",
        "{}",
    );
    assert!(!result.ok);
    let diag = find(&result, "BUDGET-CYCLE");
    assert_eq!(diag.category, "budget");
    assert!(has_constraint(diag, "cycle=a -> b -> a"));
    assert!(has_constraint(diag, "budget_kind=const_eval_fuel"));
    assert_eq!(diag.related.len(), 2);
}

#[test]
fn budget_type_cycle_node_self() {
    let result = check_profile("  record node { next: node }", "{}");
    assert!(!result.ok);
    let diag = find(&result, "BUDGET-CYCLE");
    assert_eq!(diag.category, "budget");
    assert!(has_constraint(diag, "cycle=node -> node"));
    assert!(has_constraint(diag, "budget_kind=recursion_depth"));
    assert_eq!(diag.related.len(), 1);
    assert!(!result
        .diagnostic_codes
        .iter()
        .any(|c| c == "TYP-UNKNOWN-TYPE"));
}

#[test]
fn budget_generic_type_cycle_wrap_box_wrap() {
    let result = check_profile(
        "  record box[t] { item: t }
  record wrap { inner: box<wrap> }",
        "{}",
    );
    assert!(!result.ok);
    let diag = find(&result, "BUDGET-CYCLE");
    assert!(has_constraint(diag, "cycle=wrap -> box -> wrap"));
    assert!(has_constraint(diag, "budget_kind=recursion_depth"));
    assert_eq!(diag.related.len(), 2);
}

#[test]
fn budget_override_raise_recursion_ok_and_recorded() {
    let items = "  record r0 { next: r1 }
  record r1 { next: r2 }
  record r2 { next: r3 }
  record r3 { value: Int }
  fn f (p: r0) -> Int effects none do
    ret 1
  end";
    let low = check_profile(items, "{\"compile_time_budgets\":{\"recursion_depth\":2}}");
    assert!(!low.ok);
    let raised = check_profile(
        items,
        "{\"compile_time_budgets\":{\"recursion_depth\":256}}",
    );
    assert!(
        raised.ok,
        "expected raised budget to pass, got {:?}",
        raised.diagnostic_codes
    );
    let json = document_json(&raised);
    assert!(json.contains("\"source\":\"build_profile\""));
    assert!(json.contains("\"recursion_depth\":{\"limit\":256,\"source\":\"build_profile\"}"));
}

#[test]
fn budget_unbounded_overrides_rejected_all_forms() {
    let source = module("  fn f () -> Int effects none do\n    ret 1\n  end");
    let cases = [
        (
            "null",
            "{\"compile_time_budgets\":{\"recursion_depth\":null}}",
            "recursion_depth=null",
        ),
        (
            "string",
            "{\"compile_time_budgets\":{\"type_length\":\"10\"}}",
            "type_length=\"10\"",
        ),
        (
            "float",
            "{\"compile_time_budgets\":{\"const_eval_fuel\":1.5}}",
            "const_eval_fuel=1.5",
        ),
        (
            "zero",
            "{\"compile_time_budgets\":{\"recursion_depth\":0}}",
            "recursion_depth=0",
        ),
        (
            "negative",
            "{\"compile_time_budgets\":{\"recursion_depth\":-3}}",
            "recursion_depth=-3",
        ),
        (
            "unknown key",
            "{\"compile_time_budgets\":{\"bogus\":7}}",
            "bogus=7",
        ),
    ];
    for (label, profile, expected_actual) in cases {
        let result =
            check_source_with_profile("test.themis", &source, Some(("build.json", profile)));
        assert!(!result.ok, "{}: expected rejection", label);
        assert!(
            result.modules.is_empty(),
            "{}: modules must be empty",
            label
        );
        assert!(
            result.impl_selection.is_empty(),
            "{}: impl selection must be empty",
            label
        );
        assert_eq!(
            result.diagnostics.len(),
            1,
            "{}: one profile diagnostic",
            label
        );
        let diag = find(&result, "BUDGET-OVERRIDE-UNBOUNDED");
        assert_eq!(diag.category, "budget", "{}", label);
        assert_eq!(diag.actual, expected_actual, "{}", label);
        assert_eq!(
            diag.constraints,
            vec!["valid keys: recursion_depth, type_length, const_eval_fuel".to_string()],
            "{}",
            label
        );
        assert_eq!(diag.span.file, "build.json", "{}", label);
        assert_eq!(diag.span.start_line, 1, "{}", label);
        assert_eq!(diag.span.start_col, 1, "{}", label);
        assert_eq!(diag.span.start_byte, 0, "{}", label);
    }
}

#[test]
fn budget_profile_malformed_and_unknown_top_level() {
    let source = module("  fn f () -> Int effects none do\n    ret 1\n  end");
    let malformed = check_source_with_profile("test.themis", &source, Some(("build.json", "{")));
    assert!(!malformed.ok);
    assert!(malformed.modules.is_empty());
    let diag = find(&malformed, "BUDGET-OVERRIDE-UNBOUNDED");
    assert!(!diag.actual.is_empty());
    assert!(has_constraint(
        diag,
        "valid keys: recursion_depth, type_length, const_eval_fuel"
    ));

    let unknown = check_source_with_profile(
        "test.themis",
        &source,
        Some(("build.json", "{\"mystery\":5}")),
    );
    assert!(!unknown.ok);
    let diag = find(&unknown, "BUDGET-OVERRIDE-UNBOUNDED");
    assert_eq!(diag.actual, "mystery=5");
    assert!(unknown.modules.is_empty());
}

#[test]
fn budget_mono_override_null_rejected() {
    let source = module("  fn f () -> Int effects none do\n    ret 1\n  end");
    let result = check_source_with_profile(
        "test.themis",
        &source,
        Some((
            "build.json",
            "{\"monomorphization_caps\":{\"instantiation_depth\":null}}",
        )),
    );
    assert!(!result.ok);
    assert!(result.modules.is_empty());
    let diag = find(&result, "MONO-OVERRIDE-UNBOUNDED");
    assert_eq!(diag.category, "monomorphization");
    assert_eq!(diag.actual, "instantiation_depth=null");
    assert_eq!(
        diag.constraints,
        vec![
            "valid keys: instantiation_depth, specializations_per_item, code_size_bytes, build_time_seconds"
                .to_string()
        ]
    );

    let section = check_source_with_profile(
        "test.themis",
        &source,
        Some(("build.json", "{\"monomorphization_caps\":null}")),
    );
    let diag = find(&section, "MONO-OVERRIDE-UNBOUNDED");
    assert_eq!(diag.actual, "monomorphization_caps=null");
}

#[test]
fn budget_metadata_defaults_in_document_json() {
    let src = module("  fn f () -> Int effects none do\n    ret 1\n  end");
    let result = check_source("test.themis", &src);
    assert!(result.ok);
    let json = document_json(&result);
    assert!(json.starts_with(
        "{\"compile_time_budgets\":{\"const_eval_fuel\":{\"limit\":1000000,\"source\":\"default\"},\"recursion_depth\":{\"limit\":128,\"source\":\"default\"},\"type_length\":{\"limit\":1048576,\"source\":\"default\"}},\"diagnostic_codes\":["
    ));
}

#[test]
fn budget_determinism_with_same_profile() {
    let source = module(
        "  record r0 { next: r1 }
  record r1 { next: r2 }
  record r2 { next: r3 }
  record r3 { value: Int }
  fn f (p: r0) -> Int effects none do
    ret 1
  end",
    );
    let profile = "{\"compile_time_budgets\":{\"recursion_depth\":2}}";
    let first = check_source_with_profile("test.themis", &source, Some(("build.json", profile)));
    let second = check_source_with_profile("test.themis", &source, Some(("build.json", profile)));
    assert_eq!(document_json(&first), document_json(&second));
    assert_eq!(first.diagnostic_codes, second.diagnostic_codes);
}

#[test]
fn budget_not_constant_forms_call_record_literal_match() {
    let cases = [
        (
            "  fn mk () -> Int effects none do\n    ret 1\n  end\n  const c: Int = mk() budget 100",
            "call",
        ),
        (
            "  record r { a: Int }\n  const c: r = { a: 1 } budget 100",
            "record literal",
        ),
        (
            "  const c: Int = match true { true -> 1, _ -> 2 } budget 100",
            "match",
        ),
    ];
    for (items, expected_form) in cases {
        let result = check_profile(items, "{}");
        assert!(!result.ok, "expected rejection for {}", expected_form);
        let diag = find(&result, "TYP-NOT-CONSTANT");
        assert_eq!(diag.category, "type");
        assert_eq!(diag.actual, expected_form);
        assert_eq!(diag.constraints, vec!["const expression form".to_string()]);
    }
}

#[test]
fn budget_const_overflow_diagnostics() {
    let arithmetic = check_profile(
        "  const c: Int = 9223372036854775807 add 1 budget 100",
        "{}",
    );
    let diag = find(&arithmetic, "TYP-OPERATOR-MISMATCH");
    assert_eq!(
        diag.constraints,
        vec!["integer overflow in const evaluation".to_string()]
    );

    let literal = check_profile("  const c: Int = 999999999999999999999 budget 100", "{}");
    let diag = find(&literal, "TYP-OPERATOR-MISMATCH");
    assert_eq!(
        diag.constraints,
        vec!["integer overflow in const evaluation".to_string()]
    );
}

#[test]
fn budget_const_division_by_zero() {
    let div = check_profile("  const c: Int = 1 div 0 budget 100", "{}");
    let diag = find(&div, "TYP-OPERATOR-MISMATCH");
    assert_eq!(diag.constraints, vec!["division by zero".to_string()]);

    let rem = check_profile("  const c: Int = 1 rem 0 budget 100", "{}");
    let diag = find(&rem, "TYP-OPERATOR-MISMATCH");
    assert_eq!(diag.constraints, vec!["division by zero".to_string()]);
}

#[test]
fn budget_const_type_mismatch_single_diagnostic() {
    let result = check_profile("  const c: Bool = 1 budget 100", "{}");
    assert!(!result.ok);
    let mismatches: Vec<&Diagnostic> = result
        .diagnostics
        .iter()
        .filter(|d| d.code == "TYP-MISMATCH")
        .collect();
    assert_eq!(mismatches.len(), 1);
}

#[test]
fn budget_const_forward_reference_ok() {
    let result = check_profile(
        "  const a: Int = b add 1 budget 100
  const b: Int = 41 budget 100",
        "{}",
    );
    assert!(
        result.ok,
        "expected forward const reference to pass, got {:?}",
        result.diagnostic_codes
    );
}

#[test]
fn budget_cross_module_const_reference_ok() {
    let a = "module a id \"themis.test.a\" generation 1 aliasing tree_borrows do\n  const base: Int = 4 add 5 budget 100\nend\n";
    let b = "module b id \"themis.test.b\" generation 1 aliasing tree_borrows do\n  const total: Int = base add 1 budget 100\n  fn f () -> Int effects none do\n    ret total\n  end\nend\n";
    let result = check_sources_with_profile(
        &[
            ("a.themis".to_string(), a.to_string()),
            ("b.themis".to_string(), b.to_string()),
        ],
        None,
    );
    assert!(
        result.ok,
        "expected cross-module const reference to pass, got {:?}",
        result.diagnostic_codes
    );
}

#[test]
fn budget_nested_generic_box_box_int_ok() {
    let result = check_profile(
        "  record box[t] { item: t }
  fn f (b: box<box<Int>>) -> box<box<Int>> effects none do
    ret b
  end",
        "{}",
    );
    assert!(result.ok, "expected ok, got {:?}", result.diagnostic_codes);
    assert!(result.diagnostic_codes.is_empty());
    assert_eq!(result.specializations.len(), 2);
    assert_eq!(
        result.specializations[0].identity,
        "themis.test.m/record#0[Int]"
    );
    assert_eq!(result.specializations[0].symbol, "themis.test.m/record#0");
    assert_eq!(result.specializations[0].type_args, vec!["Int".to_string()]);
    assert_eq!(
        result.specializations[1].identity,
        "themis.test.m/record#0[record { item: Int }]"
    );
    assert_eq!(result.specializations[1].symbol, "themis.test.m/record#0");

    let access = check_profile(
        "  record box[t] { item: t }
  fn f (b: box<box<Int>>) -> Int effects none do
    ret b.item.item
  end",
        "{}",
    );
    assert!(access.ok, "expected ok, got {:?}", access.diagnostic_codes);
    assert!(access.diagnostic_codes.is_empty());
}

#[test]
fn budget_nested_generic_box_triple_depth_override() {
    let items = "  record box[t] { item: t }
  fn f (b: box<box<box<Int>>>) -> Int effects none do
    ret b.item.item.item
  end";
    let default_result = check_profile(items, "{}");
    assert!(
        default_result.ok,
        "expected default ok, got {:?}",
        default_result.diagnostic_codes
    );
    let low = check_profile(items, "{\"compile_time_budgets\":{\"recursion_depth\":1}}");
    assert!(!low.ok);
    let diag = find(&low, "BUDGET-DEPTH-LIMIT");
    assert_eq!(diag.category, "budget");
    assert!(has_constraint(diag, "budget_kind=recursion_depth"));
    assert!(has_constraint(diag, "limit=1"));
    assert!(has_constraint(diag, "count=2"));
    assert!(!low.diagnostic_codes.iter().any(|c| c == "BUDGET-CYCLE"));
    // Depth is 0-based: the outermost box is depth 0, so the innermost box of
    // box<box<box<Int>>> has depth 2 and passes when the limit is 2.
    let boundary = check_profile(items, "{\"compile_time_budgets\":{\"recursion_depth\":2}}");
    assert!(
        boundary.ok,
        "expected recursion_depth 2 boundary pass, got {:?}",
        boundary.diagnostic_codes
    );
}

#[test]
fn budget_generic_recursive_record_hits_depth_limit() {
    let result = check_profile(
        "  record box[t] { item: t }
  record rec[t] { f: rec<box<t>> }
  fn start (x: rec<Int>) -> Int effects none do
    ret 1
  end",
        "{}",
    );
    assert!(!result.ok);
    let diag = find(&result, "BUDGET-DEPTH-LIMIT");
    assert_eq!(diag.category, "budget");
    assert!(has_constraint(diag, "budget_kind=recursion_depth"));
    assert!(has_constraint(diag, "limit=128"));
    assert!(has_constraint(diag, "count=129"));
    assert!(!result.diagnostic_codes.iter().any(|c| c == "BUDGET-CYCLE"));
}

#[test]
fn budget_nested_generic_determinism_twice() {
    let source = module(
        "  record box[t] { item: t }
  fn f (b: box<box<Int>>) -> box<box<Int>> effects none do
    ret b
  end",
    );
    let first = check_source_with_profile("test.themis", &source, None);
    let second = check_source_with_profile("test.themis", &source, None);
    assert_eq!(document_json(&first), document_json(&second));
    assert_eq!(first.diagnostic_codes, second.diagnostic_codes);
}

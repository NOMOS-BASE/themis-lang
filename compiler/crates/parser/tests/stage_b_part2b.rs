// SPDX-License-Identifier: Apache-2.0

//! Grammar v1.1 part 2B parser + canonical tests (Stage B branch B3b):
//! `Result <T, E>` / `Option <T>` builtin types, the postfix `propagate`
//! keyword, the `convert_to` conversion expression, the closed three-member
//! panic classes and the module boundary `termination abort|unwind` clause.

use themis_parser::{canonical_text, parse_module, Diagnostic};

fn wrapped(body: &str) -> String {
    format!(
        "module m id \"pkg.stageb\" generation 1 aliasing tree_borrows do\n{}end\n",
        body
    )
}

fn parse_ok(source: &str) -> String {
    let result = parse_module(source.as_bytes(), "main");
    assert!(
        result.ok,
        "must parse: {}\ndiagnostics: {:?}",
        source, result.diagnostics
    );
    assert!(result.diagnostics.is_empty());
    let module = result.module.as_ref().expect("module");
    let printed = canonical_text(module);
    assert!(printed.is_ascii());
    assert!(printed.ends_with('\n') && !printed.ends_with("\n\n"));
    assert!(printed.split('\n').all(|line| line == line.trim_end()));
    let second = parse_module(printed.as_bytes(), "main");
    assert!(
        second.ok,
        "canonical text must reparse: {}\ndiagnostics: {:?}",
        printed, second.diagnostics
    );
    let printed2 = canonical_text(second.module.as_ref().unwrap());
    assert_eq!(printed2, printed, "canonical round trip must be idempotent");
    printed
}

fn parse_err(source: &str, code: &str) -> Vec<Diagnostic> {
    let result = parse_module(source.as_bytes(), "main");
    assert!(
        !result.ok,
        "must be rejected: {}\nsource: {}",
        source, source
    );
    let codes: Vec<&str> = result.diagnostics.iter().map(|d| d.code.as_str()).collect();
    assert!(
        codes.contains(&code),
        "expected code {}, got {:?}",
        code,
        codes
    );
    for diagnostic in &result.diagnostics {
        assert_eq!(diagnostic.schema_version, "1.2");
        assert_eq!(diagnostic.category, "syntax");
        assert!(!diagnostic.rendered.is_empty());
    }
    result.diagnostics.clone()
}

#[test]
fn positive_result_type_param_and_return() {
    let printed = parse_ok(&wrapped(
        "  fn parse (s: Text) -> Result <Text, Int> effects none do\n    let r: Result <Text, Int> = ok(s)\n    ret r\n  end\n",
    ));
    assert!(printed.contains("fn parse (s: Text) -> Result <Text, Int> effects none do"));
    assert!(printed.contains("let r: Result <Text, Int> = ok(s)"));
}

#[test]
fn positive_option_type_and_constructors() {
    let printed = parse_ok(&wrapped(
        "  fn find (n: Int) -> Option <Int> effects none do\n    let some_v: Option <Int> = some(n)\n    let none_v: Option <Int> = none\n    ret some_v\n  end\n",
    ));
    assert!(printed.contains("fn find (n: Int) -> Option <Int> effects none do"));
    assert!(printed.contains("let some_v: Option <Int> = some(n)"));
    assert!(printed.contains("let none_v: Option <Int> = none"));
}

#[test]
fn positive_propagate_postfix_after_call_and_field() {
    let printed = parse_ok(&wrapped(
        "  fn load_value () -> Result <Int, Text> effects none do\n    ret ok(1)\n  end\n  fn caller () -> Result <Int, Text> effects none do\n    let a = load_value () propagate\n    let b = a propagate\n    ret b\n  end\n",
    ));
    assert!(printed.contains("let a = load_value() propagate\n"));
    assert!(printed.contains("let b = a propagate\n"));
}

#[test]
fn positive_propagate_chained_postfix_roundtrip() {
    let printed = parse_ok(&wrapped(
        "  fn f (x: Option <Int>) -> Option <Int> effects none do\n    ret x propagate\n  end\n",
    ));
    assert!(printed.contains("ret x propagate\n"));
}

#[test]
fn positive_convert_to_simple_and_generic_target() {
    let printed = parse_ok(&wrapped(
        "  fn convert_err (e: Text) -> Result <Int, Bool> effects none do\n    let t = convert_to Bool (e)\n    ret ok(1)\n  end\n  fn convert_wrap (e: Text) -> Result <Int, Wrap <Bool>> effects none do\n    let u = convert_to Wrap <Bool> (e)\n    ret ok(1)\n  end\n",
    ));
    assert!(printed.contains("let t = convert_to Bool (e)\n"));
    assert!(printed.contains("let u = convert_to Wrap <Bool> (e)\n"));
}

#[test]
fn positive_panic_all_three_classes() {
    let printed = parse_ok(&wrapped(
        "  fn a () -> Unit effects none do\n    panic invariant_violation 1\n  end\n  fn b () -> Unit effects none do\n    panic resource_exhaustion 2\n  end\n  fn c () -> Unit effects none do\n    panic explicit_abort \"stop\"\n  end\n",
    ));
    assert!(printed.contains("panic invariant_violation 1\n"));
    assert!(printed.contains("panic resource_exhaustion 2\n"));
    assert!(printed.contains("panic explicit_abort \"stop\"\n"));
}

#[test]
fn positive_panic_prefix_on_let_initializer() {
    let printed = parse_ok(&wrapped(
        "  fn f (n: Int) -> Int effects none do\n    let x = panic invariant_violation n\n    ret 0\n  end\n",
    ));
    assert!(printed.contains("let x = panic invariant_violation n\n"));
}

#[test]
fn positive_termination_abort_clause_roundtrip() {
    let source = "module m id \"pkg.stageb\" generation 1 aliasing tree_borrows termination abort do\n  fn f () -> Int effects none do\n    ret 1\n  end\nend\n";
    let printed = parse_ok(source);
    assert!(printed.contains(
        "module m id \"pkg.stageb\" generation 1 aliasing tree_borrows termination abort do\n"
    ));
}

#[test]
fn positive_termination_unwind_opt_in_roundtrip() {
    let source = "module m id \"pkg.stageb\" generation 1 aliasing tree_borrows termination unwind do\n  fn f () -> Int effects none do\n    ret 1\n  end\nend\n";
    let printed = parse_ok(source);
    assert!(printed.contains(
        "module m id \"pkg.stageb\" generation 1 aliasing tree_borrows termination unwind do\n"
    ));
}

#[test]
fn positive_termination_absent_printed_without_clause() {
    let printed = parse_ok(&wrapped(
        "  fn f () -> Int effects none do\n    ret 1\n  end\n",
    ));
    assert!(printed.contains("generation 1 aliasing tree_borrows do\n"));
    assert!(!printed.contains("termination"));
}

#[test]
fn positive_match_result_and_option_patterns() {
    let printed = parse_ok(&wrapped(
        "  fn f (r: Result <Int, Text>, o: Option <Int>) -> Int effects none do\n    let a = match r { ok(x) -> x, err(e) -> 0 }\n    let b = match o { some(v) -> v, none -> 0 }\n    ret a\n  end\n",
    ));
    assert!(printed.contains("let a = match r { ok(x) -> x, err(e) -> 0 }\n"));
    assert!(printed.contains("let b = match o { some(v) -> v, none -> 0 }\n"));
}

#[test]
fn negative_propagate_without_operand() {
    let diags = parse_err(
        &wrapped("  fn f () -> Int effects none do\n    let a = propagate 1\n    ret a\n  end\n"),
        "SYN-PROPAGATE-MISPLACED",
    );
    let diag = diags
        .iter()
        .find(|d| d.code == "SYN-PROPAGATE-MISPLACED")
        .expect("diagnostic");
    assert_eq!(diag.actual, "propagate");
}

#[test]
fn negative_propagate_prefix_before_ident() {
    parse_err(
        &wrapped("  fn f (x: Int) -> Int effects none do\n    ret propagate x\n  end\n"),
        "SYN-PROPAGATE-MISPLACED",
    );
}

#[test]
fn negative_panic_invalid_class() {
    let diags = parse_err(
        &wrapped("  fn f () -> Unit effects none do\n    panic fatal 1\n  end\n"),
        "SYN-INVALID-PANIC-CLASS",
    );
    let diag = diags
        .iter()
        .find(|d| d.code == "SYN-INVALID-PANIC-CLASS")
        .expect("diagnostic");
    assert_eq!(diag.actual, "fatal");
    assert!(diag.expected.join(", ").contains("invariant_violation"));
    assert!(diag.expected.join(", ").contains("resource_exhaustion"));
    assert!(diag.expected.join(", ").contains("explicit_abort"));
}

#[test]
fn negative_panic_missing_class() {
    let diags = parse_err(
        &wrapped("  fn f (x: Int) -> Unit effects none do\n    panic x\n  end\n"),
        "SYN-INVALID-PANIC-CLASS",
    );
    let diag = diags
        .iter()
        .find(|d| d.code == "SYN-INVALID-PANIC-CLASS")
        .expect("diagnostic");
    assert_eq!(diag.actual, "x");
}

#[test]
fn negative_unwind_in_function_body() {
    let diags = parse_err(
        &wrapped("  fn f () -> Int effects none do\n    unwind\n    ret 1\n  end\n"),
        "SYN-UNWIND-MISPLACED",
    );
    let diag = diags
        .iter()
        .find(|d| d.code == "SYN-UNWIND-MISPLACED")
        .expect("diagnostic");
    assert_eq!(diag.actual, "unwind");
}

#[test]
fn negative_convert_to_missing_operand_parentheses() {
    parse_err(
        &wrapped(
            "  fn f (e: Text) -> Unit effects none do\n    let t = convert_to Bool e\n    ret 0\n  end\n",
        ),
        "SYN-EXPECTED-TOKEN",
    );
}

#[test]
fn negative_convert_to_missing_target_type() {
    parse_err(
        &wrapped(
            "  fn f (e: Text) -> Unit effects none do\n    let t = convert_to (e)\n    ret 0\n  end\n",
        ),
        "SYN-EXPECTED-TOKEN",
    );
}

#[test]
fn negative_result_type_without_generic_args() {
    parse_err(
        &wrapped("  fn f (x: Result) -> Int effects none do\n    ret 0\n  end\n"),
        "SYN-EXPECTED-TOKEN",
    );
}

#[test]
fn negative_termination_invalid_behavior() {
    let source = "module m id \"pkg.stageb\" generation 1 aliasing tree_borrows termination terminate do\nend\n";
    let diags = parse_err(source, "SYN-EXPECTED-TOKEN");
    let diag = diags
        .iter()
        .find(|d| d.code == "SYN-EXPECTED-TOKEN")
        .expect("diagnostic");
    assert!(diag.expected.join(", ").contains("abort"));
    assert!(diag.expected.join(", ").contains("unwind"));
}

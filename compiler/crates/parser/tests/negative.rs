// SPDX-License-Identifier: Apache-2.0

//! Negative parser tests: one input per diagnostics.md v0.0.23 template. Every
//! rejected input must carry a structured diagnostic with a template code and
//! a well-formed span (line/column), and must never panic or truncate silently.

mod common;

use common::{assert_span_valid, TEMPLATES};
use themis_parser::{parse_module, Diagnostic};

const HEAD: &str = "module m id \"p\" generation 1 aliasing tree_borrows do\n";
const TAIL: &str = "end\n";

fn wrapped(body: &str) -> String {
    format!("{}{}{}", HEAD, body, TAIL)
}

fn check(source: &[u8], expected_code: &str) -> Vec<Diagnostic> {
    let result = parse_module(source, "main");
    assert!(
        !result.ok,
        "input must be rejected: {:?}",
        String::from_utf8_lossy(source)
    );
    assert!(result.module.is_none());
    assert!(result.symbols.is_empty());
    assert!(!result.diagnostics.is_empty());
    for diagnostic in &result.diagnostics {
        assert!(
            TEMPLATES.contains(&diagnostic.code.as_str()),
            "code {} is not in the diagnostics.md template table",
            diagnostic.code
        );
        assert_eq!(diagnostic.schema_version, "1.2");
        assert_eq!(diagnostic.severity, "error");
        assert_eq!(diagnostic.category, "syntax");
        assert!(
            !diagnostic.expected.is_empty(),
            "expected must be non-empty"
        );
        assert!(!diagnostic.actual.is_empty(), "actual must be non-empty");
        assert!(
            !diagnostic.rendered.is_empty(),
            "rendered must be non-empty"
        );
        assert_span_valid(&diagnostic.span);
        assert!(
            diagnostic.rendered.contains(&format!(
                "line {}:{}",
                diagnostic.span.start_line, diagnostic.span.start_col
            )),
            "rendered must be derived from the span: {}",
            diagnostic.rendered
        );
    }
    let matched: Vec<Diagnostic> = result
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == expected_code)
        .cloned()
        .collect();
    assert!(
        !matched.is_empty(),
        "expected code {}, got {:?}",
        expected_code,
        result
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code.clone())
            .collect::<Vec<_>>()
    );
    matched
}

#[test]
fn neg_expected_keyword_missing_do() {
    let source = wrapped("  fn f () -> Int effects none\n    ret 1\n  end\n");
    let diags = check(source.as_bytes(), "SYN-EXPECTED-KEYWORD");
    let diag = &diags[0];
    assert_eq!(diag.expected, vec!["do"]);
    assert_eq!(diag.actual, "newline");
    assert_eq!(diag.span.start_line, 2);
    assert_eq!(
        diag.span.start_byte, diag.span.end_byte,
        "missing token span is zero-width"
    );
    let remediation = diag
        .remediation
        .as_ref()
        .expect("remediation for missing keyword");
    assert_eq!(remediation.replacement, "do");
    assert_eq!(remediation.applicability, "MachineApplicable");
}

#[test]
fn neg_missing_effects() {
    let source = wrapped("  fn f () -> Int do\n    ret 1\n  end\n");
    let diags = check(source.as_bytes(), "SYN-MISSING-EFFECTS");
    let diag = &diags[0];
    assert_eq!(diag.actual, "do");
    assert_eq!(
        diag.expected,
        vec!["effects clause (effects none for the empty set)"]
    );
    let remediation = diag
        .remediation
        .as_ref()
        .expect("remediation inserts effects none");
    assert_eq!(remediation.replacement, "effects none");
    assert_eq!(remediation.applicability, "MachineApplicable");
    assert_eq!(diag.span.start_line, 2);
}

#[test]
fn neg_missing_type_annotation_param() {
    let source = wrapped("  fn f (x) -> Int effects none do\n    ret x\n  end\n");
    let diags = check(source.as_bytes(), "SYN-MISSING-TYPE-ANNOTATION");
    let diag = &diags[0];
    assert_eq!(diag.actual, "x");
    assert_eq!(diag.span.start_line, 2);
    assert_eq!(diag.span.start_col, 9, "span is the parameter name token");
    assert_eq!(diag.span.start_col + 1, diag.span.end_col);
    let remediation = diag.remediation.as_ref().expect("placeholder annotation");
    assert_eq!(remediation.applicability, "HasPlaceholders");
}

#[test]
fn neg_missing_type_annotation_return() {
    let source = wrapped("  fn f (x: Int) effects none do\n    ret x\n  end\n");
    let diags = check(source.as_bytes(), "SYN-MISSING-TYPE-ANNOTATION");
    let diag = &diags[0];
    assert_eq!(diag.actual, "f");
    assert_eq!(diag.span.start_line, 2);
}

#[test]
fn neg_missing_type_annotation_record_field() {
    let source = wrapped("  record p { x }\n");
    let diags = check(source.as_bytes(), "SYN-MISSING-TYPE-ANNOTATION");
    assert_eq!(diags[0].actual, "x");
    assert_eq!(diags[0].span.start_line, 2);
}

#[test]
fn neg_missing_type_annotation_const() {
    let source = wrapped("  const k = 1 budget 2\n");
    let diags = check(source.as_bytes(), "SYN-MISSING-TYPE-ANNOTATION");
    assert_eq!(diags[0].actual, "k");
    assert_eq!(diags[0].span.start_line, 2);
}

#[test]
fn neg_reserved_keyword() {
    let source = wrapped("  fn f () -> Int effects none do\n    let end = 1\n    ret 1\n  end\n");
    let diags = check(source.as_bytes(), "SYN-RESERVED-KEYWORD");
    let diag = &diags[0];
    assert_eq!(diag.actual, "end");
    assert_eq!(diag.expected, vec!["IDENT"]);
    assert_eq!(diag.span.start_line, 3);
}

#[test]
fn neg_unterminated_block() {
    let source = "module m id \"p\" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects none do\n    ret 1\n  end\n";
    let diags = check(source.as_bytes(), "SYN-UNTERMINATED-BLOCK");
    let diag = &diags[0];
    assert_eq!(diag.actual, "EOF");
    let do_byte = source.find("do").expect("module do token") as u64;
    assert_eq!(
        diag.span.start_byte, do_byte,
        "span starts at the opening delimiter"
    );
    assert_eq!(diag.span.start_line, 1);
    assert_eq!(
        diag.span.end_byte,
        source.len() as u64,
        "span ends at end of input"
    );
    assert_eq!(diag.span.end_line, 5);
    assert_eq!(diag.span.end_col, 1);
}

#[test]
fn neg_unexpected_eof() {
    let source = "module m id \"p\" generation 1 aliasing tree_borrows do\n  fn f () -> Int effects none do\n    let x = ";
    let diags = check(source.as_bytes(), "SYN-UNEXPECTED-EOF");
    let diag = &diags[0];
    assert_eq!(diag.actual, "EOF");
    assert_eq!(diag.span.start_byte, source.len() as u64);
    assert_eq!(diag.span.start_byte, diag.span.end_byte);
    assert_eq!(diag.span.start_line, 3);
    assert_eq!(
        diag.remediation
            .as_ref()
            .map(|rem| rem.applicability.as_str()),
        Some("HasPlaceholders")
    );
}

#[test]
fn neg_expected_token() {
    let source = wrapped("  fn f () -> Int effects none do\n    let x 1\n    ret x\n  end\n");
    let diags = check(source.as_bytes(), "SYN-EXPECTED-TOKEN");
    let diag = &diags[0];
    assert_eq!(diag.expected, vec!["="]);
    assert_eq!(diag.actual, "1");
    assert_eq!(diag.span.start_line, 3);
    let remediation = diag
        .remediation
        .as_ref()
        .expect("single expected token is machine applicable");
    assert_eq!(remediation.replacement, "=");
    assert_eq!(remediation.applicability, "MachineApplicable");
}

#[test]
fn neg_expected_ident() {
    let source = wrapped("  fn 123 () -> Int effects none do\n    ret 1\n  end\n");
    let diags = check(source.as_bytes(), "SYN-EXPECTED-IDENT");
    assert_eq!(diags[0].expected, vec!["IDENT"]);
    assert_eq!(diags[0].actual, "123");
    assert_eq!(diags[0].span.start_line, 2);
}

#[test]
fn neg_expected_type() {
    let source = wrapped("  fn f (x: ) -> Int effects none do\n    ret x\n  end\n");
    let diags = check(source.as_bytes(), "SYN-EXPECTED-TYPE");
    let diag = &diags[0];
    assert_eq!(diag.actual, ")");
    assert_eq!(diag.span.start_line, 2);
    assert!(diag.expected.contains(&"IDENT".to_string()));
}

#[test]
fn neg_expected_expr() {
    let source = wrapped("  fn f () -> Int effects none do\n    let x =\n    ret 1\n  end\n");
    let diags = check(source.as_bytes(), "SYN-EXPECTED-EXPR");
    let diag = &diags[0];
    assert_eq!(diag.actual, "newline");
    assert_eq!(diag.span.start_line, 3);
    let remediation = diag.remediation.as_ref().expect("placeholder expression");
    assert_eq!(remediation.applicability, "MaybeIncorrect");
}

#[test]
fn neg_unexpected_token() {
    let source = wrapped("  fn f () -> Int effects none do\n    ret 1 2\n  end\n");
    let diags = check(source.as_bytes(), "SYN-UNEXPECTED-TOKEN");
    let diag = &diags[0];
    assert_eq!(diag.expected, vec!["newline"]);
    assert_eq!(diag.actual, "2");
    assert_eq!(diag.span.start_line, 3);
}

#[test]
fn neg_second_cmp_operator_is_not_chainable() {
    let source = wrapped(
        "  fn f (a: Int, b: Int, c: Int) -> Bool effects none do\n    ret a lt b lt c\n  end\n",
    );
    let diags = check(source.as_bytes(), "SYN-UNEXPECTED-TOKEN");
    let diag = &diags[0];
    assert_eq!(diag.actual, "lt");
    assert_eq!(diag.span.start_line, 3);
}

#[test]
fn neg_duplicate_field_declaration() {
    let source = wrapped("  record p { x: Int, x: Int }\n");
    let diags = check(source.as_bytes(), "SYN-DUPLICATE-FIELD");
    let diag = &diags[0];
    assert_eq!(diag.actual, "x");
    assert_eq!(diag.span.start_line, 2);
    assert_eq!(diag.related.len(), 1);
    assert!(
        diag.related[0].start_col < diag.span.start_col,
        "related points at the first field occurrence"
    );
}

#[test]
fn neg_duplicate_field_literal() {
    let source =
        wrapped("  fn f () -> Int effects none do\n    let r = { a: 1, a: 2 }\n    ret 1\n  end\n");
    let diags = check(source.as_bytes(), "SYN-DUPLICATE-FIELD");
    let diag = &diags[0];
    assert_eq!(diag.actual, "a");
    assert_eq!(diag.span.start_line, 3);
    assert_eq!(diag.related.len(), 1);
    assert_eq!(diag.related[0].start_line, 3);
    assert!(diag.related[0].start_col < diag.span.start_col);
}

#[test]
fn neg_atomic_tier_invalid() {
    let source = wrapped(
        "  fn f (h: Int) -> Int effects none do\n    store acquire h 1\n    ret 1\n  end\n",
    );
    let diags = check(source.as_bytes(), "SYN-ATOMIC-TIER-INVALID");
    let diag = &diags[0];
    assert_eq!(diag.actual, "acquire");
    assert_eq!(diag.expected, vec!["seq", "relaxed"]);
    assert_eq!(diag.span.start_line, 3);
    let remediation = diag.remediation.as_ref().expect("tier replacement");
    assert_eq!(remediation.applicability, "MaybeIncorrect");
}

#[test]
fn neg_disallowed_angle_in_expr() {
    let source = wrapped(
        "  fn f (a: Int, b: Int) -> Int effects none do\n    let x = a < b\n    ret x\n  end\n",
    );
    let diags = check(source.as_bytes(), "SYN-DISALLOWED-TOKEN");
    let diag = &diags[0];
    assert_eq!(diag.actual, "<");
    assert_eq!(diag.span.start_line, 3);
    assert_eq!(diag.span.start_col, 15);
}

#[test]
fn neg_excluded_construct() {
    let source =
        wrapped("  fn f () -> Int effects none do\n    let handler = 1\n    ret 1\n  end\n");
    let diags = check(source.as_bytes(), "SYN-EXCLUDED-CONSTRUCT");
    let diag = &diags[0];
    assert_eq!(diag.actual, "handler");
    assert_eq!(diag.span.start_line, 3);
    assert_eq!(diag.span.start_col, 9);
}

#[test]
fn neg_excluded_label() {
    let source = wrapped("  fn f () -> Int effects none do\n    let label = 1\n    ret 1\n  end\n");
    let diags = check(source.as_bytes(), "SYN-EXCLUDED-CONSTRUCT");
    assert_eq!(diags[0].actual, "label");
    assert_eq!(diags[0].span.start_line, 3);
}

#[test]
fn neg_non_ascii() {
    let source = format!(
        "{}  fn f () -> Int effects none do\n    let x = \"a\u{00E9} b\"\n    ret 1\n  end\n{}",
        HEAD, TAIL
    );
    let diags = check(source.as_bytes(), "SYN-NON-ASCII-CHARACTER");
    let diag = &diags[0];
    assert_eq!(diag.span.start_line, 3);
    // The file is UTF-8 in the test source; the lexer sees the first byte of
    // the two-byte encoding of U+00E9 (0xC3 0xA9) and reports 0xC3.
    assert!(diag.actual.starts_with("U+00C3"), "actual: {}", diag.actual);
}

#[test]
fn neg_unterminated_string() {
    let source = wrapped("  fn f () -> Int effects none do\n    let x = \"abc\n    ret 1\n  end\n");
    let diags = check(source.as_bytes(), "SYN-UNTERMINATED-STRING");
    let diag = &diags[0];
    assert_eq!(diag.span.start_line, 3);
}

#[test]
fn neg_invalid_escape() {
    let source =
        wrapped("  fn f () -> Int effects none do\n    let x = \"u{0041}\"\n    ret 1\n  end\n");
    let diags = check(source.as_bytes(), "SYN-INVALID-ESCAPE");
    let diag = &diags[0];
    assert_eq!(diag.actual, "u{0041}");
    assert_eq!(diag.span.start_line, 3);
}

#[test]
fn neg_semicolon_lexer_pass_through() {
    let source = wrapped("  fn f () -> Int effects none do\n    let x = 1;\n    ret x\n  end\n");
    let diags = check(source.as_bytes(), "SYN-DISALLOWED-TOKEN");
    let diag = &diags[0];
    assert_eq!(diag.actual, ";");
    assert_eq!(diag.span.start_line, 3);
}

#[test]
fn neg_impl_bang_lexer_pass_through() {
    let source = wrapped("  impl !Trait for Point do\n  end\n");
    let diags = check(source.as_bytes(), "SYN-DISALLOWED-TOKEN");
    let diag = &diags[0];
    assert_eq!(diag.actual, "!");
    assert_eq!(diag.span.start_line, 2);
}

/// Rejection helper for the grammar v1.1+/v1.2 templates that are in
/// spec/grammar/diagnostics.md but not in the older legacy TEMPLATES subset of
/// this test module; still asserts the structured diagnostic envelope and span.
fn check_grammar_v12(source: &[u8], expected_code: &str) -> Vec<Diagnostic> {
    let result = parse_module(source, "main");
    assert!(!result.ok, "input must be rejected");
    assert!(result.module.is_none());
    for diagnostic in &result.diagnostics {
        assert_eq!(diagnostic.schema_version, "1.2");
        assert_eq!(diagnostic.severity, "error");
        assert_eq!(diagnostic.category, "syntax");
        assert!(!diagnostic.expected.is_empty());
        assert!(!diagnostic.actual.is_empty());
        assert!(!diagnostic.rendered.is_empty());
        assert_span_valid(&diagnostic.span);
    }
    let matched: Vec<Diagnostic> = result
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == expected_code)
        .cloned()
        .collect();
    assert!(
        !matched.is_empty(),
        "expected code {}, got {:?}",
        expected_code,
        result
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code.clone())
            .collect::<Vec<_>>()
    );
    matched
}

#[test]
fn neg_requires_right_outside_closed_set() {
    let source = wrapped(
        "  capability net_cap network\n  grant net_cap at boundary main\n  fn send (grant c: capability net_cap requires admin) -> Int effects network do\n    ret 0\n  end\n",
    );
    let diags = check_grammar_v12(source.as_bytes(), "SYN-INVALID-CAPABILITY-RIGHT");
    assert_eq!(diags[0].actual, "admin");
}

#[test]
fn neg_requires_duplicate_right() {
    let source = wrapped(
        "  capability net_cap network\n  grant net_cap at boundary main\n  fn send (grant c: capability net_cap requires read, read) -> Int effects network do\n    ret 0\n  end\n",
    );
    let diags = check_grammar_v12(source.as_bytes(), "SYN-DUPLICATE-RIGHT");
    assert_eq!(diags[0].actual, "read");
    assert_eq!(diags[0].related.len(), 1);
}

#[test]
fn neg_requires_on_non_grant_parameter() {
    let source = wrapped(
        "  capability fs filesystem\n  grant fs at boundary main\n  fn f (c: capability fs requires read) -> Int effects filesystem do\n    ret 0\n  end\n",
    );
    let diags = check_grammar_v12(source.as_bytes(), "SYN-UNEXPECTED-TOKEN");
    assert_eq!(diags[0].actual, "requires");
}

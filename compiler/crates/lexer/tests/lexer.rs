// SPDX-License-Identifier: Apache-2.0

use themis_lexer::{lex, LexOutput, TokenKind};

const KEYWORDS: [&str; 125] = [
    "module",
    "id",
    "generation",
    "aliasing",
    "tree_borrows",
    "low_level",
    "end",
    "export",
    "version",
    "fn",
    "record",
    "enum",
    "trait",
    "impl",
    "for",
    "capability",
    "grant",
    "at",
    "boundary",
    "requires",
    "attenuate",
    "audit",
    "read",
    "write",
    "call",
    "ffi",
    "const",
    "budget",
    "region",
    "arena",
    "alloc",
    "allocator",
    "let",
    "mut",
    "if",
    "then",
    "else",
    "match",
    "ret",
    "scope",
    "task",
    "join",
    "cancel",
    "checkpoint",
    "timeout",
    "milliseconds",
    "seconds",
    "fail_fast",
    "collect_all",
    "move",
    "borrow",
    "static",
    "linear",
    "atomic",
    "seq",
    "relaxed",
    "load",
    "store",
    "cas",
    "dispatch",
    "unload",
    "propagate",
    "convert_to",
    "panic",
    "invariant_violation",
    "resource_exhaustion",
    "explicit_abort",
    "termination",
    "abort",
    "unwind",
    "effects",
    "none",
    "memory_mutate",
    "filesystem",
    "network",
    "process_control",
    "clock",
    "random",
    "logging",
    "device",
    "environment",
    "task_control",
    "do",
    "true",
    "false",
    "unit",
    "not",
    "and",
    "or",
    "add",
    "sub",
    "mul",
    "div",
    "rem",
    "eq",
    "ne",
    "lt",
    "le",
    "gt",
    "ge",
    "array",
    "slice",
    "Int",
    "Float",
    "Bool",
    "Text",
    "Bytes",
    "Unit",
    "Allocator",
    "Region",
    "Result",
    "Option",
    "refine",
    "where",
    "secret",
    "dependent",
    "special",
    "detached",
    "handler",
    "declassify",
    "effect",
    "with",
    "perform",
    "resume",
    "return",
];

const EXCLUDED: [&str; 11] = [
    "macro",
    "implicit",
    "operator",
    "overload",
    "negative",
    "typelevel",
    "label",
    "taint",
    "spawn",
    "convert",
    "abbrev",
];

fn out(source: &str) -> LexOutput {
    lex(source.as_bytes(), "test.themis")
}

fn kinds(source: &str) -> Vec<TokenKind> {
    out(source).tokens.into_iter().map(|t| t.kind).collect()
}

#[test]
fn all_keywords_are_keyword() {
    assert_eq!(KEYWORDS.len(), 125);
    for word in KEYWORDS {
        let result = out(word);
        assert!(
            result.diagnostics.is_empty(),
            "unexpected diagnostic for {word}"
        );
        assert_eq!(result.tokens.len(), 1, "token count for {word}");
        assert_eq!(result.tokens[0].kind, TokenKind::Keyword, "kind for {word}");
        assert_eq!(result.tokens[0].text, word);
    }
}

#[test]
fn all_excluded_words_diagnose_with_no_token() {
    for word in EXCLUDED {
        let result = out(word);
        assert!(
            result.tokens.is_empty(),
            "excluded word produced token: {word}"
        );
        assert_eq!(result.diagnostics.len(), 1, "diagnostic count for {word}");
        let diag = &result.diagnostics[0];
        assert_eq!(diag.code, "SYN-EXCLUDED-CONSTRUCT");
        assert_eq!(diag.actual, word);
        assert_eq!(diag.span.start_byte, 0);
        assert_eq!(diag.span.end_byte, word.len() as u64);
        assert_eq!(diag.span.start_line, 1);
        assert_eq!(diag.span.start_col, 1);
        assert!(diag.related.is_empty());
        assert!(diag.remediation.is_none());
    }
}

#[test]
fn post_v1_keywords_are_keywords_and_no_longer_excluded() {
    // Grammar v1.3 post-V1 language surface: these words moved from the
    // reserved excluded list to the keyword allowlist (112 -> 125 keywords,
    // 18 -> 11 excluded words).
    let promoted = [
        "refine",
        "where",
        "secret",
        "dependent",
        "special",
        "detached",
        "handler",
        "declassify",
        "effect",
        "with",
        "perform",
        "resume",
        "return",
    ];
    assert_eq!(promoted.len(), 13);
    for word in promoted {
        let result = out(word);
        assert!(
            result.diagnostics.is_empty(),
            "promoted keyword still diagnoses: {word}"
        );
        assert_eq!(result.tokens.len(), 1, "token count for {word}");
        assert_eq!(result.tokens[0].kind, TokenKind::Keyword, "kind for {word}");
        assert_eq!(result.tokens[0].text, word);
        assert!(KEYWORDS.contains(&word));
        assert!(!EXCLUDED.contains(&word));
    }
}

#[test]
fn keyword_case_sensitive() {
    let result = out("Module");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::Ident);
    assert!(result.diagnostics.is_empty());
}

#[test]
fn ident_lowercase() {
    let result = out("foo_bar");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::Ident);
    assert_eq!(result.tokens[0].text, "foo_bar");
}

#[test]
fn ident_mixed_case() {
    let result = out("FooBar_baz");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::Ident);
    assert_eq!(result.tokens[0].text, "FooBar_baz");
}

#[test]
fn ident_with_digits() {
    assert_eq!(kinds("x1_y2"), vec![TokenKind::Ident]);
}

#[test]
fn wildcard_alone() {
    let result = out("_");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::Wildcard);
    assert_eq!(result.tokens[0].text, "_");
    assert_eq!(result.tokens[0].span.start_byte, 0);
    assert_eq!(result.tokens[0].span.end_byte, 1);
}

#[test]
fn wildcard_then_ident() {
    let result = out("_foo");
    assert_eq!(
        result.tokens.iter().map(|t| t.kind).collect::<Vec<_>>(),
        vec![TokenKind::Wildcard, TokenKind::Ident]
    );
    assert_eq!(result.tokens[0].text, "_");
    assert_eq!(result.tokens[1].text, "foo");
}

#[test]
fn int_basic() {
    let result = out("42");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::Int);
    assert_eq!(result.tokens[0].text, "42");
}

#[test]
fn int_with_underscores() {
    let result = out("1_000_2");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::Int);
    assert_eq!(result.tokens[0].text, "1_000_2");
}

#[test]
fn float_basic() {
    let result = out("3.14");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::Float);
    assert_eq!(result.tokens[0].text, "3.14");
}

#[test]
fn float_with_underscores() {
    let result = out("1_0.2_5");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::Float);
    assert_eq!(result.tokens[0].text, "1_0.2_5");
}

#[test]
fn one_dot_foo_splits() {
    let result = out("1.foo");
    assert_eq!(
        result.tokens.iter().map(|t| t.kind).collect::<Vec<_>>(),
        vec![TokenKind::Int, TokenKind::Dot, TokenKind::Ident]
    );
    assert!(result.diagnostics.is_empty());
}

#[test]
fn dot_without_digit_is_not_float() {
    assert_eq!(kinds("1."), vec![TokenKind::Int, TokenKind::Dot]);
    assert_eq!(
        kinds("1.2.3"),
        vec![TokenKind::Float, TokenKind::Dot, TokenKind::Int]
    );
}

#[test]
fn string_plain() {
    let result = out("\"hello world!\"");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::String);
    assert_eq!(result.tokens[0].text, "\"hello world!\"");
    assert!(result.diagnostics.is_empty());
}

#[test]
fn string_empty() {
    let result = out("\"\"");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::String);
    assert_eq!(result.tokens[0].text, "\"\"");
}

#[test]
fn string_valid_escape_u0() {
    let result = out("\"a u{0} b\"");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::String);
    assert!(result.diagnostics.is_empty());
}

#[test]
fn string_valid_escape_u12a() {
    let result = out("\"u{12A}\"");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::String);
    assert!(result.diagnostics.is_empty());
}

#[test]
fn string_valid_escape_u10ffff() {
    let result = out("\"u{10FFFF}\"");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::String);
    assert!(result.diagnostics.is_empty());
}

#[test]
fn string_valid_escape_u22() {
    let result = out("\"quote u{22} here\"");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::String);
    assert!(result.diagnostics.is_empty());
}

#[test]
fn string_backslash_is_ordinary() {
    let result = out("\"a\\b\"");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::String);
    assert_eq!(result.tokens[0].text, "\"a\\b\"");
    assert!(result.diagnostics.is_empty());
}

#[test]
fn string_literal_u75_sequence() {
    let result = out("\"u{75}{\"");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::String);
    assert_eq!(result.tokens[0].text, "\"u{75}{\"");
    assert!(result.diagnostics.is_empty());
}

#[test]
fn all_thirteen_punctuation_kinds() {
    let result = out("( ) { } , : = -> . [ ] < >");
    assert_eq!(
        result.tokens.iter().map(|t| t.kind).collect::<Vec<_>>(),
        vec![
            TokenKind::LParen,
            TokenKind::RParen,
            TokenKind::LBrace,
            TokenKind::RBrace,
            TokenKind::Comma,
            TokenKind::Colon,
            TokenKind::Eq,
            TokenKind::Arrow,
            TokenKind::Dot,
            TokenKind::LBracket,
            TokenKind::RBracket,
            TokenKind::Lt,
            TokenKind::Gt,
        ]
    );
    assert_eq!(result.tokens[7].text, "->");
    assert!(result.diagnostics.is_empty());
}

#[test]
fn arrow_is_single_token() {
    let result = out("->");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::Arrow);
    assert_eq!(result.tokens[0].span.start_byte, 0);
    assert_eq!(result.tokens[0].span.end_byte, 2);
}

#[test]
fn lone_minus_is_disallowed() {
    let result = out("-");
    assert!(result.tokens.is_empty());
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].code, "SYN-DISALLOWED-TOKEN");
    assert_eq!(result.diagnostics[0].actual, "-");
}

#[test]
fn comment_to_newline() {
    let result = out("// hi\nx");
    assert_eq!(
        result.tokens.iter().map(|t| t.kind).collect::<Vec<_>>(),
        vec![TokenKind::Comment, TokenKind::Newline, TokenKind::Ident]
    );
    assert_eq!(result.tokens[0].text, "// hi");
    assert_eq!(result.tokens[0].span.start_byte, 0);
    assert_eq!(result.tokens[0].span.end_byte, 5);
    assert!(result.diagnostics.is_empty());
}

#[test]
fn comment_at_eof() {
    let result = out("// trailing");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::Comment);
    assert_eq!(result.tokens[0].text, "// trailing");
    assert!(result.diagnostics.is_empty());
}

#[test]
fn comment_includes_trailing_cr_before_lf() {
    let result = out("// x\r\nx");
    assert_eq!(result.tokens[0].kind, TokenKind::Comment);
    assert_eq!(result.tokens[0].text, "// x\r");
    assert_eq!(result.tokens[1].kind, TokenKind::Newline);
    assert_eq!(result.tokens[1].text, "\n");
    assert_eq!(result.tokens[1].span.start_byte, 5);
    assert_eq!(result.tokens[1].span.end_byte, 6);
}

#[test]
fn newline_lf() {
    let result = out("\n");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::Newline);
    assert_eq!(result.tokens[0].text, "\n");
    let span = &result.tokens[0].span;
    assert_eq!(span.start_byte, 0);
    assert_eq!(span.end_byte, 1);
    assert_eq!(span.start_line, 1);
    assert_eq!(span.start_col, 1);
    assert_eq!(span.end_line, 2);
    assert_eq!(span.end_col, 1);
}

#[test]
fn newline_crlf_is_single_token() {
    let result = out("\r\n");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::Newline);
    assert_eq!(result.tokens[0].text, "\r\n");
    let span = &result.tokens[0].span;
    assert_eq!(span.start_byte, 0);
    assert_eq!(span.end_byte, 2);
    assert_eq!(span.start_line, 1);
    assert_eq!(span.start_col, 1);
    assert_eq!(span.end_line, 2);
    assert_eq!(span.end_col, 1);
}

#[test]
fn whitespace_ignored() {
    let result = out(" \t\x0c foo \t");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::Ident);
    assert_eq!(result.tokens[0].text, "foo");
    assert_eq!(result.tokens[0].span.start_byte, 4);
    assert_eq!(result.tokens[0].span.end_byte, 7);
    assert_eq!(result.tokens[0].span.start_col, 5);
    assert_eq!(result.tokens[0].span.end_col, 8);
}

#[test]
fn non_ascii_diagnostic() {
    let result = lex(&[0xe9], "test.themis");
    assert!(result.tokens.is_empty());
    assert_eq!(result.diagnostics.len(), 1);
    let diag = &result.diagnostics[0];
    assert_eq!(diag.code, "SYN-NON-ASCII-CHARACTER");
    assert_eq!(diag.actual, "U+00E9 byte 0xE9");
    assert_eq!(diag.span.start_byte, 0);
    assert_eq!(diag.span.end_byte, 1);
    assert_eq!(diag.expected, vec!["ASCII character (0x00 to 0x7F)"]);
    assert_eq!(diag.constraints, vec!["source is ASCII-only"]);
}

#[test]
fn non_ascii_skipped_and_lexing_continues() {
    let result = lex(&[b'x', 0xe9, b' ', b'y'], "test.themis");
    assert_eq!(
        result.tokens.iter().map(|t| t.kind).collect::<Vec<_>>(),
        vec![TokenKind::Ident, TokenKind::Ident]
    );
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].code, "SYN-NON-ASCII-CHARACTER");
}

#[test]
fn non_ascii_inside_string_diagnosed() {
    let result = lex(&[b'"', 0xe9, b'"'], "test.themis");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::String);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].code, "SYN-NON-ASCII-CHARACTER");
}

#[test]
fn semicolon_disallowed() {
    let result = out(";x");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::Ident);
    assert_eq!(result.diagnostics.len(), 1);
    let diag = &result.diagnostics[0];
    assert_eq!(diag.code, "SYN-DISALLOWED-TOKEN");
    assert_eq!(diag.actual, ";");
    assert_eq!(diag.span.start_byte, 0);
    assert_eq!(diag.span.end_byte, 1);
    assert_eq!(diag.expected, vec!["( ) { } , : = -> . [ ] < >"]);
    assert_eq!(
        diag.constraints,
        vec!["13-token punctuation allowlist; angle brackets only in type position"]
    );
}

#[test]
fn backslash_outside_string_disallowed() {
    let result = out("\\");
    assert!(result.tokens.is_empty());
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].code, "SYN-DISALLOWED-TOKEN");
    assert_eq!(result.diagnostics[0].actual, "\\");
}

#[test]
fn various_disallowed_chars() {
    for ch in ['+', '*', '!', '?', '%', '\'', '~', '#', '@', '/'] {
        let source = ch.to_string();
        let result = out(&source);
        assert!(result.tokens.is_empty(), "char {ch} produced a token");
        assert_eq!(result.diagnostics.len(), 1, "diag count for {ch}");
        assert_eq!(result.diagnostics[0].code, "SYN-DISALLOWED-TOKEN");
        assert_eq!(result.diagnostics[0].actual, source);
    }
}

#[test]
fn invalid_escape_empty() {
    let result = out("\"u{}\"");
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].code, "SYN-INVALID-ESCAPE");
    assert_eq!(result.diagnostics[0].actual, "u{}");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::String);
}

#[test]
fn invalid_escape_lowercase_hex() {
    let result = out("\"u{12a}\"");
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].code, "SYN-INVALID-ESCAPE");
    assert_eq!(result.diagnostics[0].actual, "u{12a}");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::String);
}

#[test]
fn invalid_escape_leading_zero() {
    let result = out("\"u{000041}\"");
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].code, "SYN-INVALID-ESCAPE");
    assert_eq!(result.diagnostics[0].actual, "u{000041}");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::String);
}

#[test]
fn invalid_escape_out_of_range() {
    let result = out("\"u{110000}\"");
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].code, "SYN-INVALID-ESCAPE");
    assert_eq!(result.diagnostics[0].actual, "u{110000}");
}

#[test]
fn invalid_escape_surrogate() {
    let result = out("\"u{D800}\"");
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].code, "SYN-INVALID-ESCAPE");
    assert_eq!(result.diagnostics[0].actual, "u{D800}");
}

#[test]
fn invalid_escape_too_many_digits() {
    let result = out("\"u{1234567}\"");
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].code, "SYN-INVALID-ESCAPE");
    assert_eq!(result.diagnostics[0].actual, "u{1234567}");
}

#[test]
fn invalid_escape_non_hex() {
    let result = out("\"u{GG}\"");
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].code, "SYN-INVALID-ESCAPE");
    assert_eq!(result.diagnostics[0].actual, "u{GG}");
}

#[test]
fn invalid_escape_missing_close_brace() {
    let result = out("\"u{12\"");
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].code, "SYN-INVALID-ESCAPE");
    assert_eq!(result.diagnostics[0].actual, "u{12");
    assert_eq!(result.diagnostics[0].span.start_byte, 1);
    assert_eq!(result.diagnostics[0].span.end_byte, 5);
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::String);
}

#[test]
fn invalid_escape_raw_u_open_at_eof() {
    let result = out("\"u{");
    assert_eq!(result.tokens.len(), 0);
    assert_eq!(result.diagnostics.len(), 2);
    assert_eq!(result.diagnostics[0].code, "SYN-INVALID-ESCAPE");
    assert_eq!(result.diagnostics[0].actual, "u{");
    let remediation = result.diagnostics[0].remediation.as_ref().unwrap();
    assert_eq!(remediation.replacement, "u{75}{");
    assert_eq!(remediation.applicability, "MaybeIncorrect");
    assert_eq!(result.diagnostics[1].code, "SYN-UNTERMINATED-STRING");
    assert_eq!(result.diagnostics[1].actual, "EOF");
}

#[test]
fn invalid_escape_payload_fields() {
    let result = out("\"u{12a}\"");
    let diag = &result.diagnostics[0];
    assert_eq!(diag.schema_version, "1.2");
    assert_eq!(diag.severity, "error");
    assert_eq!(diag.category, "syntax");
    assert_eq!(
        diag.expected,
        vec![
            "a valid u{HEX} escape (uppercase hex, 1-6 digits, no leading zeros, Unicode scalar value)",
            "the encoded literal u{75}{",
        ]
    );
    assert_eq!(
        diag.constraints,
        vec![
            "string escape form DR-LDS-O03: printable ASCII 0x20..0x7E except double quote is literal; every other character is u{HEX} uppercase hex, 1-6 digits, no leading zeros, scalar value 0..10FFFF non-surrogate; literal u{ is u{75}{; no backslash escape",
        ]
    );
    assert!(diag.related.is_empty());
    assert!(diag.remediation.is_none());
}

#[test]
fn unterminated_string_at_eof() {
    let result = out("\"abc");
    assert!(result.tokens.is_empty());
    assert_eq!(result.diagnostics.len(), 1);
    let diag = &result.diagnostics[0];
    assert_eq!(diag.code, "SYN-UNTERMINATED-STRING");
    assert_eq!(diag.actual, "EOF");
    assert_eq!(diag.span.start_byte, 0);
    assert_eq!(diag.span.end_byte, 4);
    assert_eq!(diag.span.start_line, 1);
    assert_eq!(diag.span.start_col, 1);
    assert_eq!(diag.span.end_line, 1);
    assert_eq!(diag.span.end_col, 5);
    assert_eq!(
        diag.expected,
        vec!["closing double quote before end of line"]
    );
    assert_eq!(
        diag.constraints,
        vec!["string literal has no newline inside"]
    );
    let remediation = diag.remediation.as_ref().unwrap();
    assert_eq!(remediation.span.start_byte, 4);
    assert_eq!(remediation.span.end_byte, 4);
    assert_eq!(remediation.replacement, "\"");
    assert_eq!(remediation.applicability, "MaybeIncorrect");
}

#[test]
fn unterminated_string_at_newline() {
    let result = out("\"abc\n");
    assert_eq!(
        result.tokens.iter().map(|t| t.kind).collect::<Vec<_>>(),
        vec![TokenKind::Newline]
    );
    assert_eq!(result.diagnostics.len(), 1);
    let diag = &result.diagnostics[0];
    assert_eq!(diag.code, "SYN-UNTERMINATED-STRING");
    assert_eq!(diag.actual, "end of line inside string");
    assert_eq!(diag.span.start_byte, 0);
    assert_eq!(diag.span.end_byte, 4);
    assert_eq!(result.tokens[0].span.start_byte, 4);
    assert_eq!(result.tokens[0].span.end_byte, 5);
}

#[test]
fn unterminated_string_at_crlf() {
    let result = out("\"abc\r\n");
    assert_eq!(
        result.tokens.iter().map(|t| t.kind).collect::<Vec<_>>(),
        vec![TokenKind::Newline]
    );
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].code, "SYN-UNTERMINATED-STRING");
    assert_eq!(result.diagnostics[0].actual, "end of line inside string");
    assert_eq!(result.diagnostics[0].span.start_byte, 0);
    assert_eq!(result.diagnostics[0].span.end_byte, 4);
    assert_eq!(result.tokens[0].span.start_byte, 4);
    assert_eq!(result.tokens[0].span.end_byte, 6);
}

#[test]
fn control_byte_inside_string_is_invalid_escape() {
    let result = lex(b"\"\x09\"", "test.themis");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::String);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].code, "SYN-INVALID-ESCAPE");
    assert_eq!(result.diagnostics[0].actual, "byte 0x09");
    assert_eq!(result.diagnostics[0].span.start_byte, 1);
    assert_eq!(result.diagnostics[0].span.end_byte, 2);
}

#[test]
fn del_byte_inside_string_is_invalid_escape() {
    let result = lex(b"\"\x7f\"", "test.themis");
    assert_eq!(result.tokens.len(), 1);
    assert_eq!(result.tokens[0].kind, TokenKind::String);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].code, "SYN-INVALID-ESCAPE");
    assert_eq!(result.diagnostics[0].actual, "byte 0x7F");
}

#[test]
fn span_fixture_multiline() {
    let source = "module foo\n  id \"x\"\n";
    let result = out(source);
    assert!(result.diagnostics.is_empty());
    assert_eq!(result.tokens.len(), 6);

    let tokens = &result.tokens;
    assert_eq!(tokens[0].kind, TokenKind::Keyword);
    assert_eq!(tokens[0].text, "module");
    assert_eq!(tokens[0].span.file, "test.themis");
    assert_eq!(tokens[0].span.start_byte, 0);
    assert_eq!(tokens[0].span.end_byte, 6);
    assert_eq!(tokens[0].span.start_line, 1);
    assert_eq!(tokens[0].span.start_col, 1);
    assert_eq!(tokens[0].span.end_line, 1);
    assert_eq!(tokens[0].span.end_col, 7);

    assert_eq!(tokens[1].kind, TokenKind::Ident);
    assert_eq!(tokens[1].text, "foo");
    assert_eq!(tokens[1].span.start_byte, 7);
    assert_eq!(tokens[1].span.end_byte, 10);
    assert_eq!(tokens[1].span.start_line, 1);
    assert_eq!(tokens[1].span.start_col, 8);
    assert_eq!(tokens[1].span.end_line, 1);
    assert_eq!(tokens[1].span.end_col, 11);

    assert_eq!(tokens[2].kind, TokenKind::Newline);
    assert_eq!(tokens[2].span.start_byte, 10);
    assert_eq!(tokens[2].span.end_byte, 11);
    assert_eq!(tokens[2].span.start_line, 1);
    assert_eq!(tokens[2].span.start_col, 11);
    assert_eq!(tokens[2].span.end_line, 2);
    assert_eq!(tokens[2].span.end_col, 1);

    assert_eq!(tokens[3].kind, TokenKind::Keyword);
    assert_eq!(tokens[3].text, "id");
    assert_eq!(tokens[3].span.start_byte, 13);
    assert_eq!(tokens[3].span.end_byte, 15);
    assert_eq!(tokens[3].span.start_line, 2);
    assert_eq!(tokens[3].span.start_col, 3);
    assert_eq!(tokens[3].span.end_line, 2);
    assert_eq!(tokens[3].span.end_col, 5);

    assert_eq!(tokens[4].kind, TokenKind::String);
    assert_eq!(tokens[4].text, "\"x\"");
    assert_eq!(tokens[4].span.start_byte, 16);
    assert_eq!(tokens[4].span.end_byte, 19);
    assert_eq!(tokens[4].span.start_line, 2);
    assert_eq!(tokens[4].span.start_col, 6);
    assert_eq!(tokens[4].span.end_line, 2);
    assert_eq!(tokens[4].span.end_col, 9);

    assert_eq!(tokens[5].kind, TokenKind::Newline);
    assert_eq!(tokens[5].span.start_byte, 19);
    assert_eq!(tokens[5].span.end_byte, 20);
    assert_eq!(tokens[5].span.start_line, 2);
    assert_eq!(tokens[5].span.start_col, 9);
    assert_eq!(tokens[5].span.end_line, 3);
    assert_eq!(tokens[5].span.end_col, 1);
}

#[test]
fn deterministic_repeat_lex() {
    let source = "module m\n; \"u{12a}\" macro\n\"oops\n";
    let first = out(source);
    let second = out(source);
    assert_eq!(first.tokens, second.tokens);
    assert_eq!(first.diagnostics, second.diagnostics);
    assert!(!first.diagnostics.is_empty());
    for (a, b) in first.diagnostics.iter().zip(second.diagnostics.iter()) {
        assert_eq!(a.to_json(), b.to_json());
    }
}

#[test]
fn diagnostic_to_json_fields_and_no_newline() {
    let result = out("\"u{12a}\"\n");
    let diag = &result.diagnostics[0];
    let json = diag.to_json();
    assert!(json.contains("\"schema_version\":\"1.2\""));
    assert!(json.contains("\"code\":\"SYN-INVALID-ESCAPE\""));
    assert!(json.contains("\"severity\":\"error\""));
    assert!(json.contains("\"category\":\"syntax\""));
    assert!(json.contains("\"file\":\"test.themis\""));
    assert!(json.contains("\"start_col\":"));
    assert!(json.contains("\"end_col\":"));
    assert!(json.contains("\"rendered\":\"line 1:2: SYN-INVALID-ESCAPE: expected "));
    assert!(!json.contains('\n'));

    let actual_pos = json.find("\"actual\":").unwrap();
    let category_pos = json.find("\"category\":").unwrap();
    let code_pos = json.find("\"code\":").unwrap();
    let constraints_pos = json.find("\"constraints\":").unwrap();
    let expected_pos = json.find("\"expected\":").unwrap();
    let related_pos = json.find("\"related\":").unwrap();
    let remediation_pos = json.find("\"remediation\":").unwrap();
    let rendered_pos = json.find("\"rendered\":").unwrap();
    let schema_pos = json.find("\"schema_version\":").unwrap();
    let severity_pos = json.find("\"severity\":").unwrap();
    let span_pos = json.find("\"span\":").unwrap();
    let subject_pos = json.find("\"subject\":").unwrap();
    assert!(actual_pos < category_pos);
    assert!(category_pos < code_pos);
    assert!(code_pos < constraints_pos);
    assert!(constraints_pos < expected_pos);
    assert!(expected_pos < related_pos);
    assert!(related_pos < remediation_pos);
    assert!(remediation_pos < rendered_pos);
    assert!(rendered_pos < schema_pos);
    assert!(schema_pos < severity_pos);
    assert!(severity_pos < span_pos);
    assert!(span_pos < subject_pos);
    assert!(json.contains("\"subject\":null"));
}

#[test]
fn excluded_construct_payload_and_json() {
    let result = out("macro");
    let diag = &result.diagnostics[0];
    assert_eq!(
        diag.expected,
        vec!["no production accepts this word; identifiers cannot use it"]
    );
    assert_eq!(
        diag.constraints,
        vec!["reserved excluded-V1 word; excluded from IDENT and every keyword"]
    );
    assert_eq!(
        diag.rendered,
        "line 1:1: SYN-EXCLUDED-CONSTRUCT: expected no production accepts this word; identifiers cannot use it, found macro"
    );
    let json = diag.to_json();
    assert!(json.contains("\"code\":\"SYN-EXCLUDED-CONSTRUCT\""));
    assert!(json.contains("\"actual\":\"macro\""));
    assert!(json.contains("\"remediation\":null"));
    assert!(!json.contains('\n'));
}

#[test]
fn rendered_format_uses_start_line_and_col() {
    let result = out("x\n  ;");
    assert_eq!(result.diagnostics.len(), 1);
    let diag = &result.diagnostics[0];
    assert_eq!(diag.span.start_line, 2);
    assert_eq!(diag.span.start_col, 3);
    assert_eq!(
        diag.rendered,
        "line 2:3: SYN-DISALLOWED-TOKEN: expected ( ) { } , : = -> . [ ] < >, found ;"
    );
}

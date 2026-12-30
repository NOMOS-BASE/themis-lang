// SPDX-License-Identifier: Apache-2.0

use themis_lexer::{Diagnostic, Remediation, RemediationSpan, Span};

pub(crate) const CONSTRAINT_GRAMMAR: &str = "grammar C2 kw-record-delimited";

pub(crate) const EXPECTED_TYPE: [&str; 16] = [
    "Int",
    "Float",
    "Bool",
    "Text",
    "Bytes",
    "Unit",
    "Allocator",
    "IDENT",
    "(",
    "record",
    "array",
    "slice",
    "linear",
    "atomic",
    "borrow",
    "fn",
];

pub(crate) const EXPECTED_EXPR: [&str; 20] = [
    "INT", "FLOAT", "STRING", "true", "false", "unit", "IDENT", "(", "{", "array", "if", "match",
    "atomic", "load", "store", "cas", "dispatch", "not", "move", "borrow",
];

pub(crate) const EXPECTED_ITEM: [&str; 10] = [
    "fn",
    "record",
    "enum",
    "trait",
    "impl",
    "capability",
    "grant",
    "const",
    "export",
    "end",
];

pub(crate) const EXPECTED_TIER: [&str; 2] = ["seq", "relaxed"];

pub(crate) const EXPECTED_PATTERN: [&str; 6] = ["_", "IDENT", "INT", "STRING", "true", "false"];

pub(crate) fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

pub(crate) fn make_diagnostic(
    code: &str,
    span: Span,
    expected: Vec<String>,
    actual: String,
    constraints: Vec<String>,
    related: Vec<Span>,
    remediation: Option<Remediation>,
) -> Diagnostic {
    let rendered = format!(
        "line {}:{}: expected {}, found {}",
        span.start_line,
        span.start_col,
        expected.join(" or "),
        actual
    );
    Diagnostic {
        schema_version: "1.0".to_string(),
        code: code.to_string(),
        severity: "error".to_string(),
        category: "syntax".to_string(),
        span,
        expected,
        actual,
        constraints,
        related,
        remediation,
        rendered,
    }
}

pub(crate) fn remediation(span: &Span, replacement: &str, applicability: &str) -> Remediation {
    Remediation {
        span: RemediationSpan {
            start_byte: span.start_byte,
            end_byte: span.end_byte,
        },
        replacement: replacement.to_string(),
        applicability: applicability.to_string(),
    }
}

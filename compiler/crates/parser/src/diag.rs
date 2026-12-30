// SPDX-License-Identifier: Apache-2.0

use themis_lexer::{
    rendered_text, Diagnostic, Remediation, RemediationSpan, Span, DIAGNOSTIC_SCHEMA_VERSION,
};

pub(crate) const CONSTRAINT_GRAMMAR: &str = "grammar C2 kw-record-delimited";

pub(crate) const EXPECTED_TYPE: [&str; 21] = [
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
    "IDENT",
    "(",
    "record",
    "array",
    "slice",
    "linear",
    "atomic",
    "borrow",
    "capability",
    "fn",
    "static",
];

pub(crate) const EXPECTED_EXPR: [&str; 28] = [
    "INT",
    "FLOAT",
    "STRING",
    "true",
    "false",
    "unit",
    "none",
    "IDENT",
    "(",
    "{",
    "array",
    "if",
    "match",
    "atomic",
    "load",
    "store",
    "cas",
    "alloc",
    "dispatch",
    "attenuate",
    "convert_to",
    "panic",
    "not",
    "move",
    "borrow",
    "propagate",
    "termination",
    "static",
];

pub(crate) const EXPECTED_ITEM: [&str; 11] = [
    "fn",
    "record",
    "enum",
    "trait",
    "impl",
    "capability",
    "grant",
    "const",
    "export",
    "low_level",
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
    let rendered = rendered_text(code, &span, &expected, &actual);
    Diagnostic {
        schema_version: DIAGNOSTIC_SCHEMA_VERSION.to_string(),
        code: code.to_string(),
        severity: "error".to_string(),
        category: "syntax".to_string(),
        span,
        subject: None,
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

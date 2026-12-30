// SPDX-License-Identifier: Apache-2.0

use crate::tokens::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemediationSpan {
    pub start_byte: u64,
    pub end_byte: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remediation {
    pub span: RemediationSpan,
    pub replacement: String,
    pub applicability: String,
}

pub const DIAGNOSTIC_SCHEMA_VERSION: &str = "1.2";

/// The single TCTL rendered-text formula of diagnostics schema 1.1 (W0 section 1.4).
///
/// With a non-empty expected list:
/// `line <start_line>:<start_col>: <code>: expected <entries joined " or ">, found <actual>`
/// With an empty expected list:
/// `line <start_line>:<start_col>: <code>: found <actual>`
pub fn rendered_text(code: &str, span: &Span, expected: &[String], actual: &str) -> String {
    if expected.is_empty() {
        format!(
            "line {}:{}: {}: found {}",
            span.start_line, span.start_col, code, actual
        )
    } else {
        format!(
            "line {}:{}: {}: expected {}, found {}",
            span.start_line,
            span.start_col,
            code,
            expected.join(" or "),
            actual
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub schema_version: String,
    pub code: String,
    pub severity: String,
    pub category: String,
    pub span: Span,
    pub subject: Option<String>,
    pub expected: Vec<String>,
    pub actual: String,
    pub constraints: Vec<String>,
    pub related: Vec<Span>,
    pub remediation: Option<Remediation>,
    pub rendered: String,
}

impl Diagnostic {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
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

    pub fn to_json(&self) -> String {
        format!(
            "{{\"actual\":{},\"category\":{},\"code\":{},\"constraints\":{},\"expected\":{},\"related\":{},\"remediation\":{},\"rendered\":{},\"schema_version\":{},\"severity\":{},\"span\":{},\"subject\":{}}}",
            json_string(&self.actual),
            json_string(&self.category),
            json_string(&self.code),
            json_string_array(&self.constraints),
            json_string_array(&self.expected),
            json_span_array(&self.related),
            json_remediation(&self.remediation),
            json_string(&self.rendered),
            json_string(&self.schema_version),
            json_string(&self.severity),
            json_span(&self.span),
            json_optional_string(&self.subject)
        )
    }
}

fn json_optional_string(value: &Option<String>) -> String {
    match value {
        None => "null".to_string(),
        Some(value) => json_string(value),
    }
}

fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn json_string_array(values: &[String]) -> String {
    let mut out = String::from("[");
    for (index, value) in values.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&json_string(value));
    }
    out.push(']');
    out
}

fn json_span(span: &Span) -> String {
    format!(
        "{{\"end_byte\":{},\"end_col\":{},\"end_line\":{},\"file\":{},\"start_byte\":{},\"start_col\":{},\"start_line\":{}}}",
        span.end_byte,
        span.end_col,
        span.end_line,
        json_string(&span.file),
        span.start_byte,
        span.start_col,
        span.start_line
    )
}

fn json_span_array(spans: &[Span]) -> String {
    let mut out = String::from("[");
    for (index, span) in spans.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(&json_span(span));
    }
    out.push(']');
    out
}

fn json_remediation(remediation: &Option<Remediation>) -> String {
    match remediation {
        None => "null".to_string(),
        Some(rem) => format!(
            "{{\"applicability\":{},\"replacement\":{},\"span\":{{\"end_byte\":{},\"start_byte\":{}}}}}",
            json_string(&rem.applicability),
            json_string(&rem.replacement),
            rem.span.end_byte,
            rem.span.start_byte
        ),
    }
}

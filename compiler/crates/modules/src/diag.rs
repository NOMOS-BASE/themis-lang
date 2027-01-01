// SPDX-License-Identifier: Apache-2.0

//! Diagnostics emitted by the workspace module-graph driver.
//!
//! Codes are proposed `MOD-ERR-*` identifiers. They are intentionally kept in
//! this crate's own tests (`tests/imports`) and are NOT yet registered in
//! `spec/diagnostics/registry.json`; registering them (with a `module`
//! category) is a required follow-up before this feature can leave prototype
//! status. Existing V1 diagnostics and the legacy checker path are unchanged.

use themis_parser::{
    rendered_text, Diagnostic, Remediation, Span, DIAGNOSTIC_SCHEMA_VERSION,
};

/// Category used for module-resolution diagnostics. Existing registry
/// categories are closed; `type` keeps the record valid under the current
/// schema until a `module` category is registered.
pub const CATEGORY: &str = "type";

pub fn diagnostic(
    code: &str,
    span: &Span,
    expected: Vec<String>,
    actual: String,
    constraints: Vec<String>,
    related: Vec<Span>,
) -> Diagnostic {
    Diagnostic {
        schema_version: DIAGNOSTIC_SCHEMA_VERSION.to_string(),
        code: code.to_string(),
        severity: "error".to_string(),
        category: CATEGORY.to_string(),
        span: span.clone(),
        subject: None,
        expected: expected.clone(),
        actual: actual.clone(),
        constraints,
        related,
        remediation: None::<Remediation>,
        rendered: rendered_text(code, span, &expected, &actual),
    }
}

/// Span anchored at the first character of a file-level error (manifest or
/// module table errors that have no source token).
pub fn file_span(file: &str) -> Span {
    Span {
        file: file.to_string(),
        start_byte: 0,
        end_byte: 0,
        start_line: 1,
        start_col: 1,
        end_line: 1,
        end_col: 1,
    }
}

pub fn sort_diagnostics(diagnostics: &mut Vec<Diagnostic>) {
    diagnostics.sort_by(|left, right| {
        (
            &left.span.file,
            left.span.start_byte,
            left.span.end_byte,
            &left.code,
            &left.actual,
            &left.rendered,
        )
            .cmp(&(
                &right.span.file,
                right.span.start_byte,
                right.span.end_byte,
                &right.code,
                &right.actual,
                &right.rendered,
            ))
    });
    diagnostics.dedup();
}

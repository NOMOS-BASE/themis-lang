// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Deterministic recursive-descent parser for THEMIS grammar v0.0.23
//! (candidate C2 `kw-record-delimited`).
//!
//! Diagnostics use the D-12 JSON diagnostic shape of
//! `spec/grammar/diagnostics.md` section 1 (schema_version from
//! `DIAGNOSTIC_SCHEMA_VERSION`, category "syntax", `span` with start_col/end_col, mandatory `subject` key, `expected`
//! as a list, derived `rendered` by the shared TCTL `rendered_text` helper),
//! built from the same `Diagnostic` struct as `themis-lexer`.
//! The `themis-diag` crate remains the TIR-pipeline envelope; both emit
//! schema 1.1 JSON.

mod ast;
pub mod canonical;
mod diag;
pub mod json;
mod parser;
mod symbols;

pub use ast::*;
pub use canonical::canonical_text;
pub use json::{parse as parse_json, stringify as stringify_json, Json};
pub use parser::{parse_module, ParseResult, MAX_NESTING_DEPTH};
pub use symbols::{collect_symbols, symbols_to_json, Symbol, SymbolKind};
pub use themis_lexer::{
    rendered_text, Diagnostic, Remediation, RemediationSpan, Span, DIAGNOSTIC_SCHEMA_VERSION,
};

/// Decode a STRING token text including quotes: `u{HEX}` becomes the Unicode
/// scalar value, every other character is literal. Malformed or defensive
/// fallback pushes the character literally and never panics.
pub fn string_literal_value(raw: &str) -> String {
    let inner = raw.strip_prefix('"').unwrap_or(raw);
    let inner = inner.strip_suffix('"').unwrap_or(inner);
    let mut chars = inner.chars();
    let mut out = String::new();
    while let Some(ch) = chars.next() {
        if ch == 'u' && chars.clone().next() == Some('{') {
            let mut look = chars.clone();
            look.next();
            let mut hex = String::new();
            let mut closed = false;
            for next in look {
                if next == '}' {
                    closed = true;
                    break;
                }
                if next.is_ascii_hexdigit() {
                    hex.push(next);
                } else {
                    break;
                }
            }
            if closed && !hex.is_empty() && hex.len() <= 6 {
                if let Ok(value) = u32::from_str_radix(&hex, 16) {
                    if let Some(decoded) = char::from_u32(value) {
                        out.push(decoded);
                        for _ in 0..(hex.len() + 2) {
                            chars.next();
                        }
                        continue;
                    }
                }
            }
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn string_literal_plain_and_escaped() {
        assert_eq!(
            string_literal_value("\"themis.demo.core\""),
            "themis.demo.core"
        );
        assert_eq!(string_literal_value("\"a u{2E} b\""), "a . b");
        assert_eq!(string_literal_value("\"u{75}{\""), "u{");
    }

    #[test]
    fn string_literal_malformed_never_panics() {
        assert_eq!(string_literal_value("\"u{ZZ}\""), "u{ZZ}");
        assert_eq!(string_literal_value("\"u{110000}\""), "u{110000}");
        assert_eq!(string_literal_value("\"u{D800}\""), "u{D800}");
        assert_eq!(string_literal_value("\"unterminated"), "unterminated");
    }
}

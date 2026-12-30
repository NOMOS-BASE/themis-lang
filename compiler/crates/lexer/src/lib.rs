// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Deterministic lexer for THEMIS grammar v0.0.23 (candidate C2 kw-record-delimited).
//!
//! Diagnostics use the D-12 JSON diagnostic shape of `spec/grammar/diagnostics.md`
//! section 1 (schema_version from `DIAGNOSTIC_SCHEMA_VERSION`, category "syntax", `span` with start_col/end_col,
//! mandatory `subject` key (null when there is no symbol subject), `expected` as a
//! list, derived `rendered` by the single TCTL formula `rendered_text`). The
//! `themis-diag` crate remains the TIR-pipeline envelope (its own `Diagnostic`
//! type); both emit schema 1.1 JSON.
//!
//! SYN codes used, exact names from diagnostics.md v0.0.23:
//! - SYN-NON-ASCII-CHARACTER (byte 0x80..=0xFF)
//! - SYN-DISALLOWED-TOKEN (character outside the 13-token punctuation allowlist)
//! - SYN-EXCLUDED-CONSTRUCT (one of the 18 reserved excluded words; no token emitted)
//! - SYN-INVALID-ESCAPE (malformed u{...} escape, raw u{, control byte inside string)
//! - SYN-UNTERMINATED-STRING (end of line or EOF inside a string literal)
//!
//! SYN-INVALID-ESCAPE payload fields emitted: `span` (the escape text as written),
//! `expected` (2 entries: valid u{HEX} escape, encoded literal u{75}{), `actual`
//! (escape text as written), `constraints` (DR-LDS-O03 string escape rule),
//! `related` (empty), `remediation` (`None`; `Some` with replacement `u{75}{` and
//! applicability `MaybeIncorrect` for a raw `u{`).
//!
//! Deliberately skipped (ponytail): decoding a string literal to its scalar-value
//! text, and any parser-level position rules (e.g. `<`/`>` only in type position).

mod diagnostic;
mod lexer;
mod tokens;

pub use diagnostic::{
    rendered_text, Diagnostic, Remediation, RemediationSpan, DIAGNOSTIC_SCHEMA_VERSION,
};
pub use lexer::lex;
pub use tokens::{LexOutput, Span, Token, TokenKind};

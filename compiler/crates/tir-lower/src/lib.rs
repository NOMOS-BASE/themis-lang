// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! `themis-tir-lower`: deterministic lowering of a checked THEMIS module (the
//! typed ANS model) to a TIR v0.0.7 document, validated by `themis-tir` and
//! hashed with the `tir_hash` pipeline.
//!
//! Lowering rules and the CFG-shape table are documented in README.md.

mod lower;
pub mod print;
mod types;

pub use print::tir_to_ans;

use themis_parser::{canonical_text, parse_module, Diagnostic, Module};
use themis_tir::{
    canonical_json, sha256_hex, tir_hash_record, validate_document, DigestRecord, Value,
};
use themis_typeck::{
    check_module_typed, check_sources_with_profile, parse_build_profile, SpecializationEntry,
    TypedModule,
};

#[cfg(test)]
mod tests;

/// Result of one lowering attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LowerOutcome {
    /// True only when parsing, type checking, lowering, validation and hashing
    /// all succeeded.
    pub ok: bool,
    /// Diagnostics from parsing or type checking; empty on success. Returned
    /// verbatim from the checker when checking failed.
    pub diagnostics: Vec<Diagnostic>,
    /// Parsed TIR document (a `themis_tir::Value`) on success.
    pub tir: Option<Value>,
    /// Canonical JCS review projection of `tir` (single line, no trailing
    /// newline) on success.
    pub tir_json: Option<String>,
    /// `tir_hash` digest record on success.
    pub digest: Option<DigestRecord>,
    /// Internal lowering/schema error (CLI maps it to exit code 2). Never set
    /// together with `tir`.
    pub internal_error: Option<String>,
}

impl LowerOutcome {
    fn parse_failure(diagnostics: Vec<Diagnostic>) -> LowerOutcome {
        LowerOutcome {
            ok: false,
            diagnostics,
            tir: None,
            tir_json: None,
            digest: None,
            internal_error: None,
        }
    }

    fn internal(message: String) -> LowerOutcome {
        LowerOutcome {
            ok: false,
            diagnostics: Vec::new(),
            tir: None,
            tir_json: None,
            digest: None,
            internal_error: Some(message),
        }
    }
}

/// Lower a parsed module. The default `source_revision` is
/// `"sha256:" + sha256_hex(canonical_text(module) bytes)` because the raw
/// source bytes are not available from a bare `Module`; use `lower_source` or
/// `lower_module_with_revision` when the original source text is known.
pub fn lower_module(module: &Module) -> LowerOutcome {
    let revision = format!("sha256:{}", sha256_hex(canonical_text(module).as_bytes()));
    lower_module_with_revision(module, &revision)
}

/// Lower a parsed module with an explicit `source_revision`.
pub fn lower_module_with_revision(module: &Module, source_revision: &str) -> LowerOutcome {
    if source_revision.is_empty() {
        return LowerOutcome::internal("source_revision must be non-empty".to_string());
    }
    let module = themis_parser::normalize_exported_types(module);
    let checked = check_module_typed(&module);
    if !checked.result.ok {
        return LowerOutcome::parse_failure(checked.result.diagnostics);
    }
    let typed = match checked.typed {
        Some(typed) => typed,
        None => {
            return LowerOutcome::internal(
                "type checker reported ok but produced no typed model".to_string(),
            )
        }
    };
    finish_lowering(
        &typed,
        &module,
        source_revision,
        checked.result.compile_time_budgets,
        checked.result.monomorphization_caps,
        &checked.result.specializations,
    )
}

/// Parse and lower one source file. On success with no explicit revision the
/// `source_revision` is `"sha256:" + sha256_hex(source bytes)`.
pub fn lower_source(file: &str, source: &str, source_revision: Option<&str>) -> LowerOutcome {
    lower_source_with_profile(file, source, source_revision, None)
}

/// Like `lower_source`, with an optional build profile `(file, text)`.
///
/// `themis-typeck` exposes the typed model API only under the default build
/// profile. When a profile is given, the checker is run with that profile for
/// diagnostics, budgets and specialization metadata; the typed model from the
/// default-profile check supplies functions and declarations. Both checks must
/// succeed for lowering to proceed.
pub fn lower_source_with_profile(
    file: &str,
    source: &str,
    source_revision: Option<&str>,
    profile: Option<(&str, &str)>,
) -> LowerOutcome {
    let parsed = parse_module(source.as_bytes(), file);
    let module = match parsed.module {
        Some(module) if parsed.ok && parsed.diagnostics.is_empty() => module,
        _ => return LowerOutcome::parse_failure(parsed.diagnostics),
    };
    let module = themis_parser::normalize_exported_types(&module);
    let revision = match source_revision {
        Some(value) => {
            if value.is_empty() {
                return LowerOutcome::internal("source_revision must be non-empty".to_string());
            }
            value.to_string()
        }
        None => format!("sha256:{}", sha256_hex(source.as_bytes())),
    };

    let checked = check_module_typed(&module);
    let Some((profile_file, profile_text)) = profile else {
        if !checked.result.ok {
            return LowerOutcome::parse_failure(checked.result.diagnostics);
        }
        let typed = match checked.typed {
            Some(typed) => typed,
            None => {
                return LowerOutcome::internal(
                    "type checker reported ok but produced no typed model".to_string(),
                )
            }
        };
        return finish_lowering(
            &typed,
            &module,
            &revision,
            checked.result.compile_time_budgets,
            checked.result.monomorphization_caps,
            &checked.result.specializations,
        );
    };

    let parsed_profile = match parse_build_profile(profile_file, profile_text) {
        Ok(profile) => profile,
        Err(diagnostics) => {
            let mut outcome = LowerOutcome::parse_failure(diagnostics);
            outcome.internal_error = Some("invalid build profile".to_string());
            return outcome;
        }
    };
    let _ = parsed_profile;
    let profiled = check_sources_with_profile(
        &[(file.to_string(), source.to_string())],
        Some((profile_file, profile_text)),
    );
    if !profiled.ok {
        return LowerOutcome::parse_failure(profiled.diagnostics);
    }
    if !checked.result.ok {
        return LowerOutcome::parse_failure(checked.result.diagnostics);
    }
    let typed = match checked.typed {
        Some(typed) => typed,
        None => {
            return LowerOutcome::internal(
                "type checker reported ok but produced no typed model".to_string(),
            )
        }
    };
    finish_lowering(
        &typed,
        &module,
        &revision,
        profiled.compile_time_budgets,
        profiled.monomorphization_caps,
        &profiled.specializations,
    )
}

fn finish_lowering(
    typed: &TypedModule,
    module: &Module,
    source_revision: &str,
    budgets: themis_typeck::CompileTimeBudgets,
    caps: themis_typeck::MonomorphizationCaps,
    specializations: &[SpecializationEntry],
) -> LowerOutcome {
    // Post-V1 syntax that has no V1 TIR semantics is rejected up front with a
    // clear error instead of being lowered after the typed model dropped the
    // construct (e.g. handler clauses or detached-task lifetimes).
    if let Some(construct) = lower::unsupported_post_v1_construct(module) {
        return LowerOutcome::internal(format!(
            "unsupported post-V1 construct in V1 TIR lowering: {construct}"
        ));
    }
    let document = match lower::lower_typed(
        typed,
        module,
        source_revision,
        budgets,
        caps,
        specializations,
    ) {
        Ok(document) => document,
        Err(message) => return LowerOutcome::internal(message),
    };
    let errors = validate_document(&document);
    if let Some(first) = errors.first() {
        let mut message = format!(
            "lowered document failed themis-tir validation ({} error(s)): {} {}: {}",
            errors.len(),
            first.code.as_str(),
            first.path,
            first.message
        );
        if errors.len() > 1 {
            let second = &errors[1];
            message.push_str(&format!(
                "; plus {} {}: {}",
                second.code.as_str(),
                second.path,
                second.message
            ));
        }
        return LowerOutcome::internal(message);
    }
    let tir_json = match canonical_json(&document) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => text,
            Err(error) => {
                return LowerOutcome::internal(format!(
                    "canonical JSON projection is not UTF-8: {}",
                    error
                ))
            }
        },
        Err(error) => {
            return LowerOutcome::internal(format!("canonical JSON rendering failed: {}", error))
        }
    };
    let digest = match tir_hash_record(&document) {
        Ok(digest) => digest,
        Err(error) => return LowerOutcome::internal(format!("tir_hash failed: {}", error)),
    };
    LowerOutcome {
        ok: true,
        diagnostics: Vec::new(),
        tir: Some(document),
        tir_json: Some(tir_json),
        digest: Some(digest),
        internal_error: None,
    }
}

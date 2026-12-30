// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Type checker for THEMIS V1 (Stage A / WP-04 part 1).

use std::collections::BTreeSet;

use themis_parser::Diagnostic;

mod call;
mod check;
mod diag;
mod expr;
mod infer;
mod json;
mod pattern;
mod resolve;
mod sig;
mod stmt;
pub mod ty;
mod tyresolve;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_positive;

pub use json::document_json;
pub use ty::{type_text, Prim, Ty};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleInfo {
    pub generation_id: String,
    pub module_id: String,
    pub module_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckResult {
    pub ok: bool,
    pub diagnostics: Vec<Diagnostic>,
    pub diagnostic_codes: Vec<String>,
    pub modules: Vec<ModuleInfo>,
}

pub fn check_source(file: &str, source: &str) -> CheckResult {
    let parsed = themis_parser::parse_module(source.as_bytes(), file);
    if !parsed.ok {
        return finalize(parsed.diagnostics, Vec::new());
    }
    match parsed.module {
        Some(module) => check_module(&module),
        None => finalize(parsed.diagnostics, Vec::new()),
    }
}

pub fn check_module(module: &themis_parser::Module) -> CheckResult {
    check::check_module_impl(module)
}

pub(crate) fn finalize(mut diagnostics: Vec<Diagnostic>, modules: Vec<ModuleInfo>) -> CheckResult {
    diagnostics.sort_by(|left, right| {
        (left.span.start_byte, left.span.end_byte, &left.code).cmp(&(
            right.span.start_byte,
            right.span.end_byte,
            &right.code,
        ))
    });
    diagnostics.dedup();
    let codes: BTreeSet<String> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code.clone())
        .collect();
    CheckResult {
        ok: diagnostics.is_empty(),
        diagnostic_codes: codes.into_iter().collect(),
        diagnostics,
        modules,
    }
}

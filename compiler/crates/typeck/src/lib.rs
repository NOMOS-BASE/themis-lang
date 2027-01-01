// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! Type checker for THEMIS V1 (Stage A / WP-04).

use std::collections::BTreeSet;

use themis_parser::Module;

mod borrow;
pub mod budget;
mod builtins;
mod call;
mod capability;
mod check;
pub mod coherence;
mod concurrency;
mod consteval;
mod diag;
mod effects;
mod error_model;
mod expr;
mod ifc;
mod infer;
mod json;
mod mono;
mod ownership;
mod pattern;
mod refinement;
mod region;
mod resolve;
mod scope;
mod sig;
mod specialization;
mod stmt;
pub mod ty;
pub mod typed;
mod tyresolve;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_b6;
#[cfg(test)]
mod tests_b7;
#[cfg(test)]
mod tests_b8;
#[cfg(test)]
mod tests_budget;
#[cfg(test)]
mod tests_builtins;
#[cfg(test)]
mod tests_coherence;
#[cfg(test)]
mod tests_mono;
#[cfg(test)]
mod tests_ownership;
#[cfg(test)]
mod tests_positive;
#[cfg(test)]
mod tests_typed;

#[cfg(test)]
mod tests_wp27;

pub use budget::{
    parse_build_profile, BuildProfile, CompileTimeBudgets, ConstValue, Limit, LimitSource,
    MonomorphizationCaps,
};
pub use coherence::{check_generation_coherence, ImplHead};
pub use json::document_json;
pub use mono::SpecializationEntry;
pub use themis_parser::{rendered_text, Diagnostic};
pub use ty::{type_text, Prim, Ty};
pub use typed::{
    check_module_typed, TypedArm, TypedAttenuation, TypedBindingKind, TypedCallTarget,
    TypedCapabilityDecl, TypedCapabilityGrant, TypedCapabilityValue, TypedCarrierConstructor,
    TypedCheck, TypedConversion, TypedConversionRelation, TypedCoverage, TypedDeclaration,
    TypedDeclarationKind, TypedErrorPathCoverage, TypedExpr, TypedExprExt, TypedExprKind,
    TypedFailurePath, TypedFieldInit, TypedFieldPattern, TypedFnBody, TypedFunction,
    TypedGenericParam, TypedIdentTarget, TypedModule, TypedPanicSite, TypedParam, TypedPattern,
    TypedPatternKind, TypedPlace, TypedPlaceBinding, TypedPlaceStep, TypedPropagation, TypedStmt,
    TypedStmtKind, TypedTimeoutClause, TypedTraitMethod, TypedTypeInstantiation,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleInfo {
    pub generation_id: String,
    pub module_id: String,
    pub module_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplSelectionEntry {
    pub for_type: String,
    pub generation_id: String,
    pub impl_id: String,
    pub module_id: String,
    pub trait_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckResult {
    pub ok: bool,
    pub diagnostics: Vec<Diagnostic>,
    pub diagnostic_codes: Vec<String>,
    pub modules: Vec<ModuleInfo>,
    pub impl_selection: Vec<ImplSelectionEntry>,
    pub compile_time_budgets: CompileTimeBudgets,
    pub monomorphization_caps: MonomorphizationCaps,
    pub specializations: Vec<SpecializationEntry>,
}

pub fn check_build(modules: &[(String, Module)]) -> CheckResult {
    check::check_build_impl(modules, BuildProfile::default())
}

pub fn check_sources(sources: &[(String, String)]) -> CheckResult {
    check_sources_with_profile(sources, None)
}

pub fn check_sources_with_profile(
    sources: &[(String, String)],
    profile: Option<(&str, &str)>,
) -> CheckResult {
    let build_profile = match profile {
        Some((file, text)) => match parse_build_profile(file, text) {
            Ok(profile) => profile,
            Err(diagnostics) => {
                return finalize(
                    diagnostics,
                    Vec::new(),
                    Vec::new(),
                    CompileTimeBudgets::default(),
                    MonomorphizationCaps::default(),
                    Vec::new(),
                );
            }
        },
        None => BuildProfile::default(),
    };
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let mut parsed_pairs: Vec<(String, Module)> = Vec::new();
    let mut failed = false;
    for (file, source) in sources.iter() {
        let parsed = themis_parser::parse_module(source.as_bytes(), file);
        diagnostics.extend(parsed.diagnostics.iter().cloned());
        match parsed.module {
            Some(module) if parsed.ok && parsed.diagnostics.is_empty() => {
                parsed_pairs.push((file.clone(), module));
            }
            _ => failed = true,
        }
    }
    if failed || !diagnostics.is_empty() {
        return finalize(
            diagnostics,
            Vec::new(),
            Vec::new(),
            build_profile.budgets,
            build_profile.caps,
            Vec::new(),
        );
    }
    check::check_build_impl(&parsed_pairs, build_profile)
}

pub fn check_source(file: &str, source: &str) -> CheckResult {
    check_source_with_profile(file, source, None)
}

pub fn check_source_with_profile(
    file: &str,
    source: &str,
    profile: Option<(&str, &str)>,
) -> CheckResult {
    check_sources_with_profile(&[(file.to_string(), source.to_string())], profile)
}

pub fn check_module(module: &Module) -> CheckResult {
    check_build(&[(String::new(), module.clone())])
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn finalize(
    mut diagnostics: Vec<Diagnostic>,
    mut modules: Vec<ModuleInfo>,
    mut impl_selection: Vec<ImplSelectionEntry>,
    compile_time_budgets: CompileTimeBudgets,
    monomorphization_caps: MonomorphizationCaps,
    mut specializations: Vec<SpecializationEntry>,
) -> CheckResult {
    diagnostics.sort_by(|left, right| {
        (
            &left.span.file,
            left.span.start_byte,
            left.span.end_byte,
            &left.code,
        )
            .cmp(&(
                &right.span.file,
                right.span.start_byte,
                right.span.end_byte,
                &right.code,
            ))
    });
    diagnostics.dedup();
    modules.sort_by(|left, right| {
        (&left.module_id, &left.generation_id, &left.module_name).cmp(&(
            &right.module_id,
            &right.generation_id,
            &right.module_name,
        ))
    });
    impl_selection.sort_by(|left, right| {
        (&left.trait_name, &left.for_type, &left.impl_id).cmp(&(
            &right.trait_name,
            &right.for_type,
            &right.impl_id,
        ))
    });
    impl_selection.dedup();
    specializations.sort_by(|left, right| left.identity.cmp(&right.identity));
    specializations.dedup_by(|left, right| left.identity == right.identity);
    let codes: BTreeSet<String> = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code.clone())
        .collect();
    CheckResult {
        ok: diagnostics.is_empty(),
        diagnostic_codes: codes.into_iter().collect(),
        diagnostics,
        modules,
        impl_selection,
        compile_time_budgets,
        monomorphization_caps,
        specializations,
    }
}

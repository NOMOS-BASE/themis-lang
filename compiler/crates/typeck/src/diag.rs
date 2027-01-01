// SPDX-License-Identifier: Apache-2.0

#![allow(dead_code)]

use themis_parser::{Diagnostic, Span};

pub(crate) const C_UNKNOWN_NAME: &str = "TYP-UNKNOWN-NAME";
pub(crate) const C_UNKNOWN_TYPE: &str = "TYP-UNKNOWN-TYPE";
pub(crate) const C_ARITY_MISMATCH: &str = "TYP-ARITY-MISMATCH";
pub(crate) const C_MISMATCH: &str = "TYP-MISMATCH";
pub(crate) const C_CONFLICTING_INFERENCE: &str = "TYP-CONFLICTING-INFERENCE";
pub(crate) const C_UNRESOLVED_INFERENCE: &str = "TYP-UNRESOLVED-INFERENCE";
pub(crate) const C_DUPLICATE_DECL: &str = "TYP-DUPLICATE-DECL";
pub(crate) const C_UNKNOWN_FIELD: &str = "TYP-UNKNOWN-FIELD";
pub(crate) const C_MISSING_FIELD: &str = "TYP-MISSING-FIELD";
pub(crate) const C_RETURN_MISMATCH: &str = "TYP-RETURN-MISMATCH";
pub(crate) const C_NOT_CALLABLE: &str = "TYP-NOT-CALLABLE";
pub(crate) const C_OPERATOR_MISMATCH: &str = "TYP-OPERATOR-MISMATCH";
pub(crate) const C_PATTERN_MISMATCH: &str = "TYP-PATTERN-MISMATCH";
pub(crate) const C_NON_EXHAUSTIVE_MATCH: &str = "TYP-NON-EXHAUSTIVE-MATCH";
pub(crate) const C_IMMUTABLE_ASSIGN: &str = "TYP-IMMUTABLE-ASSIGN";
pub(crate) const C_TRAIT_BOUND_NOT_SATISFIED: &str = "TYP-TRAIT-BOUND-NOT-SATISFIED";
pub(crate) const C_EXPORT_INVALID: &str = "TYP-EXPORT-INVALID";
pub(crate) const C_ARRAY_SIZE: &str = "TYP-ARRAY-SIZE";
pub(crate) const C_IMPL_SIGNATURE_MISMATCH: &str = "TYP-IMPL-SIGNATURE-MISMATCH";
pub(crate) const C_NOT_CONSTANT: &str = "TYP-NOT-CONSTANT";

/// Stage B ownership codes (registry version 0.0.4, category `ownership`).
/// Kept out of `ALL_CODES`, which is asserted to list exactly the 20 `TYP-*`
/// type-category codes.
pub(crate) const C_OWN_USE_AFTER_MOVE: &str = "OWN-USE-AFTER-MOVE";
pub(crate) const C_OWN_MOVE_OF_BORROWED: &str = "OWN-MOVE-OF-BORROWED";
pub(crate) const C_OWN_LINEAR_DUPLICATE: &str = "OWN-LINEAR-DUPLICATE";
pub(crate) const C_OWN_LINEAR_LEAK: &str = "OWN-LINEAR-LEAK";
pub(crate) const C_OWN_UNINITIALIZED_USE: &str = "OWN-UNINITIALIZED-USE";

/// Stage B region/arena escape codes (registry version 0.0.4, category `region`).
pub(crate) const C_RGN_ESCAPE: &str = "RGN-ESCAPE";
pub(crate) const C_RGN_ALLOCATOR_MISMATCH: &str = "RGN-ALLOCATOR-MISMATCH";
pub(crate) const C_RGN_RELEASE_LIVE_VALUE: &str = "RGN-RELEASE-LIVE-VALUE";
pub(crate) const C_RGN_GENERATION_EXPIRED: &str = "RGN-GENERATION-EXPIRED";

/// Stage B scope/task/cancel and data-race codes (category `scope`).
pub(crate) const C_SCP_DATA_RACE: &str = "SCP-DATA-RACE";
pub(crate) const C_SCP_JOIN_ESCAPE: &str = "SCP-JOIN-ESCAPE";
pub(crate) const C_SCP_TASK_ESCAPE: &str = "SCP-TASK-ESCAPE";
pub(crate) const C_SCP_CANCEL_MISUSE: &str = "SCP-CANCEL-MISUSE";

pub(crate) const C_ORPHAN: &str = "COH-ORPHAN";
pub(crate) const C_OVERLAP: &str = "COH-OVERLAP";
pub(crate) const C_GEN_OVERLAP: &str = "COH-GEN-OVERLAP";

pub(crate) const C_BUDGET_CYCLE: &str = "BUDGET-CYCLE";
pub(crate) const C_BUDGET_DEPTH_LIMIT: &str = "BUDGET-DEPTH-LIMIT";
pub(crate) const C_BUDGET_TYPE_LENGTH_LIMIT: &str = "BUDGET-TYPE-LENGTH-LIMIT";
pub(crate) const C_BUDGET_FUEL_LIMIT: &str = "BUDGET-FUEL-LIMIT";
pub(crate) const C_BUDGET_OVERRIDE_UNBOUNDED: &str = "BUDGET-OVERRIDE-UNBOUNDED";
pub(crate) const C_MONO_OVERRIDE_UNBOUNDED: &str = "MONO-OVERRIDE-UNBOUNDED";
pub(crate) const C_MONO_DEPTH_LIMIT: &str = "MONO-DEPTH-LIMIT";
pub(crate) const C_MONO_SPEC_LIMIT: &str = "MONO-SPEC-LIMIT";
pub(crate) const C_MONO_SIZE_LIMIT: &str = "MONO-SIZE-LIMIT";
pub(crate) const C_MONO_CYCLE: &str = "MONO-CYCLE";

pub(crate) const C_EFX_OUTSIDE_SET: &str = "EFX-OUTSIDE-SET";
pub(crate) const C_CAP_ABSENT: &str = "CAP-ABSENT";
pub(crate) const C_CAP_RIGHT_ABSENT: &str = "CAP-RIGHT-ABSENT";
pub(crate) const C_CAP_RIGHTS_WIDEN: &str = "CAP-RIGHTS-WIDEN";
pub(crate) const C_CAP_UNTRACEABLE_PARENT: &str = "CAP-UNTRACEABLE-PARENT";
pub(crate) const C_CAP_DERIVED_NON_ATTENUABLE: &str = "CAP-DERIVED-NON-ATTENUABLE";
pub(crate) const C_CAP_SCOPE_ESCAPE: &str = "CAP-SCOPE-ESCAPE";
pub(crate) const C_CAP_ANALYSIS_PARTIAL: &str = "CAP-ANALYSIS-PARTIAL";
pub(crate) const C_EFX_ANALYSIS_PARTIAL: &str = "EFX-ANALYSIS-PARTIAL";
/// Stage B WP-09 error-model codes (registry 0.0.4, category `error`).
pub(crate) const C_ERR_PROPAGATE_OPERAND: &str = "ERR-PROPAGATE-OPERAND";
pub(crate) const C_ERR_PROPAGATE_RETURN_MISMATCH: &str = "ERR-PROPAGATE-RETURN-MISMATCH";
pub(crate) const C_ERR_CONVERSION_MISSING: &str = "ERR-CONVERSION-MISSING";
pub(crate) const C_ERR_CONVERSION_AMBIGUOUS: &str = "ERR-CONVERSION-AMBIGUOUS";
pub(crate) const C_ERR_CONVERSION_BLANKET: &str = "ERR-CONVERSION-BLANKET";
pub(crate) const C_ERR_CONVERSION_CHAIN: &str = "ERR-CONVERSION-CHAIN";
pub(crate) const C_ERR_CONVERSION_NOT_FAILURE_PATH: &str = "ERR-CONVERSION-NOT-FAILURE-PATH";
pub(crate) const C_ERR_PANIC_LIVE_LINEAR: &str = "ERR-PANIC-LIVE-LINEAR";
pub(crate) const C_ERR_PANIC_LIVE_CAPABILITY: &str = "ERR-PANIC-LIVE-CAPABILITY";
pub(crate) const C_ERR_PANIC_BOUNDARY_MIX: &str = "ERR-PANIC-BOUNDARY-MIX";
pub(crate) const C_ERR_PANIC_IMPLICIT_UNWIND: &str = "ERR-PANIC-IMPLICIT-UNWIND";
pub(crate) const C_ERR_RUNTIME_CHECK_UNATTRIBUTED: &str = "ERR-RUNTIME-CHECK-UNATTRIBUTED";
pub(crate) const CAT_ERROR: &str = "error";
pub(crate) const CAT_CAPABILITY: &str = "capability";
pub(crate) const CAT_EFFECT: &str = "effect";

pub(crate) const ALL_CODES: [&str; 20] = [
    C_UNKNOWN_NAME,
    C_UNKNOWN_TYPE,
    C_ARITY_MISMATCH,
    C_MISMATCH,
    C_CONFLICTING_INFERENCE,
    C_UNRESOLVED_INFERENCE,
    C_DUPLICATE_DECL,
    C_UNKNOWN_FIELD,
    C_MISSING_FIELD,
    C_RETURN_MISMATCH,
    C_NOT_CALLABLE,
    C_OPERATOR_MISMATCH,
    C_PATTERN_MISMATCH,
    C_NON_EXHAUSTIVE_MATCH,
    C_IMMUTABLE_ASSIGN,
    C_TRAIT_BOUND_NOT_SATISFIED,
    C_EXPORT_INVALID,
    C_ARRAY_SIZE,
    C_IMPL_SIGNATURE_MISMATCH,
    C_NOT_CONSTANT,
];

pub(crate) fn make(
    code: &str,
    span: &Span,
    expected: Vec<String>,
    actual: String,
    constraints: Vec<String>,
    related: Vec<Span>,
) -> Diagnostic {
    make_in(code, "type", span, expected, actual, constraints, related)
}

pub(crate) fn make_in(
    code: &str,
    category: &str,
    span: &Span,
    expected: Vec<String>,
    actual: String,
    constraints: Vec<String>,
    related: Vec<Span>,
) -> Diagnostic {
    let rendered = themis_parser::rendered_text(code, span, &expected, &actual);
    Diagnostic {
        schema_version: themis_parser::DIAGNOSTIC_SCHEMA_VERSION.to_string(),
        code: code.to_string(),
        severity: "error".to_string(),
        category: category.to_string(),
        span: span.clone(),
        subject: None,
        expected,
        actual,
        constraints,
        related,
        remediation: None,
        rendered,
    }
}

pub(crate) fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

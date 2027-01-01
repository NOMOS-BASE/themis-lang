// SPDX-License-Identifier: Apache-2.0

//! Borrow and lifetime checks for DR-LDS-O05 (named lifetime/region parameters,
//! narrow mechanical elision) and the borrow half of LDS 6.2.
//!
//! Lifetime codes used here (registry version 0.0.4, schema 1.2):
//! - `BRW-LIFETIME-MISMATCH` (category `borrow`) for an undeclared lifetime
//!   name on a reference and for a missing/ambiguous output lifetime that no
//!   restricted elision case discharges. The registry lists the parser-owned
//!   signature codes `SYN-LIFETIME-UNDECLARED` / `SYN-MISSING-LIFETIME-PARAM` /
//!   `SYN-AMBIGUOUS-LIFETIME` (category `syntax`) for the same source
//!   situations; the parser in this tree only parses the forms, so the
//!   signature check lives in typeck and reports the borrow-category lifetime
//!   code.
//! - `BRW-DANGLING-REFERENCE` (category `borrow`) for a reference that outlives
//!   the storage of the borrowed value.
//!
//! Elision decision (DR-LDS-O05): the surface grammar has no omitted-lifetime
//! token (`borrow r T` always names a lifetime identifier), so an undeclared
//! lifetime name is the elided form. Elision expands it to a named lifetime
//! parameter of the same identifier before checking and is accepted only in
//! the three total cases:
//! 1. exactly one input reference lifetime and at most one output reference
//!    (the output lifetime becomes the input lifetime);
//! 2. receiver (first parameter of a trait signature or impl method is a
//!    reference) and at most one output reference (the output lifetime becomes
//!    the receiver lifetime);
//! 3. `static` (the module-region lifetime) needs no parameter.
//! Any other undeclared lifetime name is `BRW-LIFETIME-MISMATCH` naming the
//! declaration and the reference. Record/enum/trait/impl lifetime lists do not
//! admit elision; every reference there must name a declared parameter or
//! `static`.

use themis_parser::{Diagnostic, FnDecl, LifetimeParam, Param, Span, TraitSig, Type};

use crate::diag;

/// Registry codes owned by the borrow checker (category `borrow`).
pub(crate) const C_BRW_LIFETIME_MISMATCH: &str = "BRW-LIFETIME-MISMATCH";
pub(crate) const C_BRW_DANGLING_REFERENCE: &str = "BRW-DANGLING-REFERENCE";
pub(crate) const C_BRW_MUTABLE_ALIAS: &str = "BRW-MUTABLE-ALIAS";
pub(crate) const C_BRW_ALIASING_VIOLATION: &str = "BRW-ALIASING-VIOLATION";

pub(crate) const CAT_BORROW: &str = "borrow";

pub(crate) fn lifetime_names(params: &[LifetimeParam]) -> Vec<String> {
    params.iter().map(|p| p.name.name.clone()).collect()
}

/// Region names (with the region identifier span) of every `borrow` type
/// occurrence nested anywhere inside `ty`, in source order.
pub(crate) fn borrow_regions(ty: &Type, out: &mut Vec<(String, Span)>) {
    match ty {
        Type::Prim { .. } => {}
        Type::Named { args, .. } => {
            for arg in args {
                borrow_regions(arg, out);
            }
        }
        Type::Tuple { elems, .. } => {
            for elem in elems {
                borrow_regions(elem, out);
            }
        }
        Type::Record { fields, .. } => {
            for field in fields {
                borrow_regions(&field.ty, out);
            }
        }
        Type::Array { elem, .. } => borrow_regions(elem, out),
        Type::Slice { elem, .. } => borrow_regions(elem, out),
        Type::Linear { inner, .. } => borrow_regions(inner, out),
        Type::Atomic { inner, .. } => borrow_regions(inner, out),
        Type::Borrow { region, target, .. } => {
            out.push((region.name.clone(), region.span.clone()));
            borrow_regions(target, out);
        }
        Type::Fn { params, ret, .. } => {
            for param in params {
                borrow_regions(param, out);
            }
            borrow_regions(ret, out);
        }
        // Post-V1 layers: region information is carried by the wrapped type.
        Type::Secret { inner, .. } => borrow_regions(inner, out),
        Type::Refined { base, .. } => borrow_regions(base, out),
    }
}

pub(crate) fn emit_lifetime_mismatch(
    diags: &mut Vec<Diagnostic>,
    span: &Span,
    owner: &str,
    actual: String,
    constraint: String,
) {
    diags.push(diag::make_in(
        C_BRW_LIFETIME_MISMATCH,
        CAT_BORROW,
        span,
        vec![format!(
            "a declared lifetime parameter of {} or the module region `static`",
            owner
        )],
        actual,
        vec![constraint],
        Vec::new(),
    ));
}

/// Signature lifetime check for one function-like declaration.
///
/// `inherited` holds lifetime parameters visible from an enclosing trait/impl
/// declaration; `own` the declaration's own `[region ...]` list.
pub(crate) fn check_fn_lifetimes(
    owner_kind: &str,
    owner_name: &str,
    inherited: &[String],
    own: &[String],
    params: &[Param],
    ret: &Type,
    is_method: bool,
) -> Vec<Diagnostic> {
    let owner = format!("{} {}", owner_kind, owner_name);
    let declared: Vec<String> = inherited.iter().chain(own.iter()).cloned().collect();
    let mut diags: Vec<Diagnostic> = Vec::new();

    let mut input_borrows: Vec<(String, Span)> = Vec::new();
    let mut first_param_borrow_count: usize = 0;
    for (index, param) in params.iter().enumerate() {
        let mut regions = Vec::new();
        borrow_regions(&param.ty, &mut regions);
        if index == 0 {
            first_param_borrow_count = regions.len();
        }
        input_borrows.extend(regions);
    }
    let mut output_borrows: Vec<(String, Span)> = Vec::new();
    borrow_regions(ret, &mut output_borrows);

    let input_count = input_borrows.len();
    let output_count = output_borrows.len();
    let receiver_borrow = is_method && first_param_borrow_count > 0;
    // Case 1 (single input reference) and case 2 (receiver reference) both
    // require at most one output reference to be total and unambiguous.
    let input_elision = input_count == 1 && output_count <= 1;
    let receiver_elision = receiver_borrow && output_count <= 1;
    let output_elision = input_elision || receiver_elision;

    for (index, (name, span)) in input_borrows.iter().enumerate() {
        if name == "static" || declared.contains(name) {
            continue;
        }
        let is_receiver_input = receiver_borrow && index < first_param_borrow_count;
        if (is_receiver_input && output_count <= 1) || input_elision {
            // Expanded to a named lifetime parameter before checking.
            continue;
        }
        let constraint = format!(
            "lifetime `{name}` on a parameter of {owner} is not a declared lifetime parameter; \
             elision only admits a single input reference lifetime or a receiver reference"
        );
        emit_lifetime_mismatch(
            &mut diags,
            span,
            &owner,
            format!("undeclared lifetime `{}`", name),
            constraint,
        );
    }

    for (name, span) in output_borrows.iter() {
        if name == "static" || declared.contains(name) {
            continue;
        }
        if output_elision {
            // Expanded to the single input / receiver lifetime before checking.
            continue;
        }
        let constraint = format!(
            "output reference of {owner} names lifetime `{name}` but the declaration has no such \
             lifetime parameter; elision requires exactly one input reference lifetime, a receiver \
             reference, or the `static` module region"
        );
        emit_lifetime_mismatch(
            &mut diags,
            span,
            &owner,
            format!("missing lifetime parameter `{}`", name),
            constraint,
        );
    }

    diags
}

pub(crate) fn check_fn_decl(
    decl: &FnDecl,
    inherited: &[String],
    is_method: bool,
) -> Vec<Diagnostic> {
    let own = lifetime_names(&decl.lifetime_params);
    check_fn_lifetimes(
        "fn",
        &decl.name.name,
        inherited,
        &own,
        &decl.params,
        &decl.ret,
        is_method,
    )
}

pub(crate) fn check_trait_sig(sig: &TraitSig, inherited: &[String]) -> Vec<Diagnostic> {
    let own = lifetime_names(&sig.lifetime_params);
    check_fn_lifetimes(
        "trait method",
        &sig.name.name,
        inherited,
        &own,
        &sig.params,
        &sig.ret,
        true,
    )
}

/// Non-function declarations (record fields, enum payloads, impl `for` type,
/// trait `for` bounds) admit no elision: every reference must name a declared
/// lifetime parameter of the declaration or `static`.
pub(crate) fn check_declared_type_lifetimes(
    owner_kind: &str,
    owner_name: &str,
    declared: &[String],
    tys: &[&Type],
) -> Vec<Diagnostic> {
    let owner = format!("{} {}", owner_kind, owner_name);
    let mut diags: Vec<Diagnostic> = Vec::new();
    for ty in tys {
        let mut regions = Vec::new();
        borrow_regions(ty, &mut regions);
        for (name, span) in regions {
            if name == "static" || declared.contains(&name) {
                continue;
            }
            let constraint = format!(
                "lifetime `{name}` is not a declared lifetime parameter of {owner}; \
                 declarations outside function signatures admit no elision"
            );
            emit_lifetime_mismatch(
                &mut diags,
                &span,
                &owner,
                format!("undeclared lifetime `{}`", name),
                constraint,
            );
        }
    }
    diags
}

pub(crate) fn emit_dangling(span: &Span, region: &str, target: &str, owner: &str) -> Diagnostic {
    diag::make_in(
        C_BRW_DANGLING_REFERENCE,
        CAT_BORROW,
        span,
        vec![format!(
            "a reference whose lifetime does not exceed the storage of `{}`",
            target
        )],
        format!(
            "reference with lifetime `{}` to local storage `{}`",
            region, target
        ),
        vec![format!(
            "a reference in {owner} may not outlive the region of the borrowed value; \
             local storage ends before a declared lifetime parameter or `static`"
        )],
        Vec::new(),
    )
}

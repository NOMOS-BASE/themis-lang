// SPDX-License-Identifier: Apache-2.0

//! Post-V1 trait specialization (`impl special`, task-7).
//!
//! Coherence rule for a build: an `impl special Trait for Head` is coherent
//! with every impl it overlaps only when it is *strictly more specific* than
//! that impl. With `covers(general, special)` meaning "every instance of
//! `special` is an instance of `general`" (the general head's generic
//! parameters are bindable, the special head's are rigid), strict specificity
//! is:
//!
//! ```text
//! strictly_more_specific(specific, general)
//!   = covers(general.for_type, specific.for_type)
//!     && !covers(specific.for_type, general.for_type)
//! ```
//!
//! Non-special impls keep V1 coherence exactly: any two overlapping non-special
//! impls are `COH-OVERLAP`, and selection with several non-special matches keeps
//! reporting `COH-OVERLAP` at the use site. Two special impls may overlap only
//! when one is strictly more specific than the other (a specialization chain);
//! a non-special impl and a special impl may overlap only when the special impl
//! is the strictly more specific one.
//!
//! Selection prefers the unique most specific special impl among the matching
//! impls. If there is no unique maximum, selection is ambiguous (`ImplSelect::
//! Many`), which the call site reports as `COH-OVERLAP`.

use themis_parser::{Diagnostic, Span};

use crate::coherence::ImplEntry;
use crate::diag;
use crate::infer::types_equal;
use crate::ty::Ty;

/// True when every instance of `special` is an instance of `general`: the
/// generic parameters of `general` are bindable pattern variables while the
/// generic parameters of `special` are rigid atoms.
pub(crate) fn covers(general: &Ty, special: &Ty) -> bool {
    let mut bindings: Vec<(String, Ty)> = Vec::new();
    cover(general, special, &mut bindings)
}

fn cover(general: &Ty, special: &Ty, bindings: &mut Vec<(String, Ty)>) -> bool {
    match general {
        Ty::Param(name) => {
            if let Some((_, bound)) = bindings.iter().find(|(key, _)| key == name) {
                // The same general parameter must be instantiated with the
                // same rigid special subtree at every occurrence.
                types_equal(bound, special)
            } else {
                bindings.push((name.clone(), special.clone()));
                true
            }
        }
        Ty::Error | Ty::Var(_) => false,
        Ty::Prim(a) => matches!(special, Ty::Prim(b) if a == b),
        Ty::Enum { name, args } => match special {
            Ty::Enum {
                name: other_name,
                args: other_args,
            } => {
                name == other_name
                    && args.len() == other_args.len()
                    && args
                        .iter()
                        .zip(other_args.iter())
                        .all(|(a, b)| cover(a, b, bindings))
            }
            _ => false,
        },
        Ty::Record(fields) => match special {
            Ty::Record(other_fields) => {
                fields.len() == other_fields.len()
                    && fields.iter().all(|(name, ty)| {
                        other_fields
                            .iter()
                            .find(|(other_name, _)| other_name == name)
                            .map(|(_, other_ty)| cover(ty, other_ty, bindings))
                            .unwrap_or(false)
                    })
            }
            _ => false,
        },
        Ty::Tuple(elems) => match special {
            Ty::Tuple(other_elems) => {
                elems.len() == other_elems.len()
                    && elems
                        .iter()
                        .zip(other_elems.iter())
                        .all(|(a, b)| cover(a, b, bindings))
            }
            _ => false,
        },
        Ty::Array(elem, size) => match special {
            Ty::Array(other_elem, other_size) => {
                size == other_size && cover(elem, other_elem, bindings)
            }
            _ => false,
        },
        Ty::Slice(elem) => match special {
            Ty::Slice(other_elem) => cover(elem, other_elem, bindings),
            _ => false,
        },
        Ty::Linear(elem) => match special {
            Ty::Linear(other_elem) => cover(elem, other_elem, bindings),
            _ => false,
        },
        Ty::Atomic(elem) => match special {
            Ty::Atomic(other_elem) => cover(elem, other_elem, bindings),
            _ => false,
        },
        Ty::Borrow {
            region,
            mutable,
            target,
        } => match special {
            Ty::Borrow {
                region: other_region,
                mutable: other_mutable,
                target: other_target,
            } => {
                region == other_region
                    && mutable == other_mutable
                    && cover(target, other_target, bindings)
            }
            _ => false,
        },
        Ty::Fn { params, ret } => match special {
            Ty::Fn {
                params: other_params,
                ret: other_ret,
            } => {
                params.len() == other_params.len()
                    && params
                        .iter()
                        .zip(other_params.iter())
                        .all(|(a, b)| cover(a, b, bindings))
                    && cover(ret, other_ret, bindings)
            }
            _ => false,
        },
        Ty::Result { ok, error } => match special {
            Ty::Result {
                ok: other_ok,
                error: other_error,
            } => cover(ok, other_ok, bindings) && cover(error, other_error, bindings),
            _ => false,
        },
        Ty::Option { element } => match special {
            Ty::Option {
                element: other_element,
            } => cover(element, other_element, bindings),
            _ => false,
        },
    }
}

/// Strict specialization order between two overlapping impl heads.
pub(crate) fn strictly_more_specific(specific: &ImplEntry, general: &ImplEntry) -> bool {
    covers(&general.for_type, &specific.for_type) && !covers(&specific.for_type, &general.for_type)
}

/// `true` when two overlapping impl heads are coherent under specialization.
/// Two non-special impls are never coherent with each other here: the V1
/// `COH-OVERLAP` check owns that case.
pub(crate) fn overlap_allowed(a: &ImplEntry, b: &ImplEntry) -> bool {
    if !a.special && !b.special {
        return false;
    }
    // Only a `special` impl may be the strictly more specific side: a
    // non-special impl that happens to be narrower than a special impl is not
    // a valid specialization (the special impl would be a broadening).
    (a.special && strictly_more_specific(a, b)) || (b.special && strictly_more_specific(b, a))
}

/// Picks the unique most specific special impl among the matching impls.
/// Returns `None` for either no match, a single match that is not special, or
/// any ambiguity. With one match the V1 behavior (select it) is preserved.
pub(crate) fn select_most_specific(impls: &[ImplEntry], found: &[usize]) -> Option<usize> {
    if found.len() == 1 {
        return Some(found[0]);
    }
    let mut best: Option<usize> = None;
    for &candidate in found {
        let entry = &impls[candidate];
        if !entry.special {
            continue;
        }
        let wins = found
            .iter()
            .all(|&other| other == candidate || strictly_more_specific(entry, &impls[other]));
        if wins {
            if best.is_some() {
                // Two distinct impls cannot each be strictly more specific than
                // the other; treat as ambiguous rather than guessing.
                return None;
            }
            best = Some(candidate);
        }
    }
    best
}

fn overlap_span<'a>(a: &'a ImplEntry, b: &'a ImplEntry) -> (&'a Span, &'a Span) {
    if a.special && !b.special {
        (&a.span, &b.span)
    } else if b.special && !a.special {
        (&b.span, &a.span)
    } else {
        (&a.span, &b.span)
    }
}

pub(crate) fn overlap_diag(a: &ImplEntry, b: &ImplEntry) -> Diagnostic {
    let (span, other_span) = overlap_span(a, b);
    let detail = if a.special && !b.special {
        format!(
            "`special` impl for {} is not strictly more specific than base impl for {}",
            a.for_type_text, b.for_type_text
        )
    } else if b.special && !a.special {
        format!(
            "`special` impl for {} is not strictly more specific than base impl for {}",
            b.for_type_text, a.for_type_text
        )
    } else {
        format!(
            "special impls for {} and {} are not strictly ordered by specificity",
            a.for_type_text, b.for_type_text
        )
    };
    diag::make_in(
        diag::C_OVERLAP,
        "coherence",
        span,
        vec![
            "a `special` impl strictly more specific than every impl it overlaps".to_string(),
        ],
        format!(
            "overlapping impls {} for {} and {} ({})",
            a.trait_name, a.for_type_text, b.for_type_text, detail
        ),
        vec![
            "a `special` impl must be strictly more specific than every impl it overlaps: its head must be an instance of the other head and the other head must not be an instance of it"
                .to_string(),
            "two non-special impls must never overlap: V1 coherence is unchanged".to_string(),
            "specialization is decided on the resolved V1 heads; selection picks the unique most specific special impl"
                .to_string(),
        ],
        vec![other_span.clone()],
    )
}

/// Selection-time overlap text for ambiguous `select_impl` results. Kept
/// separate so the V1 non-special diagnostic text is unchanged.
pub(crate) fn selection_overlap_constraints(a: &ImplEntry, b: &ImplEntry) -> Vec<String> {
    if a.special || b.special {
        vec![
            format!(
                "trait {} has more than one impl matching the concrete type",
                a.trait_name
            ),
            format!(
                "candidate impls: {} and {}",
                a.for_type_text, b.for_type_text
            ),
            "specialization selection must pick the unique most specific `special` impl; no unique maximum exists for this concrete type"
                .to_string(),
        ]
    } else {
        vec![
            "two impl heads unify for some (type, trait) pair, in one module or across build modules"
                .to_string(),
            "V1 has no partial order, no specialization and no negative impls".to_string(),
        ]
    }
}

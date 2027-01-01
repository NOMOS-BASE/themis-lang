// SPDX-License-Identifier: Apache-2.0

//! Impl coherence: orphan and overlap checks over build impl entries and
//! across live and incoming generations.

use std::collections::HashMap;

use themis_parser::{Diagnostic, Span};

use crate::diag;
use crate::ty::{type_text, Ty};
use crate::ImplSelectionEntry;

#[derive(Debug, Clone)]
pub struct ImplHead {
    pub module_id: String,
    pub generation_id: String,
    pub trait_name: String,
    pub for_type: Ty,
    // The orphan check needs locality provenance that Ty cannot carry (Ty::Record is
    // structural and a trait name alone does not say where it is declared).
    pub trait_local: bool,
    pub local_type_names: Vec<String>,
}

impl ImplHead {
    pub fn new(
        module_id: String,
        generation_id: String,
        trait_name: String,
        for_type: Ty,
        trait_local: bool,
        local_type_names: Vec<String>,
    ) -> ImplHead {
        ImplHead {
            module_id,
            generation_id,
            trait_name,
            for_type,
            trait_local,
            local_type_names,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ImplEntry {
    pub module_id: String,
    pub generation_id: String,
    pub trait_name: String,
    pub for_type: Ty,
    pub for_type_text: String,
    #[allow(dead_code)]
    pub ordinal: usize,
    pub identity: String,
    pub span: Span,
    pub trait_local: bool,
    pub local_type_names: Vec<String>,
    /// Post-V1 `impl special` marker. Non-special impls keep V1 coherence.
    pub special: bool,
}

pub(crate) enum ImplSelect {
    None,
    One(usize),
    Many(usize, usize),
}

pub(crate) fn contains_error(ty: &Ty) -> bool {
    match ty {
        Ty::Error => true,
        Ty::Prim(_) | Ty::Param(_) | Ty::Var(_) => false,
        Ty::Enum { args, .. } => args.iter().any(contains_error),
        Ty::Result { ok, error } => contains_error(ok) || contains_error(error),
        Ty::Option { element } => contains_error(element),
        Ty::Record(fields) => fields.iter().any(|(_, field_ty)| contains_error(field_ty)),
        Ty::Tuple(elems) => elems.iter().any(contains_error),
        Ty::Array(elem, _) | Ty::Slice(elem) | Ty::Linear(elem) | Ty::Atomic(elem) => {
            contains_error(elem)
        }
        Ty::Borrow { target, .. } => contains_error(target),
        Ty::Fn { params, ret } => params.iter().any(contains_error) || contains_error(ret),
    }
}

/// True when the type still contains an error, an inference variable or a
/// generic parameter, so it is not a concrete type in the build.
pub(crate) fn contains_unresolved(ty: &Ty) -> bool {
    match ty {
        Ty::Error | Ty::Param(_) | Ty::Var(_) => true,
        Ty::Prim(_) => false,
        Ty::Enum { args, .. } => args.iter().any(contains_unresolved),
        Ty::Result { ok, error } => contains_unresolved(ok) || contains_unresolved(error),
        Ty::Option { element } => contains_unresolved(element),
        Ty::Record(fields) => fields
            .iter()
            .any(|(_, field_ty)| contains_unresolved(field_ty)),
        Ty::Tuple(elems) => elems.iter().any(contains_unresolved),
        Ty::Array(elem, _) | Ty::Slice(elem) | Ty::Linear(elem) | Ty::Atomic(elem) => {
            contains_unresolved(elem)
        }
        Ty::Borrow { target, .. } => contains_unresolved(target),
        Ty::Fn { params, ret } => {
            params.iter().any(contains_unresolved) || contains_unresolved(ret)
        }
    }
}

struct HeadUnifier {
    bindings: Vec<Option<Ty>>,
    a_params: HashMap<String, u32>,
    b_params: HashMap<String, u32>,
    a_vars: HashMap<u32, u32>,
    b_vars: HashMap<u32, u32>,
}

impl HeadUnifier {
    fn new() -> HeadUnifier {
        HeadUnifier {
            bindings: Vec::new(),
            a_params: HashMap::new(),
            b_params: HashMap::new(),
            a_vars: HashMap::new(),
            b_vars: HashMap::new(),
        }
    }

    fn fresh(&mut self) -> u32 {
        let id = self.bindings.len() as u32;
        self.bindings.push(None);
        id
    }

    // Params and vars on each side get fresh ids per side, so the same param
    // name on both sides does not force equality.
    fn map_side(&mut self, ty: &Ty, is_a: bool) -> Ty {
        match ty {
            Ty::Param(name) => {
                let existing = if is_a {
                    self.a_params.get(name).copied()
                } else {
                    self.b_params.get(name).copied()
                };
                let id = match existing {
                    Some(id) => id,
                    None => {
                        let id = self.fresh();
                        if is_a {
                            self.a_params.insert(name.clone(), id);
                        } else {
                            self.b_params.insert(name.clone(), id);
                        }
                        id
                    }
                };
                Ty::Var(id)
            }
            Ty::Var(var) => {
                let existing = if is_a {
                    self.a_vars.get(var).copied()
                } else {
                    self.b_vars.get(var).copied()
                };
                let id = match existing {
                    Some(id) => id,
                    None => {
                        let id = self.fresh();
                        if is_a {
                            self.a_vars.insert(*var, id);
                        } else {
                            self.b_vars.insert(*var, id);
                        }
                        id
                    }
                };
                Ty::Var(id)
            }
            Ty::Prim(_) | Ty::Error => ty.clone(),
            Ty::Enum { name, args } => Ty::Enum {
                name: name.clone(),
                args: args.iter().map(|arg| self.map_side(arg, is_a)).collect(),
            },
            Ty::Result { ok, error } => Ty::Result {
                ok: Box::new(self.map_side(ok, is_a)),
                error: Box::new(self.map_side(error, is_a)),
            },
            Ty::Option { element } => Ty::Option {
                element: Box::new(self.map_side(element, is_a)),
            },
            Ty::Record(fields) => Ty::Record(
                fields
                    .iter()
                    .map(|(name, field_ty)| (name.clone(), self.map_side(field_ty, is_a)))
                    .collect(),
            ),
            Ty::Tuple(elems) => Ty::Tuple(elems.iter().map(|e| self.map_side(e, is_a)).collect()),
            Ty::Array(elem, size) => Ty::Array(Box::new(self.map_side(elem, is_a)), *size),
            Ty::Slice(elem) => Ty::Slice(Box::new(self.map_side(elem, is_a))),
            Ty::Linear(elem) => Ty::Linear(Box::new(self.map_side(elem, is_a))),
            Ty::Atomic(elem) => Ty::Atomic(Box::new(self.map_side(elem, is_a))),
            Ty::Borrow {
                region,
                mutable,
                target,
            } => Ty::Borrow {
                region: region.clone(),
                mutable: *mutable,
                target: Box::new(self.map_side(target, is_a)),
            },
            Ty::Fn { params, ret } => Ty::Fn {
                params: params.iter().map(|p| self.map_side(p, is_a)).collect(),
                ret: Box::new(self.map_side(ret, is_a)),
            },
        }
    }

    fn resolve(&self, ty: &Ty) -> Ty {
        match ty {
            Ty::Var(x) => match &self.bindings[*x as usize] {
                Some(bound) => self.resolve(bound),
                None => ty.clone(),
            },
            Ty::Prim(_) | Ty::Param(_) | Ty::Error => ty.clone(),
            Ty::Enum { name, args } => Ty::Enum {
                name: name.clone(),
                args: args.iter().map(|arg| self.resolve(arg)).collect(),
            },
            Ty::Result { ok, error } => Ty::Result {
                ok: Box::new(self.resolve(ok)),
                error: Box::new(self.resolve(error)),
            },
            Ty::Option { element } => Ty::Option {
                element: Box::new(self.resolve(element)),
            },
            Ty::Record(fields) => Ty::Record(
                fields
                    .iter()
                    .map(|(name, field_ty)| (name.clone(), self.resolve(field_ty)))
                    .collect(),
            ),
            Ty::Tuple(elems) => Ty::Tuple(elems.iter().map(|e| self.resolve(e)).collect()),
            Ty::Array(elem, size) => Ty::Array(Box::new(self.resolve(elem)), *size),
            Ty::Slice(elem) => Ty::Slice(Box::new(self.resolve(elem))),
            Ty::Linear(elem) => Ty::Linear(Box::new(self.resolve(elem))),
            Ty::Atomic(elem) => Ty::Atomic(Box::new(self.resolve(elem))),
            Ty::Borrow {
                region,
                mutable,
                target,
            } => Ty::Borrow {
                region: region.clone(),
                mutable: *mutable,
                target: Box::new(self.resolve(target)),
            },
            Ty::Fn { params, ret } => Ty::Fn {
                params: params.iter().map(|p| self.resolve(p)).collect(),
                ret: Box::new(self.resolve(ret)),
            },
        }
    }

    fn occurs(&self, var: u32, ty: &Ty) -> bool {
        let resolved = self.resolve(ty);
        occurs_in(&resolved, var)
    }

    fn unify(&mut self, a: &Ty, b: &Ty) -> bool {
        let a = self.resolve(a);
        let b = self.resolve(b);
        // Ty::Error anywhere in either head makes it un-unifiable.
        if contains_error(&a) || contains_error(&b) {
            return false;
        }
        match (&a, &b) {
            (Ty::Var(x), Ty::Var(y)) => {
                if x == y {
                    true
                } else {
                    self.bindings[*x as usize] = Some(Ty::Var(*y));
                    true
                }
            }
            (Ty::Var(x), other) => {
                if self.occurs(*x, other) {
                    return false;
                }
                self.bindings[*x as usize] = Some(other.clone());
                true
            }
            (other, Ty::Var(x)) => {
                if self.occurs(*x, other) {
                    return false;
                }
                self.bindings[*x as usize] = Some(other.clone());
                true
            }
            (Ty::Prim(x), Ty::Prim(y)) => x == y,
            (Ty::Enum { name: an, args: aa }, Ty::Enum { name: bn, args: ba }) => {
                if an != bn || aa.len() != ba.len() {
                    return false;
                }
                for (x, y) in aa.iter().zip(ba.iter()) {
                    if !self.unify(x, y) {
                        return false;
                    }
                }
                true
            }
            (Ty::Record(af), Ty::Record(bf)) => {
                if af.len() != bf.len() {
                    return false;
                }
                for (name, ty) in af {
                    let Some((_, other_ty)) = bf.iter().find(|(bn, _)| bn == name) else {
                        return false;
                    };
                    if !self.unify(ty, other_ty) {
                        return false;
                    }
                }
                true
            }
            (Ty::Tuple(ae), Ty::Tuple(be)) => {
                if ae.len() != be.len() {
                    return false;
                }
                for (x, y) in ae.iter().zip(be.iter()) {
                    if !self.unify(x, y) {
                        return false;
                    }
                }
                true
            }
            (Ty::Array(ae, asz), Ty::Array(be, bsz)) => {
                if asz != bsz {
                    return false;
                }
                self.unify(ae, be)
            }
            (Ty::Slice(x), Ty::Slice(y))
            | (Ty::Linear(x), Ty::Linear(y))
            | (Ty::Atomic(x), Ty::Atomic(y)) => self.unify(x, y),
            (
                Ty::Borrow {
                    region: ar,
                    mutable: am,
                    target: at,
                },
                Ty::Borrow {
                    region: br,
                    mutable: bm,
                    target: bt,
                },
            ) => {
                if ar != br || am != bm {
                    return false;
                }
                self.unify(at, bt)
            }
            (
                Ty::Fn {
                    params: ap,
                    ret: ar,
                },
                Ty::Fn {
                    params: bp,
                    ret: br,
                },
            ) => {
                if ap.len() != bp.len() {
                    return false;
                }
                for (x, y) in ap.iter().zip(bp.iter()) {
                    if !self.unify(x, y) {
                        return false;
                    }
                }
                self.unify(ar, br)
            }
            (Ty::Param(x), Ty::Param(y)) => x == y,
            (Ty::Result { ok: ao, error: ae }, Ty::Result { ok: bo, error: be }) => {
                self.unify(ao, bo) && self.unify(ae, be)
            }
            (Ty::Option { element: ae }, Ty::Option { element: be }) => self.unify(ae, be),
            _ => false,
        }
    }
}

fn occurs_in(ty: &Ty, var: u32) -> bool {
    match ty {
        Ty::Var(x) => *x == var,
        Ty::Prim(_) | Ty::Param(_) | Ty::Error => false,
        Ty::Enum { args, .. } => args.iter().any(|arg| occurs_in(arg, var)),
        Ty::Result { ok, error } => occurs_in(ok, var) || occurs_in(error, var),
        Ty::Option { element } => occurs_in(element, var),
        Ty::Record(fields) => fields.iter().any(|(_, field_ty)| occurs_in(field_ty, var)),
        Ty::Tuple(elems) => elems.iter().any(|elem| occurs_in(elem, var)),
        Ty::Array(elem, _) | Ty::Slice(elem) | Ty::Linear(elem) | Ty::Atomic(elem) => {
            occurs_in(elem, var)
        }
        Ty::Borrow { target, .. } => occurs_in(target, var),
        Ty::Fn { params, ret } => {
            params.iter().any(|param| occurs_in(param, var)) || occurs_in(ret, var)
        }
    }
}

pub(crate) fn unify_heads(a: &Ty, b: &Ty) -> bool {
    let mut unifier = HeadUnifier::new();
    let left = unifier.map_side(a, true);
    let right = unifier.map_side(b, false);
    unifier.unify(&left, &right)
}

fn orphan_diag(
    trait_name: &str,
    for_type_text: &str,
    span: &Span,
    related: Vec<Span>,
) -> Diagnostic {
    diag::make_in(
        diag::C_ORPHAN,
        "coherence",
        span,
        vec![
            "an impl whose trait or at least one record/enum type is declared in the module that owns the impl"
                .to_string(),
        ],
        format!("impl {} for {}", trait_name, for_type_text),
        vec![
            "orphan rule: trait locality or type locality must hold in the module that owns the impl"
                .to_string(),
            "fundamental-type list is empty in V1: no wrapper makes a foreign type local".to_string(),
        ],
        related,
    )
}

fn overlap_diag(a: &ImplEntry, b: &ImplEntry) -> Diagnostic {
    diag::make_in(
        diag::C_OVERLAP,
        "coherence",
        &a.span,
        vec!["at most one impl for each (type, trait) pair".to_string()],
        format!(
            "overlapping impls {} for {} and {}",
            a.trait_name, a.for_type_text, b.for_type_text
        ),
        vec![
            "two impl heads unify for some (type, trait) pair, in one module or across build modules"
                .to_string(),
            "V1 has no partial order, no specialization and no negative impls".to_string(),
        ],
        vec![b.span.clone()],
    )
}

pub(crate) fn select_overlap_diag(a: &ImplEntry, b: &ImplEntry, concrete: &Ty) -> Diagnostic {
    let mut constraints = vec![format!(
        "trait {} has more than one impl matching {}",
        a.trait_name,
        type_text(concrete)
    )];
    constraints.push(format!(
        "candidate impls: {} and {}",
        a.for_type_text, b.for_type_text
    ));
    constraints.extend(crate::specialization::selection_overlap_constraints(a, b));
    diag::make_in(
        diag::C_OVERLAP,
        "coherence",
        &a.span,
        vec!["at most one impl for each (type, trait) pair".to_string()],
        format!(
            "overlapping impls {} for {} and {}",
            a.trait_name, a.for_type_text, b.for_type_text
        ),
        constraints,
        vec![b.span.clone()],
    )
}

pub(crate) fn check_static_coherence(
    impls: &[ImplEntry],
    diags: &mut Vec<Diagnostic>,
    selection: &mut Vec<ImplSelectionEntry>,
) {
    for entry in impls.iter() {
        if !entry.trait_local && entry.local_type_names.is_empty() {
            diags.push(orphan_diag(
                &entry.trait_name,
                &entry.for_type_text,
                &entry.span,
                vec![entry.span.clone()],
            ));
        }
    }
    for i in 0..impls.len() {
        for j in (i + 1)..impls.len() {
            let a = &impls[i];
            let b = &impls[j];
            if a.trait_name == b.trait_name && unify_heads(&a.for_type, &b.for_type) {
                if a.special || b.special {
                    // Post-V1 specialization: an overlapping pair is coherent
                    // only when one head is strictly more specific than the
                    // other and the more specific impl is marked `special`.
                    if !crate::specialization::overlap_allowed(a, b) {
                        diags.push(crate::specialization::overlap_diag(a, b));
                    }
                } else {
                    diags.push(overlap_diag(a, b));
                }
            }
        }
    }
    for entry in impls.iter() {
        if !contains_unresolved(&entry.for_type) {
            selection.push(ImplSelectionEntry {
                for_type: entry.for_type_text.clone(),
                generation_id: entry.generation_id.clone(),
                impl_id: entry.identity.clone(),
                module_id: entry.module_id.clone(),
                trait_name: entry.trait_name.clone(),
            });
        }
    }
}

pub(crate) fn select_impl(impls: &[ImplEntry], trait_name: &str, concrete: &Ty) -> ImplSelect {
    let mut found: Vec<usize> = Vec::new();
    for (index, entry) in impls.iter().enumerate() {
        if entry.trait_name == trait_name && unify_heads(&entry.for_type, concrete) {
            found.push(index);
        }
    }
    match found.len() {
        0 => ImplSelect::None,
        1 => ImplSelect::One(found[0]),
        _ => match crate::specialization::select_most_specific(impls, &found) {
            Some(index) => ImplSelect::One(index),
            None => ImplSelect::Many(found[0], found[1]),
        },
    }
}

// Module-level synthetic location: a generation check has no source file for a head.
fn synthetic_span(head: &ImplHead) -> Span {
    Span {
        file: head.module_id.clone(),
        start_byte: 0,
        end_byte: 0,
        start_line: 0,
        start_col: 0,
        end_line: 0,
        end_col: 0,
    }
}

fn gen_overlap_diag(incoming: &ImplHead, live: &ImplHead) -> Diagnostic {
    let incoming_text = type_text(&incoming.for_type);
    let live_text = type_text(&live.for_type);
    diag::make_in(
        diag::C_GEN_OVERLAP,
        "coherence",
        &synthetic_span(incoming),
        vec![
            "at most one visible impl for each (type, trait) pair across live and incoming generations"
                .to_string(),
        ],
        format!(
            "overlapping implementations of {} for {} and {}",
            incoming.trait_name, incoming_text, live_text
        ),
        vec![
            format!(
                "trait {} and type pair {} / {} overlap between generations",
                incoming.trait_name, incoming_text, live_text
            ),
            format!(
                "(module, generation) incoming: ({}, {})",
                incoming.module_id, incoming.generation_id
            ),
            format!(
                "(module, generation) live: ({}, {})",
                live.module_id, live.generation_id
            ),
        ],
        vec![synthetic_span(live)],
    )
}

pub fn check_generation_coherence(live: &[ImplHead], incoming: &[ImplHead]) -> Vec<Diagnostic> {
    let mut out: Vec<Diagnostic> = Vec::new();
    for head in incoming.iter() {
        let span = synthetic_span(head);
        if !head.trait_local && head.local_type_names.is_empty() {
            out.push(orphan_diag(
                &head.trait_name,
                &type_text(&head.for_type),
                &span,
                Vec::new(),
            ));
        }
        for live_head in live.iter() {
            if head.trait_name == live_head.trait_name
                && unify_heads(&head.for_type, &live_head.for_type)
                && (head.module_id != live_head.module_id
                    || head.generation_id != live_head.generation_id)
            {
                out.push(gen_overlap_diag(head, live_head));
            }
        }
    }
    for i in 0..incoming.len() {
        for j in (i + 1)..incoming.len() {
            let earlier = &incoming[i];
            let later = &incoming[j];
            if earlier.trait_name == later.trait_name
                && unify_heads(&earlier.for_type, &later.for_type)
                && (earlier.module_id != later.module_id
                    || earlier.generation_id != later.generation_id)
            {
                // The later watermarked head is the "live" side of the pair.
                out.push(gen_overlap_diag(earlier, later));
            }
        }
    }
    out
}

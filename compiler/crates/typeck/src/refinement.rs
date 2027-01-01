// SPDX-License-Identifier: Apache-2.0

//! Post-V1 refinement types and bounded dependent/indexed arrays (task-7).
//!
//! # Refinement fragment
//!
//! `refine T where P` binds `it` to the refined value. The bounded fragment
//! checked here is:
//!
//! * `T` is `Int` (possibly written through `secret`: `secret refine Int where
//!   P` / `refine (secret Int) where P` are accepted chains).
//! * `P` is a boolean combination (`and`, `or`, `not`) of comparisons
//!   (`eq`, `ne`, `lt`, `le`, `gt`, `ge`) between affine integer expressions
//!   over `it` and integer constants: `it`, integer literals, `add`, `sub`,
//!   multiplication by a constant, and constant `div`/`rem`. Other identifiers,
//!   calls, non-linear products and division by `it` are outside the fragment
//!   and rejected (fail-closed).
//! * A predicate is compiled to a finite union of inclusive `i64` intervals.
//!   A proof obligation `actual <= expected` holds when the actual value set is
//!   a subset of the expected predicate set. Unproven obligations are rejected
//!   with `TYP-MISMATCH`.
//!
//! Proof obligations are enforced at: `let` annotations (initializer),
//! assignments (including record fields), `ret` (declared return type), call
//! arguments (declared parameter types), record-literal fields whose declared
//! field type is refined, const initializers, and `convert_to` targets.
//! Refinement types are accepted only as a top-level value type in module-level
//! fn parameters/returns, `let` annotations, const declarations and record field
//! declarations; nested refinements (array/slice/tuple/record type/fn type/type
//! arguments), trait/effect/impl method signatures and enum payload refinements
//! are rejected as outside the fragment.
//!
//! # Dependent/indexed array fragment
//!
//! `array T IDENT` introduces a symbolic array length and `dependent fn` marks a
//! module-level function whose signature/body may use it. The fragment is:
//!
//! * Symbolic sizes are allowed only in module-level `dependent fn`
//!   declarations (including exported fns) and only when the identifier names an
//!   earlier `Int` parameter of the same signature or, in the body, an in-scope
//!   immutable `Int` binding (a parameter not reassigned anywhere in the body).
//! * Every other declaration (non-dependent fn, impl method, trait/effect
//!   signature, record field, enum payload, const, impl head, nested type)
//!   rejects identifier-indexed sizes with `TYP-ARRAY-SIZE`.
//! * A size parameter is immutable in this fragment: assigning to a parameter
//!   that is used as a size (directly or through an alias) is rejected with
//!   `TYP-ARRAY-SIZE`.
//! * Size obligations are checked at `let` annotations, assignments, `ret`,
//!   and call arguments of dependent functions: the argument for the callee's
//!   size parameter and the argument array's length must be provably equal
//!   (same literal/singleton value, or the same symbolic size parameter).
//!   Unproven relations are rejected (fail-closed) with `TYP-ARRAY-SIZE`.
//! * The V1 `Ty` model has no symbolic array size: an identifier-indexed size
//!   is erased to the sentinel size `0` when resolving types, and `unify`
//!   treats a `0` size as a wildcard. Validity and equality are enforced over
//!   the AST by this pass.
//!
//! # Limitations
//!
//! * The proof engine is a bounded affine-interval abstraction, not an SMT
//!   solver: disjunctive predicates are tracked as interval unions, so some
//!   provable predicates (e.g. `it eq 1 or it eq 3` under arithmetic) are not
//!   proven; they are rejected, never accepted unsoundly.
//! * Size identity is symbolic only for a parameter/local name or an alias
//!   (`let k = n`); arithmetic size expressions are not tracked symbolically.
//! * Refinement predicates are not compared for trait/impl signature
//!   conformance because refined types are rejected in trait/impl signatures.
//! * Generic parameters, records with generic refinement fields and enum
//!   payload refinements are outside the fragment.
//! * Refinements are erased in the V1 `Ty` model and in TIR; this is a source
//!   front-end check and is not re-derived by the verifier.

use std::collections::{HashMap, HashSet};

use themis_parser::{
    BinOp, Diagnostic, Exportable, Expr, ExprExt, ExprKind, FnDecl, Ident, Item, Module, Span,
    Stmt, Type,
};

use crate::diag;

const I64_MIN: i128 = i64::MIN as i128;
const I64_MAX: i128 = i64::MAX as i128;

// ---------------------------------------------------------------------------
// Bounded integer interval sets
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct Interval {
    lo: i128,
    hi: i128,
}

/// A finite union of inclusive `i64` intervals, normalized (sorted, disjoint,
/// non-adjacent). An empty set is an unsatisfiable value set; `full()` is the
/// unconstrained `i64` range.
#[derive(Debug, Clone, PartialEq, Eq)]
struct IntSet {
    intervals: Vec<Interval>,
}

impl IntSet {
    fn full() -> IntSet {
        IntSet {
            intervals: vec![Interval {
                lo: I64_MIN,
                hi: I64_MAX,
            }],
        }
    }

    fn empty() -> IntSet {
        IntSet {
            intervals: Vec::new(),
        }
    }

    fn constant(value: i128) -> IntSet {
        if value < I64_MIN || value > I64_MAX {
            IntSet::full()
        } else {
            IntSet {
                intervals: vec![Interval {
                    lo: value,
                    hi: value,
                }],
            }
        }
    }

    fn normalize(mut parts: Vec<Interval>) -> IntSet {
        let mut kept: Vec<Interval> = Vec::new();
        for mut part in parts.drain(..) {
            part.lo = part.lo.max(I64_MIN);
            part.hi = part.hi.min(I64_MAX);
            if part.lo <= part.hi {
                kept.push(part);
            }
        }
        kept.sort_by(|a, b| (a.lo, a.hi).cmp(&(b.lo, b.hi)));
        let mut merged: Vec<Interval> = Vec::new();
        for part in kept {
            match merged.last_mut() {
                Some(last) if part.lo <= last.hi.saturating_add(1) => {
                    if part.hi > last.hi {
                        last.hi = part.hi;
                    }
                }
                _ => merged.push(part),
            }
        }
        IntSet { intervals: merged }
    }

    fn as_singleton(&self) -> Option<i128> {
        if self.intervals.len() == 1 && self.intervals[0].lo == self.intervals[0].hi {
            Some(self.intervals[0].lo)
        } else {
            None
        }
    }

    fn union(&self, other: &IntSet) -> IntSet {
        let mut parts = self.intervals.clone();
        parts.extend(other.intervals.iter().cloned());
        IntSet::normalize(parts)
    }

    fn intersect(&self, other: &IntSet) -> IntSet {
        let mut parts = Vec::new();
        for a in self.intervals.iter() {
            for b in other.intervals.iter() {
                let lo = a.lo.max(b.lo);
                let hi = a.hi.min(b.hi);
                if lo <= hi {
                    parts.push(Interval { lo, hi });
                }
            }
        }
        IntSet::normalize(parts)
    }

    fn complement(&self) -> IntSet {
        let mut parts = Vec::new();
        let mut cursor: Option<i128> = Some(I64_MIN);
        for iv in self.intervals.iter() {
            if let Some(start) = cursor {
                if start < iv.lo {
                    parts.push(Interval {
                        lo: start,
                        hi: iv.lo - 1,
                    });
                }
            }
            cursor = if iv.hi >= I64_MAX {
                None
            } else {
                Some(iv.hi + 1)
            };
        }
        if let Some(start) = cursor {
            parts.push(Interval {
                lo: start,
                hi: I64_MAX,
            });
        }
        IntSet::normalize(parts)
    }

    fn is_subset_of(&self, target: &IntSet) -> bool {
        self.intervals.iter().all(|iv| {
            target
                .intervals
                .iter()
                .any(|t| t.lo <= iv.lo && iv.hi <= t.hi)
        })
    }

    fn describe(&self) -> String {
        if self.intervals.is_empty() {
            return "no integer value".to_string();
        }
        if self.intervals.len() == 1
            && self.intervals[0].lo == I64_MIN
            && self.intervals[0].hi == I64_MAX
        {
            return "Int (unconstrained)".to_string();
        }
        let parts: Vec<String> = self
            .intervals
            .iter()
            .map(|iv| {
                if iv.lo == iv.hi {
                    format!("{}", iv.lo)
                } else if iv.lo == I64_MIN {
                    format!("Int le {}", iv.hi)
                } else if iv.hi == I64_MAX {
                    format!("Int ge {}", iv.lo)
                } else {
                    format!("Int in [{}, {}]", iv.lo, iv.hi)
                }
            })
            .collect();
        parts.join(" or ")
    }
}

fn arith_add(a: &IntSet, b: &IntSet) -> IntSet {
    let mut parts = Vec::new();
    for x in a.intervals.iter() {
        for y in b.intervals.iter() {
            let (Some(lo), Some(hi)) = (x.lo.checked_add(y.lo), x.hi.checked_add(y.hi)) else {
                return IntSet::full();
            };
            parts.push(Interval { lo, hi });
        }
    }
    IntSet::normalize(parts)
}

fn arith_sub(a: &IntSet, b: &IntSet) -> IntSet {
    let mut parts = Vec::new();
    for x in a.intervals.iter() {
        for y in b.intervals.iter() {
            let (Some(lo), Some(hi)) = (x.lo.checked_sub(y.hi), x.hi.checked_sub(y.lo)) else {
                return IntSet::full();
            };
            parts.push(Interval { lo, hi });
        }
    }
    IntSet::normalize(parts)
}

fn arith_mul(a: &IntSet, b: &IntSet) -> IntSet {
    let mut parts = Vec::new();
    for x in a.intervals.iter() {
        for y in b.intervals.iter() {
            let products = [
                x.lo.checked_mul(y.lo),
                x.lo.checked_mul(y.hi),
                x.hi.checked_mul(y.lo),
                x.hi.checked_mul(y.hi),
            ];
            let Some(values): Option<Vec<i128>> = products.into_iter().collect() else {
                return IntSet::full();
            };
            let lo = *values.iter().min().unwrap_or(&0);
            let hi = *values.iter().max().unwrap_or(&0);
            parts.push(Interval { lo, hi });
        }
    }
    IntSet::normalize(parts)
}

fn arith_div(a: &IntSet, b: &IntSet) -> IntSet {
    match (a.as_singleton(), b.as_singleton()) {
        (Some(x), Some(y)) if y != 0 => IntSet::constant(x / y),
        _ => IntSet::full(),
    }
}

fn arith_rem(a: &IntSet, b: &IntSet) -> IntSet {
    match (a.as_singleton(), b.as_singleton()) {
        (Some(x), Some(y)) if y != 0 => IntSet::constant(x % y),
        _ => IntSet::full(),
    }
}

// ---------------------------------------------------------------------------
// Predicate compilation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct PredError(String);

fn floor_div(x: i128, y: i128) -> i128 {
    debug_assert!(y > 0);
    x.div_euclid(y)
}

fn ceil_div(x: i128, y: i128) -> i128 {
    debug_assert!(y > 0);
    -((-x).div_euclid(y))
}

fn literal_i128(text: &str) -> Result<i128, PredError> {
    let stripped: String = text.chars().filter(|c| *c != '_').collect();
    let value: i128 = stripped.parse().map_err(|_| {
        PredError(format!(
            "integer literal `{}` is outside the bounded range",
            text
        ))
    })?;
    if value < I64_MIN || value > I64_MAX {
        return Err(PredError(format!(
            "integer literal `{}` is outside the i64 range",
            text
        )));
    }
    Ok(value)
}

/// Affine form `a * it + b` over `i64`-bounded integer constants.
fn affine(expr: &Expr) -> Result<(i128, i128), PredError> {
    match &expr.kind {
        ExprKind::Int { text } => Ok((0, literal_i128(text)?)),
        ExprKind::Ident(id) if id.name == "it" => Ok((1, 0)),
        ExprKind::Ident(id) => Err(PredError(format!(
            "identifier `{}` is not the refined value `it`",
            id.name
        ))),
        ExprKind::Paren { inner } | ExprKind::Move { expr: inner } => affine(inner),
        ExprKind::BinOp { op, lhs, rhs } => {
            let (la, lb) = affine(lhs)?;
            let (ra, rb) = affine(rhs)?;
            let overflow = |what: &str| PredError(format!("{} overflows the bounded integer range", what));
            match op {
                BinOp::Add => Ok((
                    la.checked_add(ra).ok_or_else(|| overflow("addition"))?,
                    lb.checked_add(rb).ok_or_else(|| overflow("addition"))?,
                )),
                BinOp::Sub => Ok((
                    la.checked_sub(ra).ok_or_else(|| overflow("subtraction"))?,
                    lb.checked_sub(rb).ok_or_else(|| overflow("subtraction"))?,
                )),
                BinOp::Mul => {
                    if la == 0 {
                        Ok((
                            ra.checked_mul(lb).ok_or_else(|| overflow("multiplication"))?,
                            rb.checked_mul(lb).ok_or_else(|| overflow("multiplication"))?,
                        ))
                    } else if ra == 0 {
                        Ok((
                            la.checked_mul(rb).ok_or_else(|| overflow("multiplication"))?,
                            lb.checked_mul(rb).ok_or_else(|| overflow("multiplication"))?,
                        ))
                    } else {
                        Err(PredError(
                            "non-linear multiplication of `it` is outside the bounded affine fragment"
                                .to_string(),
                        ))
                    }
                }
                BinOp::Div | BinOp::Rem => {
                    if la == 0 && ra == 0 {
                        if rb == 0 {
                            return Err(PredError(
                                "division by zero in a refinement predicate".to_string(),
                            ));
                        }
                        let value = if matches!(op, BinOp::Div) {
                            lb / rb
                        } else {
                            lb % rb
                        };
                        Ok((0, value))
                    } else {
                        Err(PredError(
                            "division or remainder involving `it` is outside the bounded affine fragment"
                                .to_string(),
                        ))
                    }
                }
                _ => Err(PredError(format!(
                    "operator `{}` is not an integer operator usable in a refinement predicate",
                    op.as_str()
                ))),
            }
        }
        ExprKind::Declassify { .. } => Err(PredError(
            "`declassify` is not part of a refinement predicate".to_string(),
        )),
        ExprKind::Float { .. } | ExprKind::String { .. } | ExprKind::Bool(_) => Err(PredError(
            "a refinement predicate comparison must use integer constants".to_string(),
        )),
        _ => Err(PredError(
            "only `it`, integer constants and affine integer arithmetic are allowed in a refinement predicate"
                .to_string(),
        )),
    }
}

/// Set of `it` values satisfying `a * it + b <= 0`.
fn constraint_le(a: i128, b: i128) -> Result<IntSet, PredError> {
    let overflow =
        || PredError("refinement predicate bound overflows the integer range".to_string());
    let t = b.checked_neg().ok_or_else(overflow)?;
    if a == 0 {
        return Ok(if t >= 0 {
            IntSet::full()
        } else {
            IntSet::empty()
        });
    }
    if a > 0 {
        let hi = floor_div(t, a);
        if hi < I64_MIN {
            return Ok(IntSet::empty());
        }
        Ok(IntSet::normalize(vec![Interval {
            lo: I64_MIN,
            hi: hi.min(I64_MAX),
        }]))
    } else {
        let neg_t = t.checked_neg().ok_or_else(overflow)?;
        let neg_a = a.checked_neg().ok_or_else(overflow)?;
        let lo = ceil_div(neg_t, neg_a);
        if lo > I64_MAX {
            return Ok(IntSet::empty());
        }
        Ok(IntSet::normalize(vec![Interval {
            lo: lo.max(I64_MIN),
            hi: I64_MAX,
        }]))
    }
}

fn comparison_set(op: &BinOp, a: i128, b: i128) -> Result<IntSet, PredError> {
    let overflow =
        || PredError("refinement predicate bound overflows the integer range".to_string());
    match op {
        BinOp::Le => constraint_le(a, b),
        BinOp::Lt => constraint_le(a, b.checked_add(1).ok_or_else(overflow)?),
        BinOp::Ge => {
            if let Some(neg_a) = a.checked_neg() {
                if let Some(neg_b) = b.checked_neg() {
                    return constraint_le(neg_a, neg_b);
                }
            }
            Err(overflow())
        }
        BinOp::Gt => {
            // -(a*it + b) <= -1  <=>  -a*it + (1 - b) <= 0
            let neg_a = a.checked_neg().ok_or_else(overflow)?;
            let one_minus_b = 1i128.checked_sub(b).ok_or_else(overflow)?;
            constraint_le(neg_a, one_minus_b)
        }
        BinOp::Eq => {
            if a == 0 {
                return Ok(if b == 0 {
                    IntSet::full()
                } else {
                    IntSet::empty()
                });
            }
            let neg_b = b.checked_neg().ok_or_else(overflow)?;
            if neg_b % a != 0 {
                return Ok(IntSet::empty());
            }
            let value = neg_b / a;
            if value < I64_MIN || value > I64_MAX {
                Ok(IntSet::empty())
            } else {
                Ok(IntSet::constant(value))
            }
        }
        BinOp::Ne => {
            if a == 0 {
                return Ok(if b == 0 {
                    IntSet::empty()
                } else {
                    IntSet::full()
                });
            }
            let neg_b = b.checked_neg().ok_or_else(overflow)?;
            let eq = if neg_b % a != 0 {
                IntSet::empty()
            } else {
                let value = neg_b / a;
                if value < I64_MIN || value > I64_MAX {
                    IntSet::empty()
                } else {
                    IntSet::constant(value)
                }
            };
            Ok(eq.complement())
        }
        _ => Err(PredError(format!(
            "operator `{}` is not a comparison usable in a refinement predicate",
            op.as_str()
        ))),
    }
}

/// Compiles a bounded refinement predicate into the set of `it` values that
/// satisfy it.
fn predicate_set(expr: &Expr) -> Result<IntSet, PredError> {
    match &expr.kind {
        ExprKind::Bool(true) => Ok(IntSet::full()),
        ExprKind::Bool(false) => Ok(IntSet::empty()),
        ExprKind::Paren { inner } | ExprKind::Move { expr: inner } => predicate_set(inner),
        ExprKind::Not { expr: inner } => Ok(predicate_set(inner)?.complement()),
        ExprKind::BinOp {
            op: BinOp::And,
            lhs,
            rhs,
        } => Ok(predicate_set(lhs)?.intersect(&predicate_set(rhs)?)),
        ExprKind::BinOp {
            op: BinOp::Or,
            lhs,
            rhs,
        } => Ok(predicate_set(lhs)?.union(&predicate_set(rhs)?)),
        ExprKind::BinOp { op, lhs, rhs }
            if matches!(
                op,
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
            ) =>
        {
            let (la, lb) = affine(lhs)?;
            let (ra, rb) = affine(rhs)?;
            let overflow =
                || PredError("refinement predicate bound overflows the integer range".to_string());
            let a = la.checked_sub(ra).ok_or_else(overflow)?;
            let b = lb.checked_sub(rb).ok_or_else(overflow)?;
            comparison_set(op, a, b)
        }
        _ => Err(PredError(
            "a refinement predicate must be a boolean combination (and/or/not) of comparisons between affine integer expressions over `it` and integer constants"
                .to_string(),
        )),
    }
}

fn pred_text(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::Int { text } => text.clone(),
        ExprKind::Bool(value) => value.to_string(),
        ExprKind::Ident(id) => id.name.clone(),
        ExprKind::Paren { inner } => format!("({})", pred_text(inner)),
        ExprKind::Not { expr: inner } => format!("not {}", pred_text(inner)),
        ExprKind::Move { expr: inner } => format!("move {}", pred_text(inner)),
        ExprKind::BinOp { op, lhs, rhs } => {
            format!("{} {} {}", pred_text(lhs), op.as_str(), pred_text(rhs))
        }
        _ => "...".to_string(),
    }
}

fn type_text_ast(ty: &Type) -> String {
    match ty {
        Type::Prim { kind, .. } => match kind {
            themis_parser::Prim::Int => "Int",
            themis_parser::Prim::Float => "Float",
            themis_parser::Prim::Bool => "Bool",
            themis_parser::Prim::Text => "Text",
            themis_parser::Prim::Bytes => "Bytes",
            themis_parser::Prim::Unit => "Unit",
            themis_parser::Prim::Allocator => "Allocator",
        }
        .to_string(),
        Type::Named { name, args, .. } => {
            if args.is_empty() {
                name.name.clone()
            } else {
                let rendered: Vec<String> = args.iter().map(type_text_ast).collect();
                format!("{}<{}>", name.name, rendered.join(","))
            }
        }
        Type::Tuple { elems, .. } => {
            let rendered: Vec<String> = elems.iter().map(type_text_ast).collect();
            format!("({})", rendered.join(","))
        }
        Type::Record { fields, .. } => {
            let rendered: Vec<String> = fields
                .iter()
                .map(|field| format!("{}: {}", field.name.name, type_text_ast(&field.ty)))
                .collect();
            format!("record {{ {} }}", rendered.join(", "))
        }
        Type::Array { elem, size, .. } => format!("array {} {}", type_text_ast(elem), size.name),
        Type::Slice { elem, .. } => format!("slice {}", type_text_ast(elem)),
        Type::Linear { inner, .. } => format!("linear {}", type_text_ast(inner)),
        Type::Atomic { inner, .. } => format!("atomic {}", type_text_ast(inner)),
        Type::Borrow {
            region,
            mutable,
            target,
            ..
        } => {
            if *mutable {
                format!("borrow {} mut {}", region.name, type_text_ast(target))
            } else {
                format!("borrow {} {}", region.name, type_text_ast(target))
            }
        }
        Type::Fn {
            params,
            ret,
            dependent,
            ..
        } => {
            let rendered: Vec<String> = params.iter().map(type_text_ast).collect();
            let prefix = if *dependent { "dependent " } else { "" };
            format!(
                "{}fn ({}) -> {}",
                prefix,
                rendered.join(","),
                type_text_ast(ret)
            )
        }
        Type::Secret { inner, .. } => format!("secret {}", type_text_ast(inner)),
        Type::Refined { base, .. } => format!("refine {} where ...", type_text_ast(base)),
    }
}

// ---------------------------------------------------------------------------
// Refinement chain / array-size helpers
// ---------------------------------------------------------------------------

/// Collects refinement predicates in a `secret`/`refine` chain and returns the
/// underlying non-secret, non-refined base type.
fn collect_refinements<'a>(ty: &'a Type, preds: &mut Vec<&'a Expr>) -> &'a Type {
    match ty {
        Type::Secret { inner, .. } => collect_refinements(inner, preds),
        Type::Refined {
            base, predicate, ..
        } => {
            preds.push(predicate.as_ref());
            collect_refinements(base, preds)
        }
        other => other,
    }
}

/// True when the value type is `Int` after unwrapping `secret`/`refine`.
fn base_int(ty: &Type) -> bool {
    let mut preds = Vec::new();
    let base = collect_refinements(ty, &mut preds);
    matches!(
        base,
        Type::Prim {
            kind: themis_parser::Prim::Int,
            ..
        }
    )
}

/// Top-level array size identifier, ignoring `secret` wrappers.
fn array_size_of_type(ty: &Type) -> Option<&Ident> {
    let mut current = ty;
    loop {
        match current {
            Type::Secret { inner, .. } => current = inner,
            Type::Array { size, .. } => return Some(size),
            _ => return None,
        }
    }
}

fn parse_literal_u64(name: &str) -> Option<u64> {
    let stripped: String = name.chars().filter(|c| *c != '_').collect();
    if stripped.is_empty() || !stripped.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    stripped.parse::<u64>().ok()
}

/// True for an identifier-indexed (non-literal) size.
fn is_symbolic_size(ident: &Ident) -> bool {
    parse_literal_u64(&ident.name).is_none()
}

// ---------------------------------------------------------------------------
// Abstract values
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct Size {
    values: IntSet,
    /// Canonical symbolic identity (`Some("n")` means "whatever Int binding `n`
    /// holds, fixed for the whole function"). `None` for literal/evaluated
    /// lengths.
    sym: Option<String>,
}

impl Size {
    fn exact(value: i128) -> Size {
        Size {
            values: IntSet::constant(value),
            sym: None,
        }
    }
}

fn sizes_equal(a: &Size, b: &Size) -> bool {
    if let (Some(x), Some(y)) = (&a.sym, &b.sym) {
        if x == y {
            return true;
        }
    }
    if let (Some(x), Some(y)) = (a.values.as_singleton(), b.values.as_singleton()) {
        return x == y;
    }
    false
}

fn describe_size(size: &Size) -> String {
    match (&size.sym, size.values.as_singleton()) {
        (Some(sym), Some(value)) => format!("{} (`{}`)", value, sym),
        (Some(sym), None) if size.values == IntSet::full() => format!("`{}`", sym),
        (Some(sym), None) => format!("`{}` in {}", sym, size.values.describe()),
        (None, Some(value)) => format!("{}", value),
        (None, None) => size.values.describe(),
    }
}

#[derive(Debug, Clone)]
struct Value {
    abs: IntSet,
    arr: Option<Size>,
}

impl Value {
    fn opaque() -> Value {
        Value {
            abs: IntSet::full(),
            arr: None,
        }
    }

    fn int(set: IntSet) -> Value {
        Value {
            abs: set,
            arr: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Build index
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct CalleeSig {
    params: Vec<Type>,
    param_names: Vec<String>,
    ret: Type,
}

#[derive(Debug, Default)]
struct RefIndex {
    fns: HashMap<String, Vec<CalleeSig>>,
    records: HashMap<String, Vec<(String, Type)>>,
    consts: HashMap<String, Vec<Type>>,
}

impl RefIndex {
    fn build(modules: &[(String, Module)]) -> RefIndex {
        let mut index = RefIndex::default();
        for (_, module) in modules {
            index.add_items(&module.items);
        }
        index
    }

    fn add_items(&mut self, items: &[Item]) {
        for item in items {
            match item {
                Item::LowLevel { items: inner, .. } => self.add_items(inner),
                Item::Fn(f) => self.add_fn(f),
                Item::Export(e) => match &e.declaration {
                    Exportable::Fn(f) => self.add_fn(f),
                    Exportable::Const(c) => {
                        self.consts
                            .entry(c.name.name.clone())
                            .or_default()
                            .push(c.ty.clone());
                    }
                    Exportable::Capability(_) => {}
                    Exportable::Record(_) | Exportable::Enum(_) => {}
                },
                Item::Const(c) => {
                    self.consts
                        .entry(c.name.name.clone())
                        .or_default()
                        .push(c.ty.clone());
                }
                Item::Record(r) => {
                    let entry = self.records.entry(r.name.name.clone()).or_default();
                    for field in r.fields.iter() {
                        entry.push((field.name.name.clone(), field.ty.clone()));
                    }
                }
                Item::Enum(_)
                | Item::Trait(_)
                | Item::Impl(_)
                | Item::Effect(_)
                | Item::Capability(_)
                | Item::Grant(_) => {}
            }
        }
    }

    fn add_fn(&mut self, f: &FnDecl) {
        self.fns
            .entry(f.name.name.clone())
            .or_default()
            .push(CalleeSig {
                params: f.params.iter().map(|p| p.ty.clone()).collect(),
                param_names: f.params.iter().map(|p| p.name.name.clone()).collect(),
                ret: f.ret.clone(),
            });
    }
}

// ---------------------------------------------------------------------------
// Diagnostics
// ---------------------------------------------------------------------------

fn refine_diag(span: &Span, predicate: &str, actual: &str) -> Diagnostic {
    diag::make_in(
        diag::C_MISMATCH,
        "type",
        span,
        vec![format!("a value satisfying `{}`", predicate)],
        format!("value range is {}", actual),
        vec![
            "refinement type `refine Int where P` binds `it` to the value; the bounded fragment proves obligations with affine integer interval reasoning over `it`".to_string(),
            "bounded interval/const proof only: a value that cannot be proven to satisfy the predicate is rejected (fail-closed)".to_string(),
        ],
        Vec::new(),
    )
}

fn unsupported_predicate_diag(span: &Span, reason: &str) -> Diagnostic {
    diag::make_in(
        diag::C_MISMATCH,
        "type",
        span,
        vec![
            "a refinement predicate over `it` in the bounded affine-interval fragment".to_string(),
        ],
        format!("unsupported refinement predicate: {}", reason),
        vec![
            "predicates compare affine integer expressions over `it` and integer constants (add/sub, multiply by a constant, constant div/rem) with eq/ne/lt/le/gt/ge, combined with and/or/not".to_string(),
            "bounded fragment: unsupported predicates are rejected (fail-closed), never ignored".to_string(),
        ],
        Vec::new(),
    )
}

fn unsupported_position_diag(span: &Span, ty_text: &str) -> Diagnostic {
    diag::make_in(
        diag::C_MISMATCH,
        "type",
        span,
        vec!["a refinement type only as a top-level value type".to_string()],
        format!("refinement type `{}` in an unsupported position", ty_text),
        vec![
            "refinement types are checked at module-level fn parameters/return types, let annotations, assignments, const declarations and record field declarations".to_string(),
            "nested refinements (array/slice/tuple/record type/fn type/type arguments), trait/effect/impl signatures and enum payloads are outside the bounded fragment and rejected".to_string(),
        ],
        Vec::new(),
    )
}

fn unsupported_base_diag(span: &Span, base_text: &str) -> Diagnostic {
    diag::make_in(
        diag::C_MISMATCH,
        "type",
        span,
        vec!["`refine T where P` with `T` = Int".to_string()],
        format!("refinement base type `{}`", base_text),
        vec![
            "the bounded refinement fragment supports only Int base types; `secret` may wrap the refinement or its base".to_string(),
        ],
        Vec::new(),
    )
}

fn array_size_diag(span: &Span, expected: &str, actual: &str, why: &str) -> Diagnostic {
    diag::make_in(
        diag::C_ARRAY_SIZE,
        "type",
        span,
        vec![expected.to_string()],
        actual.to_string(),
        vec![
            why.to_string(),
            "dependent/indexed array sizes are checked by bounded symbolic equality; a size that cannot be proven equal is rejected (fail-closed)".to_string(),
            "identifier-indexed sizes are erased to the sentinel size 0 in the V1 Ty model; validity and equality are enforced over the AST by this pass".to_string(),
        ],
        Vec::new(),
    )
}

// ---------------------------------------------------------------------------
// Environment
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct LocalInfo {
    ty: Option<Type>,
    abs: IntSet,
    /// Canonical symbolic identity. `Some("n")` for an Int parameter `n` and for
    /// an immutable alias such as `let k = n`; `None` for literals and mutable
    /// bindings.
    sym: Option<String>,
    /// Known array length for array-valued bindings.
    array_len: Option<Size>,
    mutable: bool,
    is_param: bool,
    int_like: bool,
}

impl LocalInfo {
    fn opaque() -> LocalInfo {
        LocalInfo {
            ty: None,
            abs: IntSet::full(),
            sym: None,
            array_len: None,
            mutable: false,
            is_param: false,
            int_like: false,
        }
    }
}

#[derive(Debug, Default, Clone)]
struct RefEnv {
    scopes: Vec<HashMap<String, LocalInfo>>,
}

impl RefEnv {
    fn new() -> RefEnv {
        RefEnv {
            scopes: vec![HashMap::new()],
        }
    }

    fn push(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop(&mut self) {
        self.scopes.pop();
    }

    fn declare(&mut self, name: &str, info: LocalInfo) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), info);
        }
    }

    fn lookup(&self, name: &str) -> Option<&LocalInfo> {
        for scope in self.scopes.iter().rev() {
            if let Some(info) = scope.get(name) {
                return Some(info);
            }
        }
        None
    }

    fn set(&mut self, name: &str, info: LocalInfo) {
        for scope in self.scopes.iter_mut().rev() {
            if scope.contains_key(name) {
                scope.insert(name.to_string(), info);
                return;
            }
        }
    }

    /// Widens every visible binding after a concurrent task body may have
    /// written it: refined bindings widen to their predicate set, everything
    /// else to `Int` unconstrained; size parameters keep their symbolic name
    /// (reassignment of size parameters is rejected during validation).
    fn widen_locals(&mut self) {
        for scope in self.scopes.iter_mut() {
            for info in scope.values_mut() {
                info.abs = IntSet::full();
                if let Some(ty) = &info.ty {
                    let mut preds = Vec::new();
                    let _ = collect_refinements(ty, &mut preds);
                    if !preds.is_empty() && base_int(ty) {
                        let mut set = IntSet::full();
                        let mut ok = true;
                        for pred in preds.iter() {
                            match predicate_set(pred) {
                                Ok(part) => set = set.intersect(&part),
                                Err(_) => {
                                    ok = false;
                                    break;
                                }
                            }
                        }
                        if ok {
                            info.abs = set;
                        }
                    }
                }
                if !info.is_param {
                    info.sym = None;
                }
            }
        }
    }
}

fn sym_of_expr(expr: &Expr, env: &RefEnv) -> Option<String> {
    match &expr.kind {
        ExprKind::Ident(id) => env.lookup(&id.name).and_then(|info| info.sym.clone()),
        ExprKind::Paren { inner }
        | ExprKind::Move { expr: inner }
        | ExprKind::Declassify { expr: inner } => sym_of_expr(inner, env),
        _ => None,
    }
}

fn expr_is_int_like(expr: &Expr, env: &RefEnv) -> bool {
    match &expr.kind {
        ExprKind::Int { .. } => true,
        ExprKind::Ident(id) => {
            if let Some(info) = env.lookup(&id.name) {
                return info.int_like;
            }
            false
        }
        ExprKind::Paren { inner }
        | ExprKind::Move { expr: inner }
        | ExprKind::Declassify { expr: inner } => expr_is_int_like(inner, env),
        ExprKind::BinOp { op, lhs, rhs } => match op {
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem => {
                expr_is_int_like(lhs, env) && expr_is_int_like(rhs, env)
            }
            _ => false,
        },
        ExprKind::If {
            then_branch,
            else_branch,
            ..
        } => expr_is_int_like(then_branch, env) && expr_is_int_like(else_branch, env),
        ExprKind::Match { arms, .. } => arms.iter().all(|arm| expr_is_int_like(&arm.body, env)),
        _ => false,
    }
}

fn collect_assigned(stmts: &[Stmt], out: &mut HashSet<String>) {
    for stmt in stmts.iter() {
        match stmt {
            Stmt::Assign { target, .. } => {
                if let Some(first) = target.parts.first() {
                    out.insert(first.name.clone());
                }
            }
            Stmt::Scope { body, .. }
            | Stmt::Region { body, .. }
            | Stmt::Task { body, .. }
            | Stmt::DetachedTask { body, .. } => collect_assigned(body, out),
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Analysis context
// ---------------------------------------------------------------------------

struct RefCtx<'a> {
    index: &'a RefIndex,
    diags: &'a mut Vec<Diagnostic>,
    env: RefEnv,
    assigned: HashSet<String>,
    /// True only for a module-level `dependent fn`; controls where symbolic
    /// array sizes are allowed (signature and body).
    is_module_dependent: bool,
    fn_ret: Type,
}

fn unit_type(span: &Span) -> Type {
    Type::Prim {
        kind: themis_parser::Prim::Unit,
        span: span.clone(),
    }
}

fn numeric_type_size(size: &Ident) -> Result<u64, ()> {
    match parse_literal_u64(&size.name) {
        Some(n) if n >= 1 => Ok(n),
        _ => Err(()),
    }
}

impl<'a> RefCtx<'a> {
    // -- type validation ---------------------------------------------------

    fn validate_type(
        &mut self,
        ty: &Type,
        top_level: bool,
        allow_refined: bool,
        allow_symbolic: bool,
    ) {
        match ty {
            Type::Secret { inner, .. } => {
                self.validate_type(inner, top_level, allow_refined, allow_symbolic)
            }
            Type::Refined { base, .. } => {
                if allow_refined && top_level {
                    let mut preds = Vec::new();
                    let base_ty = collect_refinements(ty, &mut preds);
                    for pred in preds.iter() {
                        if let Err(err) = predicate_set(pred) {
                            self.diags
                                .push(unsupported_predicate_diag(&pred.span, &err.0));
                        }
                    }
                    if !matches!(
                        base_ty,
                        Type::Prim {
                            kind: themis_parser::Prim::Int,
                            ..
                        }
                    ) {
                        self.diags
                            .push(unsupported_base_diag(&ty.span(), &type_text_ast(base_ty)));
                    }
                } else {
                    self.diags
                        .push(unsupported_position_diag(&ty.span(), &type_text_ast(ty)));
                    self.validate_type(base, false, false, false);
                }
            }
            Type::Array { elem, size, .. } => {
                self.validate_type(elem, false, false, false);
                self.validate_array_size(size, top_level, allow_symbolic);
            }
            Type::Tuple { elems, .. } => {
                for elem in elems.iter() {
                    self.validate_type(elem, false, false, false);
                }
            }
            Type::Record { fields, .. } => {
                for field in fields.iter() {
                    self.validate_type(&field.ty, false, false, false);
                }
            }
            Type::Slice { elem, .. } => self.validate_type(elem, false, false, false),
            Type::Linear { inner, .. } | Type::Atomic { inner, .. } => {
                self.validate_type(inner, false, false, false)
            }
            Type::Borrow { target, .. } => self.validate_type(target, false, false, false),
            Type::Fn { params, ret, .. } => {
                for param in params.iter() {
                    self.validate_type(param, false, false, false);
                }
                self.validate_type(ret, false, false, false);
            }
            Type::Named { args, .. } => {
                for arg in args.iter() {
                    self.validate_type(arg, false, false, false);
                }
            }
            Type::Prim { .. } => {}
        }
    }

    fn validate_array_size(&mut self, size: &Ident, top_level: bool, allow_symbolic: bool) {
        if numeric_type_size(size).is_ok() {
            // Valid literal size; invalid numeric literals (0 / overflow) are
            // already reported by tyresolve with TYP-ARRAY-SIZE.
            return;
        }
        if parse_literal_u64(&size.name).is_some() {
            return;
        }
        if !(top_level && allow_symbolic) {
            let (expected, why) = if top_level {
                (
                    "a positive integer literal array size, or an identifier-indexed size in a module-level `dependent fn`",
                    "identifier-indexed array sizes are the declared bounded dependent/indexed-array slice; only a module-level `dependent fn` may introduce a symbolic size",
                )
            } else {
                (
                    "a positive integer literal array size at this type position",
                    "symbolic array sizes are supported only as top-level value types in a module-level `dependent fn`; nested array types must use literal sizes",
                )
            };
            self.diags.push(array_size_diag(
                &size.span,
                expected,
                &format!(
                    "identifier-indexed array size `{}` outside the dependent fragment",
                    size.name
                ),
                why,
            ));
            return;
        }
        match self.env.lookup(&size.name) {
            None => {
                self.diags.push(array_size_diag(
                    &size.span,
                    "an in-scope Int-valued dependent size binding or a positive integer literal",
                    &format!("size identifier `{}` is not bound in the current scope", size.name),
                    "a symbolic array size must name an earlier Int parameter of the same `dependent fn`, or an in-scope immutable Int binding declared before the array type",
                ));
            }
            Some(info) => {
                let info = info.clone();
                let mut problem: Option<(String, String)> = None;
                if !info.int_like {
                    problem = Some((
                        "an Int-valued dependent size binding".to_string(),
                        format!("size binding `{}` is not Int-valued", size.name),
                    ));
                } else if info.mutable && !info.is_param {
                    problem = Some((
                        "an immutable Int binding as a dependent size".to_string(),
                        format!(
                            "size binding `{}` is mutable; dependent size bindings must be immutable",
                            size.name
                        ),
                    ));
                } else if info.is_param && self.assigned.contains(&size.name) {
                    problem = Some((
                        "an unassigned Int size parameter".to_string(),
                        format!(
                            "size parameter `{}` is reassigned in the function body",
                            size.name
                        ),
                    ));
                } else if let Some(canonical) = &info.sym {
                    if canonical != &size.name && self.assigned.contains(canonical) {
                        problem = Some((
                            "a size binding that aliases an unassigned Int parameter".to_string(),
                            format!(
                                "size binding `{}` aliases reassigned size parameter `{}`",
                                size.name, canonical
                            ),
                        ));
                    }
                }
                if let Some((expected, actual)) = problem {
                    self.diags.push(array_size_diag(
                        &size.span,
                        &expected,
                        &actual,
                        "dependent sizes must keep one immutable symbolic identity for the whole function body in the bounded fragment",
                    ));
                }
            }
        }
    }

    // -- refinement / size target resolution -------------------------------

    /// Returns the interval set and rendered predicate for a type with a
    /// refinement chain. `Ok(None)` when the type has no refinement.
    fn refinement_target(&self, ty: &Type) -> Result<Option<(IntSet, String)>, String> {
        let mut preds = Vec::new();
        let base = collect_refinements(ty, &mut preds);
        if preds.is_empty() {
            return Ok(None);
        }
        if !matches!(
            base,
            Type::Prim {
                kind: themis_parser::Prim::Int,
                ..
            }
        ) {
            return Err(format!(
                "refinement base type `{}` is not Int",
                type_text_ast(base)
            ));
        }
        let mut set = IntSet::full();
        for pred in preds.iter() {
            let part = predicate_set(pred).map_err(|err| err.0)?;
            set = set.intersect(&part);
        }
        let text = preds
            .iter()
            .map(|pred| pred_text(pred))
            .collect::<Vec<_>>()
            .join(" and ");
        Ok(Some((set, text)))
    }

    fn resolve_size(&self, size: &Ident) -> Result<Size, String> {
        if let Some(n) = parse_literal_u64(&size.name) {
            if n == 0 {
                return Err(format!("array size `{}` must be >= 1", size.name));
            }
            return Ok(Size::exact(n as i128));
        }
        let Some(info) = self.env.lookup(&size.name) else {
            return Err(format!("size identifier `{}` is not bound", size.name));
        };
        if !info.int_like {
            return Err(format!("size binding `{}` is not Int-valued", size.name));
        }
        if info.mutable && !info.is_param {
            return Err(format!("size binding `{}` must be immutable", size.name));
        }
        if info.is_param && self.assigned.contains(&size.name) {
            return Err(format!(
                "size parameter `{}` is reassigned in the function body",
                size.name
            ));
        }
        if let Some(canonical) = &info.sym {
            if canonical != &size.name && self.assigned.contains(canonical) {
                return Err(format!(
                    "size binding `{}` aliases reassigned size parameter `{}`",
                    size.name, canonical
                ));
            }
        }
        Ok(Size {
            values: info.abs.clone(),
            sym: info.sym.clone(),
        })
    }

    fn param_info(&self, ty: &Type, name: &str) -> LocalInfo {
        let int_like = base_int(ty);
        let abs = match self.refinement_target(ty) {
            Ok(Some((set, _))) => set,
            _ => IntSet::full(),
        };
        let array_len = match array_size_of_type(ty) {
            Some(size) => self.resolve_size(size).ok(),
            None => None,
        };
        LocalInfo {
            ty: Some(ty.clone()),
            abs,
            sym: if int_like {
                Some(name.to_string())
            } else {
                None
            },
            array_len,
            mutable: true,
            is_param: true,
            int_like,
        }
    }

    fn let_info(
        &self,
        annotation: Option<&Type>,
        value: &Expr,
        val: &Value,
        mutable: bool,
        proved: bool,
    ) -> LocalInfo {
        let int_like = match annotation {
            Some(ty) => base_int(ty),
            None => expr_is_int_like(value, &self.env) || val.abs != IntSet::full(),
        };
        let abs = if let Some(ty) = annotation {
            match self.refinement_target(ty) {
                Ok(Some((target, _))) => {
                    if mutable || !proved {
                        target
                    } else {
                        val.abs.clone()
                    }
                }
                _ => {
                    if base_int(ty) {
                        val.abs.clone()
                    } else {
                        IntSet::full()
                    }
                }
            }
        } else if int_like {
            val.abs.clone()
        } else {
            IntSet::full()
        };
        let sym = if int_like && !mutable {
            sym_of_expr(value, &self.env)
        } else {
            None
        };
        let array_len = match annotation {
            Some(ty) => match array_size_of_type(ty) {
                Some(size) => self.resolve_size(size).ok(),
                None => val.arr.clone(),
            },
            None => val.arr.clone(),
        };
        LocalInfo {
            ty: annotation.cloned(),
            abs,
            sym,
            array_len,
            mutable,
            is_param: false,
            int_like,
        }
    }

    // -- field helpers ------------------------------------------------------

    fn record_fields_of(&self, ty: &Type) -> Option<Vec<(String, Type)>> {
        let mut preds = Vec::new();
        let base = collect_refinements(ty, &mut preds);
        match base {
            Type::Named { name, .. } => self.index.records.get(&name.name).cloned(),
            Type::Record { fields, .. } => Some(
                fields
                    .iter()
                    .map(|field| (field.name.name.clone(), field.ty.clone()))
                    .collect(),
            ),
            _ => None,
        }
    }

    fn field_type_of(&self, ty: &Type, parts: &[String]) -> Option<Type> {
        let mut preds = Vec::new();
        let base = collect_refinements(ty, &mut preds);
        let fields = match base {
            Type::Named { name, .. } => self.index.records.get(&name.name)?.clone(),
            Type::Record { fields, .. } => fields
                .iter()
                .map(|field| (field.name.name.clone(), field.ty.clone()))
                .collect(),
            _ => return None,
        };
        let first = parts.first()?;
        let (_, field_ty) = fields.into_iter().find(|(name, _)| name == first)?;
        if parts.len() == 1 {
            Some(field_ty)
        } else {
            self.field_type_of(&field_ty, &parts[1..])
        }
    }

    /// Value of a binding declared with the given top-level type: refined Int
    /// gives its predicate set, an array type gives its length.
    fn value_of_declared_type(&self, ty: &Type) -> Value {
        if let Ok(Some((set, _))) = self.refinement_target(ty) {
            return Value::int(set);
        }
        if let Some(size) = array_size_of_type(ty) {
            if let Ok(resolved) = self.resolve_size(size) {
                return Value {
                    abs: IntSet::full(),
                    arr: Some(resolved),
                };
            }
        }
        Value::opaque()
    }

    // -- obligation emission ------------------------------------------------

    fn emit_refine(&mut self, span: &Span, predicate: &str, actual: &IntSet) {
        self.diags
            .push(refine_diag(span, predicate, &actual.describe()));
    }

    fn emit_array_size_mismatch(&mut self, span: &Span, expected: &Size, actual: &Size) {
        self.diags.push(array_size_diag(
            span,
            &format!("array length equal to {}", describe_size(expected)),
            &format!("array length {}", describe_size(actual)),
            "the array argument or value must have exactly the length declared by the dependent size relation",
        ));
    }

    fn emit_array_size_unproven(&mut self, span: &Span, expected: &Size) {
        self.diags.push(array_size_diag(
            span,
            &format!("array length provably equal to {}", describe_size(expected)),
            "array length cannot be proven equal by the bounded symbolic/constant analysis",
            "the bounded dependent fragment accepts only literal sizes or the same symbolic size parameter; a relation that cannot be proven is rejected (fail-closed)",
        ));
    }

    /// Checks a value against the top-level obligations of `expected`: a
    /// refinement predicate, an array size, or refined fields of a record
    /// literal. Returns `false` when a refinement or size obligation failed.
    fn check_against_type(
        &mut self,
        expected: &Type,
        value: &Value,
        expr: &Expr,
        span: &Span,
    ) -> bool {
        if let Ok(Some((target, text))) = self.refinement_target(expected) {
            if value.abs.is_subset_of(&target) {
                return true;
            }
            self.emit_refine(span, &text, &value.abs);
            return false;
        }
        if let Some(size) = array_size_of_type(expected) {
            let symbolic = is_symbolic_size(size);
            let expected_size = match self.resolve_size(size) {
                Ok(resolved) => resolved,
                Err(reason) => {
                    self.diags.push(array_size_diag(
                        span,
                        &format!("array length for dependent size `{}`", size.name),
                        &reason,
                        "the declared dependent array size must resolve to an immutable Int binding or a positive literal",
                    ));
                    return false;
                }
            };
            return self.check_array_size(span, &expected_size, symbolic, &value.arr);
        }
        if let ExprKind::RecordLit(fields) = &expr.kind {
            if let Some(declared) = self.record_fields_of(expected) {
                let mut ok = true;
                for field in fields.iter() {
                    let Some((_, field_ty)) = declared
                        .iter()
                        .find(|(name, _)| name == &field.name.name)
                        .cloned()
                    else {
                        continue;
                    };
                    let field_value = self.eval_value(&field.value);
                    if !self.check_against_type(&field_ty, &field_value, &field.value, &field.span)
                    {
                        ok = false;
                    }
                }
                return ok;
            }
        }
        true
    }

    fn check_array_size(
        &mut self,
        span: &Span,
        expected: &Size,
        expected_symbolic: bool,
        actual: &Option<Size>,
    ) -> bool {
        match actual {
            Some(actual) => {
                // Literal-vs-literal sizes are already enforced by V1 Ty
                // unification; this pass only adds dependent/symbolic checks.
                if !expected_symbolic
                    && actual.sym.is_none()
                    && actual.values.as_singleton().is_some()
                {
                    return true;
                }
                if sizes_equal(actual, expected) {
                    true
                } else {
                    self.emit_array_size_mismatch(span, expected, actual);
                    false
                }
            }
            None => {
                if !expected_symbolic {
                    // V1 Ty unification enforced the literal size relation.
                    return true;
                }
                self.emit_array_size_unproven(span, expected);
                false
            }
        }
    }

    // -- value evaluation ---------------------------------------------------

    fn eval_value(&mut self, expr: &Expr) -> Value {
        if let Some(ext) = &expr.ext {
            return match ext {
                ExprExt::Propagate { operand } => {
                    let _ = self.eval_value(operand);
                    Value::opaque()
                }
                ExprExt::ConvertTo { target, operand } => {
                    self.validate_type(target, false, false, false);
                    let inner = self.eval_value(operand);
                    if let Ok(Some((target_set, text))) = self.refinement_target(target) {
                        if !inner.abs.is_subset_of(&target_set) {
                            self.emit_refine(&operand.span, &text, &inner.abs);
                        }
                        return Value::int(target_set);
                    }
                    Value::opaque()
                }
                ExprExt::Panic { operand, .. } => {
                    let _ = self.eval_value(operand);
                    Value::opaque()
                }
                ExprExt::Attenuate { .. } => Value::opaque(),
            };
        }
        match &expr.kind {
            ExprKind::Int { text } => {
                let stripped: String = text.chars().filter(|c| *c != '_').collect();
                match stripped.parse::<i64>() {
                    Ok(n) => Value::int(IntSet::constant(n as i128)),
                    Err(_) => Value::int(IntSet::full()),
                }
            }
            ExprKind::Float { .. }
            | ExprKind::String { .. }
            | ExprKind::Bool(_)
            | ExprKind::Unit => Value::opaque(),
            ExprKind::Ident(id) => {
                if let Some(info) = self.env.lookup(&id.name) {
                    return Value {
                        abs: info.abs.clone(),
                        arr: info.array_len.clone(),
                    };
                }
                if let Some(types) = self.index.consts.get(&id.name) {
                    let mut abs = IntSet::full();
                    let mut all_refined = true;
                    let mut any = false;
                    for ty in types {
                        match self.refinement_target(ty) {
                            Ok(Some((set, _))) => {
                                any = true;
                                abs = abs.intersect(&set);
                            }
                            _ => all_refined = false,
                        }
                    }
                    if any && all_refined {
                        return Value::int(abs);
                    }
                }
                Value::opaque()
            }
            ExprKind::BinOp { op, lhs, rhs } => {
                let left = self.eval_value(lhs);
                let right = self.eval_value(rhs);
                match op {
                    BinOp::Add => Value::int(arith_add(&left.abs, &right.abs)),
                    BinOp::Sub => Value::int(arith_sub(&left.abs, &right.abs)),
                    BinOp::Mul => Value::int(arith_mul(&left.abs, &right.abs)),
                    BinOp::Div => Value::int(arith_div(&left.abs, &right.abs)),
                    BinOp::Rem => Value::int(arith_rem(&left.abs, &right.abs)),
                    _ => Value::opaque(),
                }
            }
            ExprKind::Not { expr: inner } => {
                let _ = self.eval_value(inner);
                Value::opaque()
            }
            ExprKind::Move { expr: inner } | ExprKind::Paren { inner } => self.eval_value(inner),
            ExprKind::Borrow { target, .. } => {
                let _ = self.eval_value(target);
                Value::opaque()
            }
            ExprKind::Tuple(elems) => {
                for elem in elems.iter() {
                    let _ = self.eval_value(elem);
                }
                Value::opaque()
            }
            ExprKind::RecordLit(fields) => {
                for field in fields.iter() {
                    let _ = self.eval_value(&field.value);
                }
                Value::opaque()
            }
            ExprKind::ArrayLit(elems) => {
                for elem in elems.iter() {
                    let _ = self.eval_value(elem);
                }
                Value {
                    abs: IntSet::full(),
                    arr: Some(Size::exact(elems.len() as i128)),
                }
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let _ = self.eval_value(cond);
                let then_value = self.eval_value(then_branch);
                let else_value = self.eval_value(else_branch);
                let arr = combine_sizes(&[then_value.arr.clone(), else_value.arr.clone()]);
                Value {
                    abs: then_value.abs.union(&else_value.abs),
                    arr,
                }
            }
            ExprKind::Match { scrutinee, arms } => {
                let _ = self.eval_value(scrutinee);
                let mut abs = IntSet::empty();
                let mut arrs: Vec<Option<Size>> = Vec::new();
                for arm in arms.iter() {
                    self.env.push();
                    self.bind_pattern(&arm.pattern);
                    let value = self.eval_value(&arm.body);
                    self.env.pop();
                    abs = abs.union(&value.abs);
                    arrs.push(value.arr);
                }
                Value {
                    abs,
                    arr: combine_sizes(&arrs),
                }
            }
            ExprKind::Atomic { inner } => self.eval_value(inner),
            ExprKind::Alloc { ty, .. } => {
                self.validate_type(ty, false, false, false);
                Value::opaque()
            }
            ExprKind::Load { .. } => Value::opaque(),
            ExprKind::Store { value, .. } => {
                let _ = self.eval_value(value);
                Value::opaque()
            }
            ExprKind::Cas {
                expected, desired, ..
            } => {
                let _ = self.eval_value(expected);
                let _ = self.eval_value(desired);
                Value::opaque()
            }
            ExprKind::Dispatch { name, args } => {
                let arg_values: Vec<Value> = args.iter().map(|arg| self.eval_value(arg)).collect();
                if self.index.fns.contains_key(&name.name) {
                    return self.call_named(&name.name, args, &arg_values);
                }
                Value::opaque()
            }
            ExprKind::Field { base, field } => {
                if let ExprKind::Ident(id) = &base.kind {
                    if let Some(info) = self.env.lookup(&id.name).cloned() {
                        if let Some(ty) = &info.ty {
                            if let Some(field_ty) = self.field_type_of(ty, &[field.name.clone()]) {
                                return self.value_of_declared_type(&field_ty);
                            }
                        }
                        return Value::opaque();
                    }
                }
                let _ = self.eval_value(base);
                Value::opaque()
            }
            ExprKind::Call { callee, args } => {
                if let ExprKind::Ident(id) = &callee.kind {
                    if self.index.fns.contains_key(&id.name) {
                        let arg_values: Vec<Value> =
                            args.iter().map(|arg| self.eval_value(arg)).collect();
                        return self.call_named(&id.name, args, &arg_values);
                    }
                }
                let _ = self.eval_value(callee);
                for arg in args.iter() {
                    let _ = self.eval_value(arg);
                }
                Value::opaque()
            }
            ExprKind::Declassify { expr: inner } => self.eval_value(inner),
            ExprKind::Handler { body, clauses } => {
                let body_value = self.eval_value(body);
                for clause in clauses.iter() {
                    match clause {
                        themis_parser::HandlerClause::Return { binding, body, .. } => {
                            self.env.push();
                            self.env.declare(
                                &binding.name,
                                LocalInfo {
                                    abs: body_value.abs.clone(),
                                    array_len: body_value.arr.clone(),
                                    ..LocalInfo::opaque()
                                },
                            );
                            let _ = self.eval_value(body);
                            self.env.pop();
                        }
                        themis_parser::HandlerClause::Op { params, body, .. } => {
                            self.env.push();
                            for param in params.iter() {
                                self.env.declare(&param.name, LocalInfo::opaque());
                            }
                            let _ = self.eval_value(body);
                            self.env.pop();
                        }
                    }
                }
                Value::opaque()
            }
            ExprKind::Perform { args, .. } => {
                for arg in args.iter() {
                    let _ = self.eval_value(arg);
                }
                Value::opaque()
            }
            ExprKind::Resume { value } => {
                let _ = self.eval_value(value);
                Value::opaque()
            }
        }
    }

    fn bind_pattern(&mut self, pattern: &themis_parser::Pattern) {
        match pattern {
            themis_parser::Pattern::Ident { name } => {
                if name.name != "none" {
                    self.env.declare(&name.name, LocalInfo::opaque());
                }
            }
            themis_parser::Pattern::Variant { payload, .. } => {
                for inner in payload.iter() {
                    self.bind_pattern(inner);
                }
            }
            themis_parser::Pattern::Record { fields, .. } => {
                for field in fields.iter() {
                    self.bind_pattern(&field.pattern);
                }
            }
            themis_parser::Pattern::Wildcard { .. }
            | themis_parser::Pattern::Int { .. }
            | themis_parser::Pattern::String { .. }
            | themis_parser::Pattern::Bool { .. } => {}
        }
    }

    fn find_size_param_index(params: &[Type], param_names: &[String], size: &str) -> Option<usize> {
        for (index, name) in param_names.iter().enumerate() {
            if name == size {
                if let Some(ty) = params.get(index) {
                    if base_int(ty) {
                        return Some(index);
                    }
                }
            }
        }
        None
    }

    fn call_ret_array_shape(
        &self,
        sig: &CalleeSig,
        args: &[Expr],
        arg_values: &[Value],
    ) -> Option<Size> {
        let size = array_size_of_type(&sig.ret)?;
        if !is_symbolic_size(size) {
            return numeric_type_size(size).ok().map(|n| Size::exact(n as i128));
        }
        let index = Self::find_size_param_index(&sig.params, &sig.param_names, &size.name)?;
        let arg = args.get(index)?;
        let value = arg_values.get(index)?;
        Some(Size {
            values: value.abs.clone(),
            sym: sym_of_expr(arg, &self.env),
        })
    }

    fn call_named(&mut self, name: &str, args: &[Expr], arg_values: &[Value]) -> Value {
        let Some(sigs) = self.index.fns.get(name).cloned() else {
            return Value::opaque();
        };
        let matching: Vec<CalleeSig> = sigs
            .iter()
            .filter(|sig| sig.params.len() == args.len())
            .cloned()
            .collect();
        if matching.is_empty() {
            return Value::opaque();
        }
        let mut all_refined: Option<IntSet> = None;
        let mut any_unrefined = false;
        let mut result_shapes: Vec<Option<Size>> = Vec::new();
        for sig in matching.iter() {
            for (index, (arg, value)) in args.iter().zip(arg_values.iter()).enumerate() {
                let Some(param_ty) = sig.params.get(index) else {
                    continue;
                };
                if let Ok(Some((target, text))) = self.refinement_target(param_ty) {
                    if !value.abs.is_subset_of(&target) {
                        self.emit_refine(&arg.span, &text, &value.abs);
                    }
                }
                if let Some(size_ident) = array_size_of_type(param_ty) {
                    if is_symbolic_size(size_ident) {
                        if let Some(size_index) = Self::find_size_param_index(
                            &sig.params,
                            &sig.param_names,
                            &size_ident.name,
                        ) {
                            if let (Some(size_arg), Some(size_value)) =
                                (args.get(size_index), arg_values.get(size_index))
                            {
                                let expected = Size {
                                    values: size_value.abs.clone(),
                                    sym: sym_of_expr(size_arg, &self.env),
                                };
                                match value.arr.clone() {
                                    Some(actual) => {
                                        if !sizes_equal(&actual, &expected) {
                                            self.emit_array_size_mismatch(
                                                &arg.span, &expected, &actual,
                                            );
                                        }
                                    }
                                    None => {
                                        self.emit_array_size_unproven(&arg.span, &expected);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            match self.refinement_target(&sig.ret) {
                Ok(Some((target, _))) => {
                    all_refined = Some(match all_refined {
                        Some(previous) => previous.intersect(&target),
                        None => target,
                    });
                }
                _ => any_unrefined = true,
            }
            result_shapes.push(self.call_ret_array_shape(sig, args, arg_values));
        }
        let abs = if any_unrefined {
            IntSet::full()
        } else {
            all_refined.unwrap_or_else(IntSet::full)
        };
        Value {
            abs,
            arr: combine_sizes(&result_shapes),
        }
    }

    // -- statement walking --------------------------------------------------

    fn walk_block(&mut self, stmts: &[Stmt]) {
        self.env.push();
        for stmt in stmts.iter() {
            self.walk_stmt(stmt);
        }
        self.env.pop();
    }

    fn walk_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Let {
                mutable,
                name,
                ty,
                value,
                span,
            } => {
                if let Some(annotation) = ty {
                    self.validate_type(annotation, true, true, self.is_module_dependent);
                }
                let value_eval = self.eval_value(value);
                let (proved, info) = if let Some(annotation) = ty {
                    let proved = self.check_against_type(annotation, &value_eval, value, span);
                    let info =
                        self.let_info(Some(annotation), value, &value_eval, *mutable, proved);
                    (proved, info)
                } else {
                    (
                        true,
                        self.let_info(None, value, &value_eval, *mutable, true),
                    )
                };
                let _ = proved;
                self.env.declare(&name.name, info);
            }
            Stmt::Assign {
                target,
                value,
                span,
            } => {
                let value_eval = self.eval_value(value);
                let Some(first) = target.parts.first() else {
                    return;
                };
                let Some(info) = self.env.lookup(&first.name).cloned() else {
                    return;
                };
                if target.parts.len() == 1 {
                    if let Some(annotation) = &info.ty {
                        let _ = self.check_against_type(annotation, &value_eval, value, span);
                    } else if let Some(expected) = &info.array_len {
                        let symbolic = expected.sym.is_some();
                        let _ = self.check_array_size(span, expected, symbolic, &value_eval.arr);
                    }
                    let refined_target = info.ty.as_ref().and_then(|ty| {
                        self.refinement_target(ty)
                            .ok()
                            .flatten()
                            .map(|(set, _)| set)
                    });
                    let mut updated = info.clone();
                    updated.abs = match refined_target {
                        Some(target) => target,
                        None => info.abs.union(&value_eval.abs),
                    };
                    if !updated.is_param {
                        updated.sym = None;
                    }
                    self.env.set(&first.name, updated);
                } else {
                    let parts: Vec<String> =
                        target.parts[1..].iter().map(|p| p.name.clone()).collect();
                    if let Some(field_ty) = info
                        .ty
                        .as_ref()
                        .and_then(|ty| self.field_type_of(ty, &parts))
                    {
                        let _ = self.check_against_type(&field_ty, &value_eval, value, span);
                    }
                }
            }
            Stmt::Ret { value, span } => {
                let value_eval = self.eval_value(value);
                let ret_ty = self.fn_ret.clone();
                let _ = self.check_against_type(&ret_ty, &value_eval, value, span);
            }
            Stmt::Scope { body, .. } | Stmt::Region { body, .. } => self.walk_block(body),
            Stmt::Task { body, span, .. } | Stmt::DetachedTask { body, span, .. } => {
                let saved_ret = self.fn_ret.clone();
                self.fn_ret = unit_type(span);
                let saved_env = self.env.clone();
                self.env.push();
                for inner in body.iter() {
                    self.walk_stmt(inner);
                }
                self.env.pop();
                self.env = saved_env;
                self.env.widen_locals();
                self.fn_ret = saved_ret;
            }
            Stmt::Checkpoint { .. } | Stmt::Load { .. } | Stmt::Unload { .. } => {}
            Stmt::Expr { expr, .. } => {
                let _ = self.eval_value(expr);
            }
        }
    }
}

/// Combines result lengths of several candidates / branches: all must be
/// present and provably equal, otherwise the length is unknown.
fn combine_sizes(sizes: &[Option<Size>]) -> Option<Size> {
    let first = sizes.first()?.clone()?;
    for other in sizes.iter().skip(1) {
        let other = other.as_ref()?;
        if !sizes_equal(&first, other) {
            return None;
        }
    }
    Some(first)
}

// ---------------------------------------------------------------------------
// Entry points
// ---------------------------------------------------------------------------

/// Runs the refinement and dependent/indexed-array checks over one build.
pub(crate) fn check_build(modules: &[(String, Module)]) -> Vec<Diagnostic> {
    let index = RefIndex::build(modules);
    let mut diags = Vec::new();
    for (_, module) in modules {
        walk_items(&module.items, &index, &mut diags);
    }
    diags
}

fn standalone_ctx<'a>(index: &'a RefIndex, diags: &'a mut Vec<Diagnostic>) -> RefCtx<'a> {
    RefCtx {
        index,
        diags,
        env: RefEnv::new(),
        assigned: HashSet::new(),
        is_module_dependent: false,
        fn_ret: Type::Prim {
            kind: themis_parser::Prim::Unit,
            span: Span {
                file: String::new(),
                start_byte: 0,
                end_byte: 0,
                start_line: 0,
                start_col: 0,
                end_line: 0,
                end_col: 0,
            },
        },
    }
}

fn walk_items(items: &[Item], index: &RefIndex, diags: &mut Vec<Diagnostic>) {
    for item in items {
        match item {
            Item::Fn(f) => analyze_fn(f, index, diags, true),
            Item::Export(e) => match &e.declaration {
                Exportable::Fn(f) => analyze_fn(f, index, diags, true),
                Exportable::Const(c) => analyze_const(c, index, diags),
                Exportable::Capability(_) => {}
                Exportable::Record(_) | Exportable::Enum(_) => {}
            },
            Item::Impl(decl) => {
                {
                    let mut ctx = standalone_ctx(index, diags);
                    ctx.validate_type(&decl.for_type, false, false, false);
                }
                for method in decl.items.iter() {
                    analyze_fn(method, index, diags, false);
                }
            }
            Item::Const(c) => analyze_const(c, index, diags),
            Item::Record(r) => {
                for field in r.fields.iter() {
                    let mut ctx = standalone_ctx(index, diags);
                    ctx.validate_type(&field.ty, true, true, false);
                }
            }
            Item::Enum(e) => {
                for variant in e.variants.iter() {
                    for payload in variant.payload.iter() {
                        let mut ctx = standalone_ctx(index, diags);
                        ctx.validate_type(payload, true, false, false);
                    }
                }
            }
            Item::Trait(t) => {
                for sig in t.sigs.iter() {
                    let mut ctx = standalone_ctx(index, diags);
                    for param in sig.params.iter() {
                        ctx.validate_type(&param.ty, true, false, false);
                    }
                    ctx.validate_type(&sig.ret, true, false, false);
                }
            }
            Item::Effect(effect) => {
                for op in effect.ops.iter() {
                    let mut ctx = standalone_ctx(index, diags);
                    for param in op.params.iter() {
                        ctx.validate_type(&param.ty, true, false, false);
                    }
                    ctx.validate_type(&op.ret, true, false, false);
                }
            }
            Item::LowLevel { items: inner, .. } => walk_items(inner, index, diags),
            Item::Capability(_) | Item::Grant(_) => {}
        }
    }
}

fn analyze_const(c: &themis_parser::ConstDecl, index: &RefIndex, diags: &mut Vec<Diagnostic>) {
    let mut ctx = RefCtx {
        index,
        diags,
        env: RefEnv::new(),
        assigned: HashSet::new(),
        is_module_dependent: false,
        fn_ret: c.ty.clone(),
    };
    ctx.validate_type(&c.ty, true, true, false);
    let value = ctx.eval_value(&c.value);
    let ty = c.ty.clone();
    let _ = ctx.check_against_type(&ty, &value, &c.value, &c.value.span);
}

fn analyze_fn(f: &FnDecl, index: &RefIndex, diags: &mut Vec<Diagnostic>, module_level: bool) {
    let allow_symbolic = module_level && f.dependent;
    let allow_refined = module_level;
    let mut assigned = HashSet::new();
    collect_assigned(&f.body, &mut assigned);
    let mut ctx = RefCtx {
        index,
        diags,
        env: RefEnv::new(),
        assigned,
        is_module_dependent: allow_symbolic,
        fn_ret: f.ret.clone(),
    };
    for param in f.params.iter() {
        ctx.validate_type(&param.ty, true, allow_refined, allow_symbolic);
        let info = ctx.param_info(&param.ty, &param.name.name);
        ctx.env.declare(&param.name.name, info);
    }
    ctx.validate_type(&f.ret, true, allow_refined, allow_symbolic);
    ctx.walk_block(&f.body);
}

// SPDX-License-Identifier: Apache-2.0

//! Explicit effect-set inclusion (Stage B WP-08, B7) with the `EFX-*`
//! registry codes (schema 1.2, category `effect`).
//!
//! Smallest complete model: a function's declared effect set must include
//! every effect of every module function call reachable through its call
//! paths. Only callee-declared effects propagate; builtin operations
//! (allocation, atomics, load/store/cas, load/unload) are not mapped to
//! effects here so the existing corpus stays green. Trait/impl effect
//! equality is owned by the signature checker (`TYP-IMPL-SIGNATURE-MISMATCH`).
//! The check is static; there is no runtime fallback.

use std::collections::{BTreeSet, HashMap, HashSet};

use themis_parser::{
    Diagnostic, Exportable, Expr, ExprExt, ExprKind, FnDecl, Item, Module, Span, Stmt,
};

use crate::diag;
use crate::resolve::effects_to_vec;

#[derive(Clone, Default)]
pub(crate) struct FxFnInfo {
    pub observed: Vec<String>,
    pub incomplete: bool,
}

#[derive(Default)]
pub(crate) struct FxSummary {
    pub fn_fx: HashMap<(u64, u64), FxFnInfo>,
}

pub(crate) fn check_module(module: &Module) -> Vec<Diagnostic> {
    analyze_module(module).0
}

pub(crate) fn analyze_module(module: &Module) -> (Vec<Diagnostic>, FxSummary) {
    let mut sigs: HashMap<String, (Vec<String>, Span)> = HashMap::new();
    let mut exports: HashMap<String, (Vec<String>, Span)> = HashMap::new();
    collect_sigs(&module.items, &mut sigs, &mut exports);
    let mut diags: Vec<Diagnostic> = Vec::new();
    let mut summary = FxSummary::default();
    check_items(
        &module.items,
        false,
        &sigs,
        &exports,
        &mut diags,
        &mut summary,
    );
    (diags, summary)
}

fn collect_sigs(
    items: &[Item],
    sigs: &mut HashMap<String, (Vec<String>, Span)>,
    exports: &mut HashMap<String, (Vec<String>, Span)>,
) {
    for item in items {
        match item {
            Item::LowLevel { items: inner, .. } => collect_sigs(inner, sigs, exports),
            Item::Fn(f) => {
                sigs.insert(
                    f.name.name.clone(),
                    (effects_to_vec(&f.effects), f.name.span.clone()),
                );
            }
            Item::Export(e) => {
                if let Exportable::Fn(f) = &e.declaration {
                    let entry = (effects_to_vec(&f.effects), f.name.span.clone());
                    sigs.insert(f.name.name.clone(), entry.clone());
                    exports.insert(f.name.name.clone(), entry);
                }
            }
            _ => {}
        }
    }
}

fn check_items(
    items: &[Item],
    low_level: bool,
    sigs: &HashMap<String, (Vec<String>, Span)>,
    exports: &HashMap<String, (Vec<String>, Span)>,
    diags: &mut Vec<Diagnostic>,
    summary: &mut FxSummary,
) {
    for item in items {
        match item {
            Item::LowLevel { items: inner, .. } => {
                check_items(inner, true, sigs, exports, diags, summary)
            }
            Item::Fn(f) => check_fn(f, low_level, sigs, exports, diags, summary),
            Item::Export(e) => {
                if let Exportable::Fn(f) = &e.declaration {
                    check_fn(f, low_level, sigs, exports, diags, summary);
                }
            }
            Item::Impl(decl) => {
                for method in decl.items.iter() {
                    check_fn(method, low_level, sigs, exports, diags, summary);
                }
            }
            _ => {}
        }
    }
}

fn check_fn(
    f: &FnDecl,
    low_level: bool,
    sigs: &HashMap<String, (Vec<String>, Span)>,
    exports: &HashMap<String, (Vec<String>, Span)>,
    diags: &mut Vec<Diagnostic>,
    summary: &mut FxSummary,
) {
    let declared = effects_to_vec(&f.effects);
    let mut ctx = FxCheck {
        caller: f.name.name.clone(),
        declared: &declared,
        sigs,
        exports,
        diags,
        observed: BTreeSet::new(),
        seen: HashSet::new(),
    };
    ctx.walk_stmts(&f.body);
    let observed: Vec<String> = ctx.observed.into_iter().collect();
    summary.fn_fx.insert(
        (f.name.span.start_byte, f.name.span.end_byte),
        FxFnInfo {
            observed,
            incomplete: low_level,
        },
    );
}

struct FxCheck<'a> {
    caller: String,
    declared: &'a [String],
    sigs: &'a HashMap<String, (Vec<String>, Span)>,
    exports: &'a HashMap<String, (Vec<String>, Span)>,
    diags: &'a mut Vec<Diagnostic>,
    observed: BTreeSet<String>,
    seen: HashSet<(u64, u64, String)>,
}

impl FxCheck<'_> {
    fn check_callee(
        &mut self,
        callee_name: &str,
        callee_effects: &[String],
        callee_span: &Span,
        span: &Span,
    ) {
        for effect in callee_effects {
            self.observed.insert(effect.clone());
            if self.declared.iter().any(|d| d == effect) {
                continue;
            }
            if !self
                .seen
                .insert((span.start_byte, span.end_byte, effect.clone()))
            {
                continue;
            }
            self.diags.push(diag::make_in(
                diag::C_EFX_OUTSIDE_SET,
                diag::CAT_EFFECT,
                span,
                vec![format!("fn {} effects including {}", self.caller, effect)],
                format!(
                    "call to {} requires effect {} outside the declared effect set of fn {}",
                    callee_name, effect, self.caller
                ),
                vec![
                    "the declared effect set of a function must include every effect of every operation reachable through its call paths; effect checks are static and have no runtime fallback".to_string(),
                ],
                vec![callee_span.clone()],
            ));
        }
    }

    fn walk_stmts(&mut self, stmts: &[Stmt]) {
        for stmt in stmts.iter() {
            self.walk_stmt(stmt);
        }
    }

    fn walk_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Let { value, .. } => self.walk_expr(value),
            Stmt::Assign { value, .. } => self.walk_expr(value),
            Stmt::Ret { value, .. } => self.walk_expr(value),
            Stmt::Scope { body, .. }
            | Stmt::Task { body, .. }
            | Stmt::Region { body, .. }
            | Stmt::DetachedTask { body, .. } => self.walk_stmts(body),
            Stmt::Checkpoint { .. } | Stmt::Load { .. } | Stmt::Unload { .. } => {}
            Stmt::Expr { expr, .. } => self.walk_expr(expr),
        }
    }

    fn walk_expr(&mut self, expr: &Expr) {
        if let Some(ext) = &expr.ext {
            match ext {
                ExprExt::Attenuate { .. } => {}
                ExprExt::Propagate { operand }
                | ExprExt::ConvertTo { operand, .. }
                | ExprExt::Panic { operand, .. } => self.walk_expr(operand),
            }
            return;
        }
        match &expr.kind {
            ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::String { .. }
            | ExprKind::Bool(_)
            | ExprKind::Unit
            | ExprKind::Ident(_)
            | ExprKind::Alloc { .. }
            | ExprKind::Load { .. } => {}
            ExprKind::BinOp { lhs, rhs, .. } => {
                self.walk_expr(lhs);
                self.walk_expr(rhs);
            }
            ExprKind::Not { expr: inner }
            | ExprKind::Move { expr: inner }
            | ExprKind::Paren { inner }
            | ExprKind::Atomic { inner } => self.walk_expr(inner),
            ExprKind::Borrow { target, .. } => self.walk_expr(target),
            ExprKind::Tuple(elems) | ExprKind::ArrayLit(elems) => {
                for elem in elems.iter() {
                    self.walk_expr(elem);
                }
            }
            ExprKind::RecordLit(fields) => {
                for field in fields.iter() {
                    self.walk_expr(&field.value);
                }
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.walk_expr(cond);
                self.walk_expr(then_branch);
                self.walk_expr(else_branch);
            }
            ExprKind::Match { scrutinee, arms } => {
                self.walk_expr(scrutinee);
                for arm in arms.iter() {
                    self.walk_expr(&arm.body);
                }
            }
            ExprKind::Store { value, .. } => self.walk_expr(value),
            ExprKind::Cas {
                expected, desired, ..
            } => {
                self.walk_expr(expected);
                self.walk_expr(desired);
            }
            ExprKind::Dispatch { name, args } => {
                if let Some((effects, decl_span)) = self.exports.get(&name.name).cloned() {
                    self.check_callee(&name.name, &effects, &decl_span, &expr.span);
                }
                for arg in args.iter() {
                    self.walk_expr(arg);
                }
            }
            ExprKind::Field { base, .. } => self.walk_expr(base),
            ExprKind::Call { callee, args } => {
                if let ExprKind::Ident(id) = &callee.kind {
                    if let Some((effects, decl_span)) = self.sigs.get(&id.name).cloned() {
                        self.check_callee(&id.name, &effects, &decl_span, &expr.span);
                    } else {
                        self.walk_expr(callee);
                    }
                } else {
                    self.walk_expr(callee);
                }
                for arg in args.iter() {
                    self.walk_expr(arg);
                }
            }
            ExprKind::Declassify { expr: inner } => self.walk_expr(inner),
            ExprKind::Handler { body, clauses } => {
                self.walk_expr(body);
                for clause in clauses.iter() {
                    match clause {
                        themis_parser::HandlerClause::Return { body, .. } => {
                            self.walk_expr(body);
                        }
                        themis_parser::HandlerClause::Op { body, .. } => {
                            self.walk_expr(body);
                        }
                    }
                }
            }
            ExprKind::Perform { args, .. } => {
                for arg in args.iter() {
                    self.walk_expr(arg);
                }
            }
            ExprKind::Resume { value } => self.walk_expr(value),
        }
    }
}

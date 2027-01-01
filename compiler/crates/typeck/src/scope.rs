// SPDX-License-Identifier: Apache-2.0

//! Structured scope policy, timeout, cancellation and join checking (Stage B
//! WP-07b, O-10) with the `SCP-*` registry codes (registry version 0.0.4,
//! schema 1.2).
//!
//! Scope decisions (smallest complete model, recorded for review):
//! - The legacy `scope NAME do ... end` form is accepted unchanged and emits
//!   no scope diagnostic; structured scopes are the forms that declare a
//!   failure policy, timeout or cancel token.
//! - A structured scope must name a cancel token that is either a `cancel`
//!   parameter of the enclosing fn or the token of an enclosing active scope;
//!   a `cancel` parameter used as a scope token or at a checkpoint must be
//!   threaded through the fn's declared effect set (`effects ..., cancel`).
//! - A child task exists only inside a structured scope; a task outside every
//!   scope is `SCP-TASK-ESCAPE`. Child task handles are owned by the scope
//!   that declares them: using one outside every active scope that owns it is
//!   `SCP-JOIN-ESCAPE`. Scope exit joins children automatically (parser
//!   enforces the explicit `join` marker), so no extra join diagnostic exists.
//! - Cancellation checkpoint cleanup and linear-value handling at checkpoints
//!   are outside this card's smallest model; this checker only validates token
//!   provenance and effect threading.

use std::collections::HashSet;

use themis_parser::{
    Diagnostic, Effects, Exportable, Expr, ExprKind, FnDecl, Ident, Item, Module, ParamMod, Place,
    Span, Stmt,
};

use crate::diag;

pub(crate) const CAT_SCOPE: &str = "scope";

struct ScopeCtx {
    #[allow(dead_code)]
    name: String,
    cancel_token: Option<String>,
    tasks: Vec<String>,
}

fn fn_has_cancel_effect(f: &FnDecl) -> bool {
    match &f.effects {
        Effects::None { .. } => false,
        Effects::Set { refs, .. } => refs.iter().any(|ident| ident.name == "cancel"),
    }
}

fn next_derived_cancel_token(outer: &str, used: &HashSet<String>) -> String {
    let mut n = 2u64;
    loop {
        let candidate = format!("{}_{}", outer, n);
        if !used.contains(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

fn collect_task_names(stmts: &[Stmt], out: &mut HashSet<String>) {
    for stmt in stmts.iter() {
        match stmt {
            Stmt::Task { name, body, .. } => {
                out.insert(name.name.clone());
                collect_task_names(body, out);
            }
            Stmt::Scope { body, .. } | Stmt::Region { body, .. } => {
                collect_task_names(body, out);
            }
            _ => {}
        }
    }
}

fn collect_direct_tasks(stmts: &[Stmt]) -> Vec<String> {
    let mut tasks = Vec::new();
    for stmt in stmts.iter() {
        if let Stmt::Task { name, .. } = stmt {
            if !tasks.contains(&name.name) {
                tasks.push(name.name.clone());
            }
        }
    }
    tasks
}

pub(crate) fn check_module(module: &Module) -> Vec<Diagnostic> {
    let mut diags: Vec<Diagnostic> = Vec::new();
    check_items(&module.items, &mut diags);
    diags
}

fn check_items(items: &[Item], diags: &mut Vec<Diagnostic>) {
    for item in items {
        match item {
            Item::LowLevel { items: inner, .. } => check_items(inner, diags),
            Item::Fn(f) => check_fn(f, diags),
            Item::Export(e) => {
                if let Exportable::Fn(f) = &e.declaration {
                    check_fn(f, diags);
                }
            }
            Item::Impl(decl) => {
                for method in decl.items.iter() {
                    check_fn(method, diags);
                }
            }
            _ => {}
        }
    }
}

fn check_fn(f: &FnDecl, diags: &mut Vec<Diagnostic>) {
    let cancel_params: Vec<String> = f
        .params
        .iter()
        .filter(|param| param.modifier == Some(ParamMod::Cancel))
        .map(|param| param.name.name.clone())
        .collect();
    let mut all_tasks: HashSet<String> = HashSet::new();
    collect_task_names(&f.body, &mut all_tasks);
    let mut ctx = FnCtx {
        fn_name: f.name.name.clone(),
        cancel_params,
        has_cancel_effect: fn_has_cancel_effect(f),
        all_tasks,
        scopes: Vec::new(),
        used_cancel_tokens: HashSet::new(),
        diags: Vec::new(),
    };
    ctx.walk_stmts(&f.body);
    diags.extend(ctx.diags);
}

struct FnCtx {
    fn_name: String,
    cancel_params: Vec<String>,
    has_cancel_effect: bool,
    all_tasks: HashSet<String>,
    scopes: Vec<ScopeCtx>,
    used_cancel_tokens: HashSet<String>,
    diags: Vec<Diagnostic>,
}

impl FnCtx {
    fn emit_task_escape(&mut self, span: &Span, actual: String, constraint: String) {
        self.diags.push(diag::make_in(
            diag::C_SCP_TASK_ESCAPE,
            CAT_SCOPE,
            span,
            vec![
                "a task created inside a structured scope with explicit failure policy and timeout"
                    .to_string(),
            ],
            actual,
            vec![constraint],
            Vec::new(),
        ));
    }

    fn emit_cancel_misuse(&mut self, span: &Span, expected: String, actual: String) {
        self.diags.push(diag::make_in(
            diag::C_SCP_CANCEL_MISUSE,
            CAT_SCOPE,
            span,
            vec![expected],
            actual,
            vec!["cancellation is cooperative and requested only through a declared cancel token threaded in the effect set".to_string()],
            Vec::new(),
        ));
    }

    fn emit_join_escape(&mut self, span: &Span, actual: String) {
        self.diags.push(diag::make_in(
            diag::C_SCP_JOIN_ESCAPE,
            CAT_SCOPE,
            span,
            vec!["a child task handle used inside the scope block that owns it".to_string()],
            actual,
            vec!["a child task is owned by its structured scope and is joined before the scope exits".to_string()],
            Vec::new(),
        ));
    }

    fn check_task_ident(&mut self, name: &str, span: &Span) {
        if !self.all_tasks.contains(name) {
            return;
        }
        let owned_active = self
            .scopes
            .iter()
            .any(|scope| scope.tasks.iter().any(|task| task == name));
        if !owned_active {
            self.emit_join_escape(
                span,
                format!("child task handle `{}` escapes its owning scope", name),
            );
        }
    }

    fn check_place(&mut self, place: &Place) {
        if let Some(first) = place.parts.first() {
            self.check_task_ident(&first.name, &first.span);
        }
    }

    fn check_lvalue_parts(&mut self, parts: &[Ident]) {
        if let Some(first) = parts.first() {
            self.check_task_ident(&first.name, &first.span);
        }
    }

    fn walk_stmts(&mut self, stmts: &[Stmt]) {
        for stmt in stmts.iter() {
            self.walk_stmt(stmt);
        }
    }

    fn walk_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Scope {
                name,
                policy,
                timeout,
                cancel,
                body,
                span,
            } => {
                let structured = policy.is_some() || timeout.is_some() || cancel.is_some();
                if !structured {
                    self.walk_stmts(body);
                    return;
                }
                if policy.is_none() || timeout.is_none() {
                    self.emit_task_escape(
                        span,
                        format!(
                            "structured scope `{}` is missing its explicit failure policy or timeout",
                            name.name
                        ),
                        "structured scope requires explicit failure policy and timeout".to_string(),
                    );
                }
                let cancel_token = match cancel {
                    Some(token) => {
                        let token_name = token.name.clone();
                        let is_param = self.cancel_params.contains(&token_name);
                        let is_outer_token = self.scopes.iter().rev().any(|scope| {
                            scope.cancel_token.as_deref() == Some(token_name.as_str())
                        });
                        let is_derived_token = self.scopes.iter().rev().any(|scope| {
                            scope
                                .cancel_token
                                .as_deref()
                                .map(|outer| {
                                    next_derived_cancel_token(outer, &self.used_cancel_tokens)
                                        == token_name
                                })
                                .unwrap_or(false)
                        });
                        if !is_param && !is_outer_token && !is_derived_token {
                            self.emit_cancel_misuse(
                                &token.span,
                                "a cancel parameter of the fn or the cancel token of an enclosing active scope"
                                    .to_string(),
                                format!(
                                    "cancel token `{}` is not a declared cancel parameter of fn {} or an enclosing scope token",
                                    token_name, self.fn_name
                                ),
                            );
                        } else if is_param && !self.has_cancel_effect {
                            self.emit_cancel_misuse(
                                &token.span,
                                format!(
                                    "cancel token `{}` threaded through the declared effect set of fn {}",
                                    token_name, self.fn_name
                                ),
                                format!(
                                    "cancel token `{}` is not threaded through the declared effect set of fn {} (missing `cancel` effect)",
                                    token_name, self.fn_name
                                ),
                            );
                        }
                        self.used_cancel_tokens.insert(token_name.clone());
                        Some(token_name)
                    }
                    None => {
                        self.emit_cancel_misuse(
                            span,
                            "a structured scope declared with an explicit cancel token".to_string(),
                            format!(
                                "structured scope `{}` is missing an explicit cancel token",
                                name.name
                            ),
                        );
                        None
                    }
                };
                let tasks = collect_direct_tasks(body);
                self.scopes.push(ScopeCtx {
                    name: name.name.clone(),
                    cancel_token,
                    tasks,
                });
                self.walk_stmts(body);
                self.scopes.pop();
            }
            Stmt::Task { name, body, span } => {
                if self.scopes.is_empty() {
                    self.emit_task_escape(
                        span,
                        format!(
                            "task `{}` runs outside any structured scope; scope is the only task-creation form; no detached task exists",
                            name.name
                        ),
                        "scope is the only task-creation form; no detached task exists".to_string(),
                    );
                } else if let Some(scope) = self.scopes.last_mut() {
                    if !scope.tasks.contains(&name.name) {
                        scope.tasks.push(name.name.clone());
                    }
                }
                self.walk_stmts(body);
            }
            Stmt::Checkpoint { token, .. } => {
                let token_name = token.name.clone();
                let active_token = self
                    .scopes
                    .iter()
                    .rev()
                    .any(|scope| scope.cancel_token.as_deref() == Some(token_name.as_str()));
                let is_param = self.cancel_params.contains(&token_name);
                if !active_token && !is_param {
                    self.emit_cancel_misuse(
                        &token.span,
                        "an active scope cancel token or a cancel parameter of the fn".to_string(),
                        format!(
                            "checkpoint names cancel token `{}` which is neither an active scope token nor a cancel parameter of fn {}",
                            token_name, self.fn_name
                        ),
                    );
                } else if is_param && !self.has_cancel_effect {
                    self.emit_cancel_misuse(
                        &token.span,
                        format!(
                            "checkpoint cancel token `{}` threaded through the declared effect set of fn {}",
                            token_name, self.fn_name
                        ),
                        format!(
                            "checkpoint cancel token `{}` is not threaded through the declared effect set of fn {} (missing `cancel` effect)",
                            token_name, self.fn_name
                        ),
                    );
                }
            }
            Stmt::Let { value, .. } => self.walk_expr(value),
            Stmt::Assign { target, value, .. } => {
                self.check_lvalue_parts(&target.parts);
                self.walk_expr(value);
            }
            Stmt::Ret { value, .. } => self.walk_expr(value),
            Stmt::Expr { expr, .. } => self.walk_expr(expr),
            Stmt::Region { body, .. } => self.walk_stmts(body),
            // Post-V1: a detached task is an explicit unstructured escape from
            // the scope tree; its body is still walked for token checks.
            Stmt::DetachedTask { body, .. } => self.walk_stmts(body),
            Stmt::Load { .. } | Stmt::Unload { .. } => {}
        }
    }

    fn walk_expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::String { .. }
            | ExprKind::Bool(_)
            | ExprKind::Unit => {}
            ExprKind::Ident(id) => self.check_task_ident(&id.name, &id.span),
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
                for elem in elems {
                    self.walk_expr(elem);
                }
            }
            ExprKind::RecordLit(fields) => {
                for field in fields {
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
                for arm in arms {
                    self.walk_expr(&arm.body);
                }
            }
            ExprKind::Alloc { allocator, .. } => {
                self.check_task_ident(&allocator.name, &allocator.span);
            }
            ExprKind::Load { place, .. } => self.check_place(place),
            ExprKind::Store { place, value, .. } => {
                self.check_place(place);
                self.walk_expr(value);
            }
            ExprKind::Cas {
                place,
                expected,
                desired,
                ..
            } => {
                self.check_place(place);
                self.walk_expr(expected);
                self.walk_expr(desired);
            }
            ExprKind::Dispatch { args, .. } => {
                for arg in args {
                    self.walk_expr(arg);
                }
            }
            ExprKind::Field { base, .. } => self.walk_expr(base),
            ExprKind::Call { callee, args } => {
                self.walk_expr(callee);
                for arg in args {
                    self.walk_expr(arg);
                }
            }
            ExprKind::Declassify { expr: inner } => self.walk_expr(inner),
            ExprKind::Handler { body, clauses } => {
                self.walk_expr(body);
                for clause in clauses {
                    match clause {
                        themis_parser::HandlerClause::Return { body, .. } => {
                            self.walk_expr(body);
                        }
                        themis_parser::HandlerClause::Op { params, body, .. } => {
                            self.scopes.push(ScopeCtx {
                                name: "<handler>".to_string(),
                                cancel_token: None,
                                tasks: Vec::new(),
                            });
                            for param in params {
                                self.check_task_ident(&param.name, &param.span);
                            }
                            self.walk_expr(body);
                            self.scopes.pop();
                        }
                    }
                }
            }
            ExprKind::Perform { args, .. } => {
                for arg in args {
                    self.walk_expr(arg);
                }
            }
            ExprKind::Resume { value } => self.walk_expr(value),
        }
    }
}

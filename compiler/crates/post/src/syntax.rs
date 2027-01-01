// SPDX-License-Identifier: Apache-2.0

//! Module indexing, effect-declaration validation and the static replay-safety
//! check used by the `themis-post-run` interpreter.
//!
//! The post-V1 static semantics are owned by `themis-typeck`; this module is
//! not a typechecker. It performs exactly the two checks the runtime needs to
//! execute user-defined effect handlers honestly:
//!
//! 1. **Effect structure**: every `perform`, handler clause and effect
//!    declaration agrees on declared effect/operation names and arities.
//! 2. **Replay safety**: a handled body may be re-executed from the start each
//!    time a handler clause calls `resume`. That is a valid implementation of
//!    deep handler semantics only when re-execution is observationally pure.
//!    A body that can reach a detached task, a structured task, `join_tasks`,
//!    or an indirect call is rejected before the handler runs.

use std::collections::{HashMap, HashSet};

use themis_parser::*;

use crate::report::RunError;

/// Host builtins provided by the declared runtime subset.
pub const BUILTIN_JOIN_TASKS: &str = "join_tasks";
pub const BUILTIN_SLEEP_MS: &str = "sleep_ms";
pub const BUILTIN_THREAD_ID: &str = "thread_id";
pub const BUILTIN_YIELD_NOW: &str = "yield_now";

pub fn is_builtin(name: &str) -> bool {
    matches!(
        name,
        BUILTIN_JOIN_TASKS | BUILTIN_SLEEP_MS | BUILTIN_THREAD_ID | BUILTIN_YIELD_NOW
    )
}

/// Builtins that may be re-executed during handler replay without changing
/// observable state (`sleep_ms` only changes timing, the others are pure).
pub fn builtin_replay_safe(name: &str) -> bool {
    matches!(
        name,
        BUILTIN_SLEEP_MS | BUILTIN_THREAD_ID | BUILTIN_YIELD_NOW
    )
}

#[derive(Clone, Debug)]
pub struct OpDecl {
    pub effect: String,
    pub name: String,
    pub arity: usize,
}

#[derive(Clone, Debug)]
pub struct EffectInfo {
    pub ops: Vec<OpDecl>,
}

/// Resolution of one `perform` site found by [`ModuleIndex::resolve_performs`].
///
/// The runtime uses this to implement the forwarded-operation replay-safety
/// rule: a handled body or return clause that can forward an operation to an
/// *enclosing* handler can only be replay-safe when the enclosing frame's
/// matching clause is itself replay-pure (transitively for operations that
/// clause forwards).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PerformTarget {
    /// Handled by a `handler` expression nested inside the walked expression.
    /// Nested handlers are checked by `replay_safe` (their clauses must be
    /// replay-pure), so a forwarded operation inside them is not a new risk.
    Nested,
    /// Handled by the handler frame whose own operation clause names were
    /// passed to `resolve_performs`.
    Own,
    /// Handled by an enclosing handler frame. `index` is the position in the
    /// nearest-first `enclosing` slice passed to `resolve_performs` (`0` is
    /// the nearest enclosing frame).
    Enclosing { index: usize, op: String },
    /// No nested, own or enclosing handler claims the operation; it would be
    /// `POST-RUN-UNHANDLED-PERFORM` at runtime.
    Unhandled { op: String },
}

/// Executable top-level functions and declared effects of one module.
#[derive(Clone, Debug)]
pub struct ModuleIndex {
    pub fns: HashMap<String, usize>,
    pub fn_list: Vec<FnDecl>,
    pub effects: HashMap<String, EffectInfo>,
    /// Operation name -> declarations across effects.
    pub ops: HashMap<String, Vec<OpDecl>>,
}

impl ModuleIndex {
    pub fn build(module: &Module) -> Result<ModuleIndex, RunError> {
        let mut index = ModuleIndex {
            fns: HashMap::new(),
            fn_list: Vec::new(),
            effects: HashMap::new(),
            ops: HashMap::new(),
        };
        index.collect_items(&module.items)?;
        Ok(index)
    }

    fn collect_items(&mut self, items: &[Item]) -> Result<(), RunError> {
        for item in items {
            match item {
                Item::Fn(function) => self.add_fn(function)?,
                Item::Export(export) => match &export.declaration {
                    Exportable::Fn(function) => self.add_fn(function)?,
                    Exportable::Capability(capability) => {
                        return Err(RunError::at(
                            "POST-RUN-UNSUPPORTED",
                            format!(
                                "capability declaration `{}` is outside the declared post-V1 runtime subset",
                                capability.name.name
                            ),
                            &export.span,
                        ));
                    }
                    Exportable::Const(constant) => {
                        return Err(RunError::at(
                            "POST-RUN-UNSUPPORTED",
                            format!(
                                "exported const `{}` is outside the declared post-V1 runtime subset",
                                constant.name.name
                            ),
                            &export.span,
                        ));
                    }
                    Exportable::Record(record) => {
                        return Err(RunError::at(
                            "POST-RUN-UNSUPPORTED",
                            format!(
                                "exported record `{}` is outside the declared post-V1 runtime subset",
                                record.name.name
                            ),
                            &export.span,
                        ));
                    }
                    Exportable::Enum(enumeration) => {
                        return Err(RunError::at(
                            "POST-RUN-UNSUPPORTED",
                            format!(
                                "exported enum `{}` is outside the declared post-V1 runtime subset",
                                enumeration.name.name
                            ),
                            &export.span,
                        ));
                    }
                },
                Item::Effect(effect) => self.add_effect(effect)?,
                Item::LowLevel { items, span } => {
                    if items.iter().any(|inner| !matches!(inner, Item::Fn(_))) {
                        return Err(RunError::at(
                            "POST-RUN-UNSUPPORTED",
                            "low-level items other than functions are outside the declared post-V1 runtime subset",
                            span,
                        ));
                    }
                    self.collect_items(items)?;
                }
                other => {
                    return Err(RunError::at(
                        "POST-RUN-UNSUPPORTED",
                        format!(
                            "module item `{}` is outside the declared post-V1 runtime subset",
                            item_kind(other)
                        ),
                        other.span(),
                    ));
                }
            }
        }
        Ok(())
    }

    fn add_fn(&mut self, function: &FnDecl) -> Result<(), RunError> {
        let name = function.name.name.clone();
        if self.fns.contains_key(&name) {
            return Err(RunError::at(
                "POST-RUN-DUPLICATE-FN",
                format!("function `{}` is declared more than once", name),
                &function.name.span,
            ));
        }
        let slot = self.fn_list.len();
        self.fns.insert(name, slot);
        self.fn_list.push(function.clone());
        Ok(())
    }

    fn add_effect(&mut self, effect: &EffectDecl) -> Result<(), RunError> {
        let name = effect.name.name.clone();
        if self.effects.contains_key(&name) {
            return Err(RunError::at(
                "POST-RUN-DUPLICATE-EFFECT",
                format!("effect `{}` is declared more than once", name),
                &effect.name.span,
            ));
        }
        let mut ops = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for op in &effect.ops {
            if !seen.insert(op.name.name.clone()) {
                return Err(RunError::at(
                    "POST-RUN-DUPLICATE-EFFECT-OP",
                    format!(
                        "operation `{}` is declared more than once in effect `{}`",
                        op.name.name, name
                    ),
                    &op.name.span,
                ));
            }
            ops.push(OpDecl {
                effect: name.clone(),
                name: op.name.name.clone(),
                arity: op.params.len(),
            });
        }
        for op in &ops {
            self.ops
                .entry(op.name.clone())
                .or_default()
                .push(op.clone());
        }
        self.effects.insert(name, EffectInfo { ops });
        Ok(())
    }

    pub fn function(&self, name: &str) -> Option<&FnDecl> {
        self.fns.get(name).and_then(|slot| self.fn_list.get(*slot))
    }

    /// Resolve a `perform` target to its declared arity.
    pub fn resolve_perform(&self, effect: Option<&Ident>, op: &Ident) -> Result<usize, RunError> {
        match effect {
            Some(effect) => {
                let Some(info) = self.effects.get(&effect.name) else {
                    return Err(RunError::at(
                        "POST-RUN-UNKNOWN-EFFECT",
                        format!("perform names undeclared effect `{}`", effect.name),
                        &effect.span,
                    ));
                };
                match info.ops.iter().find(|decl| decl.name == op.name) {
                    Some(decl) => Ok(decl.arity),
                    None => Err(RunError::at(
                        "POST-RUN-UNKNOWN-EFFECT-OP",
                        format!(
                            "effect `{}` declares no operation `{}`",
                            effect.name, op.name
                        ),
                        &op.span,
                    )),
                }
            }
            None => match self.ops.get(&op.name) {
                None => Err(RunError::at(
                    "POST-RUN-UNKNOWN-EFFECT-OP",
                    format!(
                        "perform names operation `{}`, which no effect declaration in this module declares",
                        op.name
                    ),
                    &op.span,
                )),
                Some(decls) if decls.len() == 1 => Ok(decls[0].arity),
                Some(decls) => Err(RunError::at(
                    "POST-RUN-AMBIGUOUS-EFFECT-OP",
                    format!(
                        "operation `{}` is declared by effects [{}]; qualify the perform as EFFECT.OP",
                        op.name,
                        decls
                            .iter()
                            .map(|decl| decl.effect.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    &op.span,
                )),
            },
        }
    }

    /// Resolve a handler-clause operation name to its declared arity. Every
    /// declaration of the name must agree on the arity.
    pub fn resolve_handler_op(&self, op: &Ident) -> Result<usize, RunError> {
        let Some(decls) = self.ops.get(&op.name) else {
            return Err(RunError::at(
                "POST-RUN-UNKNOWN-EFFECT-OP",
                format!(
                    "handler clause names operation `{}`, which no effect declaration in this module declares",
                    op.name
                ),
                &op.span,
            ));
        };
        let arity = decls[0].arity;
        if decls.iter().any(|decl| decl.arity != arity) {
            return Err(RunError::at(
                "POST-RUN-AMBIGUOUS-EFFECT-OP",
                format!(
                    "operation `{}` has conflicting declared arities across effects; a handler clause cannot bind it unambiguously",
                    op.name
                ),
                &op.span,
            ));
        }
        Ok(arity)
    }

    /// Validate every handler expression and every perform expression in the
    /// module, including those in code paths that may not run.
    pub fn validate(&self) -> Result<(), RunError> {
        for function in &self.fn_list {
            self.validate_stmts(&function.body)?;
        }
        Ok(())
    }

    fn validate_stmts(&self, stmts: &[Stmt]) -> Result<(), RunError> {
        for stmt in stmts {
            match stmt {
                Stmt::Let { value, .. } => self.validate_expr(value)?,
                Stmt::Assign { value, .. } => self.validate_expr(value)?,
                Stmt::Ret { value, .. } => self.validate_expr(value)?,
                Stmt::Expr { expr, .. } => self.validate_expr(expr)?,
                Stmt::DetachedTask { body, .. } => self.validate_stmts(body)?,
                _ => {}
            }
        }
        Ok(())
    }

    fn validate_expr(&self, expr: &Expr) -> Result<(), RunError> {
        if let Some(ext) = &expr.ext {
            match ext {
                ExprExt::Panic { operand, .. } => self.validate_expr(operand)?,
                ExprExt::Propagate { operand } => self.validate_expr(operand)?,
                ExprExt::Attenuate { capability, .. } => {
                    return Err(RunError::at(
                        "POST-RUN-UNSUPPORTED",
                        format!(
                            "capability attenuation of `{}` is outside the declared post-V1 runtime subset",
                            capability.name
                        ),
                        &expr.span,
                    ));
                }
                ExprExt::ConvertTo { operand, .. } => self.validate_expr(operand)?,
            }
        }
        match &expr.kind {
            ExprKind::BinOp { lhs, rhs, .. } => {
                self.validate_expr(lhs)?;
                self.validate_expr(rhs)?;
            }
            ExprKind::Not { expr } | ExprKind::Move { expr } | ExprKind::Paren { inner: expr } => {
                self.validate_expr(expr)?
            }
            ExprKind::Borrow { target, .. } => self.validate_expr(target)?,
            ExprKind::Tuple(items) | ExprKind::ArrayLit(items) => {
                for item in items {
                    self.validate_expr(item)?;
                }
            }
            ExprKind::RecordLit(fields) => {
                for field in fields {
                    self.validate_expr(&field.value)?;
                }
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.validate_expr(cond)?;
                self.validate_expr(then_branch)?;
                self.validate_expr(else_branch)?;
            }
            ExprKind::Match { scrutinee, arms } => {
                self.validate_expr(scrutinee)?;
                for arm in arms {
                    self.validate_expr(&arm.body)?;
                }
            }
            ExprKind::Atomic { inner } => self.validate_expr(inner)?,
            ExprKind::Store { value, .. } => self.validate_expr(value)?,
            ExprKind::Cas {
                expected, desired, ..
            } => {
                self.validate_expr(expected)?;
                self.validate_expr(desired)?;
            }
            ExprKind::Dispatch { args, .. } => {
                for arg in args {
                    self.validate_expr(arg)?;
                }
            }
            ExprKind::Field { base, .. } => self.validate_expr(base)?,
            ExprKind::Call { callee, args } => {
                self.validate_expr(callee)?;
                for arg in args {
                    self.validate_expr(arg)?;
                }
            }
            ExprKind::Declassify { expr } => self.validate_expr(expr)?,
            ExprKind::Handler { body, clauses } => {
                self.validate_handler(&expr.span, clauses)?;
                self.validate_expr(body)?;
                for clause in clauses {
                    match clause {
                        HandlerClause::Return { body, .. } => self.validate_expr(body)?,
                        HandlerClause::Op { body, .. } => self.validate_expr(body)?,
                    }
                }
            }
            ExprKind::Perform { effect, op, args } => {
                let arity = self.resolve_perform(effect.as_ref(), op)?;
                if args.len() != arity {
                    return Err(RunError::at(
                        "POST-RUN-EFFECT-ARITY",
                        format!(
                            "perform {} supplies {} argument(s) but the operation is declared with {}",
                            op.name,
                            args.len(),
                            arity
                        ),
                        &expr.span,
                    ));
                }
                for arg in args {
                    self.validate_expr(arg)?;
                }
            }
            ExprKind::Resume { value } => self.validate_expr(value)?,
            _ => {}
        }
        Ok(())
    }

    /// Validate the clause shape of one handler expression.
    pub fn validate_handler(&self, span: &Span, clauses: &[HandlerClause]) -> Result<(), RunError> {
        if clauses.is_empty() {
            return Err(RunError::at(
                "POST-RUN-HANDLER-SHAPE",
                "handler expression must have at least one clause",
                span,
            ));
        }
        let mut returns = 0usize;
        let mut seen_ops: HashSet<String> = HashSet::new();
        for clause in clauses {
            match clause {
                HandlerClause::Return { .. } => returns += 1,
                HandlerClause::Op { op, params, .. } => {
                    if !seen_ops.insert(op.name.clone()) {
                        return Err(RunError::at(
                            "POST-RUN-DUPLICATE-HANDLER-CLAUSE",
                            format!(
                                "handler declares operation clause `{}` more than once",
                                op.name
                            ),
                            clause.span(),
                        ));
                    }
                    let arity = self.resolve_handler_op(op)?;
                    if params.len() != arity {
                        return Err(RunError::at(
                            "POST-RUN-HANDLER-ARITY",
                            format!(
                                "handler clause `{}` binds {} parameter(s) but the operation is declared with {}",
                                op.name,
                                params.len(),
                                arity
                            ),
                            clause.span(),
                        ));
                    }
                }
            }
        }
        if returns > 1 {
            return Err(RunError::at(
                "POST-RUN-HANDLER-SHAPE",
                "handler expression has more than one return clause",
                span,
            ));
        }
        Ok(())
    }

    // ------------------------------------------------------------------
    // Forwarded-operation resolution
    // ------------------------------------------------------------------

    /// Resolve every `perform` reachable from `expr` to the handler that would
    /// claim it, for the forwarded-operation replay-safety rule.
    ///
    /// `own_ops` are the operation clause names of the handler frame being
    /// checked (active while its body is evaluated; pass an empty set for a
    /// `return` clause, during which that frame is off the handler stack).
    /// `enclosing` lists the enclosing handler frames' clause names in
    /// **nearest-first** order. Direct calls to module functions are walked
    /// transitively (recursion is bounded with an in-progress set), nested
    /// `handler` expressions push their clause names only for their body (a
    /// handler frame is off the stack while its own clauses run), and `perform`
    /// arguments are visited before the operation they belong to.
    pub fn resolve_performs(
        &self,
        expr: &Expr,
        own_ops: &HashSet<String>,
        enclosing: &[HashSet<String>],
    ) -> Vec<PerformTarget> {
        let mut out = Vec::new();
        let mut nested: Vec<HashSet<String>> = Vec::new();
        let mut in_progress: HashSet<String> = HashSet::new();
        self.walk_performs_expr(
            expr,
            own_ops,
            enclosing,
            &mut nested,
            &mut in_progress,
            &mut out,
        );
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_performs_expr(
        &self,
        expr: &Expr,
        own_ops: &HashSet<String>,
        enclosing: &[HashSet<String>],
        nested: &mut Vec<HashSet<String>>,
        in_progress: &mut HashSet<String>,
        out: &mut Vec<PerformTarget>,
    ) {
        if let Some(ext) = &expr.ext {
            match ext {
                ExprExt::Panic { operand, .. } | ExprExt::Propagate { operand } => {
                    self.walk_performs_expr(operand, own_ops, enclosing, nested, in_progress, out);
                }
                ExprExt::Attenuate { .. } => {}
                ExprExt::ConvertTo { operand, .. } => {
                    self.walk_performs_expr(operand, own_ops, enclosing, nested, in_progress, out);
                }
            }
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
                self.walk_performs_expr(lhs, own_ops, enclosing, nested, in_progress, out);
                self.walk_performs_expr(rhs, own_ops, enclosing, nested, in_progress, out);
            }
            ExprKind::Not { expr }
            | ExprKind::Move { expr }
            | ExprKind::Paren { inner: expr }
            | ExprKind::Atomic { inner: expr }
            | ExprKind::Declassify { expr }
            | ExprKind::Field { base: expr, .. } => {
                self.walk_performs_expr(expr, own_ops, enclosing, nested, in_progress, out);
            }
            ExprKind::Borrow { target, .. } => {
                self.walk_performs_expr(target, own_ops, enclosing, nested, in_progress, out);
            }
            ExprKind::Tuple(items) | ExprKind::ArrayLit(items) => {
                for item in items {
                    self.walk_performs_expr(item, own_ops, enclosing, nested, in_progress, out);
                }
            }
            ExprKind::RecordLit(fields) => {
                for field in fields {
                    self.walk_performs_expr(
                        &field.value,
                        own_ops,
                        enclosing,
                        nested,
                        in_progress,
                        out,
                    );
                }
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.walk_performs_expr(cond, own_ops, enclosing, nested, in_progress, out);
                self.walk_performs_expr(then_branch, own_ops, enclosing, nested, in_progress, out);
                self.walk_performs_expr(else_branch, own_ops, enclosing, nested, in_progress, out);
            }
            ExprKind::Match { scrutinee, arms } => {
                self.walk_performs_expr(scrutinee, own_ops, enclosing, nested, in_progress, out);
                for arm in arms {
                    self.walk_performs_expr(
                        &arm.body,
                        own_ops,
                        enclosing,
                        nested,
                        in_progress,
                        out,
                    );
                }
            }
            ExprKind::Store { value, .. } => {
                self.walk_performs_expr(value, own_ops, enclosing, nested, in_progress, out);
            }
            ExprKind::Cas {
                expected, desired, ..
            } => {
                self.walk_performs_expr(expected, own_ops, enclosing, nested, in_progress, out);
                self.walk_performs_expr(desired, own_ops, enclosing, nested, in_progress, out);
            }
            ExprKind::Dispatch { args, .. } => {
                for arg in args {
                    self.walk_performs_expr(arg, own_ops, enclosing, nested, in_progress, out);
                }
            }
            ExprKind::Call { callee, args } => {
                // A direct call to a module function is walked transitively: a
                // replay-pure body may call helpers, and a helper's `perform`
                // is forwarded to the same dynamic handler stack. A cycle is
                // cut by the in-progress set; the function's first visit
                // already collected its operations.
                match &callee.kind {
                    ExprKind::Ident(ident) if self.fns.contains_key(&ident.name) => {
                        if in_progress.insert(ident.name.clone()) {
                            if let Some(function) = self.function(&ident.name) {
                                let body = function.body.clone();
                                self.walk_performs_stmts(
                                    &body,
                                    own_ops,
                                    enclosing,
                                    nested,
                                    in_progress,
                                    out,
                                );
                            }
                            in_progress.remove(&ident.name);
                        }
                    }
                    _ => {
                        self.walk_performs_expr(
                            callee,
                            own_ops,
                            enclosing,
                            nested,
                            in_progress,
                            out,
                        );
                    }
                }
                for arg in args {
                    self.walk_performs_expr(arg, own_ops, enclosing, nested, in_progress, out);
                }
            }
            ExprKind::Handler { body, clauses } => {
                let ops: HashSet<String> = clauses
                    .iter()
                    .filter_map(|clause| match clause {
                        HandlerClause::Op { op, .. } => Some(op.name.clone()),
                        _ => None,
                    })
                    .collect();
                nested.push(ops);
                self.walk_performs_expr(body, own_ops, enclosing, nested, in_progress, out);
                nested.pop();
                // The handler frame is off the dynamic stack while its clauses
                // run, so clause bodies do not see this handler's clauses.
                for clause in clauses {
                    match clause {
                        HandlerClause::Return { body, .. } => {
                            self.walk_performs_expr(
                                body,
                                own_ops,
                                enclosing,
                                nested,
                                in_progress,
                                out,
                            );
                        }
                        HandlerClause::Op { body, .. } => {
                            self.walk_performs_expr(
                                body,
                                own_ops,
                                enclosing,
                                nested,
                                in_progress,
                                out,
                            );
                        }
                    }
                }
            }
            ExprKind::Perform { op, args, .. } => {
                for arg in args {
                    self.walk_performs_expr(arg, own_ops, enclosing, nested, in_progress, out);
                }
                let mut target: Option<PerformTarget> = None;
                for ops in nested.iter().rev() {
                    if ops.contains(&op.name) {
                        target = Some(PerformTarget::Nested);
                        break;
                    }
                }
                if target.is_none() {
                    if own_ops.contains(&op.name) {
                        target = Some(PerformTarget::Own);
                    } else {
                        for (index, ops) in enclosing.iter().enumerate() {
                            if ops.contains(&op.name) {
                                target = Some(PerformTarget::Enclosing {
                                    index,
                                    op: op.name.clone(),
                                });
                                break;
                            }
                        }
                    }
                }
                out.push(target.unwrap_or(PerformTarget::Unhandled {
                    op: op.name.clone(),
                }));
            }
            ExprKind::Resume { value } => {
                self.walk_performs_expr(value, own_ops, enclosing, nested, in_progress, out);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_performs_stmts(
        &self,
        stmts: &[Stmt],
        own_ops: &HashSet<String>,
        enclosing: &[HashSet<String>],
        nested: &mut Vec<HashSet<String>>,
        in_progress: &mut HashSet<String>,
        out: &mut Vec<PerformTarget>,
    ) {
        for stmt in stmts {
            match stmt {
                Stmt::Let { value, .. } => {
                    self.walk_performs_expr(value, own_ops, enclosing, nested, in_progress, out)
                }
                Stmt::Assign { value, .. } => {
                    self.walk_performs_expr(value, own_ops, enclosing, nested, in_progress, out)
                }
                Stmt::Ret { value, .. } => {
                    self.walk_performs_expr(value, own_ops, enclosing, nested, in_progress, out)
                }
                Stmt::Expr { expr, .. } => {
                    self.walk_performs_expr(expr, own_ops, enclosing, nested, in_progress, out)
                }
                Stmt::DetachedTask { body, .. }
                | Stmt::Scope { body, .. }
                | Stmt::Task { body, .. }
                | Stmt::Region { body, .. } => {
                    self.walk_performs_stmts(body, own_ops, enclosing, nested, in_progress, out);
                }
                Stmt::Checkpoint { .. } | Stmt::Load { .. } | Stmt::Unload { .. } => {}
            }
        }
    }

    // ------------------------------------------------------------------
    // Replay safety
    // ------------------------------------------------------------------

    /// Replay-safety of one handler frame. The handled body is re-executed on
    /// every `resume`, and the `return` clause is applied to every completion
    /// of the body including replay completions, so both must be replay-pure.
    /// The frame's own operation clauses are dispatched once per live
    /// operation and are not re-executed by replay, so they are exempt; any
    /// handler expression nested inside the body is covered by `replay_safe`
    /// on the body.
    pub fn handler_replay_safe(&self, body: &Expr, clauses: &[HandlerClause]) -> bool {
        if !self.replay_safe(body) {
            return false;
        }
        clauses.iter().all(|clause| match clause {
            HandlerClause::Return { body, .. } => self.replay_safe(body),
            HandlerClause::Op { .. } => true,
        })
    }

    /// True when re-executing `expr` (and everything it can call) cannot
    /// observe or change state outside the pure expression evaluation: no
    /// detached/structured task, no `join_tasks`, no indirect call and no use
    /// of a function value.
    pub fn replay_safe(&self, expr: &Expr) -> bool {
        let mut cache = HashMap::new();
        let mut visiting = HashSet::new();
        self.expr_replay_safe(expr, &mut cache, &mut visiting)
    }

    fn fn_replay_safe(
        &self,
        name: &str,
        cache: &mut HashMap<String, bool>,
        visiting: &mut HashSet<String>,
    ) -> bool {
        if let Some(value) = cache.get(name) {
            return *value;
        }
        if !visiting.insert(name.to_string()) {
            // Recursive cycle: every member is checked on its own entry; a
            // cycle contributes no unsafe operation by itself.
            return true;
        }
        let safe = match self.function(name) {
            Some(function) => {
                let mut safe = true;
                for stmt in &function.body {
                    if !self.stmt_replay_safe(stmt, cache, visiting) {
                        safe = false;
                        break;
                    }
                }
                safe
            }
            None => false,
        };
        visiting.remove(name);
        cache.insert(name.to_string(), safe);
        safe
    }

    fn stmt_replay_safe(
        &self,
        stmt: &Stmt,
        cache: &mut HashMap<String, bool>,
        visiting: &mut HashSet<String>,
    ) -> bool {
        match stmt {
            Stmt::Let { value, .. } => self.expr_replay_safe(value, cache, visiting),
            Stmt::Assign { value, .. } => self.expr_replay_safe(value, cache, visiting),
            Stmt::Ret { value, .. } => self.expr_replay_safe(value, cache, visiting),
            Stmt::Expr { expr, .. } => self.expr_replay_safe(expr, cache, visiting),
            Stmt::DetachedTask { .. }
            | Stmt::Scope { .. }
            | Stmt::Task { .. }
            | Stmt::Region { .. }
            | Stmt::Checkpoint { .. }
            | Stmt::Load { .. }
            | Stmt::Unload { .. } => false,
        }
    }

    fn expr_replay_safe(
        &self,
        expr: &Expr,
        cache: &mut HashMap<String, bool>,
        visiting: &mut HashSet<String>,
    ) -> bool {
        if let Some(ext) = &expr.ext {
            match ext {
                ExprExt::Panic { operand, .. } | ExprExt::Propagate { operand } => {
                    if !self.expr_replay_safe(operand, cache, visiting) {
                        return false;
                    }
                }
                ExprExt::Attenuate { .. } => return false,
                ExprExt::ConvertTo { operand, .. } => {
                    if !self.expr_replay_safe(operand, cache, visiting) {
                        return false;
                    }
                }
            }
        }
        match &expr.kind {
            ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::String { .. }
            | ExprKind::Bool(_)
            | ExprKind::Unit => true,
            ExprKind::Ident(ident) => {
                !self.fns.contains_key(&ident.name) && !is_builtin(&ident.name)
            }
            ExprKind::BinOp { lhs, rhs, .. } => {
                self.expr_replay_safe(lhs, cache, visiting)
                    && self.expr_replay_safe(rhs, cache, visiting)
            }
            ExprKind::Not { expr }
            | ExprKind::Move { expr }
            | ExprKind::Paren { inner: expr }
            | ExprKind::Atomic { inner: expr }
            | ExprKind::Declassify { expr } => self.expr_replay_safe(expr, cache, visiting),
            ExprKind::Borrow { target, .. } => self.expr_replay_safe(target, cache, visiting),
            ExprKind::Tuple(items) | ExprKind::ArrayLit(items) => items
                .iter()
                .all(|item| self.expr_replay_safe(item, cache, visiting)),
            ExprKind::RecordLit(fields) => fields
                .iter()
                .all(|field| self.expr_replay_safe(&field.value, cache, visiting)),
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.expr_replay_safe(cond, cache, visiting)
                    && self.expr_replay_safe(then_branch, cache, visiting)
                    && self.expr_replay_safe(else_branch, cache, visiting)
            }
            ExprKind::Match { scrutinee, arms } => {
                self.expr_replay_safe(scrutinee, cache, visiting)
                    && arms
                        .iter()
                        .all(|arm| self.expr_replay_safe(&arm.body, cache, visiting))
            }
            ExprKind::Store { value, .. } => self.expr_replay_safe(value, cache, visiting),
            ExprKind::Cas {
                expected, desired, ..
            } => {
                self.expr_replay_safe(expected, cache, visiting)
                    && self.expr_replay_safe(desired, cache, visiting)
            }
            ExprKind::Dispatch { args, .. } => args
                .iter()
                .all(|arg| self.expr_replay_safe(arg, cache, visiting)),
            ExprKind::Field { base, .. } => self.expr_replay_safe(base, cache, visiting),
            ExprKind::Call { callee, args } => {
                if !args
                    .iter()
                    .all(|arg| self.expr_replay_safe(arg, cache, visiting))
                {
                    return false;
                }
                match &callee.kind {
                    ExprKind::Ident(ident) if self.fns.contains_key(&ident.name) => {
                        self.fn_replay_safe(&ident.name, cache, visiting)
                    }
                    ExprKind::Ident(ident) if is_builtin(&ident.name) => {
                        builtin_replay_safe(&ident.name)
                    }
                    // Unknown callee: at runtime it is either an unbound name
                    // or an indirect call through a function value. Both are
                    // outside the replay-pure subset.
                    _ => false,
                }
            }
            ExprKind::Handler { body, clauses } => {
                if !self.expr_replay_safe(body, cache, visiting) {
                    return false;
                }
                // An outer replay re-evaluates the nested handler and, when
                // its body performs an operation, the nested clauses too.
                clauses.iter().all(|clause| match clause {
                    HandlerClause::Return { body, .. } => {
                        self.expr_replay_safe(body, cache, visiting)
                    }
                    HandlerClause::Op { body, .. } => self.expr_replay_safe(body, cache, visiting),
                })
            }
            ExprKind::Perform { args, .. } => args
                .iter()
                .all(|arg| self.expr_replay_safe(arg, cache, visiting)),
            ExprKind::Resume { value } => self.expr_replay_safe(value, cache, visiting),
            ExprKind::Alloc { .. } | ExprKind::Load { .. } => true,
        }
    }
}

pub fn item_kind(item: &Item) -> &'static str {
    match item {
        Item::Fn(_) => "fn",
        Item::Record(_) => "record",
        Item::Enum(_) => "enum",
        Item::Trait(_) => "trait",
        Item::Impl(_) => "impl",
        Item::Capability(_) => "capability",
        Item::Grant(_) => "grant",
        Item::Const(_) => "const",
        Item::Export(_) => "export",
        Item::LowLevel { .. } => "low_level",
        Item::Effect(_) => "effect",
    }
}

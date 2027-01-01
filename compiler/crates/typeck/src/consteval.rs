// SPDX-License-Identifier: Apache-2.0

//! Budgeted const evaluator.
//!
//! Fuel formula (deterministic): each expression node visited by
//! `eval_const_expr` costs exactly one step. A const reference charges one step
//! for the identifier node in the caller, then evaluates the referenced const
//! under that const's own effective budget (`min(declared budget N, global
//! const_eval_fuel limit)`). A node that would make `steps > limit` emits
//! BUDGET-FUEL-LIMIT with `count` = the step that crossed the limit and aborts
//! that const evaluation.
//!
//! Evaluation is strict: both operands of a binary operator and both branches
//! of an `if` are evaluated even when the result is already determined. Text
//! literal values are the raw token text with the surrounding double quotes
//! removed; escape sequences are not decoded.

use themis_parser::{BinOp, Exportable, Expr, ExprKind, Item, Module, Span};

use crate::budget::ConstValue;
use crate::check::{Checker, ConstInfo};
use crate::diag;
use crate::resolve::ValueDef;
use crate::ty::{type_text, Prim, Ty};

struct EvalCtx {
    limit: u64,
    declared: Option<u64>,
    steps: u64,
    aborted: bool,
}

impl Checker {
    pub(crate) fn check_const_exprs(&mut self, module: &Module) {
        for (item_idx, item) in module.items.iter().enumerate() {
            let c = match item {
                Item::Const(c) => c,
                Item::Export(e) => match &e.declaration {
                    Exportable::Const(c) => c,
                    _ => continue,
                },
                _ => continue,
            };
            if self.local().value_owner.get(&c.name.name) != Some(&item_idx) {
                continue;
            }
            let t = match self.local().values.get(&c.name.name) {
                Some(ValueDef::Const { ty, .. }) => ty.clone(),
                _ => Ty::Error,
            };
            if t != Ty::Error {
                self.check_expr(&c.value, Some(&t), diag::C_MISMATCH);
            } else {
                self.check_expr(&c.value, None, diag::C_MISMATCH);
            }
        }
    }

    pub(crate) fn evaluate_consts(&mut self, module: &Module) {
        for (item_idx, item) in module.items.iter().enumerate() {
            let c = match item {
                Item::Const(c) => c,
                Item::Export(e) => match &e.declaration {
                    Exportable::Const(c) => c,
                    _ => continue,
                },
                _ => continue,
            };
            if self.local().value_owner.get(&c.name.name) != Some(&item_idx) {
                continue;
            }
            let module_idx = self.module_idx;
            let name = c.name.name.clone();
            let _ = self.ensure_const_value(module_idx, &name, None, None);
        }
    }

    fn ensure_const_value(
        &mut self,
        module_idx: usize,
        name: &str,
        ref_span: Option<&Span>,
        caller_limit: Option<u64>,
    ) -> Option<ConstValue> {
        let key = (module_idx, name.to_string());
        if let Some(cached) = self.const_values.get(&key) {
            return cached.clone();
        }
        if let Some(first) = self
            .const_stack
            .iter()
            .position(|(m, n, _)| *m == module_idx && n == name)
        {
            let mut names: Vec<String> = self.const_stack[first..]
                .iter()
                .map(|(_, n, _)| n.clone())
                .collect();
            names.push(name.to_string());
            let cycle = names.join(" -> ");
            let related: Vec<Span> = self.const_stack[first..]
                .iter()
                .map(|(_, _, span)| span.clone())
                .collect();
            let limit = caller_limit.unwrap_or(self.budgets.const_eval_fuel.value);
            let count = self.const_stack.len() as u64;
            let span = match ref_span {
                Some(span) => span.clone(),
                None => related
                    .first()
                    .cloned()
                    .unwrap_or_else(|| crate::budget::synthetic_span("")),
            };
            self.emit_in(
                "budget",
                diag::C_BUDGET_CYCLE,
                &span,
                vec!["acyclic const evaluation".to_string()],
                format!("cycle {}", cycle),
                vec![
                    format!("cycle={}", cycle),
                    "budget_kind=const_eval_fuel".to_string(),
                    format!("limit={}", limit),
                    format!("count={}", count),
                ],
                related,
            );
            return None;
        }
        let info: ConstInfo = match self
            .const_infos
            .get(module_idx)
            .and_then(|map| map.get(name))
            .cloned()
        {
            Some(info) => info,
            None => return None,
        };
        let declared_ty = match self.ns[module_idx].values.get(name) {
            Some(ValueDef::Const { ty, .. }) => ty.clone(),
            _ => Ty::Error,
        };
        let declared_budget = parse_budget(&info.budget);
        let global = self.budgets.const_eval_fuel.value;
        let effective = match declared_budget {
            Some(n) => n.min(global),
            None => global,
        };
        self.const_stack
            .push((module_idx, name.to_string(), info.decl_span.clone()));
        let saved_module = self.module_idx;
        self.module_idx = module_idx;
        let mut ctx = EvalCtx {
            limit: effective,
            declared: declared_budget,
            steps: 0,
            aborted: false,
        };
        let value = self.eval_const_expr(&info.value, &mut ctx);
        if let Some(val) = &value {
            let value_ty = const_value_ty(val);
            let declared_res = self.resolve_ty(&declared_ty);
            if !matches!(declared_res, Ty::Error) && declared_res != value_ty {
                let value_span = &info.value.span;
                let already = self
                    .diags
                    .iter()
                    .any(|d| d.code == diag::C_MISMATCH && d.span == *value_span);
                if !already {
                    self.emit_one(
                        diag::C_MISMATCH,
                        value_span,
                        vec![type_text(&declared_res)],
                        type_text(&value_ty),
                        "expected type and actual type must unify; V1 has no implicit conversion",
                        Vec::new(),
                    );
                }
            }
        }
        self.module_idx = saved_module;
        self.const_stack.pop();
        let result = value.clone();
        self.const_values.insert(key, value);
        result
    }

    fn const_target(&self, name: &str) -> Option<(usize, String)> {
        if let Some(value) = self.ns[self.module_idx].values.get(name) {
            return match value {
                ValueDef::Const { .. } => Some((self.module_idx, name.to_string())),
                _ => None,
            };
        }
        let mut found: Option<usize> = None;
        for (index, ns) in self.ns.iter().enumerate() {
            if index == self.module_idx {
                continue;
            }
            if ns.value_spans.contains_key(name) {
                if found.is_some() {
                    return None;
                }
                found = Some(index);
            }
        }
        let index = found?;
        match self.ns[index].values.get(name) {
            Some(ValueDef::Const { .. }) => Some((index, name.to_string())),
            _ => None,
        }
    }

    fn eval_const_expr(&mut self, expr: &Expr, ctx: &mut EvalCtx) -> Option<ConstValue> {
        if ctx.aborted {
            return None;
        }
        ctx.steps = ctx.steps.saturating_add(1);
        if ctx.steps > ctx.limit {
            ctx.aborted = true;
            let mut constraints = vec![
                "budget_kind=const_eval_fuel".to_string(),
                format!("limit={}", ctx.limit),
                format!("count={}", ctx.steps),
            ];
            if let Some(declared) = ctx.declared {
                constraints.push(format!("declared={}", declared));
            }
            self.emit_in(
                "budget",
                diag::C_BUDGET_FUEL_LIMIT,
                &expr.span,
                vec![format!("const evaluation within {} steps", ctx.limit)],
                format!(
                    "const evaluation steps {} exceed limit {}",
                    ctx.steps, ctx.limit
                ),
                constraints,
                Vec::new(),
            );
            return None;
        }
        match &expr.kind {
            ExprKind::Int { text } => {
                let stripped: String = text.chars().filter(|c| *c != '_').collect();
                match stripped.parse::<i64>() {
                    Ok(n) => Some(ConstValue::Int(n)),
                    Err(_) => {
                        self.emit_one(
                            diag::C_OPERATOR_MISMATCH,
                            &expr.span,
                            vec!["integer literal within i64 range".to_string()],
                            text.clone(),
                            "integer overflow in const evaluation",
                            Vec::new(),
                        );
                        None
                    }
                }
            }
            ExprKind::Bool(value) => Some(ConstValue::Bool(*value)),
            ExprKind::String { text } => {
                let inner = text.strip_prefix('"').unwrap_or(text);
                let inner = inner.strip_suffix('"').unwrap_or(inner);
                Some(ConstValue::Text(inner.to_string()))
            }
            ExprKind::Unit => Some(ConstValue::Unit),
            ExprKind::Paren { inner } => self.eval_const_expr(inner, ctx),
            ExprKind::Not { expr: inner } => {
                let value = self.eval_const_expr(inner, ctx)?;
                match value {
                    ConstValue::Bool(b) => Some(ConstValue::Bool(!b)),
                    _ => None,
                }
            }
            ExprKind::BinOp { op, lhs, rhs } => {
                let left = self.eval_const_expr(lhs, ctx);
                let right = self.eval_const_expr(rhs, ctx);
                let (left, right) = (left?, right?);
                self.eval_const_binop(op, left, right, &expr.span)
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let condition = self.eval_const_expr(cond, ctx);
                let then_value = self.eval_const_expr(then_branch, ctx);
                let else_value = self.eval_const_expr(else_branch, ctx);
                let condition = condition?;
                let then_value = then_value?;
                let else_value = else_value?;
                match condition {
                    ConstValue::Bool(flag) => {
                        if flag {
                            Some(then_value)
                        } else {
                            Some(else_value)
                        }
                    }
                    _ => None,
                }
            }
            ExprKind::Ident(id) => match self.const_target(&id.name) {
                Some((module_idx, name)) => {
                    self.ensure_const_value(module_idx, &name, Some(&id.span), Some(ctx.limit))
                }
                None => {
                    self.not_constant(&expr.span, "identifier");
                    None
                }
            },
            ExprKind::Float { .. } => self.not_constant(&expr.span, "float literal"),
            ExprKind::Move { .. } => self.not_constant(&expr.span, "move"),
            ExprKind::Borrow { .. } => self.not_constant(&expr.span, "borrow"),
            ExprKind::Tuple(_) => self.not_constant(&expr.span, "tuple literal"),
            ExprKind::RecordLit(_) => self.not_constant(&expr.span, "record literal"),
            ExprKind::ArrayLit(_) => self.not_constant(&expr.span, "array literal"),
            ExprKind::Match { .. } => self.not_constant(&expr.span, "match"),
            ExprKind::Atomic { .. } => self.not_constant(&expr.span, "atomic"),
            ExprKind::Load { .. } => self.not_constant(&expr.span, "load"),
            ExprKind::Store { .. } => self.not_constant(&expr.span, "store"),
            ExprKind::Cas { .. } => self.not_constant(&expr.span, "cas"),
            ExprKind::Dispatch { .. } => self.not_constant(&expr.span, "dispatch"),
            ExprKind::Alloc { .. } => self.not_constant(&expr.span, "alloc"),
            ExprKind::Field { .. } => self.not_constant(&expr.span, "field"),
            ExprKind::Call { .. } => self.not_constant(&expr.span, "call"),
            // Post-V1 forms are outside the const-expression fragment.
            ExprKind::Declassify { .. } => self.not_constant(&expr.span, "declassify"),
            ExprKind::Handler { .. } => self.not_constant(&expr.span, "handler"),
            ExprKind::Perform { .. } => self.not_constant(&expr.span, "perform"),
            ExprKind::Resume { .. } => self.not_constant(&expr.span, "resume"),
        }
    }

    fn not_constant(&mut self, span: &Span, form: &'static str) -> Option<ConstValue> {
        self.emit_one(
            diag::C_NOT_CONSTANT,
            span,
            vec!["const expression form".to_string()],
            form.to_string(),
            "const expression form",
            Vec::new(),
        );
        None
    }

    fn eval_const_binop(
        &mut self,
        op: &BinOp,
        lhs: ConstValue,
        rhs: ConstValue,
        span: &Span,
    ) -> Option<ConstValue> {
        match (op, lhs, rhs) {
            (BinOp::And, ConstValue::Bool(a), ConstValue::Bool(b)) => {
                Some(ConstValue::Bool(a && b))
            }
            (BinOp::Or, ConstValue::Bool(a), ConstValue::Bool(b)) => Some(ConstValue::Bool(a || b)),
            (BinOp::Eq, a, b) => same_kind(&a, &b).then(|| ConstValue::Bool(a == b)),
            (BinOp::Ne, a, b) => same_kind(&a, &b).then(|| ConstValue::Bool(a != b)),
            (BinOp::Lt, ConstValue::Int(a), ConstValue::Int(b)) => Some(ConstValue::Bool(a < b)),
            (BinOp::Le, ConstValue::Int(a), ConstValue::Int(b)) => Some(ConstValue::Bool(a <= b)),
            (BinOp::Gt, ConstValue::Int(a), ConstValue::Int(b)) => Some(ConstValue::Bool(a > b)),
            (BinOp::Ge, ConstValue::Int(a), ConstValue::Int(b)) => Some(ConstValue::Bool(a >= b)),
            (BinOp::Add, ConstValue::Int(a), ConstValue::Int(b)) => {
                self.checked_int_op(op, a, b, span)
            }
            (BinOp::Sub, ConstValue::Int(a), ConstValue::Int(b)) => {
                self.checked_int_op(op, a, b, span)
            }
            (BinOp::Mul, ConstValue::Int(a), ConstValue::Int(b)) => {
                self.checked_int_op(op, a, b, span)
            }
            (BinOp::Div, ConstValue::Int(a), ConstValue::Int(b)) => {
                self.checked_int_op(op, a, b, span)
            }
            (BinOp::Rem, ConstValue::Int(a), ConstValue::Int(b)) => {
                self.checked_int_op(op, a, b, span)
            }
            _ => None,
        }
    }

    fn checked_int_op(&mut self, op: &BinOp, a: i64, b: i64, span: &Span) -> Option<ConstValue> {
        let result = match op {
            BinOp::Add => a.checked_add(b),
            BinOp::Sub => a.checked_sub(b),
            BinOp::Mul => a.checked_mul(b),
            BinOp::Div => a.checked_div(b),
            BinOp::Rem => a.checked_rem(b),
            _ => None,
        };
        match result {
            Some(value) => Some(ConstValue::Int(value)),
            None => {
                let division = matches!(op, BinOp::Div | BinOp::Rem) && b == 0;
                let (expected, constraint) = if division {
                    ("non-zero divisor".to_string(), "division by zero")
                } else {
                    (
                        "valid i64 const arithmetic".to_string(),
                        "integer overflow in const evaluation",
                    )
                };
                self.emit_one(
                    diag::C_OPERATOR_MISMATCH,
                    span,
                    vec![expected],
                    format!("{} {} {}", a, op.as_str(), b),
                    constraint,
                    Vec::new(),
                );
                None
            }
        }
    }
}

fn parse_budget(raw: &str) -> Option<u64> {
    let stripped: String = raw.chars().filter(|c| *c != '_').collect();
    if !stripped.is_empty() && stripped.chars().all(|c| c.is_ascii_digit()) {
        stripped.parse::<u64>().ok()
    } else {
        None
    }
}

fn same_kind(left: &ConstValue, right: &ConstValue) -> bool {
    matches!(
        (left, right),
        (ConstValue::Int(_), ConstValue::Int(_))
            | (ConstValue::Bool(_), ConstValue::Bool(_))
            | (ConstValue::Text(_), ConstValue::Text(_))
            | (ConstValue::Unit, ConstValue::Unit)
    )
}

fn const_value_ty(value: &ConstValue) -> Ty {
    match value {
        ConstValue::Int(_) => Ty::Prim(Prim::Int),
        ConstValue::Bool(_) => Ty::Prim(Prim::Bool),
        ConstValue::Text(_) => Ty::Prim(Prim::Text),
        ConstValue::Unit => Ty::Prim(Prim::Unit),
    }
}

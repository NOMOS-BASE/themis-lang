// SPDX-License-Identifier: Apache-2.0

use themis_parser::{
    Exportable, Expr, ExprKind, FnDecl, GenericParam, Item, LValue, Module, Place, Stmt,
};

use crate::check::{Checker, Genv, LocalKind};
use crate::diag;
use crate::resolve::{Lookup, ValueDef};
use crate::ty::Ty;

impl Checker {
    pub(crate) fn check_consts(&mut self, module: &Module) {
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
            if !self.is_constant_expr(&c.value) {
                self.emit(
                    diag::C_NOT_CONSTANT,
                    &c.value.span,
                    vec!["literal, const reference, enum constructor, tuple/record/array of constants, or operator/if/match over constants".to_string()],
                    Self::describe_expr(&c.value).to_string(),
                    vec!["const initializer must be a compile-time constant expression; constant evaluation runs in a later compiler step".to_string()],
                    vec![],
                );
            }
        }
    }

    pub(crate) fn check_fn_bodies(&mut self, module: &Module) {
        for (item_idx, item) in module.items.iter().enumerate() {
            let f = match item {
                Item::Fn(f) => f,
                Item::Export(e) => match &e.declaration {
                    Exportable::Fn(f) => f,
                    _ => continue,
                },
                _ => continue,
            };
            if self.local().value_owner.get(&f.name.name) != Some(&item_idx) {
                continue;
            }
            let info = match self.local().values.get(&f.name.name) {
                Some(ValueDef::Fn(info)) => info.clone(),
                _ => continue,
            };
            self.check_fn_body(f, info.params, info.ret);
        }
    }

    fn genv_for(&self, params: &[GenericParam]) -> Genv {
        let mut genv = Genv::default();
        for param in params {
            let name = param.name.name.clone();
            genv.names.push(name.clone());
            genv.map.push((name.clone(), Ty::Param(name)));
        }
        genv
    }

    /// Function parameters are mutable bindings: grammar C2 has no `mut`
    /// modifier on parameters, so the techlead ruled them mutable by default.
    pub(crate) fn check_fn_body(&mut self, decl: &FnDecl, param_tys: Vec<Ty>, ret_ty: Ty) {
        self.push_scope();
        let saved_genv = self.current_genv.clone();
        let genv = self.genv_for(&decl.generic_params);
        self.current_genv = saved_genv.extend(genv.names, genv.map);
        for (param, ty) in decl.params.iter().zip(param_tys) {
            self.declare_local(&param.name.name, ty, LocalKind::Param, &param.name.span);
        }
        self.return_ty = Some(ret_ty);
        self.check_block(&decl.body);
        self.return_ty = None;
        self.current_genv = saved_genv;
        self.pop_scope();
    }

    pub(crate) fn check_block(&mut self, stmts: &[Stmt]) {
        self.push_scope();
        for stmt in stmts.iter() {
            self.check_stmt(stmt);
        }
        self.pop_scope();
    }

    pub(crate) fn check_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Let {
                mutable,
                name,
                ty,
                value,
                ..
            } => {
                let t = if let Some(ast) = ty {
                    let genv = self.current_genv.clone();
                    let t = self.resolve_type(ast, &genv);
                    self.check_expr(value, Some(&t), diag::C_MISMATCH);
                    t
                } else {
                    self.check_expr(value, None, diag::C_MISMATCH)
                };
                self.declare_local(
                    &name.name,
                    t,
                    LocalKind::Let { mutable: *mutable },
                    &name.span,
                );
            }
            Stmt::Assign { target, value, .. } => {
                if let Some(tt) = self.resolve_assign_path(target) {
                    self.check_expr(value, Some(&tt), diag::C_MISMATCH);
                } else {
                    self.check_expr(value, None, diag::C_MISMATCH);
                }
            }
            Stmt::Ret { value, .. } => {
                if let Some(r) = self.return_ty.clone() {
                    self.check_expr(value, Some(&r), diag::C_RETURN_MISMATCH);
                } else {
                    self.check_expr(value, None, diag::C_MISMATCH);
                }
            }
            Stmt::Scope { body, .. } | Stmt::Region { body, .. } => self.check_block(body),
            Stmt::Load { .. } | Stmt::Unload { .. } => {}
            Stmt::Expr { expr, .. } => {
                self.check_expr(expr, None, diag::C_MISMATCH);
            }
        }
    }

    pub(crate) fn resolve_place(&mut self, place: &Place) -> Option<Ty> {
        let first = &place.parts[0];
        let mut ty = if let Some(b) = self.lookup_local(&first.name) {
            b.ty
        } else {
            match self.lookup_value(&first.name, &first.span) {
                Lookup::Found(ValueDef::Const { ty, .. }) => ty,
                Lookup::Found(v) => {
                    let kind = Checker::value_kind_name(&v);
                    self.emit_one(
                        diag::C_MISMATCH,
                        &first.span,
                        vec!["a local binding place of atomic type".to_string()],
                        format!("{} {}", kind, first.name),
                        "load/store/cas place must start with a local binding",
                        vec![],
                    );
                    return None;
                }
                Lookup::Ambiguous => return None,
                Lookup::Missing => {
                    self.emit_one(
                        diag::C_UNKNOWN_NAME,
                        &first.span,
                        vec!["bound local name".to_string()],
                        first.name.clone(),
                        "place path must start with a declared local binding",
                        vec![],
                    );
                    return None;
                }
            }
        };
        for part in &place.parts[1..] {
            ty = self.field_type(&ty, part)?;
        }
        Some(self.resolve_ty(&ty))
    }

    pub(crate) fn resolve_assign_path(&mut self, target: &LValue) -> Option<Ty> {
        let first = &target.parts[0];
        let mut ty = if let Some(b) = self.lookup_local(&first.name) {
            if b.kind == (LocalKind::Let { mutable: false }) {
                self.emit(
                    diag::C_IMMUTABLE_ASSIGN,
                    &first.span,
                    vec!["a mutable binding (let mut) or function parameter".to_string()],
                    format!("immutable binding {}", first.name),
                    vec![
                        "let without mut is immutable; function parameters are mutable bindings"
                            .to_string(),
                    ],
                    vec![b.span.clone()],
                );
            }
            b.ty
        } else {
            match self.lookup_value(&first.name, &first.span) {
                Lookup::Found(ValueDef::Const { ty, span }) => {
                    self.emit(
                        diag::C_IMMUTABLE_ASSIGN,
                        &first.span,
                        vec!["mutable binding".to_string()],
                        format!("const {}", first.name),
                        vec!["const declarations cannot be assigned".to_string()],
                        vec![span],
                    );
                    ty
                }
                Lookup::Found(v) => {
                    let kind = Checker::value_kind_name(&v);
                    self.emit(
                        diag::C_IMMUTABLE_ASSIGN,
                        &first.span,
                        vec!["mutable binding".to_string()],
                        format!("{} {}", kind, first.name),
                        vec!["only local bindings can be assigned".to_string()],
                        vec![],
                    );
                    Ty::Error
                }
                Lookup::Ambiguous => return None,
                Lookup::Missing => {
                    self.emit(
                        diag::C_UNKNOWN_NAME,
                        &first.span,
                        vec!["bound local name".to_string()],
                        first.name.clone(),
                        vec!["assignment target must start with a declared local binding"
                            .to_string()],
                        vec![],
                    );
                    return None;
                }
            }
        };
        for part in &target.parts[1..] {
            ty = self.resolve_ty(&ty);
            ty = match self.field_type(&ty, part) {
                Some(t) => t,
                None => return None,
            };
        }
        Some(self.resolve_ty(&ty))
    }

    pub(crate) fn is_constant_expr(&mut self, expr: &Expr) -> bool {
        match &expr.kind {
            ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::String { .. }
            | ExprKind::Bool(_)
            | ExprKind::Unit => true,
            ExprKind::Ident(id) => {
                if self.lookup_local(&id.name).is_some() {
                    return false;
                }
                match self.lookup_value(&id.name, &id.span) {
                    Lookup::Found(ValueDef::Const { .. }) => true,
                    Lookup::Found(ValueDef::Variant { payload, .. }) if payload.is_empty() => true,
                    _ => false,
                }
            }
            ExprKind::BinOp { lhs, rhs, .. } => {
                self.is_constant_expr(lhs) && self.is_constant_expr(rhs)
            }
            ExprKind::Not { expr } => self.is_constant_expr(expr),
            ExprKind::Paren { inner } => self.is_constant_expr(inner),
            ExprKind::Tuple(elems) | ExprKind::ArrayLit(elems) => {
                let elems = elems.clone();
                elems.iter().all(|e| self.is_constant_expr(e))
            }
            ExprKind::RecordLit(fields) => {
                let values: Vec<Expr> = fields.iter().map(|f| f.value.clone()).collect();
                values.iter().all(|e| self.is_constant_expr(e))
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let cond = (**cond).clone();
                let then_branch = (**then_branch).clone();
                let else_branch = (**else_branch).clone();
                self.is_constant_expr(&cond)
                    && self.is_constant_expr(&then_branch)
                    && self.is_constant_expr(&else_branch)
            }
            ExprKind::Match { scrutinee, arms } => {
                let scrutinee = (**scrutinee).clone();
                let bodies: Vec<Expr> = arms.iter().map(|a| a.body.clone()).collect();
                self.is_constant_expr(&scrutinee) && bodies.iter().all(|b| self.is_constant_expr(b))
            }
            ExprKind::Call { callee, args } => {
                let is_payload_variant = match &callee.kind {
                    ExprKind::Ident(id) => matches!(
                        self.lookup_value(&id.name, &id.span),
                        Lookup::Found(ValueDef::Variant { payload, .. }) if !payload.is_empty()
                    ),
                    _ => false,
                };
                let args = args.clone();
                is_payload_variant && args.iter().all(|a| self.is_constant_expr(a))
            }
            _ => false,
        }
    }

    fn describe_expr(expr: &Expr) -> &'static str {
        match &expr.kind {
            ExprKind::Int { .. } => "int literal",
            ExprKind::Float { .. } => "float literal",
            ExprKind::String { .. } => "string literal",
            ExprKind::Bool(_) => "bool literal",
            ExprKind::Unit => "unit",
            ExprKind::Ident(_) => "identifier",
            ExprKind::BinOp { .. } => "binary operator",
            ExprKind::Not { .. } => "not",
            ExprKind::Move { .. } => "move",
            ExprKind::Borrow { .. } => "borrow",
            ExprKind::Paren { .. } => "parenthesised expression",
            ExprKind::Tuple(_) => "tuple",
            ExprKind::RecordLit(_) => "record literal",
            ExprKind::ArrayLit(_) => "array literal",
            ExprKind::If { .. } => "if expression",
            ExprKind::Match { .. } => "match expression",
            ExprKind::Atomic { .. } => "atomic expression",
            ExprKind::Load { .. } => "load",
            ExprKind::Store { .. } => "store",
            ExprKind::Cas { .. } => "cas",
            ExprKind::Dispatch { .. } => "dispatch",
            ExprKind::Field { .. } => "field access",
            ExprKind::Call { .. } => "call",
        }
    }
}

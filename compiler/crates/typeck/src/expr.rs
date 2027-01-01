// SPDX-License-Identifier: Apache-2.0

use themis_parser::{Arm, BinOp, Expr, ExprKind, Ident, Place, Span};

use crate::check::Checker;
use crate::diag;
use crate::resolve::{Lookup, ValueDef};
use crate::ty::{type_text, Prim, Ty};

impl Checker {
    pub(crate) fn check_expr(
        &mut self,
        expr: &Expr,
        expected: Option<&Ty>,
        on_mismatch: &str,
    ) -> Ty {
        let ty = if let Some(ext) = &expr.ext {
            match ext {
                themis_parser::ExprExt::Attenuate { capability, .. } => {
                    let parent = self.check_ident_expr(capability);
                    let rt = self.resolve_ty(&parent);
                    if crate::ty::capability_name_of(&rt).is_some() {
                        rt
                    } else if matches!(rt, Ty::Error) {
                        Ty::Error
                    } else {
                        self.emit_one(
                            diag::C_MISMATCH,
                            &expr.span,
                            vec!["capability NAME".to_string()],
                            type_text(&rt),
                            "attenuate requires a capability value parent",
                            Vec::new(),
                        );
                        Ty::Error
                    }
                }
                themis_parser::ExprExt::Propagate { operand } => {
                    self.check_propagate(operand, &expr.span)
                }
                themis_parser::ExprExt::ConvertTo { target, operand } => {
                    self.check_convert_to(target, operand, &expr.span)
                }
                themis_parser::ExprExt::Panic { class, operand } => {
                    self.check_panic_expr(class, operand, &expr.span, expected)
                }
            }
        } else if let Some(carrier) = self.check_builtin_carrier(expr, expected, on_mismatch) {
            carrier
        } else {
            match &expr.kind {
                ExprKind::Int { .. } => Ty::Prim(Prim::Int),
                ExprKind::Float { .. } => Ty::Prim(Prim::Float),
                ExprKind::String { .. } => Ty::Prim(Prim::Text),
                ExprKind::Bool(_) => Ty::Prim(Prim::Bool),
                ExprKind::Unit => Ty::Prim(Prim::Unit),
                ExprKind::Ident(id) => self.check_ident_expr(id),
                ExprKind::BinOp { op, lhs, rhs } => {
                    let l = self.check_expr(lhs, None, diag::C_MISMATCH);
                    let r = self.check_expr(rhs, None, diag::C_MISMATCH);
                    self.check_binop_ty(op, &l, &r, &expr.span)
                }
                ExprKind::Not { expr: inner } => {
                    let t = self.check_expr(inner, None, diag::C_MISMATCH);
                    let rt = self.resolve_ty(&t);
                    if matches!(rt, Ty::Error) {
                        Ty::Error
                    } else if rt == Ty::Prim(Prim::Bool) {
                        Ty::Prim(Prim::Bool)
                    } else {
                        self.emit_one(
                            diag::C_OPERATOR_MISMATCH,
                            &expr.span,
                            vec!["Bool".to_string()],
                            format!("not {}", type_text(&rt)),
                            "not requires a Bool operand",
                            Vec::new(),
                        );
                        Ty::Prim(Prim::Bool)
                    }
                }
                ExprKind::Move { expr: inner } => {
                    self.check_expr(inner, expected, diag::C_MISMATCH)
                }
                ExprKind::Borrow {
                    region,
                    mutable,
                    target,
                } => {
                    let exp_borrow = expected.map(|e| self.resolve_ty(e));
                    let inner = match exp_borrow {
                        Some(Ty::Borrow {
                            region: er,
                            mutable: em,
                            target: et,
                        }) if er == region.name && em == *mutable => {
                            self.check_expr(target, Some(&et), diag::C_MISMATCH)
                        }
                        _ => self.check_expr(target, None, diag::C_MISMATCH),
                    };
                    let ri = self.resolve_ty(&inner);
                    if matches!(ri, Ty::Error) {
                        Ty::Error
                    } else {
                        Ty::Borrow {
                            region: region.name.clone(),
                            mutable: *mutable,
                            target: Box::new(ri),
                        }
                    }
                }
                ExprKind::Paren { inner } => self.check_expr(inner, expected, on_mismatch),
                ExprKind::Tuple(elems) => {
                    let exp_elems = match expected.map(|e| self.resolve_ty(e)) {
                        Some(Ty::Tuple(v)) if v.len() == elems.len() => Some(v),
                        _ => None,
                    };
                    let mut types = Vec::with_capacity(elems.len());
                    for (i, elem) in elems.iter().enumerate() {
                        let et = exp_elems.as_ref().map(|v| &v[i]);
                        let t = self.check_expr(elem, et, diag::C_MISMATCH);
                        types.push(self.resolve_ty(&t));
                    }
                    Ty::Tuple(types)
                }
                ExprKind::RecordLit(fields) => self.check_record_lit(fields, expected, &expr.span),
                ExprKind::ArrayLit(elems) => self.check_array_lit(elems, expected, &expr.span),
                ExprKind::If {
                    cond,
                    then_branch,
                    else_branch,
                } => self.check_if(
                    cond,
                    then_branch,
                    else_branch,
                    expected,
                    on_mismatch,
                    &expr.span,
                ),
                ExprKind::Match { scrutinee, arms } => {
                    self.check_match(scrutinee, arms, expected, on_mismatch, &expr.span)
                }
                ExprKind::Atomic { inner } => {
                    let exp_atomic = match expected.map(|e| self.resolve_ty(e)) {
                        Some(Ty::Atomic(t)) => Some(*t),
                        _ => None,
                    };
                    let inner_ty = self.check_expr(inner, exp_atomic.as_ref(), diag::C_MISMATCH);
                    let ri = self.resolve_ty(&inner_ty);
                    if matches!(ri, Ty::Error) {
                        Ty::Error
                    } else {
                        Ty::Atomic(Box::new(ri))
                    }
                }
                ExprKind::Load { place, .. } => match self.check_atomic_place(place, "load") {
                    Some(t) => t,
                    None => Ty::Error,
                },
                ExprKind::Store { place, value, .. } => {
                    match self.check_atomic_place(place, "store") {
                        Some(t) => {
                            self.check_expr(value, Some(&t), diag::C_MISMATCH);
                            Ty::Prim(Prim::Unit)
                        }
                        None => {
                            self.check_expr(value, None, diag::C_MISMATCH);
                            Ty::Error
                        }
                    }
                }
                ExprKind::Cas {
                    place,
                    expected: e1,
                    desired: e2,
                    ..
                } => match self.check_atomic_place(place, "cas") {
                    Some(t) => {
                        self.check_expr(e1, Some(&t), diag::C_MISMATCH);
                        self.check_expr(e2, Some(&t), diag::C_MISMATCH);
                        Ty::Prim(Prim::Bool)
                    }
                    None => {
                        self.check_expr(e1, None, diag::C_MISMATCH);
                        self.check_expr(e2, None, diag::C_MISMATCH);
                        Ty::Error
                    }
                },
                ExprKind::Dispatch { name, args } => self.check_dispatch(name, args, &expr.span),
                // Post-V1 information-flow declassification: the operand is
                // typechecked at the base type; the drop from `secret T` to
                // the public base type is checked by `ifc.rs`.
                ExprKind::Declassify { expr: inner } => {
                    self.check_expr(inner, expected, on_mismatch)
                }
                // Post-V1 handled computation. The body is checked first; the
                // `return` clause determines the handler expression type, and
                // each operation clause is checked with its parameters bound
                // to opaque inference variables (the operation signature is
                // resolved by the post-V1 handler runtime).
                ExprKind::Handler { body, clauses } => {
                    let body_ty = self.check_expr(body, None, diag::C_MISMATCH);
                    let mut result_ty: Option<Ty> = None;
                    for clause in clauses {
                        match clause {
                            themis_parser::HandlerClause::Return { binding, body, .. } => {
                                let bt = self.resolve_ty(&body_ty);
                                self.push_scope();
                                self.declare_local(
                                    &binding.name,
                                    bt.clone(),
                                    crate::check::LocalKind::Param,
                                    &binding.span,
                                );
                                let ct = self.check_expr(body, expected, on_mismatch);
                                self.pop_scope();
                                if result_ty.is_none() {
                                    result_ty = Some(self.resolve_ty(&ct));
                                }
                            }
                            themis_parser::HandlerClause::Op { params, body, .. } => {
                                self.push_scope();
                                for param in params {
                                    let fresh = self.fresh_var();
                                    self.declare_local(
                                        &param.name,
                                        fresh,
                                        crate::check::LocalKind::Param,
                                        &param.span,
                                    );
                                }
                                self.check_expr(body, None, diag::C_MISMATCH);
                                self.pop_scope();
                            }
                        }
                    }
                    match result_ty {
                        Some(ty) => ty,
                        None => body_ty,
                    }
                }
                // Post-V1 effect operation invocation: arguments are checked
                // and the result type is left open (`Ty::Error` unifies with
                // any expected type) because operation signatures live in
                // post-V1 effect declarations handled by the handler runtime.
                ExprKind::Perform { args, .. } => {
                    for arg in args {
                        self.check_expr(arg, None, diag::C_MISMATCH);
                    }
                    Ty::Error
                }
                // Post-V1 handler resumption: the resumed value is checked;
                // the type received back depends on the handler frame.
                ExprKind::Resume { value } => {
                    self.check_expr(value, None, diag::C_MISMATCH);
                    Ty::Error
                }
                ExprKind::Alloc { allocator, ty } => {
                    let genv = self.current_genv.clone();
                    let allocated = self.resolve_type(ty, &genv);
                    self.check_ident_expr(allocator);
                    allocated
                }
                ExprKind::Field { base, field } => self.check_field(base, field, &expr.span),
                ExprKind::Call { callee, args } => self.check_call(callee, args, &expr.span),
            }
        };
        let result = if let Some(exp) = expected {
            if matches!(ty, Ty::Error) || matches!(exp, Ty::Error) {
                ty
            } else {
                let exp_r = self.resolve_ty(exp);
                match self.unify_ty(&ty, &exp_r) {
                    Ok(()) => self.resolve_ty(&ty),
                    Err(_) => {
                        let actual = type_text(&self.resolve_ty(&ty));
                        self.emit_one(
                            on_mismatch,
                            &expr.span,
                            vec![type_text(&exp_r)],
                            actual,
                            "expected type and actual type must unify; V1 has no implicit conversion",
                            Vec::new(),
                        );
                        self.resolve_ty(&ty)
                    }
                }
            }
        } else {
            self.resolve_ty(&ty)
        };
        self.record_expr_ty(&expr.span, result.clone());
        result
    }

    fn check_ident_expr(&mut self, id: &Ident) -> Ty {
        if let Some(b) = self.lookup_local(&id.name) {
            let ty = b.ty.clone();
            let target = crate::typed::TypedIdentTarget::Local {
                name: id.name.clone(),
                ty: ty.clone(),
                binding_kind: crate::typed::map_local_kind(b.kind),
            };
            self.record_ident_target(&id.span, target);
            return ty;
        }
        match self.lookup_value(&id.name, &id.span) {
            Lookup::Found(ValueDef::Const { ty, symbol_id, .. }) => {
                let target = crate::typed::TypedIdentTarget::Const {
                    name: id.name.clone(),
                    symbol_id,
                    ty: ty.clone(),
                };
                self.record_ident_target(&id.span, target);
                ty
            }
            Lookup::Found(ValueDef::Capability { .. }) => {
                self.emit_one(
                    diag::C_UNKNOWN_NAME,
                    &id.span,
                    vec!["a value name".to_string()],
                    id.name.clone(),
                    "capability names are declarations usable only in grant and export, not value expressions",
                    Vec::new(),
                );
                self.record_ident_target(&id.span, crate::typed::TypedIdentTarget::Unresolved);
                Ty::Error
            }
            Lookup::Found(ValueDef::Fn(info)) => {
                let ty = Ty::Fn {
                    params: info.params.clone(),
                    ret: Box::new(info.ret.clone()),
                };
                let target = crate::typed::TypedIdentTarget::Fn {
                    name: id.name.clone(),
                    symbol_id: info.symbol_id.clone(),
                    ty: ty.clone(),
                };
                self.record_ident_target(&id.span, target);
                ty
            }
            Lookup::Found(ValueDef::Variant {
                enum_name,
                enum_symbol_id,
                symbol_id,
                enum_generic_params,
                payload,
                ..
            }) => {
                if !payload.is_empty() {
                    self.emit_one(
                        diag::C_ARITY_MISMATCH,
                        &id.span,
                        vec![format!(
                            "{} payload arguments for variant {}",
                            payload.len(),
                            id.name
                        )],
                        "variant used as a value without payload".to_string(),
                        "a payload-carrying enum variant is constructed by calling it with its payload values",
                        Vec::new(),
                    );
                    self.record_ident_target(&id.span, crate::typed::TypedIdentTarget::Unresolved);
                    Ty::Error
                } else {
                    let args: Vec<Ty> = enum_generic_params
                        .iter()
                        .map(|_| self.fresh_var())
                        .collect();
                    let target = crate::typed::TypedIdentTarget::Variant {
                        enum_name: enum_name.clone(),
                        enum_symbol_id,
                        variant_symbol_id: symbol_id,
                        variant_name: id.name.clone(),
                        payload_types: Vec::new(),
                    };
                    self.record_ident_target(&id.span, target);
                    Ty::Enum {
                        name: enum_name,
                        args,
                    }
                }
            }
            Lookup::Ambiguous => {
                self.record_ident_target(&id.span, crate::typed::TypedIdentTarget::Unresolved);
                Ty::Error
            }
            Lookup::Missing => {
                self.emit_one(
                    diag::C_UNKNOWN_NAME,
                    &id.span,
                    vec!["bound local, function, const, or enum variant name".to_string()],
                    id.name.clone(),
                    "name is not bound in any enclosing scope or the module value namespace",
                    Vec::new(),
                );
                self.record_ident_target(&id.span, crate::typed::TypedIdentTarget::Unresolved);
                Ty::Error
            }
        }
    }

    fn check_binop_ty(&mut self, op: &BinOp, lhs: &Ty, rhs: &Ty, span: &Span) -> Ty {
        let l = self.resolve_ty(lhs);
        let r = self.resolve_ty(rhs);
        if matches!(l, Ty::Error) || matches!(r, Ty::Error) {
            return Ty::Error;
        }
        let is_prim = |ty: &Ty, prim: Prim| matches!(ty, Ty::Prim(p) if *p == prim);
        match op {
            BinOp::Or | BinOp::And => {
                if is_prim(&l, Prim::Bool) && is_prim(&r, Prim::Bool) {
                    return Ty::Prim(Prim::Bool);
                }
                self.emit_binop_error(
                    op,
                    &l,
                    &r,
                    span,
                    vec!["Bool and Bool".to_string()],
                    "and/or require two Bool operands",
                );
            }
            BinOp::Eq | BinOp::Ne => {
                let eq_prim = matches!(
                    l,
                    Ty::Prim(Prim::Int)
                        | Ty::Prim(Prim::Float)
                        | Ty::Prim(Prim::Bool)
                        | Ty::Prim(Prim::Text)
                        | Ty::Prim(Prim::Bytes)
                        | Ty::Prim(Prim::Unit)
                );
                if l == r && eq_prim {
                    return Ty::Prim(Prim::Bool);
                }
                self.emit_binop_error(
                    op,
                    &l,
                    &r,
                    span,
                    vec![
                        "same primitive type on both sides (Int, Float, Bool, Text, Bytes or Unit)"
                            .to_string(),
                    ],
                    "equality requires both operands to have the same primitive type",
                );
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                if l == r && (is_prim(&l, Prim::Int) || is_prim(&l, Prim::Float)) {
                    return Ty::Prim(Prim::Bool);
                }
                self.emit_binop_error(
                    op,
                    &l,
                    &r,
                    span,
                    vec!["Int and Int or Float and Float".to_string()],
                    "ordering comparison requires two Int or two Float operands",
                );
            }
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div => {
                if is_prim(&l, Prim::Int) && is_prim(&r, Prim::Int) {
                    return Ty::Prim(Prim::Int);
                }
                if is_prim(&l, Prim::Float) && is_prim(&r, Prim::Float) {
                    return Ty::Prim(Prim::Float);
                }
                self.emit_binop_error(
                    op,
                    &l,
                    &r,
                    span,
                    vec!["Int and Int or Float and Float".to_string()],
                    "arithmetic requires two Int or two Float operands",
                );
            }
            BinOp::Rem => {
                if is_prim(&l, Prim::Int) && is_prim(&r, Prim::Int) {
                    return Ty::Prim(Prim::Int);
                }
                self.emit_binop_error(
                    op,
                    &l,
                    &r,
                    span,
                    vec!["Int and Int".to_string()],
                    "rem requires two Int operands",
                );
            }
        }
        Ty::Error
    }

    fn emit_binop_error(
        &mut self,
        op: &BinOp,
        l: &Ty,
        r: &Ty,
        span: &Span,
        expected: Vec<String>,
        constraint: &str,
    ) {
        self.emit_one(
            diag::C_OPERATOR_MISMATCH,
            span,
            expected,
            format!("{} {} {}", type_text(l), op.as_str(), type_text(r)),
            constraint,
            Vec::new(),
        );
    }

    fn check_if(
        &mut self,
        cond: &Expr,
        then_branch: &Expr,
        else_branch: &Expr,
        expected: Option<&Ty>,
        on_mismatch: &str,
        span: &Span,
    ) -> Ty {
        self.check_expr(cond, Some(&Ty::Prim(Prim::Bool)), diag::C_MISMATCH);
        match expected {
            Some(exp) => {
                let e = self.resolve_ty(exp);
                if e == Ty::Error {
                    return Ty::Error;
                }
                self.check_expr(then_branch, Some(&e), on_mismatch);
                self.check_expr(else_branch, Some(&e), on_mismatch);
                e
            }
            None => {
                let t1 = self.check_expr(then_branch, None, diag::C_MISMATCH);
                let t2 = self.check_expr(else_branch, None, diag::C_MISMATCH);
                let r1 = self.resolve_ty(&t1);
                let r2 = self.resolve_ty(&t2);
                if matches!(r1, Ty::Error) || matches!(r2, Ty::Error) {
                    return Ty::Error;
                }
                match self.unify_ty(&r1, &r2) {
                    Ok(()) => self.resolve_ty(&r1),
                    Err(_) => {
                        let e1 = type_text(&self.resolve_ty(&r1));
                        let e2 = type_text(&self.resolve_ty(&r2));
                        self.emit_one(
                            diag::C_MISMATCH,
                            span,
                            vec![e1],
                            e2,
                            "if branches must have the same type",
                            Vec::new(),
                        );
                        Ty::Error
                    }
                }
            }
        }
    }

    fn check_match(
        &mut self,
        scrutinee: &Expr,
        arms: &[Arm],
        expected: Option<&Ty>,
        on_mismatch: &str,
        span: &Span,
    ) -> Ty {
        let st = self.check_expr(scrutinee, None, diag::C_MISMATCH);
        let st = self.resolve_ty(&st);
        let mut coverages = Vec::new();
        let mut body_tys: Vec<(Ty, Span)> = Vec::new();
        for arm in arms {
            self.push_scope();
            let cov = self.check_pattern(&arm.pattern, &st);
            let bt = match expected {
                Some(exp) => {
                    let e = self.resolve_ty(exp);
                    self.check_expr(&arm.body, Some(&e), on_mismatch)
                }
                None => self.check_expr(&arm.body, None, diag::C_MISMATCH),
            };
            self.pop_scope();
            coverages.push(cov);
            body_tys.push((bt, arm.body.span.clone()));
        }
        self.record_arm_failure_paths_for_match(&st, arms);
        self.check_exhaustive(&st, &coverages, span);
        match expected {
            Some(exp) => self.resolve_ty(exp),
            None => {
                let Some((first, _)) = body_tys.first() else {
                    return Ty::Error;
                };
                let mut acc = self.resolve_ty(first);
                if matches!(acc, Ty::Error) {
                    return Ty::Error;
                }
                for (ty, arm_span) in body_tys.iter().skip(1) {
                    let next = self.resolve_ty(ty);
                    if matches!(next, Ty::Error) {
                        continue;
                    }
                    if matches!(acc, Ty::Error) {
                        continue;
                    }
                    if self.unify_ty(&acc, &next).is_err() {
                        let exp_text = type_text(&acc);
                        let actual = type_text(&next);
                        self.emit_one(
                            diag::C_MISMATCH,
                            arm_span,
                            vec![exp_text],
                            actual,
                            "all match arm bodies must have the same type",
                            Vec::new(),
                        );
                        acc = Ty::Error;
                    }
                }
                acc
            }
        }
    }

    fn check_field(&mut self, base: &Expr, field: &Ident, span: &Span) -> Ty {
        let bt = self.check_expr(base, None, diag::C_MISMATCH);
        let bt = self.resolve_ty(&bt);
        if matches!(bt, Ty::Error) {
            return Ty::Error;
        }
        let _ = span;
        self.field_type(&bt, field).unwrap_or(Ty::Error)
    }

    fn check_dispatch(&mut self, name: &Ident, args: &[Expr], span: &Span) -> Ty {
        if !self.local().export_fns.contains(&name.name) {
            return self.dispatch_unknown_name(name, args);
        }
        match self.lookup_value(&name.name, &name.span) {
            Lookup::Found(ValueDef::Fn(info)) => self.check_named_call(&info, args, span),
            Lookup::Ambiguous => {
                for a in args {
                    self.check_expr(a, None, diag::C_MISMATCH);
                }
                Ty::Error
            }
            _ => self.dispatch_unknown_name(name, args),
        }
    }

    fn dispatch_unknown_name(&mut self, name: &Ident, args: &[Expr]) -> Ty {
        self.emit_one(
            diag::C_UNKNOWN_NAME,
            &name.span,
            vec!["exported function name (export version N fn NAME)".to_string()],
            name.name.clone(),
            "dispatch targets the versioned export table; non-exported functions are not dispatchable",
            Vec::new(),
        );
        for a in args {
            self.check_expr(a, None, diag::C_MISMATCH);
        }
        Ty::Error
    }

    fn check_atomic_place(&mut self, place: &Place, what: &str) -> Option<Ty> {
        let pt = self.resolve_place(place)?;
        let pt = self.resolve_ty(&pt);
        if matches!(pt, Ty::Error) {
            return None;
        }
        match pt {
            Ty::Atomic(inner) => Some(*inner),
            other => {
                self.emit_one(
                    diag::C_MISMATCH,
                    &place.span,
                    vec!["atomic T".to_string()],
                    type_text(&other),
                    &format!("{} requires an atomic place", what),
                    Vec::new(),
                );
                None
            }
        }
    }
}

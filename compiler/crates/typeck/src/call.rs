// SPDX-License-Identifier: Apache-2.0

use themis_parser::{Expr, ExprKind, FieldInit, Span};

use crate::check::Checker;
use crate::coherence::{contains_unresolved, select_impl, select_overlap_diag, ImplSelect};
use crate::diag;
use crate::infer::UnifyError;
use crate::mono::has_var_or_error;
use crate::resolve::{FnInfo, GenericParamInfo, Lookup, ValueDef};
use crate::ty::{contains_var, subst, type_text, Ty};
use crate::ImplSelectionEntry;

impl Checker {
    pub(crate) fn check_call(&mut self, callee: &Expr, args: &[Expr], span: &Span) -> Ty {
        if let ExprKind::Ident(id) = &callee.kind {
            if let Some(sig) = crate::builtins::lookup(&id.name) {
                if self.builtin_name_free(&id.name) {
                    let result = self.check_builtin_call(&sig, args, span);
                    let fn_ty = Ty::Fn {
                        params: sig.params.clone(),
                        ret: Box::new(sig.ret.clone()),
                    };
                    self.record_expr_ty(&callee.span, fn_ty);
                    return result;
                }
            }
            match self.lookup_value(&id.name, &id.span) {
                Lookup::Found(ValueDef::Variant {
                    enum_name,
                    enum_symbol_id,
                    symbol_id,
                    enum_generic_params,
                    payload,
                    ..
                }) => {
                    if payload.is_empty() {
                        self.emit_one(
                            diag::C_NOT_CALLABLE,
                            &id.span,
                            vec!["a function value".to_string()],
                            format!("enum variant {} without payload", id.name),
                            "a zero-payload variant is a value, not a function",
                            Vec::new(),
                        );
                        for a in args {
                            self.check_expr(a, None, diag::C_MISMATCH);
                        }
                        return Ty::Error;
                    }
                    let result = self.check_variant_call(
                        &enum_name,
                        &enum_symbol_id,
                        &symbol_id,
                        &enum_generic_params,
                        &payload,
                        args,
                        span,
                        &id.name,
                    );
                    let key = crate::typed::key_for(self.module_idx, span);
                    let recorded = self.typed.call_targets.get(&key).cloned();
                    if let Some(crate::typed::TypedCallTarget::Variant {
                        payload_types, ret, ..
                    }) = recorded
                    {
                        let fn_ty = Ty::Fn {
                            params: payload_types.clone(),
                            ret: Box::new(ret),
                        };
                        self.record_expr_ty(&callee.span, fn_ty);
                        self.record_ident_target(
                            &callee.span,
                            crate::typed::TypedIdentTarget::Variant {
                                enum_name: enum_name.clone(),
                                enum_symbol_id: enum_symbol_id.clone(),
                                variant_symbol_id: symbol_id.clone(),
                                variant_name: id.name.clone(),
                                payload_types,
                            },
                        );
                    } else {
                        let fallback = self.resolve_ty(&result);
                        self.record_expr_ty(&callee.span, fallback);
                    }
                    return result;
                }
                Lookup::Found(ValueDef::Fn(info)) => {
                    let result = self.check_named_call(&info, args, span);
                    let key = crate::typed::key_for(self.module_idx, span);
                    let recorded = self.typed.call_targets.get(&key).cloned();
                    if let Some(crate::typed::TypedCallTarget::Fn {
                        param_types, ret, ..
                    }) = recorded
                    {
                        let fn_ty = Ty::Fn {
                            params: param_types,
                            ret: Box::new(ret),
                        };
                        self.record_expr_ty(&callee.span, fn_ty.clone());
                        self.record_ident_target(
                            &callee.span,
                            crate::typed::TypedIdentTarget::Fn {
                                name: id.name.clone(),
                                symbol_id: info.symbol_id.clone(),
                                ty: fn_ty,
                            },
                        );
                    } else {
                        let fn_ty = Ty::Fn {
                            params: info.params.clone(),
                            ret: Box::new(info.ret.clone()),
                        };
                        self.record_expr_ty(&callee.span, fn_ty.clone());
                        self.record_ident_target(
                            &callee.span,
                            crate::typed::TypedIdentTarget::Fn {
                                name: id.name.clone(),
                                symbol_id: info.symbol_id.clone(),
                                ty: fn_ty,
                            },
                        );
                    }
                    return result;
                }
                Lookup::Ambiguous => {
                    for a in args {
                        self.check_expr(a, None, diag::C_MISMATCH);
                    }
                    return Ty::Error;
                }
                _ => {}
            }
        }
        let ct = self.check_expr(callee, None, diag::C_MISMATCH);
        let ct = self.resolve_ty(&ct);
        if matches!(ct, Ty::Error) {
            for a in args {
                self.check_expr(a, None, diag::C_MISMATCH);
            }
            return Ty::Error;
        }
        match ct {
            Ty::Fn { params, ret } => {
                let ret = *ret;
                self.check_fn_types(&params, &ret, args, span)
            }
            other => {
                self.emit_one(
                    diag::C_NOT_CALLABLE,
                    &callee.span,
                    vec!["a function type fn (...) -> ...".to_string()],
                    type_text(&other),
                    "callee must have a function type",
                    Vec::new(),
                );
                for a in args {
                    self.check_expr(a, None, diag::C_MISMATCH);
                }
                Ty::Error
            }
        }
    }

    pub(crate) fn check_named_call(&mut self, info: &FnInfo, args: &[Expr], span: &Span) -> Ty {
        let subst_map: Vec<(String, Ty)> = info
            .generic_params
            .iter()
            .map(|p| (p.name.clone(), self.fresh_var()))
            .collect();
        let params: Vec<Ty> = info.params.iter().map(|t| subst(t, &subst_map)).collect();
        let ret = subst(&info.ret, &subst_map);
        let effective: Vec<(usize, Ty)> = params
            .iter()
            .enumerate()
            .filter(|(index, ty)| {
                !(info.param_modifiers.get(*index).and_then(|m| m.as_deref()) == Some("grant")
                    && crate::ty::capability_name_of(ty).is_some())
            })
            .map(|(index, ty)| (index, ty.clone()))
            .collect();
        if args.len() != effective.len() {
            self.emit_one(
                diag::C_ARITY_MISMATCH,
                span,
                vec![format!("{} arguments", effective.len())],
                format!("{} arguments", args.len()),
                "call argument count must equal the declared parameter count",
                Vec::new(),
            );
            for a in args {
                self.check_expr(a, None, diag::C_MISMATCH);
            }
            return Ty::Error;
        }
        for (arg, (_, pt)) in args.iter().zip(effective.iter()) {
            self.resolve_arg_for_param(arg, pt);
        }
        if !info.generic_params.is_empty() {
            let mut type_args: Vec<Ty> = Vec::new();
            let mut resolved = true;
            for param in info.generic_params.iter() {
                let var_ty = subst_map
                    .iter()
                    .find(|(key, _)| key == &param.name)
                    .map(|(_, value)| value.clone())
                    .unwrap_or(Ty::Error);
                let resolved_ty = self.resolve_ty(&var_ty);
                if has_var_or_error(&resolved_ty) {
                    resolved = false;
                    break;
                }
                type_args.push(resolved_ty);
            }
            if resolved {
                self.record_mono_edge(info.symbol_id.clone(), true, type_args, span);
            }
        }
        for param in info.generic_params.iter() {
            let Some(trait_name) = &param.bound else {
                continue;
            };
            let Some(var_ty) = subst_map
                .iter()
                .find(|(key, _)| key == &param.name)
                .map(|(_, value)| value.clone())
            else {
                continue;
            };
            let concrete_ty = self.resolve_ty(&var_ty);
            if contains_unresolved(&concrete_ty) {
                continue;
            }
            let bound_span = param
                .bound_span
                .clone()
                .unwrap_or_else(|| param.span.clone());
            match select_impl(&self.impls, trait_name, &concrete_ty) {
                ImplSelect::None => {
                    self.emit_one(
                        diag::C_TRAIT_BOUND_NOT_SATISFIED,
                        &bound_span,
                        vec![format!(
                            "an impl of trait {} for {}",
                            trait_name,
                            type_text(&concrete_ty)
                        )],
                        format!(
                            "no impl of trait {} for {}",
                            trait_name,
                            type_text(&concrete_ty)
                        ),
                        "generic parameter bound must be satisfied by a coherent impl in the build",
                        Vec::new(),
                    );
                }
                ImplSelect::One(index) => {
                    let entry = self.impls[index].clone();
                    self.selection.push(ImplSelectionEntry {
                        for_type: type_text(&concrete_ty),
                        generation_id: entry.generation_id,
                        impl_id: entry.identity,
                        module_id: entry.module_id,
                        trait_name: trait_name.clone(),
                    });
                }
                ImplSelect::Many(first, second) => {
                    let diag_ty = concrete_ty.clone();
                    let first_entry = self.impls[first].clone();
                    let second_entry = self.impls[second].clone();
                    let overlap = select_overlap_diag(&first_entry, &second_entry, &diag_ty);
                    self.diags.push(overlap);
                }
            }
        }
        let rr = self.resolve_ty(&ret);
        if contains_var(&rr) {
            self.emit_one(
                diag::C_UNRESOLVED_INFERENCE,
                span,
                vec!["the generic return type can be inferred from the argument types".to_string()],
                format!("unresolved type variable in {}", type_text(&rr)),
                "local inference cannot determine a generic type argument that appears only in the return type",
                Vec::new(),
            );
            return Ty::Error;
        }
        let type_args: Vec<Ty> = info
            .generic_params
            .iter()
            .map(|param| {
                subst_map
                    .iter()
                    .find(|(key, _)| key == &param.name)
                    .map(|(_, value)| self.resolve_ty(value))
                    .unwrap_or(Ty::Error)
            })
            .collect();
        let param_types: Vec<Ty> = effective
            .iter()
            .map(|(_, param)| self.resolve_ty(param))
            .collect();
        self.record_call_target(
            span,
            crate::typed::TypedCallTarget::Fn {
                symbol_id: info.symbol_id.clone(),
                name: info.name.clone(),
                type_args,
                param_types,
                ret: rr.clone(),
            },
        );
        rr
    }

    pub(crate) fn check_fn_types(
        &mut self,
        params: &[Ty],
        ret: &Ty,
        args: &[Expr],
        span: &Span,
    ) -> Ty {
        if args.len() != params.len() {
            self.emit_one(
                diag::C_ARITY_MISMATCH,
                span,
                vec![format!("{} arguments", params.len())],
                format!("{} arguments", args.len()),
                "call argument count must equal the declared parameter count",
                Vec::new(),
            );
            for a in args {
                self.check_expr(a, None, diag::C_MISMATCH);
            }
            return Ty::Error;
        }
        for (arg, param) in args.iter().zip(params.iter()) {
            let pr = self.resolve_ty(param);
            self.resolve_arg_for_param(arg, &pr);
        }
        let resolved_ret = self.resolve_ty(ret);
        let param_types: Vec<Ty> = params.iter().map(|param| self.resolve_ty(param)).collect();
        self.record_call_target(
            span,
            crate::typed::TypedCallTarget::Indirect {
                param_types,
                ret: resolved_ret.clone(),
            },
        );
        resolved_ret
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn check_variant_call(
        &mut self,
        enum_name: &str,
        enum_symbol_id: &str,
        variant_symbol_id: &str,
        enum_generic_params: &[GenericParamInfo],
        payload: &[Ty],
        args: &[Expr],
        span: &Span,
        variant_name: &str,
    ) -> Ty {
        let subst_map: Vec<(String, Ty)> = enum_generic_params
            .iter()
            .map(|p| (p.name.clone(), self.fresh_var()))
            .collect();
        let enum_args: Vec<Ty> = enum_generic_params
            .iter()
            .map(|p| {
                subst_map
                    .iter()
                    .find(|(key, _)| key == &p.name)
                    .map(|(_, value)| value.clone())
                    .unwrap_or(Ty::Error)
            })
            .collect();
        let payload_tys: Vec<Ty> = payload.iter().map(|t| subst(t, &subst_map)).collect();
        if args.len() != payload_tys.len() {
            self.emit_one(
                diag::C_ARITY_MISMATCH,
                span,
                vec![format!(
                    "{} payload arguments for variant constructor",
                    payload_tys.len()
                )],
                format!("{} arguments", args.len()),
                "variant constructor arity must equal the declared payload arity",
                Vec::new(),
            );
            for a in args {
                self.check_expr(a, None, diag::C_MISMATCH);
            }
            return Ty::Error;
        }
        for (arg, pt) in args.iter().zip(payload_tys.iter()) {
            self.resolve_arg_for_param(arg, pt);
        }
        let mut resolved_enum_args: Vec<Ty> = Vec::new();
        let mut resolved = true;
        for ty in enum_args.iter() {
            let resolved_ty = self.resolve_ty(ty);
            if has_var_or_error(&resolved_ty) {
                resolved = false;
                break;
            }
            resolved_enum_args.push(resolved_ty);
        }
        if resolved {
            self.record_mono_edge(enum_symbol_id.to_string(), false, resolved_enum_args, span);
        }
        let final_enum_args: Vec<Ty> = enum_args.iter().map(|ty| self.resolve_ty(ty)).collect();
        let final_payload_types: Vec<Ty> =
            payload_tys.iter().map(|ty| self.resolve_ty(ty)).collect();
        let ret = Ty::Enum {
            name: enum_name.to_string(),
            args: final_enum_args.clone(),
        };
        self.record_call_target(
            span,
            crate::typed::TypedCallTarget::Variant {
                enum_symbol_id: enum_symbol_id.to_string(),
                enum_name: enum_name.to_string(),
                variant_symbol_id: variant_symbol_id.to_string(),
                variant_name: variant_name.to_string(),
                enum_type_args: final_enum_args,
                payload_types: final_payload_types,
                ret,
            },
        );
        Ty::Enum {
            name: enum_name.to_string(),
            args: enum_args,
        }
    }

    pub(crate) fn check_record_lit(
        &mut self,
        fields: &[FieldInit],
        expected: Option<&Ty>,
        span: &Span,
    ) -> Ty {
        let exp = expected.map(|e| self.resolve_ty(e));
        match exp {
            None => {
                self.emit_one(
                    diag::C_UNRESOLVED_INFERENCE,
                    span,
                    vec!["an expected record type from an annotation, parameter, return type or field"
                        .to_string()],
                    "record literal without expected record type".to_string(),
                    "record literals are checked bidirectionally; V1 has no structural record inference",
                    Vec::new(),
                );
                for f in fields {
                    self.check_expr(&f.value, None, diag::C_MISMATCH);
                }
                Ty::Error
            }
            Some(Ty::Var(_)) => {
                // Limited to an inference-variable expectation (e.g. a nested
                // record literal in a generic record parameter); an
                // annotation-free literal (None) still errors.
                let mut seen: Vec<(String, Span)> = Vec::new();
                let mut out_fields: Vec<(String, Ty)> = Vec::new();
                for init in fields {
                    if let Some((_, first_span)) =
                        seen.iter().find(|(name, _)| name == &init.name.name)
                    {
                        let related = vec![first_span.clone()];
                        self.emit_one(
                            diag::C_DUPLICATE_DECL,
                            &init.name.span,
                            vec!["unique field names inside one record literal".to_string()],
                            init.name.name.clone(),
                            "record literal field names are unique",
                            related,
                        );
                        continue;
                    }
                    seen.push((init.name.name.clone(), init.name.span.clone()));
                    let ft = self.check_expr(&init.value, None, diag::C_MISMATCH);
                    let resolved = self.resolve_ty(&ft);
                    out_fields.push((init.name.name.clone(), resolved));
                }
                Ty::Record(out_fields)
            }
            Some(Ty::Error) => {
                for f in fields {
                    self.check_expr(&f.value, None, diag::C_MISMATCH);
                }
                Ty::Error
            }
            Some(Ty::Record(exp_fields)) => {
                let mut seen: Vec<(String, Span)> = Vec::new();
                for init in fields {
                    if let Some((_, first_span)) =
                        seen.iter().find(|(name, _)| name == &init.name.name)
                    {
                        let related = vec![first_span.clone()];
                        self.emit_one(
                            diag::C_DUPLICATE_DECL,
                            &init.name.span,
                            vec!["unique field names inside one record literal".to_string()],
                            init.name.name.clone(),
                            "record literal field names are unique",
                            related,
                        );
                        continue;
                    }
                    seen.push((init.name.name.clone(), init.name.span.clone()));
                    match exp_fields.iter().find(|(name, _)| name == &init.name.name) {
                        None => {
                            let names: Vec<String> =
                                exp_fields.iter().map(|(name, _)| name.clone()).collect();
                            self.emit_one(
                                diag::C_UNKNOWN_FIELD,
                                &init.name.span,
                                vec![names.join(", ")],
                                init.name.name.clone(),
                                "record literal may only initialise fields of the expected record type",
                                Vec::new(),
                            );
                            self.check_expr(&init.value, None, diag::C_MISMATCH);
                        }
                        Some((_, fty)) => {
                            let fty = fty.clone();
                            self.check_expr(&init.value, Some(&fty), diag::C_MISMATCH);
                        }
                    }
                }
                for (fname, fty) in &exp_fields {
                    if !fields.iter().any(|f| f.name.name == *fname) {
                        self.emit_one(
                            diag::C_MISSING_FIELD,
                            span,
                            vec![format!("field {}: {}", fname, type_text(fty))],
                            format!("record literal missing field {}", fname),
                            "record literal must initialise every field of the expected record type",
                            Vec::new(),
                        );
                    }
                }
                Ty::Record(exp_fields.clone())
            }
            Some(other) => {
                self.emit_one(
                    diag::C_MISMATCH,
                    span,
                    vec![type_text(&other)],
                    "record literal".to_string(),
                    "record literal requires an expected record type",
                    Vec::new(),
                );
                for f in fields {
                    self.check_expr(&f.value, None, diag::C_MISMATCH);
                }
                Ty::Error
            }
        }
    }

    pub(crate) fn check_array_lit(
        &mut self,
        elems: &[Expr],
        expected: Option<&Ty>,
        span: &Span,
    ) -> Ty {
        let exp = expected.map(|e| self.resolve_ty(e));
        match exp {
            Some(Ty::Array(elem, n)) => {
                // Size 0 is the sentinel for a symbolic/dependent size; the
                // length relation is enforced by `refinement.rs`.
                let literal_size = n != 0;
                if literal_size && elems.len() as u64 != n {
                    self.emit_one(
                        diag::C_MISMATCH,
                        span,
                        vec![format!("array literal of {} elements", n)],
                        format!("array literal of {} elements", elems.len()),
                        "array literal length must equal the declared array size",
                        Vec::new(),
                    );
                }
                for e in elems {
                    let et = (*elem).clone();
                    self.check_expr(e, Some(&et), diag::C_MISMATCH);
                }
                Ty::Array(elem, n)
            }
            Some(Ty::Error) => {
                for e in elems {
                    self.check_expr(e, None, diag::C_MISMATCH);
                }
                Ty::Error
            }
            _ => {
                if elems.is_empty() {
                    self.emit_one(
                        diag::C_UNRESOLVED_INFERENCE,
                        span,
                        vec!["a non-empty array literal or an expected array type".to_string()],
                        "empty array literal".to_string(),
                        "an empty array literal needs an expected array type to determine the element type and size",
                        Vec::new(),
                    );
                    return Ty::Error;
                }
                let t0 = self.check_expr(&elems[0], None, diag::C_MISMATCH);
                let mut elem_ty = self.resolve_ty(&t0);
                for e in &elems[1..] {
                    let et = self.check_expr(e, None, diag::C_MISMATCH);
                    let er = self.resolve_ty(&et);
                    if matches!(elem_ty, Ty::Error) || matches!(er, Ty::Error) {
                        continue;
                    }
                    let exp_text = type_text(&elem_ty);
                    let act_text = type_text(&er);
                    if self.unify_ty(&elem_ty, &er).is_err() {
                        self.emit_one(
                            diag::C_MISMATCH,
                            &e.span,
                            vec![exp_text],
                            act_text,
                            "array elements must all have the same type",
                            Vec::new(),
                        );
                    }
                    elem_ty = self.resolve_ty(&elem_ty);
                }
                Ty::Array(Box::new(elem_ty), elems.len() as u64)
            }
        }
    }

    pub(crate) fn resolve_arg_for_param(&mut self, arg: &Expr, param: &Ty) {
        if !contains_var(param) {
            self.check_expr(arg, Some(param), diag::C_MISMATCH);
        } else if matches!(param, Ty::Var(_)) {
            let at = self.check_expr(arg, None, diag::C_MISMATCH);
            let ar = self.resolve_ty(&at);
            if matches!(ar, Ty::Error) {
                return;
            }
            // unify resolves its inputs at entry, so a generic variable that was
            // already bound surfaces as a plain mismatch; it is still a
            // conflicting inference rather than an argument type mismatch.
            let had_bound_var = self.resolve_ty(param) != *param;
            let exp = type_text(param);
            let act = type_text(&ar);
            match self.unify_ty(param, &ar) {
                Ok(()) => {}
                Err(UnifyError::ConflictVar(_)) => self.emit_one(
                    diag::C_CONFLICTING_INFERENCE,
                    &arg.span,
                    vec![exp],
                    act,
                    "local type inference bound a generic type variable to two incompatible types",
                    Vec::new(),
                ),
                Err(UnifyError::Mismatch) if had_bound_var => self.emit_one(
                    diag::C_CONFLICTING_INFERENCE,
                    &arg.span,
                    vec![exp],
                    act,
                    "local type inference bound a generic type variable to two incompatible types",
                    Vec::new(),
                ),
                Err(UnifyError::Mismatch) => self.emit_one(
                    diag::C_MISMATCH,
                    &arg.span,
                    vec![exp],
                    act,
                    "argument type must unify with the declared parameter type",
                    Vec::new(),
                ),
            }
        } else {
            let resolved = self.resolve_ty(param);
            let on_mismatch = if resolved != *param {
                diag::C_CONFLICTING_INFERENCE
            } else {
                diag::C_MISMATCH
            };
            self.check_expr(arg, Some(param), on_mismatch);
        }
    }
}

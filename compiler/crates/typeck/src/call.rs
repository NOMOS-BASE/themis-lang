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
            match self.lookup_value(&id.name, &id.span) {
                Lookup::Found(ValueDef::Variant {
                    enum_name,
                    enum_symbol_id,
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
                    return self.check_variant_call(
                        &enum_name,
                        &enum_symbol_id,
                        &enum_generic_params,
                        &payload,
                        args,
                        span,
                    );
                }
                Lookup::Found(ValueDef::Fn(info)) => {
                    return self.check_named_call(&info, args, span)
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
        for (arg, pt) in args.iter().zip(params.iter()) {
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
        self.resolve_ty(ret)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn check_variant_call(
        &mut self,
        enum_name: &str,
        enum_symbol_id: &str,
        enum_generic_params: &[GenericParamInfo],
        payload: &[Ty],
        args: &[Expr],
        span: &Span,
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
                if elems.len() as u64 != n {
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

    fn resolve_arg_for_param(&mut self, arg: &Expr, param: &Ty) {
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

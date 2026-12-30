// SPDX-License-Identifier: Apache-2.0

use themis_parser::{
    CapabilityDecl, ConstDecl, ExportDecl, Exportable, FnDecl, GenericParam, Ident, Item, Module,
    Span,
};

use crate::check::{Checker, Genv};
use crate::diag::*;
use crate::infer::types_equal;
use crate::resolve::*;
use crate::ty::{subst, type_text, Ty};

impl Checker {
    pub(crate) fn collect_names(&mut self, module: &Module) {
        for (item_idx, item) in module.items.iter().enumerate() {
            match item {
                Item::Record(r) => {
                    if self.register_type(&r.name, item_idx) {
                        self.types.insert(
                            r.name.name.clone(),
                            TypeDef::Record(RecordDef {
                                name: r.name.name.clone(),
                                generic_params: vec![],
                                fields_ast: r.fields.clone(),
                                fields: vec![],
                                span: r.span.clone(),
                            }),
                        );
                    }
                }
                Item::Enum(e) => {
                    if self.register_type(&e.name, item_idx) {
                        self.types.insert(
                            e.name.name.clone(),
                            TypeDef::Enum(EnumDef {
                                name: e.name.name.clone(),
                                generic_params: vec![],
                                variants: vec![],
                                variants_ast: e.variants.clone(),
                                span: e.span.clone(),
                            }),
                        );
                    }
                    for v in e.variants.iter() {
                        if self.register_value(&v.name, item_idx) {
                            self.values.insert(
                                v.name.name.clone(),
                                ValueDef::Variant {
                                    enum_name: e.name.name.clone(),
                                    enum_generic_params: vec![],
                                    payload: vec![],
                                    payload_ast: v.payload.clone(),
                                    span: v.name.span.clone(),
                                },
                            );
                        }
                    }
                }
                Item::Trait(t) => {
                    if self.register_type(&t.name, item_idx) {
                        self.types.insert(
                            t.name.name.clone(),
                            TypeDef::Trait(TraitDef {
                                name: t.name.name.clone(),
                                generic_params: vec![],
                                sigs: vec![],
                                sigs_ast: t.sigs.clone(),
                                span: t.span.clone(),
                            }),
                        );
                    }
                }
                Item::Fn(f) => self.register_fn_placeholder(f, item_idx),
                Item::Const(c) => {
                    if self.register_value(&c.name, item_idx) {
                        self.values.insert(
                            c.name.name.clone(),
                            ValueDef::Const {
                                ty: Ty::Error,
                                span: c.name.span.clone(),
                            },
                        );
                    }
                }
                Item::Capability(c) => self.register_capability(c, item_idx),
                Item::Export(exp) => match &exp.declaration {
                    Exportable::Fn(f) => self.register_fn_placeholder(f, item_idx),
                    Exportable::Const(c) => {
                        if self.register_value(&c.name, item_idx) {
                            self.values.insert(
                                c.name.name.clone(),
                                ValueDef::Const {
                                    ty: Ty::Error,
                                    span: c.name.span.clone(),
                                },
                            );
                        }
                    }
                    Exportable::Capability(c) => self.register_capability(c, item_idx),
                },
                Item::Impl(_) | Item::Grant(_) => {}
            }
        }
    }

    fn register_fn_placeholder(&mut self, f: &FnDecl, item_idx: usize) {
        if self.register_value(&f.name, item_idx) {
            self.values.insert(
                f.name.name.clone(),
                ValueDef::Fn(FnInfo {
                    generic_params: vec![],
                    params: vec![],
                    ret: Ty::Error,
                    effects: vec![],
                    span: f.name.span.clone(),
                }),
            );
        }
    }

    fn register_capability(&mut self, c: &CapabilityDecl, item_idx: usize) {
        if self.register_value(&c.name, item_idx) {
            self.values.insert(
                c.name.name.clone(),
                ValueDef::Capability {
                    span: c.name.span.clone(),
                },
            );
        }
    }

    pub(crate) fn resolve_signatures(&mut self, module: &Module) {
        for (item_idx, item) in module.items.iter().enumerate() {
            match item {
                Item::Record(r) => {
                    if self.type_owner.get(&r.name.name) != Some(&item_idx) {
                        continue;
                    }
                    let genv = self.build_genv(&r.generic_params);
                    let infos = generic_param_infos(&r.generic_params);
                    let mut fields: Vec<(String, Ty)> = Vec::new();
                    let mut first_spans: Vec<(String, Span)> = Vec::new();
                    for field in r.fields.iter() {
                        if let Some((_, first)) =
                            first_spans.iter().find(|(n, _)| n == &field.name.name)
                        {
                            let related = vec![first.clone()];
                            self.emit_one(
                                C_DUPLICATE_DECL,
                                &field.name.span,
                                vec![format!("unique field `{}`", field.name.name)],
                                format!("duplicate field `{}`", field.name.name),
                                "each field name may only appear once",
                                related,
                            );
                            continue;
                        }
                        first_spans.push((field.name.name.clone(), field.name.span.clone()));
                        let ty = self.resolve_type(&field.ty, &genv);
                        fields.push((field.name.name.clone(), ty));
                    }
                    self.types.insert(
                        r.name.name.clone(),
                        TypeDef::Record(RecordDef {
                            name: r.name.name.clone(),
                            generic_params: infos,
                            fields_ast: r.fields.clone(),
                            fields,
                            span: r.span.clone(),
                        }),
                    );
                }
                Item::Enum(e) => {
                    if self.type_owner.get(&e.name.name) != Some(&item_idx) {
                        continue;
                    }
                    let genv = self.build_genv(&e.generic_params);
                    let infos = generic_param_infos(&e.generic_params);
                    let mut variants: Vec<(String, Vec<Ty>, Span)> = Vec::new();
                    for v in e.variants.iter() {
                        let payload: Vec<Ty> = v
                            .payload
                            .iter()
                            .map(|t| self.resolve_type(t, &genv))
                            .collect();
                        if self.value_owner.get(&v.name.name) == Some(&item_idx) {
                            if let Some(ValueDef::Variant {
                                enum_name,
                                enum_generic_params,
                                payload: stored_payload,
                                ..
                            }) = self.values.get_mut(&v.name.name)
                            {
                                if enum_name == &e.name.name {
                                    *enum_generic_params = infos.clone();
                                    *stored_payload = payload.clone();
                                }
                            }
                        }
                        variants.push((v.name.name.clone(), payload, v.span.clone()));
                    }
                    self.types.insert(
                        e.name.name.clone(),
                        TypeDef::Enum(EnumDef {
                            name: e.name.name.clone(),
                            generic_params: infos,
                            variants,
                            variants_ast: e.variants.clone(),
                            span: e.span.clone(),
                        }),
                    );
                }
                Item::Trait(t) => {
                    if self.type_owner.get(&t.name.name) != Some(&item_idx) {
                        continue;
                    }
                    let genv = self.build_genv(&t.generic_params);
                    let infos = generic_param_infos(&t.generic_params);
                    let mut sigs: Vec<TraitSigInfo> = Vec::new();
                    let mut first_spans: Vec<(String, Span)> = Vec::new();
                    for sig in t.sigs.iter() {
                        if let Some((_, first)) =
                            first_spans.iter().find(|(n, _)| n == &sig.name.name)
                        {
                            let related = vec![first.clone()];
                            self.emit_one(
                                C_DUPLICATE_DECL,
                                &sig.name.span,
                                vec![format!("unique method `{}`", sig.name.name)],
                                format!("duplicate method `{}`", sig.name.name),
                                "each trait method name may only be declared once",
                                related,
                            );
                            continue;
                        }
                        first_spans.push((sig.name.name.clone(), sig.name.span.clone()));
                        let params: Vec<Ty> = sig
                            .params
                            .iter()
                            .map(|p| self.resolve_type(&p.ty, &genv))
                            .collect();
                        let ret = self.resolve_type(&sig.ret, &genv);
                        let effects = crate::resolve::effects_to_vec(&sig.effects);
                        sigs.push(TraitSigInfo {
                            name: sig.name.name.clone(),
                            params,
                            ret,
                            effects,
                            span: sig.span.clone(),
                        });
                    }
                    self.types.insert(
                        t.name.name.clone(),
                        TypeDef::Trait(TraitDef {
                            name: t.name.name.clone(),
                            generic_params: infos,
                            sigs,
                            sigs_ast: t.sigs.clone(),
                            span: t.span.clone(),
                        }),
                    );
                }
                Item::Fn(f) => {
                    if self.value_owner.get(&f.name.name) != Some(&item_idx) {
                        continue;
                    }
                    self.resolve_fn_signature(f);
                }
                Item::Const(c) => {
                    if self.value_owner.get(&c.name.name) != Some(&item_idx) {
                        continue;
                    }
                    self.resolve_const_signature(c);
                }
                Item::Export(exp) => {
                    self.resolve_export_version(exp);
                    match &exp.declaration {
                        Exportable::Fn(f) => {
                            if self.value_owner.get(&f.name.name) == Some(&item_idx) {
                                self.resolve_fn_signature(f);
                            }
                        }
                        Exportable::Const(c) => {
                            if self.value_owner.get(&c.name.name) == Some(&item_idx) {
                                self.resolve_const_signature(c);
                            }
                        }
                        Exportable::Capability(_) => {}
                    }
                }
                Item::Grant(g) => {
                    let ok = matches!(
                        self.values.get(&g.capability.name),
                        Some(ValueDef::Capability { .. })
                    );
                    if !ok {
                        self.emit_one(
                            C_UNKNOWN_NAME,
                            &g.capability.span,
                            vec!["declared capability name".to_string()],
                            g.capability.name.clone(),
                            "grant target must be a capability declared in this module",
                            vec![],
                        );
                    }
                }
                Item::Impl(_) | Item::Capability(_) => {}
            }
        }
    }

    fn resolve_fn_signature(&mut self, f: &FnDecl) {
        let genv = self.build_genv(&f.generic_params);
        let infos = generic_param_infos(&f.generic_params);
        let params: Vec<Ty> = f
            .params
            .iter()
            .map(|p| self.resolve_type(&p.ty, &genv))
            .collect();
        let ret = self.resolve_type(&f.ret, &genv);
        let effects = crate::resolve::effects_to_vec(&f.effects);
        self.values.insert(
            f.name.name.clone(),
            ValueDef::Fn(FnInfo {
                generic_params: infos,
                params,
                ret,
                effects,
                span: f.name.span.clone(),
            }),
        );
    }

    fn resolve_const_signature(&mut self, c: &ConstDecl) {
        let ty = self.resolve_type(&c.ty, &Genv::default());
        self.values.insert(
            c.name.name.clone(),
            ValueDef::Const {
                ty,
                span: c.name.span.clone(),
            },
        );
    }

    fn resolve_export_version(&mut self, exp: &ExportDecl) {
        let raw = exp.version.name.clone();
        let stripped: String = raw.chars().filter(|c| *c != '_').collect();
        let parsed = if !stripped.is_empty() && stripped.chars().all(|c| c.is_ascii_digit()) {
            stripped.parse::<u64>().ok().filter(|n| *n >= 1)
        } else {
            None
        };
        if parsed.is_none() {
            self.emit_one(
                C_EXPORT_INVALID,
                &exp.version.span,
                vec!["export version integer >= 1".to_string()],
                raw,
                "export version must be a positive integer",
                vec![],
            );
        }
    }

    pub(crate) fn check_impls(&mut self, module: &Module) {
        for item in module.items.iter() {
            let Item::Impl(decl) = item else {
                continue;
            };
            let impl_genv = self.build_genv(&decl.generic_params);
            let for_type = self.resolve_type(&decl.for_type, &impl_genv);
            let trait_def: Option<TraitDef> = match self.types.get(&decl.trait_name.name) {
                Some(TypeDef::Trait(t)) => Some(t.clone()),
                _ => {
                    self.emit_one(
                        C_UNKNOWN_TYPE,
                        &decl.trait_name.span,
                        vec!["declared trait name".to_string()],
                        decl.trait_name.name.clone(),
                        "impl must name a trait declared in this module",
                        vec![],
                    );
                    None
                }
            };

            let mut seen: Vec<(String, Span)> = Vec::new();
            for method in decl.items.iter() {
                if let Some((_, first)) = seen.iter().find(|(n, _)| n == &method.name.name) {
                    let related = vec![first.clone()];
                    self.emit_one(
                        C_DUPLICATE_DECL,
                        &method.name.span,
                        vec![format!("unique method `{}`", method.name.name)],
                        format!("duplicate method `{}`", method.name.name),
                        "each impl method name may only be declared once",
                        related,
                    );
                } else {
                    seen.push((method.name.name.clone(), method.name.span.clone()));
                }
            }

            let save = self.current_genv.clone();
            let mut resolved: Vec<(&FnDecl, Vec<Ty>, Ty, Vec<String>, Genv)> = Vec::new();
            for method in decl.items.iter() {
                let mgenv = self.build_genv(&method.generic_params);
                let method_genv = impl_genv.extend(mgenv.names, mgenv.map);
                self.current_genv = method_genv.clone();
                let params: Vec<Ty> = method
                    .params
                    .iter()
                    .map(|p| self.resolve_type(&p.ty, &method_genv))
                    .collect();
                let ret = self.resolve_type(&method.ret, &method_genv);
                let effects = crate::resolve::effects_to_vec(&method.effects);
                resolved.push((method, params, ret, effects, method_genv));
            }

            if let Some(trait_def) = &trait_def {
                let subst_map: Vec<(String, Ty)> = if !trait_def.generic_params.is_empty() {
                    vec![(trait_def.generic_params[0].name.clone(), for_type.clone())]
                } else {
                    vec![]
                };
                for sig in trait_def.sigs.iter() {
                    let exp_params: Vec<Ty> =
                        sig.params.iter().map(|t| subst(t, &subst_map)).collect();
                    let exp_ret = subst(&sig.ret, &subst_map);
                    let found = resolved
                        .iter()
                        .find(|(method, _, _, _, _)| method.name.name == sig.name);
                    match found {
                        None => {
                            self.emit_one(
                                C_IMPL_SIGNATURE_MISMATCH,
                                &decl.span,
                                vec![format!(
                                    "impl method {} for trait {}",
                                    sig.name, trait_def.name
                                )],
                                "missing method".to_string(),
                                "impl must implement every trait method with the exact trait signature",
                                vec![sig.span.clone()],
                            );
                        }
                        Some((method, params, ret, effects, _)) => {
                            let params_ok = params.len() == exp_params.len()
                                && params
                                    .iter()
                                    .zip(exp_params.iter())
                                    .all(|(a, b)| types_equal(a, b));
                            let ret_ok = types_equal(ret, &exp_ret);
                            let effects_ok = Self::effects_equal(effects, &sig.effects);
                            if !(params_ok && ret_ok && effects_ok) {
                                let exp_param_text: Vec<String> =
                                    exp_params.iter().map(type_text).collect();
                                let param_text: Vec<String> =
                                    params.iter().map(type_text).collect();
                                let sig_effects = if sig.effects.is_empty() {
                                    "none".to_string()
                                } else {
                                    sig.effects.join(",")
                                };
                                let method_effects = if effects.is_empty() {
                                    "none".to_string()
                                } else {
                                    effects.join(",")
                                };
                                self.emit_one(
                                    C_IMPL_SIGNATURE_MISMATCH,
                                    &method.name.span,
                                    vec![format!(
                                        "fn {} with trait signature ({}) -> {} effects {}",
                                        sig.name,
                                        exp_param_text.join(","),
                                        type_text(&exp_ret),
                                        sig_effects
                                    )],
                                    format!(
                                        "fn {} with signature ({}) -> {} effects {}",
                                        method.name.name,
                                        param_text.join(","),
                                        type_text(ret),
                                        method_effects
                                    ),
                                    "impl method signature must match the trait signature after substituting the trait generic parameter with the impl for type",
                                    vec![sig.span.clone()],
                                );
                            }
                        }
                    }
                }
                for (method, _, _, _, _) in resolved.iter() {
                    let declared = trait_def
                        .sigs
                        .iter()
                        .any(|sig| sig.name == method.name.name);
                    if !declared {
                        self.emit_one(
                            C_IMPL_SIGNATURE_MISMATCH,
                            &method.name.span,
                            vec!["no methods beyond the trait declaration".to_string()],
                            method.name.name.clone(),
                            "impl may only declare methods declared by the trait",
                            vec![],
                        );
                    }
                }
            }

            for (method, params, ret, _effects, method_genv) in resolved.iter() {
                self.current_genv = method_genv.clone();
                self.check_fn_body(method, params.clone(), ret.clone());
            }
            self.current_genv = save;
        }
    }

    fn register_type(&mut self, name: &Ident, item_idx: usize) -> bool {
        if let Some(first) = self.type_spans.get(&name.name).cloned() {
            self.emit(
                C_DUPLICATE_DECL,
                &name.span,
                vec!["unique type name per module".to_string()],
                name.name.clone(),
                vec!["type namespace name is declared once per module".to_string()],
                vec![first],
            );
            return false;
        }
        self.type_spans.insert(name.name.clone(), name.span.clone());
        self.type_owner.insert(name.name.clone(), item_idx);
        true
    }

    fn register_value(&mut self, name: &Ident, item_idx: usize) -> bool {
        if let Some(first) = self.value_spans.get(&name.name).cloned() {
            self.emit(
                C_DUPLICATE_DECL,
                &name.span,
                vec!["unique value name per module".to_string()],
                name.name.clone(),
                vec!["value namespace name is declared once per module".to_string()],
                vec![first],
            );
            return false;
        }
        self.value_spans
            .insert(name.name.clone(), name.span.clone());
        self.value_owner.insert(name.name.clone(), item_idx);
        true
    }
}

fn generic_param_infos(params: &[GenericParam]) -> Vec<GenericParamInfo> {
    params
        .iter()
        .map(|p| GenericParamInfo {
            name: p.name.name.clone(),
            bound: p.bound.as_ref().map(|b| b.name.clone()),
            span: p.name.span.clone(),
        })
        .collect()
}

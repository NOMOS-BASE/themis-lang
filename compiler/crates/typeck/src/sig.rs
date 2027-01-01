// SPDX-License-Identifier: Apache-2.0

use themis_parser::{
    CapabilityDecl, ConstDecl, ExportDecl, Exportable, FnDecl, GenericParam, Ident, Item, Module,
    Span,
};

use crate::check::{Checker, Genv};
use crate::coherence::{contains_error, ImplEntry};
use crate::diag::*;
use crate::infer::types_equal;
use crate::mono::MonoKind;
use crate::resolve::*;
use crate::ty::{subst, type_text, Ty};

impl Checker {
    pub(crate) fn collect_names(&mut self, module: &Module) {
        for (item_idx, item) in module.items.iter().enumerate() {
            match item {
                Item::Record(r) => {
                    let symbol_id = self.item_symbol("record", &r.name.span);
                    if self.register_type(&r.name, item_idx) {
                        self.local_mut().types.insert(
                            r.name.name.clone(),
                            TypeDef::Record(RecordDef {
                                name: r.name.name.clone(),
                                symbol_id,
                                generic_params: generic_param_infos(&r.generic_params),
                                fields_ast: r.fields.clone(),
                                fields: vec![],
                                span: r.span.clone(),
                            }),
                        );
                    }
                }
                Item::Enum(e) => {
                    let enum_symbol_id = self.item_symbol("enum", &e.name.span);
                    if self.register_type(&e.name, item_idx) {
                        self.local_mut().types.insert(
                            e.name.name.clone(),
                            TypeDef::Enum(EnumDef {
                                name: e.name.name.clone(),
                                symbol_id: enum_symbol_id.clone(),
                                generic_params: generic_param_infos(&e.generic_params),
                                variants: vec![],
                                variants_ast: e.variants.clone(),
                                span: e.span.clone(),
                            }),
                        );
                    }
                    for v in e.variants.iter() {
                        let variant_symbol_id = self.item_symbol("variant", &v.name.span);
                        let reserved = self.reject_reserved_predeclared_value(&v.name);
                        if !reserved && self.register_value(&v.name, item_idx) {
                            self.local_mut().values.insert(
                                v.name.name.clone(),
                                ValueDef::Variant {
                                    enum_name: e.name.name.clone(),
                                    enum_symbol_id: enum_symbol_id.clone(),
                                    symbol_id: variant_symbol_id,
                                    enum_generic_params: generic_param_infos(&e.generic_params),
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
                        self.local_mut().types.insert(
                            t.name.name.clone(),
                            TypeDef::Trait(TraitDef {
                                name: t.name.name.clone(),
                                generic_params: generic_param_infos(&t.generic_params),
                                sigs: vec![],
                                sigs_ast: t.sigs.clone(),
                                span: t.span.clone(),
                            }),
                        );
                    }
                }
                Item::Fn(f) => self.register_fn_placeholder(f, item_idx),
                Item::Const(c) => {
                    let symbol_id = self.item_symbol("const", &c.name.span);
                    if !self.reject_reserved_predeclared_value(&c.name)
                        && self.register_value(&c.name, item_idx)
                    {
                        self.local_mut().values.insert(
                            c.name.name.clone(),
                            ValueDef::Const {
                                ty: Ty::Error,
                                span: c.name.span.clone(),
                                symbol_id,
                            },
                        );
                    }
                }
                Item::Capability(c) => self.register_capability(c, item_idx),
                Item::Export(exp) => match &exp.declaration {
                    Exportable::Fn(f) => {
                        self.local_mut().export_fns.insert(f.name.name.clone());
                        self.register_fn_placeholder(f, item_idx);
                    }
                    Exportable::Const(c) => {
                        let symbol_id = self.item_symbol("const", &c.name.span);
                        if !self.reject_reserved_predeclared_value(&c.name)
                            && self.register_value(&c.name, item_idx)
                        {
                            self.local_mut().values.insert(
                                c.name.name.clone(),
                                ValueDef::Const {
                                    ty: Ty::Error,
                                    span: c.name.span.clone(),
                                    symbol_id,
                                },
                            );
                        }
                    }
                    Exportable::Capability(c) => self.register_capability(c, item_idx),
                    // Exported record/enum items are normalized to plain
                    // declarations before checking (see check_build_internal);
                    // they never reach name collection in this form.
                    Exportable::Record(_) | Exportable::Enum(_) => {}
                },
                Item::Impl(_) | Item::Grant(_) | Item::LowLevel { .. } | Item::Effect(_) => {}
            }
        }
    }

    fn register_fn_placeholder(&mut self, f: &FnDecl, item_idx: usize) {
        let symbol_id = self.item_symbol("fn", &f.name.span);
        if self.register_value(&f.name, item_idx) {
            self.local_mut().values.insert(
                f.name.name.clone(),
                ValueDef::Fn(FnInfo {
                    symbol_id,
                    name: f.name.name.clone(),
                    generic_params: vec![],
                    params: vec![],
                    param_modifiers: vec![],
                    ret: Ty::Error,
                    effects: vec![],
                    span: f.name.span.clone(),
                }),
            );
        }
    }

    fn register_capability(&mut self, c: &CapabilityDecl, item_idx: usize) {
        if !self.reject_reserved_predeclared_value(&c.name)
            && self.register_value(&c.name, item_idx)
        {
            self.local_mut().values.insert(
                c.name.name.clone(),
                ValueDef::Capability {
                    span: c.name.span.clone(),
                },
            );
        }
    }

    pub(crate) fn resolve_definition_signatures(&mut self, module: &Module) {
        for (item_idx, item) in module.items.iter().enumerate() {
            match item {
                Item::Record(r) => {
                    if self.local().type_owner.get(&r.name.name) != Some(&item_idx) {
                        continue;
                    }
                    let genv = self.build_genv(&r.generic_params);
                    let infos = generic_param_infos(&r.generic_params);
                    let symbol_id = self.item_symbol("record", &r.name.span);
                    let generic_names: Vec<String> = r
                        .generic_params
                        .iter()
                        .map(|p| p.name.name.clone())
                        .collect();
                    let decl_key = Self::declaration_cycle_key(&generic_names);
                    let previous_mono = self.mono.current.clone();
                    self.mono
                        .register(&symbol_id, MonoKind::Record, generic_names, &r.span, false);
                    self.mono.current = Some(symbol_id.clone());
                    self.start_type_measurement();
                    let _ = self.charge_type_node(&r.span);
                    self.expansion_stack
                        .push((r.name.name.clone(), r.span.clone(), decl_key));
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
                        let ty = self.resolve_type_inner(&field.ty, &genv);
                        fields.push((field.name.name.clone(), ty));
                    }
                    self.expansion_stack.pop();
                    self.mono.current = previous_mono;
                    self.local_mut().types.insert(
                        r.name.name.clone(),
                        TypeDef::Record(RecordDef {
                            name: r.name.name.clone(),
                            symbol_id,
                            generic_params: infos,
                            fields_ast: r.fields.clone(),
                            fields,
                            span: r.span.clone(),
                        }),
                    );
                }
                Item::Enum(e) => {
                    if self.local().type_owner.get(&e.name.name) != Some(&item_idx) {
                        continue;
                    }
                    let genv = self.build_genv(&e.generic_params);
                    let infos = generic_param_infos(&e.generic_params);
                    let enum_symbol_id = self.item_symbol("enum", &e.name.span);
                    let generic_names: Vec<String> = e
                        .generic_params
                        .iter()
                        .map(|p| p.name.name.clone())
                        .collect();
                    let decl_key = Self::declaration_cycle_key(&generic_names);
                    let previous_mono = self.mono.current.clone();
                    self.mono.register(
                        &enum_symbol_id,
                        MonoKind::Enum,
                        generic_names,
                        &e.span,
                        false,
                    );
                    self.mono.current = Some(enum_symbol_id.clone());
                    self.start_type_measurement();
                    let _ = self.charge_type_node(&e.span);
                    self.expansion_stack
                        .push((e.name.name.clone(), e.span.clone(), decl_key));
                    let mut variants: Vec<(String, Vec<Ty>, Span)> = Vec::new();
                    for v in e.variants.iter() {
                        let payload: Vec<Ty> = v
                            .payload
                            .iter()
                            .map(|t| self.resolve_type_inner(t, &genv))
                            .collect();
                        if self.local().value_owner.get(&v.name.name) == Some(&item_idx) {
                            if let Some(ValueDef::Variant {
                                enum_name,
                                enum_symbol_id: stored_enum_symbol,
                                enum_generic_params,
                                payload: stored_payload,
                                ..
                            }) = self.local_mut().values.get_mut(&v.name.name)
                            {
                                if enum_name == &e.name.name {
                                    *stored_enum_symbol = enum_symbol_id.clone();
                                    *enum_generic_params = infos.clone();
                                    *stored_payload = payload.clone();
                                }
                            }
                        }
                        variants.push((v.name.name.clone(), payload, v.span.clone()));
                    }
                    self.expansion_stack.pop();
                    self.mono.current = previous_mono;
                    self.local_mut().types.insert(
                        e.name.name.clone(),
                        TypeDef::Enum(EnumDef {
                            name: e.name.name.clone(),
                            symbol_id: enum_symbol_id,
                            generic_params: infos,
                            variants,
                            variants_ast: e.variants.clone(),
                            span: e.span.clone(),
                        }),
                    );
                }
                Item::Trait(t) => {
                    if self.local().type_owner.get(&t.name.name) != Some(&item_idx) {
                        continue;
                    }
                    let genv = self.build_genv(&t.generic_params);
                    let infos = generic_param_infos(&t.generic_params);
                    if t.generic_params.len() > 1 {
                        self.emit_one(
                            C_ARITY_MISMATCH,
                            &t.span,
                            vec!["[] or [one generic parameter]".to_string()],
                            format!("[{} generic parameters]", t.generic_params.len()),
                            "V1 trait accepts at most one generic parameter (impl has a single for_type)",
                            vec![],
                        );
                    }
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
                    self.local_mut().types.insert(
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
                _ => {}
            }
        }
    }

    /// A source declaration that redeclares a predeclared core function name
    /// with a different signature is rejected with the duplicate-declaration
    /// diagnostic (THEMIS-LANG-LDS-001 section 4.5). Non-function values have
    /// no call signature, so every such declaration differs from the
    /// predeclared function signature.
    fn reject_reserved_predeclared_value(&mut self, name: &Ident) -> bool {
        let Some(sig) = crate::builtins::lookup(&name.name) else {
            return false;
        };
        let expected: Vec<String> = sig.params.iter().map(type_text).collect();
        let expected = format!(
            "{}({}) -> {}",
            sig.name,
            expected.join(", "),
            type_text(&sig.ret)
        );
        self.emit(
            C_DUPLICATE_DECL,
            &name.span,
            vec![expected],
            format!("source declaration named {}", name.name),
            vec![
                "predeclared core function names are reserved; a source declaration may only redeclare one with the identical signature".to_string(),
            ],
            Vec::new(),
        );
        true
    }

    pub(crate) fn resolve_value_signatures(&mut self, module: &Module) {
        for (item_idx, item) in module.items.iter().enumerate() {
            match item {
                Item::Fn(f) => {
                    if self.local().value_owner.get(&f.name.name) != Some(&item_idx) {
                        continue;
                    }
                    self.resolve_fn_signature(f);
                }
                Item::Const(c) => {
                    if self.local().value_owner.get(&c.name.name) != Some(&item_idx) {
                        continue;
                    }
                    self.resolve_const_signature(c);
                }
                Item::Export(exp) => {
                    self.resolve_export_version(exp);
                    match &exp.declaration {
                        Exportable::Fn(f) => {
                            if self.local().value_owner.get(&f.name.name) == Some(&item_idx) {
                                self.resolve_fn_signature(f);
                            }
                        }
                        Exportable::Const(c) => {
                            if self.local().value_owner.get(&c.name.name) == Some(&item_idx) {
                                self.resolve_const_signature(c);
                            }
                        }
                        Exportable::Capability(_) => {}
                        Exportable::Record(_) | Exportable::Enum(_) => {}
                    }
                }
                Item::Grant(g) => match self.lookup_value(&g.capability.name, &g.capability.span) {
                    Lookup::Found(ValueDef::Capability { .. }) => {}
                    Lookup::Ambiguous => {}
                    Lookup::Found(_) | Lookup::Missing => {
                        self.emit_one(
                            C_UNKNOWN_NAME,
                            &g.capability.span,
                            vec!["declared capability name".to_string()],
                            g.capability.name.clone(),
                            "grant target must be a capability declared in this module",
                            vec![],
                        );
                    }
                },
                _ => {}
            }
        }
    }

    fn resolve_fn_signature(&mut self, f: &FnDecl) {
        let symbol_id = self.item_symbol("fn", &f.name.span);
        let generic_names: Vec<String> = f
            .generic_params
            .iter()
            .map(|p| p.name.name.clone())
            .collect();
        let previous_mono = self.mono.current.clone();
        self.mono.register(
            &symbol_id,
            MonoKind::Fn,
            generic_names.clone(),
            &f.span,
            generic_names.is_empty(),
        );
        self.mono.current = Some(symbol_id.clone());
        let genv = self.build_genv(&f.generic_params);
        let infos = generic_param_infos(&f.generic_params);
        let params: Vec<Ty> = f
            .params
            .iter()
            .map(|p| self.resolve_type(&p.ty, &genv))
            .collect();
        let ret = self.resolve_type(&f.ret, &genv);
        let effects = crate::resolve::effects_to_vec(&f.effects);
        if let Some(sig) = crate::builtins::lookup(&f.name.name) {
            let same = f.generic_params.is_empty()
                && params.len() == sig.params.len()
                && params
                    .iter()
                    .zip(sig.params.iter())
                    .all(|(a, b)| types_equal(a, b))
                && types_equal(&ret, &sig.ret);
            if !same {
                let expected: Vec<String> = sig.params.iter().map(type_text).collect();
                let declared: Vec<String> = params.iter().map(type_text).collect();
                self.emit_one(
                    C_DUPLICATE_DECL,
                    &f.name.span,
                    vec![format!(
                        "predeclared signature {}({}) -> {}",
                        sig.name,
                        expected.join(", "),
                        type_text(&sig.ret)
                    )],
                    format!(
                        "fn {}({}) -> {}",
                        f.name.name,
                        declared.join(", "),
                        type_text(&ret)
                    ),
                    "a source declaration that redeclares a predeclared core function name with a different signature is rejected with the duplicate-declaration diagnostic",
                    Vec::new(),
                );
            }
        }
        self.record_fn_header(
            &f.name.span,
            crate::typed::TypedFunctionHeader {
                symbol_id: symbol_id.clone(),
                name: f.name.name.clone(),
                generic_params: crate::typed::generic_params_from_ast(&f.generic_params),
                effects: effects.clone(),
                params: f
                    .params
                    .iter()
                    .zip(params.iter())
                    .map(|(p, ty)| crate::typed::TypedParam {
                        modifier: crate::typed::param_modifier(&p.modifier),
                        name: p.name.name.clone(),
                        ty: ty.clone(),
                    })
                    .collect(),
                ret: ret.clone(),
            },
        );
        self.mono.current = previous_mono;
        self.local_mut().values.insert(
            f.name.name.clone(),
            ValueDef::Fn(FnInfo {
                symbol_id,
                name: f.name.name.clone(),
                generic_params: infos,
                params,
                param_modifiers: f
                    .params
                    .iter()
                    .map(|p| crate::typed::param_modifier(&p.modifier))
                    .collect(),
                ret,
                effects,
                span: f.name.span.clone(),
            }),
        );
    }

    fn resolve_const_signature(&mut self, c: &ConstDecl) {
        let ty = self.resolve_type(&c.ty, &Genv::default());
        let symbol_id = self.item_symbol("const", &c.name.span);
        self.local_mut().values.insert(
            c.name.name.clone(),
            ValueDef::Const {
                ty,
                span: c.name.span.clone(),
                symbol_id,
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
        let module_id = themis_parser::string_literal_value(&module.id.name);
        let generation_id = module.generation.name.clone();
        let mut impl_ordinal: usize = 0;
        for item in module.items.iter() {
            let Item::Impl(decl) = item else {
                continue;
            };
            let ordinal = impl_ordinal;
            impl_ordinal += 1;
            let impl_genv = self.build_genv(&decl.generic_params);
            let for_type = self.resolve_type(&decl.for_type, &impl_genv);
            self.record_impl_for_type(&decl.span, for_type.clone());
            let trait_def: Option<TraitDef> =
                match self.lookup_type(&decl.trait_name.name, &decl.trait_name.span) {
                    Lookup::Found(TypeDef::Trait(t)) => Some(t),
                    Lookup::Found(_) | Lookup::Missing => {
                        self.emit_one(
                            C_UNKNOWN_TYPE,
                            &decl.trait_name.span,
                            vec!["declared trait name".to_string()],
                            decl.trait_name.name.clone(),
                            "impl must name a trait declared in the build",
                            vec![],
                        );
                        None
                    }
                    Lookup::Ambiguous => None,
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
                let method_symbol = self.item_symbol("fn", &method.name.span);
                let header_symbol = method_symbol.clone();
                let mut method_generics: Vec<String> = decl
                    .generic_params
                    .iter()
                    .map(|p| p.name.name.clone())
                    .collect();
                method_generics.extend(method.generic_params.iter().map(|p| p.name.name.clone()));
                let previous_mono = self.mono.current.clone();
                self.mono.register(
                    &method_symbol,
                    MonoKind::Fn,
                    method_generics.clone(),
                    &method.span,
                    method_generics.is_empty(),
                );
                self.mono.current = Some(method_symbol);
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
                let mut method_generic_params =
                    crate::typed::generic_params_from_ast(&decl.generic_params);
                method_generic_params.extend(crate::typed::generic_params_from_ast(
                    &method.generic_params,
                ));
                self.record_fn_header(
                    &method.name.span,
                    crate::typed::TypedFunctionHeader {
                        symbol_id: header_symbol,
                        name: method.name.name.clone(),
                        generic_params: method_generic_params,
                        effects: effects.clone(),
                        params: method
                            .params
                            .iter()
                            .zip(params.iter())
                            .map(|(p, ty)| crate::typed::TypedParam {
                                modifier: crate::typed::param_modifier(&p.modifier),
                                name: p.name.name.clone(),
                                ty: ty.clone(),
                            })
                            .collect(),
                        ret: ret.clone(),
                    },
                );
                self.mono.current = previous_mono;
                resolved.push((method, params, ret, effects, method_genv));
            }

            if let Some(trait_def) = &trait_def {
                if trait_def.generic_params.len() <= 1 {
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
                                // Stage B WP-09: the single conversion interface
                                // `Convert` instantiates its target type per
                                // relation impl (the impl return type is the
                                // relation target), so its return is not fixed to
                                // the trait placeholder; every other trait keeps
                                // the exact return-signature rule.
                                let conversion_interface = decl.trait_name.name == "Convert"
                                    && sig.name == "convert_err"
                                    && trait_def.generic_params.len() == 1;
                                let ret_ok = types_equal(ret, &exp_ret) || conversion_interface;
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
            }

            for (method, params, ret, _effects, method_genv) in resolved.iter() {
                let method_symbol = self.item_symbol("fn", &method.name.span);
                let mut method_generics: Vec<String> = decl
                    .generic_params
                    .iter()
                    .map(|p| p.name.name.clone())
                    .collect();
                method_generics.extend(method.generic_params.iter().map(|p| p.name.name.clone()));
                self.mono.register(
                    &method_symbol,
                    MonoKind::Fn,
                    method_generics.clone(),
                    &method.span,
                    method_generics.is_empty(),
                );
                self.current_genv = method_genv.clone();
                let previous_mono = self.mono.current.clone();
                self.mono.current = Some(method_symbol);
                self.check_fn_body(method, params.clone(), ret.clone());
                self.mono.current = previous_mono;
            }
            self.current_genv = save;

            if trait_def.is_some() && !contains_error(&for_type) {
                let trait_local = self.local().type_spans.contains_key(&decl.trait_name.name)
                    && matches!(
                        self.local().types.get(&decl.trait_name.name),
                        Some(TypeDef::Trait(_))
                    );
                let impl_generics: Vec<String> = decl
                    .generic_params
                    .iter()
                    .map(|param| param.name.name.clone())
                    .collect();
                let mut local_type_names: Vec<String> = Vec::new();
                self.collect_local_type_names(
                    &decl.for_type,
                    &impl_generics,
                    &mut local_type_names,
                );
                let for_type_text = type_text(&for_type);
                self.impls.push(ImplEntry {
                    module_id: module_id.clone(),
                    generation_id: generation_id.clone(),
                    trait_name: decl.trait_name.name.clone(),
                    for_type,
                    for_type_text,
                    ordinal,
                    identity: format!("{}/impl#{}@{}", module_id, ordinal, generation_id),
                    span: decl.span.clone(),
                    trait_local,
                    local_type_names,
                    special: decl.special,
                });
            }
        }
    }

    fn collect_local_type_names(
        &self,
        ty: &themis_parser::Type,
        impl_generics: &[String],
        out: &mut Vec<String>,
    ) {
        match ty {
            themis_parser::Type::Named { name, args, .. } => {
                for arg in args {
                    self.collect_local_type_names(arg, impl_generics, out);
                }
                if !impl_generics.contains(&name.name)
                    && self.local().type_spans.contains_key(&name.name)
                    && matches!(
                        self.local().types.get(&name.name),
                        Some(TypeDef::Record(_)) | Some(TypeDef::Enum(_))
                    )
                    && !out.contains(&name.name)
                {
                    out.push(name.name.clone());
                }
            }
            themis_parser::Type::Tuple { elems, .. } => {
                for elem in elems {
                    self.collect_local_type_names(elem, impl_generics, out);
                }
            }
            themis_parser::Type::Record { fields, .. } => {
                for field in fields {
                    self.collect_local_type_names(&field.ty, impl_generics, out);
                }
            }
            themis_parser::Type::Array { elem, .. } => {
                self.collect_local_type_names(elem, impl_generics, out)
            }
            themis_parser::Type::Slice { elem, .. } => {
                self.collect_local_type_names(elem, impl_generics, out)
            }
            themis_parser::Type::Linear { inner, .. } => {
                self.collect_local_type_names(inner, impl_generics, out)
            }
            themis_parser::Type::Atomic { inner, .. } => {
                self.collect_local_type_names(inner, impl_generics, out)
            }
            themis_parser::Type::Borrow { target, .. } => {
                self.collect_local_type_names(target, impl_generics, out)
            }
            themis_parser::Type::Fn { params, ret, .. } => {
                for param in params {
                    self.collect_local_type_names(param, impl_generics, out);
                }
                self.collect_local_type_names(ret, impl_generics, out);
            }
            themis_parser::Type::Secret { inner, .. } => {
                self.collect_local_type_names(inner, impl_generics, out);
            }
            themis_parser::Type::Refined { base, .. } => {
                self.collect_local_type_names(base, impl_generics, out);
            }
            themis_parser::Type::Prim { .. } => {}
        }
    }

    fn register_type(&mut self, name: &Ident, item_idx: usize) -> bool {
        if let Some(first) = self.local().type_spans.get(&name.name).cloned() {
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
        let local = self.local_mut();
        local
            .type_spans
            .insert(name.name.clone(), name.span.clone());
        local.type_owner.insert(name.name.clone(), item_idx);
        true
    }

    fn register_value(&mut self, name: &Ident, item_idx: usize) -> bool {
        if let Some(first) = self.local().value_spans.get(&name.name).cloned() {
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
        let local = self.local_mut();
        local
            .value_spans
            .insert(name.name.clone(), name.span.clone());
        local.value_owner.insert(name.name.clone(), item_idx);
        true
    }
}

fn generic_param_infos(params: &[GenericParam]) -> Vec<GenericParamInfo> {
    params
        .iter()
        .map(|p| GenericParamInfo {
            name: p.name.name.clone(),
            bound: p.bound.as_ref().map(|b| b.name.clone()),
            bound_span: p.bound.as_ref().map(|b| b.span.clone()),
            span: p.name.span.clone(),
        })
        .collect()
}

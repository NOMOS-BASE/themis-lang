// SPDX-License-Identifier: Apache-2.0

use crate::check::{Checker, Genv};
use crate::diag::*;
use crate::mono::has_var_or_error;
use crate::resolve::{Lookup, TypeDef, ValueDef};
use crate::ty::{Prim, Ty};
use themis_parser::{GenericParam, Span, Type};

impl Checker {
    pub(crate) fn build_genv(&mut self, params: &[GenericParam]) -> Genv {
        let mut genv = Genv::default();
        for param in params {
            let name = param.name.name.clone();
            if let Some(first_idx) = genv.names.iter().position(|n| n == &name) {
                let first_span = params[first_idx].name.span.clone();
                self.emit_one(
                    C_DUPLICATE_DECL,
                    &param.name.span,
                    vec![format!("unique generic parameter `{}`", name)],
                    format!("duplicate generic parameter `{}`", name),
                    "each generic parameter name may only be declared once",
                    vec![first_span],
                );
            }
            if let Some(bound) = &param.bound {
                let ok = match self.lookup_type(&bound.name, &bound.span) {
                    Lookup::Found(TypeDef::Trait(_)) => true,
                    // Ambiguous already reported TYP-DUPLICATE-DECL by lookup_type.
                    Lookup::Ambiguous => true,
                    Lookup::Found(_) | Lookup::Missing => false,
                };
                if !ok {
                    self.emit_one(
                        C_TRAIT_BOUND_NOT_SATISFIED,
                        &bound.span,
                        vec!["trait name declared in the build".to_string()],
                        bound.name.clone(),
                        "generic parameter bound must name a trait; V1 has no value or const generic parameters",
                        vec![],
                    );
                }
            }
            genv.names.push(name.clone());
            genv.map.push((name.clone(), Ty::Param(name)));
        }
        genv
    }

    /// Begins one type-expansion measurement. The recursion depth of the first
    /// named type expanded in the measurement is 0 (stack length before push);
    /// nested named expansions increment depth by one. Each record/enum
    /// declaration and each type occurrence (signature, field, variant payload,
    /// annotation) is one measurement; a record/enum declaration roots its
    /// measurement at the declared name.
    pub(crate) fn start_type_measurement(&mut self) {
        self.type_len = 0;
        self.type_halted = false;
        self.expansion_stack.clear();
    }

    /// Deterministic type-length formula for one measurement:
    /// - +1 for every AST type node resolved by `resolve_type_inner`
    ///   (primitives, named types, generic argument nodes, tuple/record/array/
    ///   slice/linear/atomic/borrow/fn nodes, and expanded record fields),
    /// - +1 per generic parameter bound (substitution) when expanding a named
    ///   record usage (`def.generic_params.len()`),
    /// - +1 for the declared root named node of a record/enum declaration.
    /// When the running count exceeds the effective `type_length` limit, emit
    /// BUDGET-TYPE-LENGTH-LIMIT once at the node that crosses the limit and
    /// halt the current measurement (later nodes return `Ty::Error`).
    pub(crate) fn charge_type_node(&mut self, span: &Span) -> bool {
        if self.type_halted {
            return false;
        }
        self.type_len += 1;
        let limit = self.budgets.type_length.value;
        if self.type_len > limit {
            self.emit_in(
                "budget",
                C_BUDGET_TYPE_LENGTH_LIMIT,
                span,
                vec![format!("type length within limit {}", limit)],
                format!("type length {} exceeds limit {}", self.type_len, limit),
                vec![
                    "budget_kind=type_length".to_string(),
                    format!("limit={}", limit),
                    format!("count={}", self.type_len),
                ],
                Vec::new(),
            );
            self.type_halted = true;
            return false;
        }
        true
    }

    pub(crate) fn declaration_cycle_key(generic_names: &[String]) -> Option<Vec<Ty>> {
        Some(
            generic_names
                .iter()
                .map(|name| Ty::Param(name.clone()))
                .collect(),
        )
    }

    pub(crate) fn check_named_cycle_and_depth(
        &mut self,
        name: &str,
        arg_key: &[Ty],
        span: &Span,
    ) -> bool {
        let limit = self.budgets.recursion_depth.value;
        let active = self.expansion_stack.len().saturating_sub(1);
        if let Some(first_idx) =
            self.expansion_stack[..active]
                .iter()
                .position(|(stack_name, _, stack_key)| {
                    stack_name == name
                        && matches!(stack_key, Some(key) if key.as_slice() == arg_key)
                })
        {
            let mut names: Vec<String> = self.expansion_stack[first_idx..active]
                .iter()
                .map(|(stack_name, _, _)| stack_name.clone())
                .collect();
            names.push(name.to_string());
            let cycle = names.join(" -> ");
            let related: Vec<Span> = self.expansion_stack[first_idx..active]
                .iter()
                .map(|(_, decl_span, _)| decl_span.clone())
                .collect();
            let count = active as u64;
            self.emit_in(
                "budget",
                C_BUDGET_CYCLE,
                span,
                vec!["acyclic type expansion".to_string()],
                format!("cycle {}", cycle),
                vec![
                    format!("cycle={}", cycle),
                    "budget_kind=recursion_depth".to_string(),
                    format!("limit={}", limit),
                    format!("count={}", count),
                ],
                related,
            );
            return false;
        }
        let depth = active as u64;
        if depth > limit {
            self.emit_in(
                "budget",
                C_BUDGET_DEPTH_LIMIT,
                span,
                vec![format!("type expansion depth within limit {}", limit)],
                format!("type expansion depth {} exceeds limit {}", depth, limit),
                vec![
                    "budget_kind=recursion_depth".to_string(),
                    format!("limit={}", limit),
                    format!("count={}", depth),
                ],
                Vec::new(),
            );
            self.type_halted = true;
            return false;
        }
        true
    }

    pub(crate) fn resolve_type(&mut self, ty: &Type, genv: &Genv) -> Ty {
        self.start_type_measurement();
        self.resolve_type_inner(ty, genv)
    }

    pub(crate) fn resolve_type_inner(&mut self, ty: &Type, genv: &Genv) -> Ty {
        let node_span = ty.span().clone();
        if !self.charge_type_node(&node_span) {
            return Ty::Error;
        }
        if self.type_halted {
            return Ty::Error;
        }
        match ty {
            Type::Prim { kind, .. } => Ty::Prim(match kind {
                themis_parser::Prim::Int => Prim::Int,
                themis_parser::Prim::Float => Prim::Float,
                themis_parser::Prim::Bool => Prim::Bool,
                themis_parser::Prim::Text => Prim::Text,
                themis_parser::Prim::Bytes => Prim::Bytes,
                themis_parser::Prim::Unit => Prim::Unit,
                themis_parser::Prim::Allocator => Prim::Allocator,
            }),
            Type::Named { name, args, span } => {
                if genv.has(&name.name) {
                    if !args.is_empty() {
                        self.emit_one(
                            C_ARITY_MISMATCH,
                            span,
                            vec!["0 type arguments".to_string()],
                            format!("{} type arguments", args.len()),
                            "a generic parameter takes no type arguments",
                            vec![],
                        );
                        return Ty::Error;
                    }
                    return genv
                        .lookup(&name.name)
                        .cloned()
                        .unwrap_or_else(|| Ty::Param(name.name.clone()));
                }
                if name.name == "capability" {
                    if args.len() != 1 {
                        self.emit_one(
                            C_ARITY_MISMATCH,
                            span,
                            vec!["1 capability name argument".to_string()],
                            format!("{} type arguments", args.len()),
                            "the capability type is written `capability NAME`",
                            vec![],
                        );
                        return Ty::Error;
                    }
                    let (cap_name, cap_args, cap_span) = match &args[0] {
                        Type::Named {
                            name: cap_name,
                            args: cap_args,
                            span: cap_span,
                        } if cap_args.is_empty() => (cap_name, cap_args, cap_span),
                        other => {
                            self.emit_one(
                                C_UNKNOWN_TYPE,
                                other.span(),
                                vec!["declared capability name".to_string()],
                                "capability type argument".to_string(),
                                "capability type must name a capability declared in the module",
                                vec![],
                            );
                            return Ty::Error;
                        }
                    };
                    let _ = cap_args;
                    return match self.lookup_value(&cap_name.name, cap_span) {
                        Lookup::Found(ValueDef::Capability { .. }) => {
                            crate::ty::capability_ty(&cap_name.name)
                        }
                        Lookup::Ambiguous => Ty::Error,
                        Lookup::Found(_) | Lookup::Missing => {
                            self.emit_one(
                                C_UNKNOWN_TYPE,
                                cap_span,
                                vec!["declared capability name".to_string()],
                                cap_name.name.clone(),
                                "capability type must name a capability declared in the module",
                                vec![],
                            );
                            Ty::Error
                        }
                    };
                }
                if name.name == "Result" || name.name == "Option" {
                    let expected_arity = if name.name == "Result" { 2 } else { 1 };
                    if args.len() != expected_arity {
                        self.emit_one(
                            C_ARITY_MISMATCH,
                            span,
                            vec![format!("{} type arguments", expected_arity)],
                            format!("{} type arguments", args.len()),
                            "Result takes two type arguments and Option takes one",
                            vec![],
                        );
                        return Ty::Error;
                    }
                    let resolved: Vec<Ty> = args
                        .iter()
                        .map(|arg| self.resolve_type_inner(arg, genv))
                        .collect();
                    if self.type_halted || resolved.iter().any(|t| matches!(t, Ty::Error)) {
                        return Ty::Error;
                    }
                    if name.name == "Result" {
                        return Ty::Result {
                            ok: Box::new(resolved[0].clone()),
                            error: Box::new(resolved[1].clone()),
                        };
                    }
                    return Ty::Option {
                        element: Box::new(resolved[0].clone()),
                    };
                }
                if args.is_empty() && (name.name == "Region" || name.name == "CancelToken") {
                    return Ty::Enum {
                        name: name.name.clone(),
                        args: Vec::new(),
                    };
                }
                let def = match self.lookup_type(&name.name, &name.span) {
                    Lookup::Found(def) => def,
                    Lookup::Missing => {
                        self.emit_one(
                            C_UNKNOWN_TYPE,
                            &name.span,
                            vec!["declared type name".to_string()],
                            name.name.clone(),
                            "type name must be a declared record, enum, trait or in-scope generic parameter",
                            vec![],
                        );
                        return Ty::Error;
                    }
                    Lookup::Ambiguous => return Ty::Error,
                };
                match def {
                    TypeDef::Record(def) => {
                        if args.len() != def.generic_params.len() {
                            self.emit_one(
                                C_ARITY_MISMATCH,
                                span,
                                vec![format!("{} type arguments", def.generic_params.len())],
                                format!("{} type arguments", args.len()),
                                "generic argument count must equal the declared arity",
                                vec![],
                            );
                            return Ty::Error;
                        }
                        self.expansion_stack
                            .push((name.name.clone(), def.span.clone(), None));
                        let arg_tys: Vec<Ty> = args
                            .iter()
                            .map(|arg| self.resolve_type_inner(arg, genv))
                            .collect();
                        if self.type_halted {
                            self.expansion_stack.pop();
                            return Ty::Error;
                        }
                        if !self.check_named_cycle_and_depth(&name.name, &arg_tys, &name.span) {
                            self.expansion_stack.pop();
                            return Ty::Error;
                        }
                        self.record_type_instantiation(
                            span,
                            def.symbol_id.clone(),
                            name.name.clone(),
                            "record",
                            arg_tys.clone(),
                        );
                        if let Some(top) = self.expansion_stack.last_mut() {
                            top.2 = Some(arg_tys.clone());
                        }
                        if self.mono_expansion_depth == 0 && !arg_tys.iter().any(has_var_or_error) {
                            let symbol_id = def.symbol_id.clone();
                            self.record_mono_edge(symbol_id, false, arg_tys.clone(), span);
                        }
                        for _ in 0..def.generic_params.len() {
                            if !self.charge_type_node(span) {
                                self.expansion_stack.pop();
                                return Ty::Error;
                            }
                        }
                        let ext = genv.extend(
                            def.generic_params.iter().map(|p| p.name.clone()).collect(),
                            def.generic_params
                                .iter()
                                .zip(arg_tys)
                                .map(|(p, t)| (p.name.clone(), t))
                                .collect(),
                        );
                        let mut fields: Vec<(String, Ty)> = Vec::new();
                        if def.fields_ast.is_empty() {
                            fields = def.fields.clone();
                        } else {
                            let mut first_spans: Vec<(String, themis_parser::Span)> = Vec::new();
                            // Declaration-field expansion under substitution must not
                            // record mono edges on the referencing item; the declaration's
                            // own edges (recorded in sig.rs) already describe those
                            // dependencies. Intentionally the smallest guard (a per-call
                            // flag), not an edge-graph redesign.
                            self.mono_expansion_depth += 1;
                            for field in def.fields_ast.iter() {
                                if let Some((_, first)) =
                                    first_spans.iter().find(|(n, _)| n == &field.name.name)
                                {
                                    self.emit_one(
                                        C_DUPLICATE_DECL,
                                        &field.name.span,
                                        vec![format!("unique field `{}`", field.name.name)],
                                        format!("duplicate field `{}`", field.name.name),
                                        "each field name may only appear once",
                                        vec![first.clone()],
                                    );
                                    continue;
                                }
                                first_spans
                                    .push((field.name.name.clone(), field.name.span.clone()));
                                let fty = self.resolve_type_inner(&field.ty, &ext);
                                fields.push((field.name.name.clone(), fty));
                            }
                            self.mono_expansion_depth -= 1;
                        }
                        self.expansion_stack.pop();
                        if self.type_halted {
                            Ty::Error
                        } else {
                            Ty::Record(fields)
                        }
                    }
                    TypeDef::Enum(def) => {
                        if args.len() != def.generic_params.len() {
                            self.emit_one(
                                C_ARITY_MISMATCH,
                                span,
                                vec![format!("{} type arguments", def.generic_params.len())],
                                format!("{} type arguments", args.len()),
                                "generic argument count must equal the declared arity",
                                vec![],
                            );
                            return Ty::Error;
                        }
                        self.expansion_stack
                            .push((name.name.clone(), def.span.clone(), None));
                        let arg_tys: Vec<Ty> = args
                            .iter()
                            .map(|arg| self.resolve_type_inner(arg, genv))
                            .collect();
                        if self.type_halted {
                            self.expansion_stack.pop();
                            return Ty::Error;
                        }
                        if !self.check_named_cycle_and_depth(&name.name, &arg_tys, &name.span) {
                            self.expansion_stack.pop();
                            return Ty::Error;
                        }
                        self.record_type_instantiation(
                            span,
                            def.symbol_id.clone(),
                            name.name.clone(),
                            "enum",
                            arg_tys.clone(),
                        );
                        self.expansion_stack.pop();
                        if self.mono_expansion_depth == 0 && !arg_tys.iter().any(has_var_or_error) {
                            let symbol_id = def.symbol_id.clone();
                            self.record_mono_edge(symbol_id, false, arg_tys.clone(), span);
                        }
                        Ty::Enum {
                            name: name.name.clone(),
                            args: arg_tys,
                        }
                    }
                    TypeDef::Trait(_) => {
                        self.emit_one(
                            C_UNKNOWN_TYPE,
                            &name.span,
                            vec!["record, enum or generic parameter in type position".to_string()],
                            format!("trait {}", name.name),
                            "a trait name is not a value type; traits are named only in generic parameter bounds",
                            vec![],
                        );
                        Ty::Error
                    }
                }
            }
            Type::Tuple { elems, .. } => Ty::Tuple(
                elems
                    .iter()
                    .map(|elem| self.resolve_type_inner(elem, genv))
                    .collect(),
            ),
            Type::Record { fields, .. } => {
                let mut resolved: Vec<(String, Ty)> = Vec::new();
                let mut first_spans: Vec<(String, themis_parser::Span)> = Vec::new();
                for field in fields.iter() {
                    if let Some((_, first)) =
                        first_spans.iter().find(|(n, _)| n == &field.name.name)
                    {
                        self.emit_one(
                            C_DUPLICATE_DECL,
                            &field.name.span,
                            vec![format!("unique field `{}`", field.name.name)],
                            format!("duplicate field `{}`", field.name.name),
                            "each field name may only appear once",
                            vec![first.clone()],
                        );
                        continue;
                    }
                    first_spans.push((field.name.name.clone(), field.name.span.clone()));
                    let fty = self.resolve_type_inner(&field.ty, genv);
                    resolved.push((field.name.name.clone(), fty));
                }
                Ty::Record(resolved)
            }
            Type::Array { elem, size, .. } => {
                let stripped: String = size.name.chars().filter(|c| *c != '_').collect();
                let numeric = !stripped.is_empty() && stripped.chars().all(|c| c.is_ascii_digit());
                if !numeric {
                    // Post-V1 dependent/indexed array size (`array T IDENT`).
                    // The V1 Ty model has no symbolic size: erase it to the
                    // sentinel size 0 here. `refinement.rs` validates the size
                    // identifier and enforces size equality at let / return /
                    // call / assignment sites; `unify` treats size 0 as a
                    // wildcard.
                    let elem_ty = self.resolve_type_inner(elem, genv);
                    return Ty::Array(Box::new(elem_ty), 0);
                }
                let parsed = stripped.parse::<u64>().ok().filter(|n| *n >= 1);
                let Some(n) = parsed else {
                    self.emit_one(
                        C_ARRAY_SIZE,
                        &size.span,
                        vec!["positive integer array size that fits in u64".to_string()],
                        size.name.clone(),
                        "array size must be >= 1 and fit in u64; underscores are ignored",
                        vec![],
                    );
                    return Ty::Array(Box::new(Ty::Error), 0);
                };
                let elem_ty = self.resolve_type_inner(elem, genv);
                Ty::Array(Box::new(elem_ty), n)
            }
            Type::Slice { elem, .. } => Ty::Slice(Box::new(self.resolve_type_inner(elem, genv))),
            Type::Linear { inner, .. } => {
                Ty::Linear(Box::new(self.resolve_type_inner(inner, genv)))
            }
            Type::Atomic { inner, .. } => {
                Ty::Atomic(Box::new(self.resolve_type_inner(inner, genv)))
            }
            Type::Borrow {
                region,
                mutable,
                target,
                ..
            } => Ty::Borrow {
                region: region.name.clone(),
                mutable: *mutable,
                target: Box::new(self.resolve_type_inner(target, genv)),
            },
            Type::Fn { params, ret, .. } => Ty::Fn {
                params: params
                    .iter()
                    .map(|p| self.resolve_type_inner(p, genv))
                    .collect(),
                ret: Box::new(self.resolve_type_inner(ret, genv)),
            },
            // Post-V1 type layers: the base type is what V1 type inference and
            // unification see. `secret` labels are enforced by `ifc.rs` and
            // refinement predicates by `refinement.rs` over the AST.
            Type::Secret { inner, .. } => self.resolve_type_inner(inner, genv),
            Type::Refined { base, .. } => self.resolve_type_inner(base, genv),
        }
    }
}

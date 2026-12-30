// SPDX-License-Identifier: Apache-2.0

use crate::check::{Checker, Genv};
use crate::diag::*;
use crate::resolve::{Lookup, TypeDef};
use crate::ty::{Prim, Ty};
use themis_parser::{GenericParam, Type};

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

    pub(crate) fn resolve_type(&mut self, ty: &Type, genv: &Genv) -> Ty {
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
                        let arg_tys: Vec<Ty> = args
                            .iter()
                            .map(|arg| self.resolve_type(arg, genv))
                            .collect();
                        if self.expanding_records.contains(&name.name) {
                            self.emit_one(
                                C_UNKNOWN_TYPE,
                                &name.span,
                                vec!["non-recursive record type".to_string()],
                                name.name.clone(),
                                "recursive record types are not supported by structural record normalisation in V1",
                                vec![],
                            );
                            return Ty::Error;
                        }
                        let ext = genv.extend(
                            def.generic_params.iter().map(|p| p.name.clone()).collect(),
                            def.generic_params
                                .iter()
                                .zip(arg_tys)
                                .map(|(p, t)| (p.name.clone(), t))
                                .collect(),
                        );
                        self.expanding_records.push(name.name.clone());
                        let mut fields: Vec<(String, Ty)> = Vec::new();
                        if def.fields_ast.is_empty() {
                            fields = def.fields.clone();
                        } else {
                            let mut first_spans: Vec<(String, themis_parser::Span)> = Vec::new();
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
                                let fty = self.resolve_type(&field.ty, &ext);
                                fields.push((field.name.name.clone(), fty));
                            }
                        }
                        self.expanding_records.pop();
                        Ty::Record(fields)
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
                        let arg_tys: Vec<Ty> = args
                            .iter()
                            .map(|arg| self.resolve_type(arg, genv))
                            .collect();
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
                    .map(|elem| self.resolve_type(elem, genv))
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
                    let fty = self.resolve_type(&field.ty, genv);
                    resolved.push((field.name.name.clone(), fty));
                }
                Ty::Record(resolved)
            }
            Type::Array { elem, size, .. } => {
                let stripped: String = size.name.chars().filter(|c| *c != '_').collect();
                let parsed = if !stripped.is_empty() && stripped.chars().all(|c| c.is_ascii_digit())
                {
                    stripped.parse::<u64>().ok().filter(|n| *n >= 1)
                } else {
                    None
                };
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
                let elem_ty = self.resolve_type(elem, genv);
                Ty::Array(Box::new(elem_ty), n)
            }
            Type::Slice { elem, .. } => Ty::Slice(Box::new(self.resolve_type(elem, genv))),
            Type::Linear { inner, .. } => Ty::Linear(Box::new(self.resolve_type(inner, genv))),
            Type::Atomic { inner, .. } => Ty::Atomic(Box::new(self.resolve_type(inner, genv))),
            Type::Borrow {
                region,
                mutable,
                target,
                ..
            } => Ty::Borrow {
                region: region.name.clone(),
                mutable: *mutable,
                target: Box::new(self.resolve_type(target, genv)),
            },
            Type::Fn { params, ret, .. } => Ty::Fn {
                params: params.iter().map(|p| self.resolve_type(p, genv)).collect(),
                ret: Box::new(self.resolve_type(ret, genv)),
            },
        }
    }
}

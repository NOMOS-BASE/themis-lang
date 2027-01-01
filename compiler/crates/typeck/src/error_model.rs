// SPDX-License-Identifier: Apache-2.0

//! Stage B WP-09 error model (DR-LDS-O07/O08/O09, DR-ASR-D16):
//! Result/Option carriers and constructors, propagation with fixed match
//! desugaring, declared one-step error conversion relations, closed panic
//! classification with live-linear/capability rejection and per-branch
//! failure-path records.
//!
//! Ponytail scope choices kept intentionally small:
//! - Conversion relations are declared with the existing trait syntax: the
//!   single conversion interface is a local `trait Convert [t]` with one
//!   declared operation `fn convert_err () -> t effects none`; each relation
//!   impl `impl Convert for E1` supplies the concrete target as its
//!   `convert_err` return type `E2`. The impl signature check is relaxed for
//!   this one interface in sig.rs so the target type can differ from the
//!   placeholder `t`.
//! - `Option<T>` propagation has no error payload to convert, so its
//!   typed failure-path record carries no conversion relation id; a `Result`
//!   propagation records exactly one conversion node with the relation id.
//! - The panic live-linear/capability walk is a dedicated AST dataflow pass
//!   rather than a change to the B5/B7 ownership/capability passes; it
//!   tracks linear/capability bindings consumed by move/ret/unload.

use themis_parser::{
    Diagnostic, Exportable, Expr, ExprExt, ExprKind, FnDecl, Item, Module, PanicClass, Param,
    Pattern, Span, Stmt, Termination, Type,
};

use crate::check::Checker;
use crate::diag;
use crate::infer::types_equal;
use crate::ty::{option_ty, result_ty, type_text, Ty};
use crate::typed::{
    TypedCarrierConstructor, TypedConversion, TypedFailurePath, TypedPanicSite, TypedPropagation,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConversionRelation {
    pub id: String,
    pub from: Ty,
    pub to: Ty,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RelationLookup {
    One(String),
    Missing,
    Ambiguous(usize),
    Chain(Vec<String>),
}

pub(crate) struct ErrorModelAnalysis {
    pub diagnostics: Vec<Diagnostic>,
    pub panic_sites: Vec<TypedPanicSite>,
}

/// Render an AST `Type` as clean, ASCII source text (no Rust Debug, spans or
/// file paths). Used only where the type may still mention generic parameters,
/// before it can be resolved to a `Ty`.
fn ast_type_text(ty: &Type) -> String {
    match ty {
        Type::Prim { kind, .. } => match kind {
            themis_parser::Prim::Int => "Int",
            themis_parser::Prim::Float => "Float",
            themis_parser::Prim::Bool => "Bool",
            themis_parser::Prim::Text => "Text",
            themis_parser::Prim::Bytes => "Bytes",
            themis_parser::Prim::Unit => "Unit",
            themis_parser::Prim::Allocator => "Allocator",
        }
        .to_string(),
        Type::Named { name, args, .. } => {
            if args.is_empty() {
                name.name.clone()
            } else {
                let rendered: Vec<String> = args.iter().map(ast_type_text).collect();
                format!("{}<{}>", name.name, rendered.join(","))
            }
        }
        Type::Tuple { elems, .. } => {
            let rendered: Vec<String> = elems.iter().map(ast_type_text).collect();
            format!("({})", rendered.join(","))
        }
        Type::Record { fields, .. } => {
            if fields.is_empty() {
                "record { }".to_string()
            } else {
                let rendered: Vec<String> = fields
                    .iter()
                    .map(|field| format!("{}: {}", field.name.name, ast_type_text(&field.ty)))
                    .collect();
                format!("record {{ {} }}", rendered.join(", "))
            }
        }
        Type::Array { elem, size, .. } => format!("array {} {}", ast_type_text(elem), size.name),
        Type::Slice { elem, .. } => format!("slice {}", ast_type_text(elem)),
        Type::Linear { inner, .. } => format!("linear {}", ast_type_text(inner)),
        Type::Atomic { inner, .. } => format!("atomic {}", ast_type_text(inner)),
        Type::Borrow {
            region,
            mutable,
            target,
            ..
        } => {
            if *mutable {
                format!("borrow {} mut {}", region.name, ast_type_text(target))
            } else {
                format!("borrow {} {}", region.name, ast_type_text(target))
            }
        }
        Type::Fn { params, ret, .. } => {
            let rendered: Vec<String> = params.iter().map(ast_type_text).collect();
            format!("fn ({}) -> {}", rendered.join(","), ast_type_text(ret))
        }
        Type::Secret { inner, .. } => format!("secret {}", ast_type_text(inner)),
        Type::Refined { base, .. } => format!("refine {} where <predicate>", ast_type_text(base)),
    }
}

fn sanitize_type(text: &str) -> String {
    text.chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect()
}

fn relation_id_for(from: &Ty, to: &Ty) -> String {
    format!(
        "rel_{}_{}",
        sanitize_type(&type_text(from)),
        sanitize_type(&type_text(to))
    )
}

impl Checker {
    /// Collect the module's declared conversion relations from `trait Convert`
    /// and its concrete `impl Convert for E1` relation impls. A generic impl is
    /// a rejected blanket conversion (no automatic convert-all).
    pub(crate) fn collect_conversion_relations(&mut self, module: &Module) {
        let mut has_interface = false;
        for item in module.items.iter() {
            if let Item::Trait(t) = item {
                if t.name.name == "Convert" && t.sigs.len() == 1 {
                    has_interface = true;
                }
            }
        }
        if !has_interface {
            return;
        }
        for item in module.items.iter() {
            let Item::Impl(decl) = item else {
                continue;
            };
            if decl.trait_name.name != "Convert" {
                continue;
            }
            if !decl.generic_params.is_empty() {
                self.emit_in(
                    diag::CAT_ERROR,
                    diag::C_ERR_CONVERSION_BLANKET,
                    &decl.span,
                    vec!["concrete source and target error types".to_string()],
                    format!("generic impl Convert for {}", ast_type_text(&decl.for_type)),
                    vec![
                        "no blanket conversion impl; one declared relation per exact error type pair".to_string(),
                    ],
                    vec![],
                );
                continue;
            }
            let genv = self.build_genv(&decl.generic_params);
            let saved_genv = self.current_genv.clone();
            self.current_genv = genv.clone();
            let from = self.resolve_type(&decl.for_type, &genv);
            let methods: Vec<&FnDecl> = decl
                .items
                .iter()
                .filter(|m| m.name.name == "convert_err")
                .collect();
            if methods.len() != 1 {
                self.current_genv = saved_genv;
                continue;
            }
            let method = methods[0];
            let mgenv = self.build_genv(&method.generic_params);
            let combined = genv.extend(mgenv.names, mgenv.map);
            let to = self.resolve_type(&method.ret, &combined);
            self.current_genv = saved_genv;
            if matches!(from, Ty::Error) || matches!(to, Ty::Error) {
                continue;
            }
            let id = relation_id_for(&from, &to);
            self.conversion_relations.push(ConversionRelation {
                id,
                from,
                to,
                span: decl.span.clone(),
            });
        }
    }

    fn transitive_chain(&self, from: &Ty, to: &Ty) -> Option<Vec<String>> {
        let mut queue: Vec<(Ty, Vec<String>)> = vec![(from.clone(), Vec::new())];
        let mut visited: Vec<String> = vec![type_text(from)];
        while let Some((current, path)) = queue.pop() {
            if path.len() >= 6 {
                continue;
            }
            for relation in self.conversion_relations.iter() {
                if !types_equal(&relation.from, &current) {
                    continue;
                }
                let mut next_path = path.clone();
                next_path.push(relation.id.clone());
                if types_equal(&relation.to, to) && next_path.len() >= 2 {
                    return Some(next_path);
                }
                let key = type_text(&relation.to);
                if !visited.contains(&key) {
                    visited.push(key);
                    queue.push((relation.to.clone(), next_path));
                }
            }
        }
        None
    }

    pub(crate) fn lookup_relation(&self, from: &Ty, to: &Ty) -> RelationLookup {
        let exact: Vec<&ConversionRelation> = self
            .conversion_relations
            .iter()
            .filter(|relation| types_equal(&relation.from, from) && types_equal(&relation.to, to))
            .collect();
        if exact.len() == 1 {
            return RelationLookup::One(exact[0].id.clone());
        }
        if exact.len() > 1 {
            return RelationLookup::Ambiguous(exact.len());
        }
        match self.transitive_chain(from, to) {
            Some(path) => RelationLookup::Chain(path),
            None => RelationLookup::Missing,
        }
    }

    /// Conversion lookup at a conversion site: exactly one declared relation
    /// for the exact (from, to) pair, no blanket impl and no implicit chain.
    pub(crate) fn require_conversion(&mut self, from: &Ty, to: &Ty, site: &Span) -> Option<String> {
        match self.lookup_relation(from, to) {
            RelationLookup::One(id) => Some(id),
            RelationLookup::Ambiguous(count) => {
                self.emit_in(
                    diag::CAT_ERROR,
                    diag::C_ERR_CONVERSION_AMBIGUOUS,
                    site,
                    vec![format!(
                        "exactly one declared conversion relation from {} to {}",
                        type_text(from),
                        type_text(to)
                    )],
                    format!(
                        "{} overlapping conversion relations from {} to {} at site",
                        count,
                        type_text(from),
                        type_text(to)
                    ),
                    vec![
                        "conversion relations must be coherent; overlapping impls are ambiguous"
                            .to_string(),
                    ],
                    vec![],
                );
                None
            }
            RelationLookup::Chain(path) => {
                self.emit_in(
                    diag::CAT_ERROR,
                    diag::C_ERR_CONVERSION_CHAIN,
                    site,
                    vec![format!(
                        "one declared conversion relation from {} to {}",
                        type_text(from),
                        type_text(to)
                    )],
                    format!(
                        "no direct relation from {} to {}; only transitive chain {} at site",
                        type_text(from),
                        type_text(to),
                        path.join(" -> ")
                    ),
                    vec![
                        "conversion lookup is exactly one declared relation step; no implicit transitive chain"
                            .to_string(),
                    ],
                    vec![],
                );
                None
            }
            RelationLookup::Missing => {
                self.emit_in(
                    diag::CAT_ERROR,
                    diag::C_ERR_CONVERSION_MISSING,
                    site,
                    vec![format!(
                        "a declared conversion relation from {} to {}",
                        type_text(from),
                        type_text(to)
                    )],
                    format!(
                        "missing conversion relation from {} to {} at conversion site",
                        type_text(from),
                        type_text(to)
                    ),
                    vec![
                        "declare exactly one Convert relation impl for the exact error type pair"
                            .to_string(),
                    ],
                    vec![],
                );
                None
            }
        }
    }

    pub(crate) fn module_termination_text(&self) -> String {
        self.module_terminations
            .get(self.module_idx)
            .cloned()
            .unwrap_or_else(|| "abort".to_string())
    }

    pub(crate) fn builtin_name_free(&self, name: &str) -> bool {
        if self.lookup_local(name).is_some() {
            return false;
        }
        !self.local().values.contains_key(name)
    }

    /// Type a predeclared core function call of THEMIS-LANG-LDS-001 section
    /// 4.5 using its fixed signature. The call keeps the ordinary call syntax;
    /// the typed target records `Builtin` so tir-lower emits the matching
    /// primitive instruction.
    pub(crate) fn check_builtin_call(
        &mut self,
        sig: &crate::builtins::PredeclaredSig,
        args: &[Expr],
        span: &Span,
    ) -> Ty {
        if args.len() != sig.params.len() {
            self.emit_one(
                diag::C_ARITY_MISMATCH,
                span,
                vec![format!("{} arguments", sig.params.len())],
                format!("{} arguments", args.len()),
                "call argument count must equal the predeclared function signature",
                Vec::new(),
            );
            for a in args {
                self.check_expr(a, None, diag::C_MISMATCH);
            }
            return Ty::Error;
        }
        for (arg, param) in args.iter().zip(sig.params.iter()) {
            self.resolve_arg_for_param(arg, param);
        }
        let param_types: Vec<Ty> = sig.params.iter().map(|p| self.resolve_ty(p)).collect();
        let ret = self.resolve_ty(&sig.ret);
        self.record_call_target(
            span,
            crate::typed::TypedCallTarget::Builtin {
                name: sig.name.to_string(),
                param_types,
                ret: ret.clone(),
            },
        );
        ret
    }

    /// Type `ok(x)`, `err(e)`, `some(x)` and the `none` keyword atom as builtin
    /// Result/Option constructors (not unknown names). Returns None when the
    /// expression is not a builtin constructor.
    pub(crate) fn check_builtin_carrier(
        &mut self,
        expr: &Expr,
        expected: Option<&Ty>,
        on_mismatch: &str,
    ) -> Option<Ty> {
        let exp = expected.map(|ty| self.resolve_ty(ty));
        match &expr.kind {
            ExprKind::Ident(id) if id.name == "none" => {
                if !self.builtin_name_free("none") {
                    return None;
                }
                let element = match &exp {
                    Some(Ty::Option { element }) => (**element).clone(),
                    _ => self.fresh_var(),
                };
                let carrier = option_ty(element);
                if self.typed_enabled {
                    self.record_carrier_constructor(
                        &expr.span,
                        TypedCarrierConstructor {
                            span: expr.span.clone(),
                            constructor: "none".to_string(),
                            carrier_ty: carrier.clone(),
                            payload_ty: None,
                        },
                    );
                }
                Some(carrier)
            }
            ExprKind::Call { callee, args } => {
                let ExprKind::Ident(id) = &callee.kind else {
                    return None;
                };
                let name = id.name.as_str();
                if !matches!(name, "ok" | "err" | "some") || !self.builtin_name_free(name) {
                    return None;
                }
                if args.len() != 1 {
                    self.emit_one(
                        diag::C_ARITY_MISMATCH,
                        &expr.span,
                        vec!["1 payload argument".to_string()],
                        format!("{} arguments", args.len()),
                        "carrier constructor takes exactly one payload value",
                        vec![],
                    );
                    for arg in args {
                        self.check_expr(arg, None, diag::C_MISMATCH);
                    }
                    return Some(Ty::Error);
                }
                if is_panic_expression(&args[0]) {
                    self.emit_one(
                        diag::C_MISMATCH,
                        &args[0].span,
                        vec!["a value (panic and Result/Option are disjoint paths)".to_string()],
                        format!("panic expression inside {} constructor", name),
                        "panic is never carried on the Result/Option channel",
                        vec![],
                    );
                    self.check_expr(&args[0], None, diag::C_MISMATCH);
                    let _ = result_ty(self.fresh_var(), self.fresh_var());
                    return Some(Ty::Error);
                }
                let (carrier, payload_ty) = match name {
                    "ok" => {
                        let (ok_expected, error_ty) = match &exp {
                            Some(Ty::Result { ok, error }) => {
                                (Some((**ok).clone()), (**error).clone())
                            }
                            _ => (None, self.fresh_var()),
                        };
                        let payload = self.check_expr(&args[0], ok_expected.as_ref(), on_mismatch);
                        let payload = self.resolve_ty(&payload);
                        let error_ty = self.resolve_ty(&error_ty);
                        (
                            Ty::Result {
                                ok: Box::new(payload.clone()),
                                error: Box::new(error_ty),
                            },
                            Some(payload),
                        )
                    }
                    "err" => {
                        let (ok_ty, error_expected) = match &exp {
                            Some(Ty::Result { ok, error }) => {
                                ((**ok).clone(), Some((**error).clone()))
                            }
                            _ => (self.fresh_var(), None),
                        };
                        let payload =
                            self.check_expr(&args[0], error_expected.as_ref(), on_mismatch);
                        let payload = self.resolve_ty(&payload);
                        let ok_ty = self.resolve_ty(&ok_ty);
                        (
                            Ty::Result {
                                ok: Box::new(ok_ty),
                                error: Box::new(payload.clone()),
                            },
                            Some(payload),
                        )
                    }
                    "some" => {
                        let element_expected = match &exp {
                            Some(Ty::Option { element }) => Some((**element).clone()),
                            _ => None,
                        };
                        let payload =
                            self.check_expr(&args[0], element_expected.as_ref(), on_mismatch);
                        let payload = self.resolve_ty(&payload);
                        (option_ty(payload.clone()), Some(payload))
                    }
                    _ => (Ty::Error, None),
                };
                if self.typed_enabled {
                    self.record_carrier_constructor(
                        &expr.span,
                        TypedCarrierConstructor {
                            span: expr.span.clone(),
                            constructor: name.to_string(),
                            carrier_ty: carrier.clone(),
                            payload_ty,
                        },
                    );
                }
                Some(carrier)
            }
            _ => None,
        }
    }

    /// O-07 propagation: accepted only on Result<T,E> or Option<T>; the
    /// enclosing declared return type must match; a Result error type needs a
    /// declared one-step conversion relation to the return error type.
    pub(crate) fn check_propagate(&mut self, operand: &Expr, span: &Span) -> Ty {
        let operand_ty = self.check_expr(operand, None, diag::C_MISMATCH);
        let operand_ty = self.resolve_ty(&operand_ty);
        if matches!(operand_ty, Ty::Error) {
            return Ty::Error;
        }
        let return_ty = self.return_ty.as_ref().map(|ty| self.resolve_ty(ty));
        let path_id = format!("p.prop.{}", span.start_byte);
        let return_text = return_ty
            .as_ref()
            .map(type_text)
            .unwrap_or_else(|| "no enclosing function return type".to_string());
        match &operand_ty {
            Ty::Result { ok, error } => {
                let (ok_ty, error_ty) = ((**ok).clone(), (**error).clone());
                let matched_return = match &return_ty {
                    Some(Ty::Result {
                        ok: return_ok,
                        error: return_error,
                    }) => {
                        let ok_ok = self.unify_ty(&ok_ty, return_ok).is_ok();
                        if ok_ok {
                            let ok_resolved = self.resolve_ty(&ok_ty);
                            let return_error = self.resolve_ty(return_error);
                            let relation = self.require_conversion(&error_ty, &return_error, span);
                            Some((
                                ok_resolved,
                                return_ty.clone().unwrap_or(Ty::Error),
                                relation,
                                return_error,
                            ))
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                match matched_return {
                    Some((success_ty, ret_ty, relation, _return_error)) => {
                        let relation_id = relation.clone();
                        if self.typed_enabled {
                            let info = TypedPropagation {
                                span: span.clone(),
                                operand_ty: operand_ty.clone(),
                                success_ty: success_ty.clone(),
                                return_ty: ret_ty,
                                conversion_relation_id: relation_id.clone(),
                                desugar_success_pattern: "ok".to_string(),
                                desugar_failure_pattern: "err".to_string(),
                                conversion_node_count: 1,
                                path_id: path_id.clone(),
                            };
                            self.record_propagation(span, info);
                            if let Some(id) = relation_id {
                                self.record_failure_path(
                                    span,
                                    TypedFailurePath {
                                        path_id: path_id.clone(),
                                        category: "result_failure_return".to_string(),
                                        exit_kind: "return_error".to_string(),
                                        node: None,
                                        conversion_relation_id: Some(id),
                                        branch: "err".to_string(),
                                        arm_span: Some(span.clone()),
                                    },
                                );
                            }
                        }
                        success_ty
                    }
                    None => {
                        self.emit_in(
                            diag::CAT_ERROR,
                            diag::C_ERR_PROPAGATE_RETURN_MISMATCH,
                            span,
                            vec![format!(
                                "enclosing return Result<{},E'> matching the propagated ok type {}",
                                type_text(&ok_ty),
                                type_text(&ok_ty)
                            )],
                            format!(
                                "propagated Result operand {} with ok type {} in function returning {}",
                                type_text(&operand_ty),
                                type_text(&ok_ty),
                                return_text
                            ),
                            vec![
                                "propagation requires the enclosing declared return type to match the propagated operand"
                                    .to_string(),
                            ],
                            vec![],
                        );
                        if self.typed_enabled {
                            self.record_propagation(
                                span,
                                TypedPropagation {
                                    span: span.clone(),
                                    operand_ty: operand_ty.clone(),
                                    success_ty: ok_ty.clone(),
                                    return_ty: return_ty.clone().unwrap_or(Ty::Error),
                                    conversion_relation_id: None,
                                    desugar_success_pattern: "ok".to_string(),
                                    desugar_failure_pattern: "err".to_string(),
                                    conversion_node_count: 0,
                                    path_id,
                                },
                            );
                        }
                        ok_ty
                    }
                }
            }
            Ty::Option { element } => {
                let element_ty = (**element).clone();
                let matched = match &return_ty {
                    Some(Ty::Option {
                        element: return_element,
                    }) => self.unify_ty(&element_ty, return_element).is_ok(),
                    _ => false,
                };
                if !matched {
                    self.emit_in(
                        diag::CAT_ERROR,
                        diag::C_ERR_PROPAGATE_RETURN_MISMATCH,
                        span,
                        vec![format!(
                            "enclosing return Option<{}> matching the propagated Option element type {}",
                            type_text(&element_ty),
                            type_text(&element_ty)
                        )],
                        format!(
                            "propagated Option operand {} in function returning {}",
                            type_text(&operand_ty),
                            return_text
                        ),
                        vec![
                            "propagating Option<T> requires an Option<T'> return with matching T"
                                .to_string(),
                        ],
                        vec![],
                    );
                }
                let success_ty = self.resolve_ty(&element_ty);
                if self.typed_enabled {
                    self.record_propagation(
                        span,
                        TypedPropagation {
                            span: span.clone(),
                            operand_ty: operand_ty.clone(),
                            success_ty: success_ty.clone(),
                            return_ty: return_ty.clone().unwrap_or(Ty::Error),
                            conversion_relation_id: None,
                            desugar_success_pattern: "some".to_string(),
                            desugar_failure_pattern: "none".to_string(),
                            conversion_node_count: 0,
                            path_id: path_id.clone(),
                        },
                    );
                    if matched {
                        self.record_failure_path(
                            span,
                            TypedFailurePath {
                                path_id,
                                category: "result_failure_return".to_string(),
                                exit_kind: "return_error".to_string(),
                                node: None,
                                conversion_relation_id: None,
                                branch: "none".to_string(),
                                arm_span: Some(span.clone()),
                            },
                        );
                    }
                }
                success_ty
            }
            other => {
                self.emit_in(
                    diag::CAT_ERROR,
                    diag::C_ERR_PROPAGATE_OPERAND,
                    span,
                    vec!["Result<T,E> or Option<T> operand".to_string()],
                    type_text(other),
                    vec![
                        "propagation is accepted only on Result and Option operands; ControlFlow, Poll and user types have no propagation"
                            .to_string(),
                    ],
                    vec![],
                );
                Ty::Error
            }
        }
    }

    /// O-08 explicit conversion site `convert_to TARGET (expr)`.
    pub(crate) fn check_convert_to(
        &mut self,
        target_ast: &Type,
        operand: &Expr,
        span: &Span,
    ) -> Ty {
        let genv = self.current_genv.clone();
        let target_ty = self.resolve_type(target_ast, &genv);
        let operand_ty = self.check_expr(operand, None, diag::C_MISMATCH);
        let operand_ty = self.resolve_ty(&operand_ty);
        if matches!(target_ty, Ty::Error) || matches!(operand_ty, Ty::Error) {
            return target_ty;
        }
        if matches!(operand_ty, Ty::Result { .. } | Ty::Option { .. }) {
            self.emit_in(
                diag::CAT_ERROR,
                diag::C_ERR_CONVERSION_NOT_FAILURE_PATH,
                span,
                vec![format!("a failure error value convertible to {}", type_text(&target_ty))],
                format!("carrier value {}", type_text(&operand_ty)),
                vec![
                    "conversion applies only to failure values on the error/None path; success values and ordinary carriers are never converted"
                        .to_string(),
                ],
                vec![],
            );
            return target_ty;
        }
        match self.require_conversion(&operand_ty, &target_ty, span) {
            Some(relation_id) => {
                if self.typed_enabled {
                    self.record_conversion(
                        span,
                        TypedConversion {
                            span: span.clone(),
                            operand_ty: operand_ty.clone(),
                            target_ty: target_ty.clone(),
                            conversion_relation_id: relation_id,
                            conversion_node_count: 1,
                        },
                    );
                }
                self.resolve_ty(&target_ty)
            }
            None => self.resolve_ty(&target_ty),
        }
    }

    /// O-09 panic expression: the operand is checked, the closed class comes
    /// from the parser, and the expression itself has type Unit. Live linear
    /// and capability rejection is done by the module AST dataflow pass.
    pub(crate) fn check_panic_expr(
        &mut self,
        class: &PanicClass,
        operand: &Expr,
        span: &Span,
        expected: Option<&Ty>,
    ) -> Ty {
        self.check_expr(operand, None, diag::C_MISMATCH);
        if let Some(exp) = expected {
            let exp = self.resolve_ty(exp);
            if matches!(exp, Ty::Result { .. } | Ty::Option { .. }) {
                self.emit_one(
                    diag::C_MISMATCH,
                    span,
                    vec!["a non-panic value (panic and Result/Option are disjoint paths)".to_string()],
                    format!("panic {} carried on {}", class.as_str(), type_text(&exp)),
                    "panic is never reachable from ordinary Result/Option handling and never carried on that channel",
                    vec![],
                );
                return Ty::Error;
            }
        }
        if self.typed_enabled {
            let site = TypedPanicSite {
                span: span.clone(),
                class: class.as_str().to_string(),
                termination: self.module_termination_text(),
                runtime_check_id: format!("rc_{}", span.start_byte),
                path_id: format!("p.panic.{}", span.start_byte),
                live_linear: Vec::new(),
                live_capability: Vec::new(),
                function: String::new(),
            };
            self.record_panic_site(span, site);
        }
        Ty::Prim(crate::ty::Prim::Unit)
    }

    /// D-16 failure-path record for a failure arm (err/none) of a explicit
    /// Result/Option match. Success/catch-all arms have no failure edge.
    pub(crate) fn record_match_arm_failure_path(
        &mut self,
        scrutinee: &Ty,
        pattern: &Pattern,
        arm_span: &Span,
        body: &Expr,
    ) {
        let branch = match scrutinee {
            Ty::Result { .. } => match pattern {
                Pattern::Variant { name, .. } if name.name == "err" => Some("err"),
                _ => None,
            },
            Ty::Option { .. } => match pattern {
                Pattern::Ident { name } if name.name == "none" => Some("none"),
                Pattern::Variant { name, .. } if name.name == "none" => Some("none"),
                _ => None,
            },
            _ => None,
        };
        let Some(branch) = branch else {
            return;
        };
        let relation_id = first_convert_span(body).and_then(|span| {
            self.typed
                .conversions
                .get(&crate::typed::key_for(self.module_idx, span))
                .map(|conversion| conversion.conversion_relation_id.clone())
        });
        let path_id = format!("p.arm.{}", arm_span.start_byte);
        self.record_failure_path(
            arm_span,
            TypedFailurePath {
                path_id,
                category: "result_failure_return".to_string(),
                exit_kind: "return_error".to_string(),
                node: None,
                conversion_relation_id: relation_id,
                branch: branch.to_string(),
                arm_span: Some(arm_span.clone()),
            },
        );
    }
}

fn is_panic_expression(expr: &Expr) -> bool {
    match &expr.ext {
        Some(ExprExt::Panic { .. }) => true,
        _ => match &expr.kind {
            ExprKind::Paren { inner } => is_panic_expression(inner),
            _ => false,
        },
    }
}

/// Find the span of the first explicit convert_to expression in an AST subtree.
pub(crate) fn first_convert_span(expr: &Expr) -> Option<&Span> {
    if let Some(ExprExt::ConvertTo { .. }) = &expr.ext {
        return Some(&expr.span);
    }
    match &expr.kind {
        ExprKind::Paren { inner } => first_convert_span(inner),
        ExprKind::Move { expr: inner } | ExprKind::Not { expr: inner } => first_convert_span(inner),
        ExprKind::BinOp { lhs, rhs, .. } => {
            first_convert_span(lhs).or_else(|| first_convert_span(rhs))
        }
        ExprKind::Call { callee, args } => {
            first_convert_span(callee).or_else(|| args.iter().find_map(first_convert_span))
        }
        ExprKind::Dispatch { args, .. } => args.iter().find_map(first_convert_span),
        ExprKind::If {
            cond,
            then_branch,
            else_branch,
        } => first_convert_span(cond)
            .or_else(|| first_convert_span(then_branch))
            .or_else(|| first_convert_span(else_branch)),
        ExprKind::Match { scrutinee, arms } => first_convert_span(scrutinee)
            .or_else(|| arms.iter().find_map(|arm| first_convert_span(&arm.body))),
        _ => None,
    }
}

impl Checker {
    pub(crate) fn record_arm_failure_paths_for_match(
        &mut self,
        scrutinee: &Ty,
        arms: &[themis_parser::Arm],
    ) {
        for arm in arms.iter() {
            self.record_match_arm_failure_path(scrutinee, &arm.pattern, &arm.span, &arm.body);
        }
    }
}

// ---------------------------------------------------------------------------
// O-09 panic live-linear / live-capability dataflow pass
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum LiveKind {
    Linear,
    Capability,
}

#[derive(Clone)]
struct LiveBinding {
    name: String,
    span: Span,
    kind: LiveKind,
    consumed: bool,
}

struct PanicWalker<'a> {
    fn_name: String,
    termination: String,
    bindings: Vec<LiveBinding>,
    diags: Vec<Diagnostic>,
    sites: Vec<TypedPanicSite>,
    _marker: std::marker::PhantomData<&'a ()>,
}

fn type_live_kind(ty: &Type) -> Option<LiveKind> {
    match ty {
        Type::Linear { .. } => Some(LiveKind::Linear),
        Type::Named { name, .. } if name.name == "capability" => Some(LiveKind::Capability),
        _ => None,
    }
}

fn place_base(expr: &Expr) -> Option<&str> {
    let mut current = expr;
    loop {
        match &current.kind {
            ExprKind::Paren { inner } => current = inner,
            ExprKind::Move { expr: inner } => current = inner,
            ExprKind::Ident(id) => return Some(&id.name),
            ExprKind::Field { base, .. } => current = base,
            _ => return None,
        }
    }
}

fn pattern_binds_linear(_pattern: &Pattern) -> bool {
    // Pattern binders of a Result/Option payload can carry a linear payload;
    // the walker only needs the explicit annotated locals in this pass.
    false
}

impl<'a> PanicWalker<'a> {
    fn new(fn_name: &str, termination: &str) -> PanicWalker<'a> {
        PanicWalker {
            fn_name: fn_name.to_string(),
            termination: termination.to_string(),
            bindings: Vec::new(),
            diags: Vec::new(),
            sites: Vec::new(),
            _marker: std::marker::PhantomData,
        }
    }

    fn declare_param(&mut self, param: &Param) {
        if let Some(kind) = type_live_kind(&param.ty) {
            self.bindings.push(LiveBinding {
                name: param.name.name.clone(),
                span: param.name.span.clone(),
                kind,
                consumed: false,
            });
        }
    }

    fn declare(&mut self, name: &str, span: &Span, kind: LiveKind) {
        self.bindings.push(LiveBinding {
            name: name.to_string(),
            span: span.clone(),
            kind,
            consumed: false,
        });
    }

    fn live_kind(&self, name: &str) -> Option<LiveKind> {
        self.bindings
            .iter()
            .rev()
            .find(|binding| binding.name == name)
            .map(|binding| binding.kind)
    }

    fn consume(&mut self, name: &str) {
        for binding in self.bindings.iter_mut().rev() {
            if binding.name == name {
                binding.consumed = true;
                break;
            }
        }
    }

    fn live_unconsumed(&self) -> Vec<&LiveBinding> {
        self.bindings
            .iter()
            .filter(|binding| !binding.consumed)
            .collect()
    }

    fn walk_block(&mut self, stmts: &[Stmt]) {
        let mark = self.bindings.len();
        for stmt in stmts.iter() {
            self.walk_stmt(stmt);
        }
        self.bindings.truncate(mark);
    }

    fn walk_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Let {
                name, ty, value, ..
            } => {
                self.walk_expr(value);
                let kind = ty
                    .as_ref()
                    .and_then(type_live_kind)
                    .or_else(|| place_base(value).and_then(|base| self.live_kind(base)));
                if let Some(kind) = kind {
                    self.declare(&name.name, &name.span, kind);
                }
            }
            Stmt::Assign { target, value, .. } => {
                self.walk_expr(value);
                if let Some(first) = target.parts.first() {
                    self.consume_if_place(&first.name);
                }
            }
            Stmt::Ret { value, .. } => {
                self.walk_expr(value);
                if let Some(base) = place_base(value) {
                    self.consume(base);
                }
            }
            Stmt::Scope { body, .. }
            | Stmt::Region { body, .. }
            | Stmt::Task { body, .. }
            | Stmt::DetachedTask { body, .. } => {
                self.walk_block(body);
            }
            Stmt::Unload { name, .. } => {
                let name = &name.name;
                self.consume(name);
            }
            Stmt::Checkpoint { .. } | Stmt::Load { .. } => {}
            Stmt::Expr { expr, .. } => self.walk_expr(expr),
        }
    }

    fn consume_if_place(&mut self, name: &str) {
        if self.live_kind(name).is_some() {
            self.consume(name);
        }
    }

    fn walk_branches(&mut self, branches: &[&Expr]) {
        let baseline = self.bindings.clone();
        let mut states: Vec<Vec<LiveBinding>> = Vec::new();
        for branch in branches {
            self.bindings = baseline.clone();
            self.walk_expr(branch);
            states.push(self.bindings.clone());
        }
        self.bindings = baseline;
        for index in 0..self.bindings.len() {
            let consumed_all = states
                .iter()
                .all(|state| state.get(index).map(|b| b.consumed).unwrap_or(false));
            if consumed_all {
                self.bindings[index].consumed = true;
            }
        }
    }

    fn walk_match_arms(&mut self, arms: &[themis_parser::Arm]) {
        let baseline = self.bindings.clone();
        let mut states: Vec<Vec<LiveBinding>> = Vec::new();
        for arm in arms {
            self.bindings = baseline.clone();
            let mark = self.bindings.len();
            if pattern_binds_linear(&arm.pattern) {
                let _ = mark;
            }
            self.walk_expr(&arm.body);
            self.bindings.truncate(mark);
            states.push(self.bindings.clone());
        }
        self.bindings = baseline;
        for index in 0..self.bindings.len() {
            let consumed_all = states
                .iter()
                .all(|state| state.get(index).map(|b| b.consumed).unwrap_or(false));
            if consumed_all {
                self.bindings[index].consumed = true;
            }
        }
    }

    fn record_panic(&mut self, class: &PanicClass, span: &Span) {
        let live: Vec<(String, Span, LiveKind)> = self
            .live_unconsumed()
            .into_iter()
            .map(|binding| (binding.name.clone(), binding.span.clone(), binding.kind))
            .collect();
        let linear: Vec<String> = live
            .iter()
            .filter(|(_, _, kind)| *kind == LiveKind::Linear)
            .map(|(name, _, _)| name.clone())
            .collect();
        let capabilities: Vec<String> = live
            .iter()
            .filter(|(_, _, kind)| *kind == LiveKind::Capability)
            .map(|(name, _, _)| name.clone())
            .collect();
        if !linear.is_empty() {
            let related: Vec<Span> = live
                .iter()
                .filter(|(_, _, kind)| *kind == LiveKind::Linear)
                .map(|(_, span, _)| span.clone())
                .collect();
            let related_spans = related.clone();
            self.diags.push(diag::make_in(
                diag::C_ERR_PANIC_LIVE_LINEAR,
                diag::CAT_ERROR,
                span,
                vec!["no live linear value at a reachable panic site".to_string()],
                format!(
                    "panic {} while linear value {} is live",
                    class.as_str(),
                    linear.join(", ")
                ),
                vec![
                    "strict option (b): a panic site reachable while a linear value is live is a compile-time error"
                        .to_string(),
                ],
                related_spans,
            ));
            let _ = related;
        }
        if !capabilities.is_empty() {
            let related: Vec<Span> = live
                .iter()
                .filter(|(_, _, kind)| *kind == LiveKind::Capability)
                .map(|(_, span, _)| span.clone())
                .collect();
            self.diags.push(diag::make_in(
                diag::C_ERR_PANIC_LIVE_CAPABILITY,
                diag::CAT_ERROR,
                span,
                vec!["no live capability at a reachable panic site".to_string()],
                format!(
                    "panic {} while capability {} is live",
                    class.as_str(),
                    capabilities.join(", ")
                ),
                vec![
                    "a panic site reachable while a capability is live is a compile-time error"
                        .to_string(),
                ],
                related,
            ));
        }
        self.sites.push(TypedPanicSite {
            span: span.clone(),
            class: class.as_str().to_string(),
            termination: self.termination.clone(),
            runtime_check_id: format!("rc_{}", span.start_byte),
            path_id: format!("p.panic.{}", span.start_byte),
            live_linear: linear,
            live_capability: capabilities,
            function: self.fn_name.clone(),
        });
    }

    fn walk_expr(&mut self, expr: &Expr) {
        if let Some(ext) = &expr.ext {
            match ext {
                ExprExt::Propagate { operand } => self.walk_expr(operand),
                ExprExt::ConvertTo { operand, .. } => self.walk_expr(operand),
                ExprExt::Panic { class, operand } => {
                    self.record_panic(class, &expr.span);
                    self.walk_expr(operand);
                }
                ExprExt::Attenuate { capability, .. } => {
                    self.consume(&capability.name);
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
            | ExprKind::Alloc { .. } => {}
            ExprKind::BinOp { lhs, rhs, .. } => {
                self.walk_expr(lhs);
                self.walk_expr(rhs);
            }
            ExprKind::Not { expr: inner } | ExprKind::Paren { inner } => self.walk_expr(inner),
            ExprKind::Move { expr: inner } => {
                if let Some(base) = place_base(inner) {
                    self.consume(base);
                } else {
                    self.walk_expr(inner);
                }
            }
            ExprKind::Borrow { target, .. } | ExprKind::Atomic { inner: target } => {
                self.walk_expr(target)
            }
            ExprKind::Tuple(elems) | ExprKind::ArrayLit(elems) => {
                for elem in elems {
                    self.walk_expr(elem);
                }
            }
            ExprKind::RecordLit(fields) => {
                for field in fields {
                    self.walk_expr(&field.value);
                }
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.walk_expr(cond);
                self.walk_branches(&[then_branch.as_ref(), else_branch.as_ref()]);
            }
            ExprKind::Match { scrutinee, arms } => {
                self.walk_expr(scrutinee);
                self.walk_match_arms(arms);
            }
            ExprKind::Load { place, .. } => {
                if let Some(first) = place.parts.first() {
                    let _ = first;
                }
            }
            ExprKind::Store { value, place, .. } => {
                self.walk_expr(value);
                if let Some(first) = place.parts.first() {
                    let _ = first;
                }
            }
            ExprKind::Cas {
                expected, desired, ..
            } => {
                self.walk_expr(expected);
                self.walk_expr(desired);
            }
            ExprKind::Dispatch { args, .. } => {
                for arg in args {
                    self.walk_expr(arg);
                }
            }
            ExprKind::Field { base, .. } => self.walk_expr(base),
            ExprKind::Call { callee, args } => {
                self.walk_expr(callee);
                for arg in args {
                    self.walk_expr(arg);
                }
            }
            // Post-V1 expression forms: traverse operands conservatively so
            // live-linear/capability panic obligations are not lost.
            ExprKind::Declassify { expr: inner } => self.walk_expr(inner),
            ExprKind::Handler { body, clauses } => {
                self.walk_expr(body);
                for clause in clauses {
                    match clause {
                        themis_parser::HandlerClause::Return { binding, body, .. } => {
                            self.walk_expr(body);
                            let _ = binding;
                        }
                        themis_parser::HandlerClause::Op { params, body, .. } => {
                            self.walk_expr(body);
                            let _ = params;
                        }
                    }
                }
            }
            ExprKind::Perform { args, .. } => {
                for arg in args {
                    self.walk_expr(arg);
                }
            }
            ExprKind::Resume { value } => self.walk_expr(value),
        }
    }
}

fn walk_function(
    f: &FnDecl,
    termination: &str,
    diags: &mut Vec<Diagnostic>,
    sites: &mut Vec<TypedPanicSite>,
) {
    let mut walker = PanicWalker::new(&f.name.name, termination);
    for param in f.params.iter() {
        walker.declare_param(param);
    }
    walker.walk_block(&f.body);
    diags.extend(walker.diags);
    sites.extend(walker.sites);
}

fn walk_items(
    items: &[Item],
    termination: &str,
    diags: &mut Vec<Diagnostic>,
    sites: &mut Vec<TypedPanicSite>,
) {
    for item in items.iter() {
        match item {
            Item::LowLevel { items: inner, .. } => walk_items(inner, termination, diags, sites),
            Item::Fn(f) => walk_function(f, termination, diags, sites),
            Item::Export(exp) => {
                if let Exportable::Fn(f) = &exp.declaration {
                    walk_function(f, termination, diags, sites);
                }
            }
            Item::Impl(decl) => {
                for method in decl.items.iter() {
                    walk_function(method, termination, diags, sites);
                }
            }
            _ => {}
        }
    }
}

/// Analyze one module for panic sites, live linear/capability rejection and
/// panic-site metadata. Also emits `ERR-PANIC-*` diagnostics into the returned
/// diagnostic list for the check pipeline.
pub(crate) fn analyze_module(module: &Module) -> ErrorModelAnalysis {
    let termination = module
        .termination
        .map(|t| t.as_str().to_string())
        .unwrap_or_else(|| "abort".to_string());
    let mut diagnostics = Vec::new();
    let mut panic_sites = Vec::new();
    walk_items(
        &module.items,
        &termination,
        &mut diagnostics,
        &mut panic_sites,
    );
    panic_sites.sort_by(|left, right| {
        (left.span.start_byte, left.span.end_byte, &left.path_id).cmp(&(
            right.span.start_byte,
            right.span.end_byte,
            &right.path_id,
        ))
    });
    ErrorModelAnalysis {
        diagnostics,
        panic_sites,
    }
}

/// O-09 module boundary coherence: mixing abort and unwind across a module
/// boundary is rejected at load time.
pub(crate) fn check_build_termination(modules: &[(String, Module)]) -> Vec<Diagnostic> {
    if modules.len() < 2 {
        return Vec::new();
    }
    let has_abort = modules
        .iter()
        .any(|(_, module)| module.termination != Some(Termination::Unwind));
    let has_unwind = modules
        .iter()
        .any(|(_, module)| module.termination == Some(Termination::Unwind));
    if !(has_abort && has_unwind) {
        return Vec::new();
    }
    let mut diagnostics = Vec::new();
    for (_, module) in modules.iter() {
        if module.termination == Some(Termination::Unwind) {
            diagnostics.push(diag::make_in(
                diag::C_ERR_PANIC_BOUNDARY_MIX,
                diag::CAT_ERROR,
                &module.span,
                vec!["unwind boundary first with every linked unit declaring unwind".to_string()],
                "module declares termination unwind while another linked module declares abort".to_string(),
                vec![
                    "if any linked unit is compiled or declared with abort, the whole program termination behavior is abort; mixing is rejected"
                        .to_string(),
                ],
                vec![],
            ));
        }
    }
    diagnostics
}

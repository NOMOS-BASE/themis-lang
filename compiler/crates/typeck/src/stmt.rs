// SPDX-License-Identifier: Apache-2.0

use themis_parser::{Exportable, FnDecl, GenericParam, Item, LValue, Module, Place, Stmt};

use crate::check::{Checker, Genv, LocalKind};
use crate::diag;
use crate::mono::MonoKind;
use crate::resolve::{Lookup, ValueDef};
use crate::ty::{Prim, Ty};

impl Checker {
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
            let symbol_id = info.symbol_id.clone();
            let generic_names: Vec<String> = f
                .generic_params
                .iter()
                .map(|p| p.name.name.clone())
                .collect();
            self.mono.register(
                &symbol_id,
                MonoKind::Fn,
                generic_names.clone(),
                &f.span,
                generic_names.is_empty(),
            );
            let previous_mono = self.mono.current.clone();
            self.mono.current = Some(symbol_id);
            self.check_fn_body(f, info.params, info.ret);
            self.mono.current = previous_mono;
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
                span,
            } => {
                let t = if let Some(ast) = ty {
                    let genv = self.current_genv.clone();
                    let t = self.resolve_type(ast, &genv);
                    self.check_expr(value, Some(&t), diag::C_MISMATCH);
                    t
                } else {
                    self.check_expr(value, None, diag::C_MISMATCH)
                };
                let resolved = self.resolve_ty(&t);
                self.record_stmt_let(span, resolved);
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
            Stmt::Task { body, .. } => {
                let saved_return_ty = self.return_ty.replace(Ty::Prim(Prim::Unit));
                self.check_block(body);
                self.return_ty = saved_return_ty;
            }
            // Post-V1 detached task: the body is a concurrent task body, so
            // explicit `ret` inside it returns from the task (Unit), exactly
            // like a structured `task` body.
            Stmt::DetachedTask { body, .. } => {
                let saved_return_ty = self.return_ty.replace(Ty::Prim(Prim::Unit));
                self.check_block(body);
                self.return_ty = saved_return_ty;
            }
            Stmt::Checkpoint { .. } | Stmt::Load { .. } | Stmt::Unload { .. } => {}
            Stmt::Expr { expr, .. } => {
                self.check_expr(expr, None, diag::C_MISMATCH);
            }
        }
    }

    pub(crate) fn resolve_place(&mut self, place: &Place) -> Option<Ty> {
        let first = &place.parts[0];
        let (mut ty, binding_kind) = if let Some(b) = self.lookup_local(&first.name) {
            (b.ty, crate::typed::map_local_kind(b.kind))
        } else {
            match self.lookup_value(&first.name, &first.span) {
                Lookup::Found(ValueDef::Const { ty, .. }) => {
                    (ty, crate::typed::TypedBindingKind::Let { mutable: false })
                }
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
        let mut steps: Vec<crate::typed::TypedPlaceStep> = Vec::new();
        for part in &place.parts[1..] {
            let next = self.field_type(&ty, part)?;
            if self.typed_enabled {
                let rt = self.resolve_ty(&next);
                steps.push(crate::typed::TypedPlaceStep {
                    field: part.name.clone(),
                    ty: rt,
                });
            }
            ty = next;
        }
        let final_ty = self.resolve_ty(&ty);
        if self.typed_enabled {
            self.record_place(
                &place.span,
                crate::typed::TypedPlace {
                    binding: crate::typed::TypedPlaceBinding {
                        name: first.name.clone(),
                        binding_kind,
                    },
                    parts: place.parts.iter().map(|p| p.name.clone()).collect(),
                    steps,
                    ty: final_ty.clone(),
                },
            );
        }
        Some(final_ty)
    }

    pub(crate) fn resolve_assign_path(&mut self, target: &LValue) -> Option<Ty> {
        let first = &target.parts[0];
        let (mut ty, binding_kind) = if let Some(b) = self.lookup_local(&first.name) {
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
            let kind = crate::typed::map_local_kind(b.kind);
            (b.ty, kind)
        } else {
            match self.lookup_value(&first.name, &first.span) {
                Lookup::Found(ValueDef::Const { ty, span, .. }) => {
                    self.emit(
                        diag::C_IMMUTABLE_ASSIGN,
                        &first.span,
                        vec!["mutable binding".to_string()],
                        format!("const {}", first.name),
                        vec!["const declarations cannot be assigned".to_string()],
                        vec![span],
                    );
                    (ty, crate::typed::TypedBindingKind::Let { mutable: false })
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
                    (
                        Ty::Error,
                        crate::typed::TypedBindingKind::Let { mutable: false },
                    )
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
        let mut steps: Vec<crate::typed::TypedPlaceStep> = Vec::new();
        for part in &target.parts[1..] {
            ty = self.resolve_ty(&ty);
            ty = match self.field_type(&ty, part) {
                Some(t) => t,
                None => return None,
            };
            if self.typed_enabled {
                let rt = self.resolve_ty(&ty);
                steps.push(crate::typed::TypedPlaceStep {
                    field: part.name.clone(),
                    ty: rt,
                });
            }
        }
        let final_ty = self.resolve_ty(&ty);
        if self.typed_enabled {
            self.record_place(
                &target.span,
                crate::typed::TypedPlace {
                    binding: crate::typed::TypedPlaceBinding {
                        name: first.name.clone(),
                        binding_kind,
                    },
                    parts: target.parts.iter().map(|p| p.name.clone()).collect(),
                    steps,
                    ty: final_ty.clone(),
                },
            );
        }
        Some(final_ty)
    }
}

// SPDX-License-Identifier: Apache-2.0

use std::collections::HashMap;

use themis_parser::{Diagnostic, Ident, Module, Span};

use crate::diag;
use crate::infer::{Infer, UnifyError};
use crate::resolve::{TypeDef, ValueDef};
use crate::ty::{type_text, Ty};

#[derive(Debug, Clone)]
pub(crate) struct LocalBinding {
    pub ty: Ty,
    pub kind: LocalKind,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LocalKind {
    Let { mutable: bool },
    Param,
}

#[derive(Default, Clone)]
pub(crate) struct Genv {
    pub names: Vec<String>,
    pub map: Vec<(String, Ty)>,
}

impl Genv {
    pub(crate) fn lookup(&self, name: &str) -> Option<&Ty> {
        self.map
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, ty)| ty)
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.names.iter().any(|key| key == name)
    }

    pub(crate) fn extend(&self, names: Vec<String>, map: Vec<(String, Ty)>) -> Genv {
        let mut out_names = self.names.clone();
        for name in names.iter() {
            if !out_names.contains(name) {
                out_names.push(name.clone());
            }
        }
        let mut out_map = self.map.clone();
        for (name, ty) in map {
            if let Some(entry) = out_map.iter_mut().find(|(key, _)| key == &name) {
                entry.1 = ty;
            } else {
                out_map.push((name, ty));
            }
        }
        for (name, _) in out_map.iter() {
            if !out_names.contains(name) {
                out_names.push(name.clone());
            }
        }
        Genv {
            names: out_names,
            map: out_map,
        }
    }
}

pub(crate) struct Checker {
    pub types: HashMap<String, TypeDef>,
    pub values: HashMap<String, ValueDef>,
    pub type_spans: HashMap<String, Span>,
    pub value_spans: HashMap<String, Span>,
    pub type_owner: HashMap<String, usize>,
    pub value_owner: HashMap<String, usize>,
    pub diags: Vec<Diagnostic>,
    pub infer: Infer,
    pub scopes: Vec<Vec<(String, LocalBinding)>>,
    pub return_ty: Option<Ty>,
    pub expanding_records: Vec<String>,
    pub current_genv: Genv,
}

pub(crate) fn check_module_impl(module: &Module) -> crate::CheckResult {
    let mut checker = Checker::new(module);
    checker.collect_names(module);
    checker.resolve_signatures(module);
    checker.check_impls(module);
    checker.check_consts(module);
    checker.check_fn_bodies(module);
    crate::finalize(
        checker.diags,
        vec![crate::ModuleInfo {
            generation_id: module.generation.name.clone(),
            module_id: themis_parser::string_literal_value(&module.id.name),
            module_name: module.name.name.clone(),
        }],
    )
}

impl Checker {
    pub(crate) fn new(_module: &Module) -> Checker {
        Checker {
            types: HashMap::new(),
            values: HashMap::new(),
            type_spans: HashMap::new(),
            value_spans: HashMap::new(),
            type_owner: HashMap::new(),
            value_owner: HashMap::new(),
            diags: Vec::new(),
            infer: Infer::new(),
            scopes: Vec::new(),
            return_ty: None,
            expanding_records: Vec::new(),
            current_genv: Genv::default(),
        }
    }

    pub(crate) fn emit(
        &mut self,
        code: &str,
        span: &Span,
        expected: Vec<String>,
        actual: String,
        constraints: Vec<String>,
        related: Vec<Span>,
    ) {
        self.diags.push(diag::make(
            code,
            span,
            expected,
            actual,
            constraints,
            related,
        ));
    }

    pub(crate) fn emit_one(
        &mut self,
        code: &str,
        span: &Span,
        expected: Vec<String>,
        actual: String,
        constraint: &str,
        related: Vec<Span>,
    ) {
        self.emit(
            code,
            span,
            expected,
            actual,
            vec![constraint.to_string()],
            related,
        );
    }

    pub(crate) fn fresh_var(&mut self) -> Ty {
        self.infer.fresh()
    }

    pub(crate) fn resolve_ty(&self, ty: &Ty) -> Ty {
        self.infer.resolve(ty)
    }

    pub(crate) fn unify_ty(&mut self, a: &Ty, b: &Ty) -> Result<(), UnifyError> {
        self.infer.unify(a, b)
    }

    pub(crate) fn push_scope(&mut self) {
        self.scopes.push(Vec::new());
    }

    pub(crate) fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    pub(crate) fn declare_local(
        &mut self,
        name: &str,
        ty: Ty,
        kind: LocalKind,
        span: &Span,
    ) -> bool {
        let Some(scope) = self.scopes.last() else {
            return false;
        };
        if let Some(prior) = scope.iter().find(|(key, _)| key == name) {
            let related = vec![prior.1.span.clone()];
            self.emit_one(
                diag::C_DUPLICATE_DECL,
                span,
                vec![format!("unique binding for `{}`", name)],
                format!("duplicate binding `{}`", name),
                "each name may only be declared once in a scope",
                related,
            );
            return false;
        }
        let scope = self.scopes.last_mut().expect("scope exists");
        scope.push((
            name.to_string(),
            LocalBinding {
                ty,
                kind,
                span: span.clone(),
            },
        ));
        true
    }

    pub(crate) fn lookup_local(&self, name: &str) -> Option<LocalBinding> {
        for scope in self.scopes.iter().rev() {
            if let Some((_, binding)) = scope.iter().find(|(key, _)| key == name) {
                return Some(binding.clone());
            }
        }
        None
    }

    pub(crate) fn field_type(&mut self, base: &Ty, field: &Ident) -> Option<Ty> {
        let base = self.resolve_ty(base);
        match base {
            Ty::Error => None,
            Ty::Record(fields) => {
                if let Some((_, ty)) = fields.iter().find(|(name, _)| name == &field.name) {
                    Some(ty.clone())
                } else {
                    self.emit_one(
                        diag::C_UNKNOWN_FIELD,
                        &field.span,
                        vec!["known record field".to_string()],
                        format!("unknown field `{}`", field.name),
                        "field must exist on the record type",
                        vec![],
                    );
                    None
                }
            }
            other => {
                self.emit_one(
                    diag::C_UNKNOWN_FIELD,
                    &field.span,
                    vec!["record".to_string()],
                    type_text(&other),
                    "field access requires a record type",
                    vec![],
                );
                None
            }
        }
    }

    pub(crate) fn value_kind_name(value: &ValueDef) -> &'static str {
        match value {
            ValueDef::Fn(_) => "fn",
            ValueDef::Const { .. } => "const",
            ValueDef::Capability { .. } => "capability",
            ValueDef::Variant { .. } => "variant",
        }
    }

    pub(crate) fn effects_equal(a: &[String], b: &[String]) -> bool {
        let mut left = a.to_vec();
        let mut right = b.to_vec();
        left.sort();
        right.sort();
        left == right
    }
}

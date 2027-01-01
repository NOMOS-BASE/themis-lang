// SPDX-License-Identifier: Apache-2.0

use std::collections::HashMap;

use themis_parser::{Diagnostic, Exportable, Ident, Item, Module, Span};

use crate::budget::{BuildProfile, CompileTimeBudgets, ConstValue, MonomorphizationCaps};
use crate::coherence::ImplEntry;
use crate::diag;
use crate::infer::{Infer, UnifyError};
use crate::mono::MonoState;
use crate::resolve::{Lookup, ModuleNs, TypeDef, ValueDef};
use crate::ty::{type_text, Ty};
use crate::ImplSelectionEntry;

#[derive(Debug, Clone)]
pub(crate) struct ConstInfo {
    pub value: themis_parser::Expr,
    pub budget: String,
    pub decl_span: Span,
}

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
    pub ns: Vec<ModuleNs>,
    pub module_idx: usize,
    pub impls: Vec<ImplEntry>,
    pub selection: Vec<ImplSelectionEntry>,
    pub diags: Vec<Diagnostic>,
    pub infer: Infer,
    pub scopes: Vec<Vec<(String, LocalBinding)>>,
    pub return_ty: Option<Ty>,
    pub budgets: CompileTimeBudgets,
    pub caps: MonomorphizationCaps,
    pub mono: MonoState,
    pub symbol_indexes: Vec<HashMap<(String, u64, u64), String>>,
    /// Active named type expansions. The third element is the cycle key: the
    /// resolved type arguments (`Some`), or `None` while an instantiation's
    /// arguments are still being resolved (a pending entry never matches a
    /// cycle). `mono_expansion_depth` counts declaration-field expansions under
    /// substitution, during which mono edges are not recorded on the
    /// referencing item.
    pub expansion_stack: Vec<(String, Span, Option<Vec<Ty>>)>,
    pub mono_expansion_depth: u32,
    pub type_len: u64,
    pub type_halted: bool,
    pub const_infos: Vec<HashMap<String, ConstInfo>>,
    pub const_values: HashMap<(usize, String), Option<ConstValue>>,
    pub const_stack: Vec<(usize, String, Span)>,
    pub current_genv: Genv,
    pub typed_enabled: bool,
    pub typed: crate::typed::TypedState,
    /// Stage B WP-09: declared conversion relations per module (resolved).
    pub conversion_relations: Vec<crate::error_model::ConversionRelation>,
    /// Effective module termination clause per module (`abort` default).
    pub module_terminations: Vec<String>,
}

pub(crate) fn check_build_impl(
    input: &[(String, Module)],
    profile: BuildProfile,
) -> crate::CheckResult {
    check_build_internal(input, profile, false).0
}

pub(crate) fn check_build_internal(
    input: &[(String, Module)],
    profile: BuildProfile,
    typed_enabled: bool,
) -> (crate::CheckResult, Option<crate::typed::TypedModule>) {
    // Imports are resolved only by the workspace module-graph driver. The
    // legacy single-file/multi-file `themis-check` path does not implement
    // import semantics, so silently ignoring an import declaration would
    // change the meaning of the source. Fail closed with a clear diagnostic
    // instead; V1 sources have no import declarations and are unaffected.
    let mut import_diags: Vec<Diagnostic> = Vec::new();
    for (_, module) in input.iter() {
        for import in module.imports.iter() {
            let target = themis_parser::string_literal_value(&import.module_id.name);
            import_diags.push(diag::make_in(
                "MOD-ERR-WORKSPACE-REQUIRED",
                "module",
                &import.span,
                vec!["a workspace module-graph check".to_string()],
                format!("import \"{}\" as {}", target, import.alias.name),
                vec![
                    "import declarations are resolved only by `themis-build --workspace <dir> [--check]`; legacy `themis-check FILE...` does not implement import semantics"
                        .to_string(),
                ],
                Vec::new(),
            ));
        }
    }
    if !import_diags.is_empty() {
        let result = crate::finalize(
            import_diags,
            Vec::new(),
            Vec::new(),
            profile.budgets,
            profile.caps,
            Vec::new(),
        );
        return (result, None);
    }
    // Exported record/enum declarations are an import-surface feature. The
    // workspace driver enforces visibility and strips the wrapper; direct
    // single-module checking treats them as plain declarations.
    let mut modules: Vec<(String, Module)> = input
        .iter()
        .map(|(file, module)| (file.clone(), themis_parser::normalize_exported_types(module)))
        .collect();
    modules.sort_by(|left, right| {
        (
            themis_parser::string_literal_value(&left.1.id.name),
            &left.1.generation.name,
            &left.1.name.name,
            &left.0,
        )
            .cmp(&(
                themis_parser::string_literal_value(&right.1.id.name),
                &right.1.generation.name,
                &right.1.name.name,
                &right.0,
            ))
    });
    let module_infos: Vec<crate::ModuleInfo> = modules
        .iter()
        .map(|(_, module)| crate::ModuleInfo {
            generation_id: module.generation.name.clone(),
            module_id: themis_parser::string_literal_value(&module.id.name),
            module_name: module.name.name.clone(),
        })
        .collect();
    let mut checker = Checker::new(&modules, profile.budgets, profile.caps, typed_enabled);
    let count = modules.len();

    // Known limitation: a cross-module reference to a record placeholder that
    // is not yet resolved expands from its AST in the referring module's
    // namespace (V1 has no import/use; no deeper fix).
    for index in 0..count {
        checker.begin_module(index);
        checker.collect_names(&modules[index].1);
    }
    for index in 0..count {
        checker.begin_module(index);
        checker.resolve_definition_signatures(&modules[index].1);
    }
    for index in 0..count {
        checker.begin_module(index);
        checker.resolve_value_signatures(&modules[index].1);
    }
    for index in 0..count {
        checker.begin_module(index);
        checker.check_impls(&modules[index].1);
    }
    for index in 0..count {
        checker.begin_module(index);
        checker.collect_conversion_relations(&modules[index].1);
    }
    crate::coherence::check_static_coherence(
        &checker.impls,
        &mut checker.diags,
        &mut checker.selection,
    );
    for index in 0..count {
        checker.begin_module(index);
        checker.check_const_exprs(&modules[index].1);
    }
    for index in 0..count {
        checker.begin_module(index);
        checker.evaluate_consts(&modules[index].1);
    }
    for index in 0..count {
        checker.begin_module(index);
        checker.check_fn_bodies(&modules[index].1);
    }
    // Post-V1 static semantics (task-7): information-flow control for
    // `secret T` / `declassify` over the build AST. Emits `TYP-MISMATCH`
    // diagnostics for explicit and implicit flows; no effect on V1 programs.
    checker.diags.extend(crate::ifc::check_build(&modules));
    // Post-V1 refinement types and the bounded dependent/indexed-array slice.
    // Emits `TYP-MISMATCH` for unproven/unsupported refinement obligations and
    // `TYP-ARRAY-SIZE` for dependent-size violations; no effect on V1 programs.
    checker
        .diags
        .extend(crate::refinement::check_build(&modules));
    // Stage B WP-07a: ownership/move/linear and borrow/lifetime checks run
    // after ordinary type checking (diagnostic categories `ownership` and
    // `borrow`); they do not alter the budget, coherence or mono passes.
    for index in 0..count {
        checker.begin_module(index);
        let owned = crate::ownership::check_module(&modules[index].1);
        checker.diags.extend(owned);
    }
    // Stage B WP-07b: region/arena escape (`region`), structured scope policy,
    // cancellation and join (`scope`), and static sibling-task data races
    // (`scope`).
    for index in 0..count {
        checker.begin_module(index);
        let region = crate::region::check_module(&modules[index].1);
        checker.diags.extend(region);
        let scope = crate::scope::check_module(&modules[index].1);
        checker.diags.extend(scope);
        let races = crate::concurrency::check_module(&modules[index].1);
        checker.diags.extend(races);
    }
    // Stage B WP-08 (B7): effect-set inclusion and linear capability checks.
    for index in 0..count {
        checker.begin_module(index);
        let fx = crate::effects::check_module(&modules[index].1);
        checker.diags.extend(fx);
        let caps = crate::capability::check_module(&modules[index].1);
        checker.diags.extend(caps);
    }
    // Stage B WP-09 (B8): panic classification, live-linear/capability panic
    // rejection and module termination boundary coherence (`error` category).
    for index in 0..count {
        checker.begin_module(index);
        let em = crate::error_model::analyze_module(&modules[index].1);
        checker.diags.extend(em.diagnostics);
    }
    checker
        .diags
        .extend(crate::error_model::check_build_termination(&modules));
    let mut typed = if typed_enabled && count == 1 {
        Some(checker.build_typed_module(&modules[0].1, 0))
    } else {
        None
    };
    let specializations = checker.collect_monomorphization();
    let result = crate::finalize(
        checker.diags,
        module_infos,
        checker.selection,
        profile.budgets,
        profile.caps,
        specializations,
    );
    if let Some(typed_module) = typed.as_mut() {
        typed_module.compile_time_budgets = result.compile_time_budgets;
        typed_module.monomorphization_caps = result.monomorphization_caps;
        typed_module.specializations = result.specializations.clone();
        typed_module.impl_selection = result.impl_selection.clone();
    }
    let typed = if result.ok { typed } else { None };
    (result, typed)
}

impl Checker {
    pub(crate) fn new(
        modules: &[(String, Module)],
        budgets: CompileTimeBudgets,
        caps: MonomorphizationCaps,
        typed_enabled: bool,
    ) -> Checker {
        let const_infos: Vec<HashMap<String, ConstInfo>> = modules
            .iter()
            .map(|(_, module)| {
                let mut map: HashMap<String, ConstInfo> = HashMap::new();
                for item in module.items.iter() {
                    let c = match item {
                        Item::Const(c) => Some(c),
                        Item::Export(export) => match &export.declaration {
                            Exportable::Const(c) => Some(c),
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some(c) = c {
                        map.entry(c.name.name.clone()).or_insert_with(|| ConstInfo {
                            value: c.value.clone(),
                            budget: c.budget.name.clone(),
                            decl_span: c.span.clone(),
                        });
                    }
                }
                map
            })
            .collect();
        let ns: Vec<ModuleNs> = modules
            .iter()
            .map(|(_, module)| ModuleNs {
                module_id: themis_parser::string_literal_value(&module.id.name),
                generation_id: module.generation.name.clone(),
                module_name: module.name.name.clone(),
                ..ModuleNs::default()
            })
            .collect();
        let symbol_indexes: Vec<HashMap<(String, u64, u64), String>> = modules
            .iter()
            .map(|(_, module)| {
                themis_parser::collect_symbols(module)
                    .into_iter()
                    .map(|symbol| {
                        (
                            (
                                symbol.kind.as_str().to_string(),
                                symbol.span.start_byte,
                                symbol.span.end_byte,
                            ),
                            symbol.id,
                        )
                    })
                    .collect()
            })
            .collect();
        let module_terminations: Vec<String> = modules
            .iter()
            .map(|(_, module)| {
                module
                    .termination
                    .map(|t| t.as_str().to_string())
                    .unwrap_or_else(|| "abort".to_string())
            })
            .collect();
        Checker {
            ns,
            module_idx: 0,
            impls: Vec::new(),
            selection: Vec::new(),
            diags: Vec::new(),
            infer: Infer::new(),
            scopes: Vec::new(),
            return_ty: None,
            budgets,
            caps,
            mono: MonoState::default(),
            symbol_indexes,
            expansion_stack: Vec::new(),
            mono_expansion_depth: 0,
            type_len: 0,
            type_halted: false,
            const_infos,
            const_values: HashMap::new(),
            const_stack: Vec::new(),
            current_genv: Genv::default(),
            typed_enabled,
            typed: crate::typed::TypedState::default(),
            conversion_relations: Vec::new(),
            module_terminations,
        }
    }

    fn begin_module(&mut self, index: usize) {
        self.module_idx = index;
        self.scopes.clear();
        self.return_ty = None;
        self.expansion_stack.clear();
        self.mono_expansion_depth = 0;
        self.type_len = 0;
        self.type_halted = false;
        self.current_genv = Genv::default();
        self.mono.current = None;
    }

    pub(crate) fn local(&self) -> &ModuleNs {
        &self.ns[self.module_idx]
    }

    pub(crate) fn local_mut(&mut self) -> &mut ModuleNs {
        &mut self.ns[self.module_idx]
    }

    pub(crate) fn lookup_type(&mut self, name: &str, span: &Span) -> Lookup<TypeDef> {
        if let Some(def) = self.local().types.get(name) {
            return Lookup::Found(def.clone());
        }
        let candidates: Vec<(usize, Span)> = self
            .ns
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != self.module_idx)
            .filter_map(|(index, ns)| {
                ns.type_spans
                    .get(name)
                    .map(|decl_span| (index, decl_span.clone()))
            })
            .collect();
        match candidates.len() {
            0 => Lookup::Missing,
            1 => match self.ns[candidates[0].0].types.get(name) {
                Some(def) => Lookup::Found(def.clone()),
                None => Lookup::Missing,
            },
            _ => {
                let related: Vec<Span> = candidates.iter().map(|(_, span)| span.clone()).collect();
                self.emit_in(
                    "type",
                    diag::C_DUPLICATE_DECL,
                    span,
                    vec!["unique type declaration visible to the build".to_string()],
                    name.to_string(),
                    vec![
                        "name is declared in more than one module of the build; V1 has no import/use to disambiguate"
                            .to_string(),
                    ],
                    related,
                );
                Lookup::Ambiguous
            }
        }
    }

    pub(crate) fn lookup_value(&mut self, name: &str, span: &Span) -> Lookup<ValueDef> {
        if let Some(def) = self.local().values.get(name) {
            return Lookup::Found(def.clone());
        }
        let candidates: Vec<(usize, Span)> = self
            .ns
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != self.module_idx)
            .filter_map(|(index, ns)| {
                ns.value_spans
                    .get(name)
                    .map(|decl_span| (index, decl_span.clone()))
            })
            .collect();
        match candidates.len() {
            0 => Lookup::Missing,
            1 => match self.ns[candidates[0].0].values.get(name) {
                Some(def) => Lookup::Found(def.clone()),
                None => Lookup::Missing,
            },
            _ => {
                let related: Vec<Span> = candidates.iter().map(|(_, span)| span.clone()).collect();
                self.emit_in(
                    "type",
                    diag::C_DUPLICATE_DECL,
                    span,
                    vec!["unique value declaration visible to the build".to_string()],
                    name.to_string(),
                    vec![
                        "name is declared in more than one module of the build; V1 has no import/use to disambiguate"
                            .to_string(),
                    ],
                    related,
                );
                Lookup::Ambiguous
            }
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
        self.emit_in("type", code, span, expected, actual, constraints, related);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn emit_in(
        &mut self,
        category: &str,
        code: &str,
        span: &Span,
        expected: Vec<String>,
        actual: String,
        constraints: Vec<String>,
        related: Vec<Span>,
    ) {
        self.diags.push(diag::make_in(
            code,
            category,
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

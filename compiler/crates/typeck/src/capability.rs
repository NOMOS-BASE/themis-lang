// SPDX-License-Identifier: Apache-2.0

//! Linear capability and lexical authority checking (Stage B WP-08, B7).
//!
//! Pure AST pass after ordinary type checking. Capability values are linear,
//! carry their origin grant boundary and derivation lineage, and are revoked
//! when the scope or region that granted or derived them exits. Attenuation
//! narrows rights (subset of the parent) and consumes the parent; only
//! non-attenuable classes (`process_control`, `ffi`, `device`) may never be
//! derived. There is no ambient authority: a callee declaring a classed
//! effect requires a live capability of that class on the call path.

use std::collections::{BTreeSet, HashMap, HashSet};

use themis_parser::{
    Diagnostic, Exportable, Expr, ExprExt, ExprKind, FnDecl, GrantDecl, Ident, Item, LValue,
    Module, Param, ParamMod, Right, Span, Stmt, Type,
};

use crate::diag;
use crate::resolve::effects_to_vec;

const CANONICAL_RIGHTS: [&str; 4] = ["read", "write", "call", "attenuate"];

#[derive(Clone, Debug)]
pub(crate) struct CapDeclInfo {
    pub name: String,
    pub class: Option<String>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub(crate) struct GrantInfo {
    pub capability: String,
    pub boundary: String,
    pub audit: bool,
    pub span: Span,
    pub name_span: Span,
    pub is_param: bool,
    #[allow(dead_code)]
    pub fn_key: Option<(u64, u64)>,
}

#[derive(Clone, Debug)]
pub(crate) struct CapValueInfo {
    #[allow(dead_code)]
    pub fn_key: (u64, u64),
    pub name: String,
    pub capability: String,
    pub rights: Vec<String>,
    pub parent: Option<String>,
    pub chain: Vec<String>,
    pub root_boundary: String,
    pub origin_scope: usize,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub(crate) struct AttenInfo {
    #[allow(dead_code)]
    pub fn_key: (u64, u64),
    pub span: Span,
    pub parent: String,
    pub capability: String,
    pub rights: Vec<String>,
    pub parent_chain: Vec<String>,
    pub root_boundary: String,
}

#[derive(Clone, Default)]
pub(crate) struct FnCapCoverage {
    pub present: bool,
    pub partial: bool,
}

#[derive(Clone, Default)]
pub(crate) struct CapSummary {
    pub decls: Vec<CapDeclInfo>,
    pub grants: Vec<GrantInfo>,
    pub values: Vec<CapValueInfo>,
    pub attenuations: Vec<AttenInfo>,
    pub fn_caps: HashMap<(u64, u64), FnCapCoverage>,
}

pub(crate) fn check_module(module: &Module) -> Vec<Diagnostic> {
    analyze_module(module).0
}

pub(crate) fn analyze_module(module: &Module) -> (Vec<Diagnostic>, CapSummary) {
    let mut decls: Vec<CapDeclInfo> = Vec::new();
    let mut decl_map: HashMap<String, Option<String>> = HashMap::new();
    let mut grants: Vec<GrantInfo> = Vec::new();
    let mut grant_map: HashMap<String, GrantInfo> = HashMap::new();
    collect_decls_and_grants(
        &module.items,
        &mut decls,
        &mut decl_map,
        &mut grants,
        &mut grant_map,
    );

    let mut sigs: HashMap<String, FnSig> = HashMap::new();
    let mut export_names: HashSet<String> = HashSet::new();
    collect_sigs(&module.items, &mut sigs, &mut export_names);

    let mut entry_boundaries: HashMap<String, String> = HashMap::new();
    collect_entry_boundaries(&module.items, &mut entry_boundaries);

    let ctx = CapCtx {
        decl_map: &decl_map,
        grant_map: &grant_map,
        entry_boundaries: &entry_boundaries,
        sigs: &sigs,
        export_names: &export_names,
    };

    let mut summary = CapSummary {
        decls,
        grants,
        ..CapSummary::default()
    };
    let mut diags: Vec<Diagnostic> = Vec::new();
    check_items(&module.items, false, &ctx, &mut summary, &mut diags);

    for grant in summary.grants.iter() {
        if grant.is_param || grant.audit {
            continue;
        }
        let class = decl_map.get(&grant.capability).cloned().flatten();
        if let Some(class) = class {
            if is_non_attenuable_class(&class) {
                diags.push(diag::make_in(
                    "SYN-MISSING-AUDIT-MARKER",
                    "syntax",
                    &grant.span,
                    vec!["the keyword \"audit\" after the boundary name".to_string()],
                    format!(
                        "grant {} at boundary {} without audit",
                        grant.capability, grant.boundary
                    ),
                    vec![
                        "grant for a non-attenuable capability class requires the audit marker"
                            .to_string(),
                    ],
                    Vec::new(),
                ));
            }
        }
    }

    (diags, summary)
}

fn collect_decls_and_grants(
    items: &[Item],
    decls: &mut Vec<CapDeclInfo>,
    decl_map: &mut HashMap<String, Option<String>>,
    grants: &mut Vec<GrantInfo>,
    grant_map: &mut HashMap<String, GrantInfo>,
) {
    for item in items {
        match item {
            Item::LowLevel { items: inner, .. } => {
                collect_decls_and_grants(inner, decls, decl_map, grants, grant_map)
            }
            Item::Capability(c) => {
                push_decl(c, decls, decl_map);
            }
            Item::Export(e) => {
                if let Exportable::Capability(c) = &e.declaration {
                    push_decl(c, decls, decl_map);
                }
            }
            Item::Grant(g) => push_grant(g, grants, grant_map),
            _ => {}
        }
    }
}

fn push_decl(
    c: &themis_parser::CapabilityDecl,
    decls: &mut Vec<CapDeclInfo>,
    decl_map: &mut HashMap<String, Option<String>>,
) {
    let class = c.class.map(|cl| cl.as_str().to_string());
    if !decl_map.contains_key(&c.name.name) {
        decl_map.insert(c.name.name.clone(), class.clone());
    }
    decls.push(CapDeclInfo {
        name: c.name.name.clone(),
        class,
        span: c.span.clone(),
    });
}

fn push_grant(
    g: &GrantDecl,
    grants: &mut Vec<GrantInfo>,
    grant_map: &mut HashMap<String, GrantInfo>,
) {
    let info = GrantInfo {
        capability: g.capability.name.clone(),
        boundary: g.boundary.name.clone(),
        audit: g.audit,
        span: g.span.clone(),
        name_span: g.capability.span.clone(),
        is_param: false,
        fn_key: None,
    };
    if !grant_map.contains_key(&info.capability) {
        grant_map.insert(info.capability.clone(), info.clone());
    }
    grants.push(info);
}

#[derive(Clone)]
struct ParamSig {
    #[allow(dead_code)]
    name: String,
    modifier: Option<ParamMod>,
    #[allow(dead_code)]
    cap_name: Option<String>,
    /// Rights required by a `grant ... requires RIGHT, ...` annotation; empty
    /// when the annotation is absent (legacy full-rights behaviour).
    requires: Vec<String>,
}

#[derive(Clone)]
struct FnSig {
    effects: Vec<String>,
    params: Vec<ParamSig>,
    ret_cap: Option<String>,
}

fn fn_sig(f: &FnDecl) -> FnSig {
    FnSig {
        effects: effects_to_vec(&f.effects),
        params: f
            .params
            .iter()
            .map(|p| ParamSig {
                name: p.name.name.clone(),
                modifier: p.modifier.clone(),
                cap_name: cap_name_of_type(&p.ty),
                requires: canonical_rights(
                    &p.requires
                        .iter()
                        .map(|right| right.as_str().to_string())
                        .collect(),
                ),
            })
            .collect(),
        ret_cap: cap_name_of_type(&f.ret),
    }
}

fn collect_sigs(
    items: &[Item],
    sigs: &mut HashMap<String, FnSig>,
    export_names: &mut HashSet<String>,
) {
    for item in items {
        match item {
            Item::LowLevel { items: inner, .. } => collect_sigs(inner, sigs, export_names),
            Item::Fn(f) => {
                sigs.insert(f.name.name.clone(), fn_sig(f));
            }
            Item::Export(e) => {
                if let Exportable::Fn(f) = &e.declaration {
                    sigs.insert(f.name.name.clone(), fn_sig(f));
                    export_names.insert(f.name.name.clone());
                }
            }
            _ => {}
        }
    }
}

fn collect_entry_boundaries(items: &[Item], out: &mut HashMap<String, String>) {
    for item in items {
        match item {
            Item::LowLevel { items: inner, .. } => collect_entry_boundaries(inner, out),
            Item::Fn(f) => {
                if f.name.name == "main" {
                    collect_entry_fn_grants(f, out);
                }
            }
            Item::Export(e) => {
                if let Exportable::Fn(f) = &e.declaration {
                    collect_entry_fn_grants(f, out);
                }
            }
            Item::Impl(decl) => {
                for method in decl.items.iter() {
                    if method.name.name == "main" {
                        collect_entry_fn_grants(method, out);
                    }
                }
            }
            _ => {}
        }
    }
}

fn collect_entry_fn_grants(f: &FnDecl, out: &mut HashMap<String, String>) {
    for param in f.params.iter() {
        if param.modifier == Some(ParamMod::Grant) {
            if let Some(cap) = cap_name_of_type(&param.ty) {
                out.entry(cap).or_insert_with(|| f.name.name.clone());
            }
        }
    }
}

fn cap_name_of_type(ty: &Type) -> Option<String> {
    match ty {
        Type::Named { name, args, .. } if name.name == "capability" && args.len() == 1 => {
            match &args[0] {
                Type::Named {
                    name: cap,
                    args: cap_args,
                    ..
                } if cap_args.is_empty() => Some(cap.name.clone()),
                _ => None,
            }
        }
        _ => None,
    }
}

fn effect_class(effect: &str) -> Option<&'static str> {
    match effect {
        "filesystem" => Some("filesystem"),
        "network" => Some("network"),
        "process_control" => Some("process_control"),
        "device" => Some("device"),
        _ => None,
    }
}

fn is_non_attenuable_class(class: &str) -> bool {
    matches!(class, "process_control" | "ffi" | "device")
}

fn canonical_rights(set: &BTreeSet<String>) -> Vec<String> {
    CANONICAL_RIGHTS
        .iter()
        .filter(|right| set.contains(**right))
        .map(|right| (*right).to_string())
        .collect()
}

fn full_rights() -> BTreeSet<String> {
    CANONICAL_RIGHTS
        .iter()
        .map(|right| (*right).to_string())
        .collect()
}

fn unwrap_parens(expr: &Expr) -> &Expr {
    match &expr.kind {
        ExprKind::Paren { inner } => unwrap_parens(inner),
        _ => expr,
    }
}

struct CapCtx<'a> {
    decl_map: &'a HashMap<String, Option<String>>,
    grant_map: &'a HashMap<String, GrantInfo>,
    entry_boundaries: &'a HashMap<String, String>,
    sigs: &'a HashMap<String, FnSig>,
    export_names: &'a HashSet<String>,
}

impl<'a> CapCtx<'a> {
    fn class_of(&self, cap_name: &str) -> Option<String> {
        self.decl_map.get(cap_name).cloned().flatten()
    }

    fn origin_boundary(&self, cap_name: &str) -> Option<String> {
        if let Some(grant) = self.grant_map.get(cap_name) {
            return Some(grant.boundary.clone());
        }
        self.entry_boundaries.get(cap_name).cloned()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ConsumeKind {
    Move,
    Attenuate,
    Ret,
    Assign,
}

#[derive(Clone)]
struct Binding {
    name: String,
    span: Span,
    cap_name: String,
    class: Option<String>,
    rights: BTreeSet<String>,
    parent: Option<String>,
    chain: Vec<String>,
    root_boundary: String,
    origin_scope: usize,
    decl_scope: usize,
    consumed: bool,
    consume_kind: Option<ConsumeKind>,
    used: bool,
    boundary_grant: bool,
    #[allow(dead_code)]
    leak_reported: bool,
}

#[derive(Clone)]
struct Derived {
    cap_name: String,
    class: Option<String>,
    rights: BTreeSet<String>,
    parent: String,
    parent_chain: Vec<String>,
    root_boundary: String,
    origin_scope: usize,
}

#[derive(Clone, Default)]
struct ExprCap {
    ident_ref: Option<String>,
    derived: Option<Derived>,
    call_return_cap: Option<String>,
}

enum Access {
    Read,
    Consume(ConsumeKind),
}

struct FnRun {
    diags: Vec<Diagnostic>,
    values: Vec<CapValueInfo>,
    attenuations: Vec<AttenInfo>,
    grants: Vec<GrantInfo>,
    coverage: Option<FnCapCoverage>,
}

struct FnChecker<'a> {
    fn_key: (u64, u64),
    fn_name: String,
    in_low_level: bool,
    ctx: &'a CapCtx<'a>,
    bindings: HashMap<String, Binding>,
    active_scopes: Vec<usize>,
    scope_decls: HashMap<usize, Vec<String>>,
    next_scope: usize,
    present: bool,
    partial: bool,
    diags: Vec<Diagnostic>,
    values: Vec<CapValueInfo>,
    attenuations: Vec<AttenInfo>,
    grants: Vec<GrantInfo>,
}

fn check_items(
    items: &[Item],
    low_level: bool,
    ctx: &CapCtx,
    summary: &mut CapSummary,
    diags: &mut Vec<Diagnostic>,
) {
    for item in items {
        match item {
            Item::LowLevel { items: inner, .. } => {
                check_items(inner, true, ctx, summary, diags);
            }
            Item::Fn(f) => check_fn(f, false, low_level, ctx, summary, diags),
            Item::Export(e) => {
                if let Exportable::Fn(f) = &e.declaration {
                    check_fn(f, true, low_level, ctx, summary, diags);
                }
            }
            Item::Impl(decl) => {
                for method in decl.items.iter() {
                    check_fn(method, false, low_level, ctx, summary, diags);
                }
            }
            _ => {}
        }
    }
}

fn check_fn(
    f: &FnDecl,
    exported: bool,
    low_level: bool,
    ctx: &CapCtx,
    summary: &mut CapSummary,
    diags: &mut Vec<Diagnostic>,
) {
    let key = (f.name.span.start_byte, f.name.span.end_byte);
    let entry = exported || f.name.name == "main";
    let mut fc = FnChecker {
        fn_key: key,
        fn_name: f.name.name.clone(),
        in_low_level: low_level,
        ctx,
        bindings: HashMap::new(),
        active_scopes: vec![0],
        scope_decls: HashMap::from([(0usize, Vec::new())]),
        next_scope: 1,
        present: false,
        partial: false,
        diags: Vec::new(),
        values: Vec::new(),
        attenuations: Vec::new(),
        grants: Vec::new(),
    };
    let run = fc.run(f, entry);
    diags.extend(run.diags);
    summary.values.extend(run.values);
    summary.attenuations.extend(run.attenuations);
    summary.grants.extend(run.grants);
    if let Some(cov) = run.coverage {
        summary.fn_caps.insert(key, cov);
    }
}

impl<'a> FnChecker<'a> {
    fn run(&mut self, f: &FnDecl, entry: bool) -> FnRun {
        let mut param_classes: Vec<Option<String>> = Vec::new();
        for param in f.params.iter() {
            if let Some(cap_name) = cap_name_of_type(&param.ty) {
                self.present = true;
                param_classes.push(self.ctx.class_of(&cap_name));
                self.check_param(param, &cap_name, entry);
            }
        }

        let declared = effects_to_vec(&f.effects);
        for effect in declared.iter() {
            if let Some(class) = effect_class(effect) {
                let satisfied = param_classes
                    .iter()
                    .any(|param_class| param_class.as_deref() == Some(class));
                // P2 applies when the module declares any capability; a
                // legacy capability-free module only declares the effect.
                let class_modeled = !self.ctx.decl_map.is_empty();
                if !satisfied && class_modeled {
                    self.diags.push(diag::make_in(
                        diag::C_CAP_ABSENT,
                        diag::CAT_CAPABILITY,
                        &f.name.span,
                        vec![format!(
                            "fn {} with a capability parameter of class {} declared in its signature",
                            self.fn_name, class
                        )],
                        format!(
                            "fn {} declares effect {} requiring capability class {} but declares no capability of that class",
                            self.fn_name, effect, class
                        ),
                        vec![
                            "a privileged operation requires a capability present on the call path and declared in the callee signature".to_string(),
                        ],
                        Vec::new(),
                    ));
                }
            }
        }

        for stmt in f.body.iter() {
            self.walk_stmt(stmt);
        }
        while !self.active_scopes.is_empty() {
            self.pop_scope();
        }

        FnRun {
            diags: std::mem::take(&mut self.diags),
            values: std::mem::take(&mut self.values),
            attenuations: std::mem::take(&mut self.attenuations),
            grants: std::mem::take(&mut self.grants),
            coverage: Some(FnCapCoverage {
                present: self.present,
                partial: self.partial || self.in_low_level,
            }),
        }
    }

    fn check_param(&mut self, param: &Param, cap_name: &str, entry: bool) {
        let modifier_grant = param.modifier == Some(ParamMod::Grant);
        if modifier_grant && !entry {
            self.diags.push(diag::make_in(
                diag::C_CAP_UNTRACEABLE_PARENT,
                diag::CAT_CAPABILITY,
                &param.name.span,
                vec![
                    "a grant at a declared boundary (module boundary, entry point, FFI boundary or panic-safety boundary)".to_string(),
                ],
                format!(
                    "grant parameter `{}` in non-entry fn {}",
                    param.name.name, self.fn_name
                ),
                vec![
                    "a root grant originates only at a declared boundary; a grant outside a declared boundary is rejected".to_string(),
                ],
                Vec::new(),
            ));
        }
        let root_boundary = if entry && modifier_grant {
            self.grants.push(GrantInfo {
                capability: cap_name.to_string(),
                boundary: self.fn_name.clone(),
                audit: false,
                span: param.span.clone(),
                name_span: param.name.span.clone(),
                is_param: true,
                fn_key: Some(self.fn_key),
            });
            format!("entry:{}", self.fn_name)
        } else {
            match self.ctx.origin_boundary(cap_name) {
                Some(boundary) => boundary,
                None => {
                    self.emit_untraceable_value(&param.name, cap_name);
                    "<untrusted>".to_string()
                }
            }
        };
        let class = self.ctx.class_of(cap_name);
        // `requires RIGHT, ...` on a grant capability parameter fixes the
        // rights the boundary grants to this function; absent annotation keeps
        // the legacy full rights (THEMIS-LANG-LDS-001 section 8.2).
        let rights = if param.requires.is_empty() {
            full_rights()
        } else {
            param
                .requires
                .iter()
                .map(|right| right.as_str().to_string())
                .collect()
        };
        let binding = Binding {
            name: param.name.name.clone(),
            span: param.name.span.clone(),
            cap_name: cap_name.to_string(),
            class,
            rights,
            parent: None,
            chain: vec![param.name.name.clone()],
            root_boundary,
            origin_scope: 0,
            decl_scope: 0,
            consumed: false,
            consume_kind: None,
            used: false,
            boundary_grant: entry && modifier_grant,
            leak_reported: false,
        };
        self.insert_binding(binding, param.name.span.clone());
    }

    fn insert_binding(&mut self, binding: Binding, record_span: Span) {
        self.present = true;
        let decl_scope = binding.decl_scope;
        self.scope_decls
            .entry(decl_scope)
            .or_default()
            .push(binding.name.clone());
        let info = CapValueInfo {
            fn_key: self.fn_key,
            name: binding.name.clone(),
            capability: binding.cap_name.clone(),
            rights: canonical_rights(&binding.rights),
            parent: binding.parent.clone(),
            chain: binding.chain.clone(),
            root_boundary: binding.root_boundary.clone(),
            origin_scope: binding.origin_scope,
            span: record_span,
        };
        self.values.push(info);
        self.bindings.insert(binding.name.clone(), binding);
    }

    fn record_value(&mut self, name: &str, span: Span) {
        if let Some(b) = self.bindings.get(name).cloned() {
            self.values.push(CapValueInfo {
                fn_key: self.fn_key,
                name: b.name,
                capability: b.cap_name,
                rights: canonical_rights(&b.rights),
                parent: b.parent,
                chain: b.chain,
                root_boundary: b.root_boundary,
                origin_scope: b.origin_scope,
                span,
            });
        }
    }

    fn current_scope(&self) -> usize {
        *self.active_scopes.last().unwrap_or(&0)
    }

    fn push_scope(&mut self) -> usize {
        let id = self.next_scope;
        self.next_scope += 1;
        self.active_scopes.push(id);
        self.scope_decls.insert(id, Vec::new());
        id
    }

    fn pop_scope(&mut self) {
        let Some(id) = self.active_scopes.pop() else {
            return;
        };
        let names = self.scope_decls.remove(&id).unwrap_or_default();
        for name in names {
            let binding = self.bindings.get(&name).cloned();
            if let Some(b) = binding {
                if b.decl_scope != id {
                    continue;
                }
                if !b.consumed && !b.leak_reported && !b.boundary_grant {
                    self.emit_leak(
                        &b.span,
                        format!("capability value `{}` is still live", b.name),
                    );
                }
                self.bindings.remove(&name);
            }
        }
    }

    fn emit_leak(&mut self, span: &Span, actual: String) {
        self.diags.push(diag::make_in(
            diag::C_OWN_LINEAR_LEAK,
            "ownership",
            span,
            vec!["capability value consumed exactly once".to_string()],
            actual,
            vec![
                "a capability is a linear value consumed exactly once: moved, returned, attenuated, or assigned; it cannot be duplicated or leaked".to_string(),
            ],
            Vec::new(),
        ));
    }

    fn emit_use_after_move(&mut self, span: &Span, actual: String) {
        self.diags.push(diag::make_in(
            diag::C_OWN_USE_AFTER_MOVE,
            "ownership",
            span,
            vec!["a capability value that has not been moved".to_string()],
            actual,
            vec![
                "a capability is a linear value consumed exactly once: moved, returned, attenuated, or assigned; it cannot be duplicated or leaked".to_string(),
            ],
            Vec::new(),
        ));
    }

    fn emit_duplicate_consumed(&mut self, span: &Span, name: &str) {
        self.diags.push(diag::make_in(
            diag::C_OWN_LINEAR_DUPLICATE,
            "ownership",
            span,
            vec!["capability value used exactly once".to_string()],
            format!("capability value `{}` used again after consumption", name),
            vec!["a capability is linear: consumed exactly once".to_string()],
            Vec::new(),
        ));
    }

    fn emit_duplicate_attenuate(&mut self, span: &Span, actual: String) {
        self.diags.push(diag::make_in(
            diag::C_OWN_LINEAR_DUPLICATE,
            "ownership",
            span,
            vec!["capability value used exactly once".to_string()],
            actual,
            vec!["a capability is linear: consumed exactly once".to_string()],
            Vec::new(),
        ));
    }

    fn emit_scope_escape(&mut self, span: &Span, actual: String) {
        self.diags.push(diag::make_in(
            diag::C_CAP_SCOPE_ESCAPE,
            diag::CAT_CAPABILITY,
            span,
            vec!["a capability value used inside the scope that granted or derived it".to_string()],
            actual,
            vec![
                "revocation is lexical in V1: leaving the scope or region that granted a capability revokes it together with its derived capabilities".to_string(),
            ],
            Vec::new(),
        ));
    }

    fn emit_untraceable_value(&mut self, name: &Ident, cap_name: &str) {
        self.diags.push(diag::make_in(
            diag::C_CAP_UNTRACEABLE_PARENT,
            diag::CAT_CAPABILITY,
            &name.span,
            vec!["a capability value traced to an origin grant at a declared boundary".to_string()],
            format!(
                "capability value `{}` of type capability {} has no origin grant",
                name.name, cap_name
            ),
            vec![
                "capability values cannot be forged; the derivation chain must trace to an origin grant declared in the module".to_string(),
            ],
            Vec::new(),
        ));
    }

    fn check_live(&mut self, name: &str, span: &Span, access: Access) -> bool {
        let Some(b) = self.bindings.get(name).cloned() else {
            return false;
        };
        if !self.active_scopes.contains(&b.origin_scope) {
            self.emit_scope_escape(
                span,
                format!(
                    "capability value `{}` used after its scope/region revoked it",
                    b.name
                ),
            );
            return false;
        }
        match access {
            Access::Read => {
                if b.consumed {
                    if b.consume_kind != Some(ConsumeKind::Move) {
                        self.emit_duplicate_consumed(span, &b.name);
                    }
                }
                if let Some(bm) = self.bindings.get_mut(name) {
                    bm.used = true;
                }
                true
            }
            Access::Consume(kind) => {
                if b.consumed {
                    if b.consume_kind != Some(ConsumeKind::Move) {
                        self.emit_duplicate_consumed(span, &b.name);
                    }
                    if let Some(bm) = self.bindings.get_mut(name) {
                        bm.used = true;
                    }
                    return true;
                }
                if b.used {
                    self.emit_duplicate_consumed(span, &b.name);
                }
                if let Some(bm) = self.bindings.get_mut(name) {
                    bm.consumed = true;
                    bm.consume_kind = Some(kind);
                    bm.used = true;
                }
                true
            }
        }
    }

    fn consume_parent_for_assign(&mut self, name: &str, span: &Span) {
        let Some(b) = self.bindings.get(name).cloned() else {
            return;
        };
        if !self.active_scopes.contains(&b.origin_scope) {
            self.emit_scope_escape(
                span,
                format!(
                    "capability value `{}` used after its scope/region revoked it",
                    b.name
                ),
            );
            return;
        }
        if b.consumed {
            match b.consume_kind {
                Some(ConsumeKind::Move) => {
                    self.emit_use_after_move(
                        span,
                        format!("assignment of moved capability `{}`", b.name),
                    );
                }
                _ => self.emit_duplicate_consumed(span, &b.name),
            }
            return;
        }
        if b.used {
            self.emit_duplicate_consumed(span, &b.name);
        }
        if let Some(bm) = self.bindings.get_mut(name) {
            bm.consumed = true;
            bm.consume_kind = Some(ConsumeKind::Assign);
            bm.used = true;
        }
    }

    fn walk_stmts(&mut self, stmts: &[Stmt]) {
        for stmt in stmts.iter() {
            self.walk_stmt(stmt);
        }
    }

    fn walk_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Let {
                name, ty, value, ..
            } => self.check_let(name, ty, value),
            Stmt::Assign { target, value, .. } => self.check_assign(target, value),
            Stmt::Ret { value, .. } => self.check_ret(value),
            Stmt::Scope { body, .. }
            | Stmt::Task { body, .. }
            | Stmt::Region { body, .. }
            | Stmt::DetachedTask { body, .. } => {
                self.push_scope();
                self.walk_stmts(body);
                self.pop_scope();
            }
            Stmt::Checkpoint { .. } | Stmt::Load { .. } | Stmt::Unload { .. } => {}
            Stmt::Expr { expr, .. } => {
                let res = self.walk_expr(expr);
                if res.derived.is_some() {
                    self.emit_leak(
                        &expr.span,
                        "derived capability value is not bound or consumed".to_string(),
                    );
                }
            }
        }
    }

    fn direct_cap_value(&self, expr: &Expr) -> Option<(String, bool, Span)> {
        let un = unwrap_parens(expr);
        if un.ext.is_some() {
            return None;
        }
        match &un.kind {
            ExprKind::Move { expr: inner } => {
                let inner = unwrap_parens(inner);
                if inner.ext.is_none() {
                    if let ExprKind::Ident(id) = &inner.kind {
                        if self.bindings.contains_key(&id.name) {
                            return Some((id.name.clone(), true, id.span.clone()));
                        }
                    }
                }
                None
            }
            ExprKind::Ident(id) => {
                if self.bindings.contains_key(&id.name) {
                    Some((id.name.clone(), false, id.span.clone()))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn check_let(&mut self, name: &Ident, ty: &Option<Type>, value: &Expr) {
        let res = self.walk_expr(value);
        let annotation = ty.as_ref().and_then(cap_name_of_type);

        if let Some(d) = res.derived.clone() {
            let mut chain = d.parent_chain.clone();
            chain.push(name.name.clone());
            let binding = Binding {
                name: name.name.clone(),
                span: name.span.clone(),
                cap_name: d.cap_name,
                class: d.class,
                rights: d.rights,
                parent: Some(d.parent),
                chain,
                root_boundary: d.root_boundary,
                origin_scope: d.origin_scope,
                decl_scope: self.current_scope(),
                consumed: false,
                consume_kind: None,
                used: false,
                boundary_grant: false,
                leak_reported: false,
            };
            self.insert_binding(binding, name.span.clone());
            return;
        }

        if let Some(cap) = annotation {
            if let Some((parent_name, is_move, ident_span)) = self.direct_cap_value(value) {
                self.derive_from_parent(name, &parent_name, is_move, &ident_span);
                return;
            }
            if let Some(return_cap) = res.call_return_cap.clone() {
                let _ = cap;
                self.make_origin_binding(name, &return_cap);
                return;
            }
            self.make_origin_binding(name, &cap);
            return;
        }

        if let Some(ident_ref) = res.ident_ref.clone() {
            if self.bindings.contains_key(&ident_ref) {
                let is_move = match &unwrap_parens(value).kind {
                    ExprKind::Move { .. } => true,
                    _ => false,
                };
                self.derive_from_parent(name, &ident_ref, is_move, &value.span);
                return;
            }
        }
        if let Some(cap) = res.call_return_cap.clone() {
            self.make_origin_binding(name, &cap);
        }
    }

    fn derive_from_parent(
        &mut self,
        name: &Ident,
        parent_name: &str,
        is_move: bool,
        ident_span: &Span,
    ) {
        if !is_move {
            self.diags.push(diag::make_in(
                diag::C_OWN_LINEAR_DUPLICATE,
                "ownership",
                ident_span,
                vec!["capability value moved explicitly".to_string()],
                format!(
                    "capability value `{}` copied into `{}` without move",
                    parent_name, name.name
                ),
                vec![
                    "a capability is a linear value; it is moved explicitly and never copied"
                        .to_string(),
                ],
                Vec::new(),
            ));
        }
        let Some(parent) = self.bindings.get(parent_name).cloned() else {
            return;
        };
        let mut chain = parent.chain.clone();
        chain.push(name.name.clone());
        let binding = Binding {
            name: name.name.clone(),
            span: name.span.clone(),
            cap_name: parent.cap_name,
            class: parent.class,
            rights: parent.rights,
            parent: Some(parent_name.to_string()),
            chain,
            root_boundary: parent.root_boundary,
            origin_scope: parent.origin_scope,
            decl_scope: self.current_scope(),
            consumed: false,
            consume_kind: None,
            used: false,
            boundary_grant: false,
            leak_reported: false,
        };
        self.insert_binding(binding, name.span.clone());
    }

    fn make_origin_binding(&mut self, name: &Ident, cap_name: &str) {
        let root_boundary = match self.ctx.origin_boundary(cap_name) {
            Some(boundary) => boundary,
            None => {
                self.emit_untraceable_value(name, cap_name);
                "<untrusted>".to_string()
            }
        };
        let binding = Binding {
            name: name.name.clone(),
            span: name.span.clone(),
            cap_name: cap_name.to_string(),
            class: self.ctx.class_of(cap_name),
            rights: full_rights(),
            parent: None,
            chain: vec![name.name.clone()],
            root_boundary,
            origin_scope: self.current_scope(),
            decl_scope: self.current_scope(),
            consumed: false,
            consume_kind: None,
            used: false,
            boundary_grant: false,
            leak_reported: false,
        };
        self.insert_binding(binding, name.span.clone());
    }

    fn overwrite_check(&mut self, name: &str, span: &Span) {
        if let Some(b) = self.bindings.get(name) {
            if !b.consumed {
                let actual = format!("assignment overwrites live capability value `{}`", b.name);
                self.emit_leak(span, actual);
            }
        }
    }

    fn apply_derived_to_target(&mut self, target_name: &str, d: &Derived, span: Span) {
        if let Some(b) = self.bindings.get_mut(target_name) {
            let mut chain = d.parent_chain.clone();
            chain.push(target_name.to_string());
            b.cap_name = d.cap_name.clone();
            b.class = d.class.clone();
            b.rights = d.rights.clone();
            b.parent = Some(d.parent.clone());
            b.chain = chain;
            b.root_boundary = d.root_boundary.clone();
            b.origin_scope = d.origin_scope;
            b.consumed = false;
            b.consume_kind = None;
            b.used = false;
            b.leak_reported = false;
        }
        self.record_value(target_name, span);
    }

    fn check_assign(&mut self, target: &LValue, value: &Expr) {
        let Some(base) = target.parts.first() else {
            self.walk_expr(value);
            return;
        };
        if !self.bindings.contains_key(&base.name) {
            self.walk_expr(value);
            return;
        }
        if let Some((parent_name, _is_move, ident_span)) = self.direct_cap_value(value) {
            self.consume_parent_for_assign(&parent_name, &ident_span);
            self.overwrite_check(&base.name, &target.span);
            if let Some(parent) = self.bindings.get(&parent_name).cloned() {
                let mut chain = parent.chain.clone();
                chain.push(base.name.clone());
                if let Some(b) = self.bindings.get_mut(&base.name) {
                    b.cap_name = parent.cap_name;
                    b.class = parent.class;
                    b.rights = parent.rights;
                    b.parent = Some(parent_name.clone());
                    b.chain = chain;
                    b.root_boundary = parent.root_boundary;
                    b.origin_scope = parent.origin_scope;
                    b.consumed = false;
                    b.consume_kind = None;
                    b.used = false;
                    b.leak_reported = false;
                }
                self.record_value(&base.name, target.span.clone());
            }
            return;
        }

        let res = self.walk_expr(value);
        if let Some(d) = res.derived.clone() {
            self.overwrite_check(&base.name, &target.span);
            self.apply_derived_to_target(&base.name, &d, target.span.clone());
            return;
        }
        if let Some(cap) = res.call_return_cap.clone() {
            self.overwrite_check(&base.name, &target.span);
            let root_boundary = match self.ctx.origin_boundary(&cap) {
                Some(boundary) => boundary,
                None => {
                    let ident = Ident {
                        name: base.name.clone(),
                        span: target.span.clone(),
                    };
                    self.emit_untraceable_value(&ident, &cap);
                    "<untrusted>".to_string()
                }
            };
            let class = self.ctx.class_of(&cap);
            let scope = self.current_scope();
            if let Some(b) = self.bindings.get_mut(&base.name) {
                b.cap_name = cap;
                b.class = class;
                b.rights = full_rights();
                b.parent = None;
                b.chain = vec![base.name.clone()];
                b.root_boundary = root_boundary;
                b.origin_scope = scope;
                b.consumed = false;
                b.consume_kind = None;
                b.used = false;
                b.leak_reported = false;
            }
            self.record_value(&base.name, target.span.clone());
        }
    }

    fn check_ret(&mut self, value: &Expr) {
        if let Some((name, is_move, _ident_span)) = self.direct_cap_value(value) {
            let kind = if is_move {
                ConsumeKind::Move
            } else {
                ConsumeKind::Ret
            };
            self.check_live(&name, &value.span, Access::Consume(kind));
            return;
        }
        self.walk_expr(value);
    }

    fn walk_expr(&mut self, expr: &Expr) -> ExprCap {
        if let Some(ext) = &expr.ext {
            match ext {
                ExprExt::Attenuate { capability, rights } => {
                    return self.handle_attenuate(expr, capability, rights);
                }
                ExprExt::Propagate { operand }
                | ExprExt::ConvertTo { operand, .. }
                | ExprExt::Panic { operand, .. } => {
                    self.walk_expr(operand);
                    return ExprCap::default();
                }
            }
        }
        match &expr.kind {
            ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::String { .. }
            | ExprKind::Bool(_)
            | ExprKind::Unit
            | ExprKind::Alloc { .. }
            | ExprKind::Load { .. } => ExprCap::default(),
            ExprKind::Ident(id) => {
                if self.bindings.contains_key(&id.name) {
                    self.check_live(&id.name, &id.span, Access::Read);
                    ExprCap {
                        ident_ref: Some(id.name.clone()),
                        ..ExprCap::default()
                    }
                } else {
                    ExprCap::default()
                }
            }
            ExprKind::BinOp { lhs, rhs, .. } => {
                self.walk_expr(lhs);
                self.walk_expr(rhs);
                ExprCap::default()
            }
            ExprKind::Not { expr: inner } => {
                self.walk_expr(inner);
                ExprCap::default()
            }
            ExprKind::Move { expr: inner } => {
                let un = unwrap_parens(inner);
                if un.ext.is_none() {
                    if let ExprKind::Ident(id) = &un.kind {
                        if self.bindings.contains_key(&id.name) {
                            self.check_live(
                                &id.name,
                                &expr.span,
                                Access::Consume(ConsumeKind::Move),
                            );
                            return ExprCap {
                                ident_ref: Some(id.name.clone()),
                                ..ExprCap::default()
                            };
                        }
                    }
                }
                self.walk_expr(inner)
            }
            ExprKind::Borrow { target, .. } => {
                self.walk_expr(target);
                ExprCap::default()
            }
            ExprKind::Paren { inner } => self.walk_expr(inner),
            ExprKind::Tuple(elems) | ExprKind::ArrayLit(elems) => {
                for elem in elems.iter() {
                    self.walk_expr(elem);
                }
                ExprCap::default()
            }
            ExprKind::RecordLit(fields) => {
                for field in fields.iter() {
                    self.walk_expr(&field.value);
                }
                ExprCap::default()
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.walk_expr(cond);
                let snapshot = self.bindings.clone();
                self.walk_expr(then_branch);
                let left = self.bindings.clone();
                self.bindings = snapshot;
                self.walk_expr(else_branch);
                let right = self.bindings.clone();
                self.bindings = merge_bindings(&left, &right);
                ExprCap::default()
            }
            ExprKind::Match { scrutinee, arms } => {
                self.walk_expr(scrutinee);
                let snapshot = self.bindings.clone();
                let mut states: Vec<HashMap<String, Binding>> = Vec::new();
                for arm in arms.iter() {
                    self.bindings = snapshot.clone();
                    self.walk_expr(&arm.body);
                    states.push(self.bindings.clone());
                }
                if let Some(mut merged) = states.first().cloned() {
                    for state in states.iter().skip(1) {
                        merged = merge_bindings(&merged, state);
                    }
                    self.bindings = merged;
                } else {
                    self.bindings = snapshot;
                }
                ExprCap::default()
            }
            ExprKind::Atomic { inner } => {
                self.walk_expr(inner);
                ExprCap::default()
            }
            ExprKind::Store { value, .. } => {
                self.walk_expr(value);
                ExprCap::default()
            }
            ExprKind::Cas {
                expected, desired, ..
            } => {
                self.walk_expr(expected);
                self.walk_expr(desired);
                ExprCap::default()
            }
            ExprKind::Dispatch { name, args } => {
                if self.ctx.export_names.contains(&name.name) {
                    if let Some(sig) = self.ctx.sigs.get(&name.name).cloned() {
                        self.check_call_privilege(&name.name, &sig, &expr.span);
                        self.walk_named_args(args, &sig);
                        if let Some(ret_cap) = sig.ret_cap.clone() {
                            self.present = true;
                            return ExprCap {
                                call_return_cap: Some(ret_cap),
                                ..ExprCap::default()
                            };
                        }
                        return ExprCap::default();
                    }
                }
                for arg in args.iter() {
                    self.walk_expr(arg);
                }
                ExprCap::default()
            }
            ExprKind::Field { base, .. } => {
                self.walk_expr(base);
                ExprCap::default()
            }
            ExprKind::Call { callee, args } => self.walk_call(callee, args, &expr.span),
            ExprKind::Declassify { expr: inner } => {
                self.walk_expr(inner);
                ExprCap::default()
            }
            ExprKind::Handler { body, clauses } => {
                self.walk_expr(body);
                for clause in clauses {
                    match clause {
                        themis_parser::HandlerClause::Return { binding, body, .. } => {
                            let _ = binding;
                            self.walk_expr(body);
                        }
                        themis_parser::HandlerClause::Op { params, body, .. } => {
                            let _ = params;
                            self.walk_expr(body);
                        }
                    }
                }
                ExprCap::default()
            }
            ExprKind::Perform { args, .. } => {
                for arg in args.iter() {
                    self.walk_expr(arg);
                }
                ExprCap::default()
            }
            ExprKind::Resume { value } => {
                self.walk_expr(value);
                ExprCap::default()
            }
        }
    }

    fn walk_call(&mut self, callee: &Expr, args: &[Expr], span: &Span) -> ExprCap {
        if let ExprKind::Ident(id) = &callee.kind {
            if let Some(sig) = self.ctx.sigs.get(&id.name).cloned() {
                self.check_call_privilege(&id.name, &sig, span);
                self.walk_named_args(args, &sig);
                if let Some(ret_cap) = sig.ret_cap.clone() {
                    self.present = true;
                    return ExprCap {
                        call_return_cap: Some(ret_cap),
                        ..ExprCap::default()
                    };
                }
                return ExprCap::default();
            }
        }
        self.walk_expr(callee);
        for arg in args.iter() {
            if let Some((name, is_move, ident_span)) = self.direct_cap_value(arg) {
                self.partial = true;
                if is_move {
                    self.check_live(&name, &ident_span, Access::Consume(ConsumeKind::Move));
                } else {
                    self.check_live(&name, &ident_span, Access::Read);
                }
            } else {
                self.walk_expr(arg);
            }
        }
        ExprCap::default()
    }

    fn walk_named_args(&mut self, args: &[Expr], sig: &FnSig) {
        let effective: Vec<&ParamSig> = sig
            .params
            .iter()
            .filter(|p| !(p.modifier == Some(ParamMod::Grant) && p.cap_name.is_some()))
            .collect();
        for (index, arg) in args.iter().enumerate() {
            let param_move = effective
                .get(index)
                .map(|p| p.modifier == Some(ParamMod::Move))
                .unwrap_or(false);
            if let Some((name, is_move, ident_span)) = self.direct_cap_value(arg) {
                if is_move || param_move {
                    self.check_live(&name, &ident_span, Access::Consume(ConsumeKind::Move));
                } else {
                    self.check_live(&name, &ident_span, Access::Read);
                }
            } else {
                self.walk_expr(arg);
            }
        }
    }

    fn check_call_privilege(&mut self, callee_name: &str, sig: &FnSig, span: &Span) {
        for effect in sig.effects.iter() {
            let Some(class) = effect_class(effect) else {
                continue;
            };
            let available = self.bindings.values().any(|b| {
                b.class.as_deref() == Some(class)
                    && !b.consumed
                    && self.active_scopes.contains(&b.origin_scope)
            });
            if !available {
                self.diags.push(diag::make_in(
                    diag::C_CAP_ABSENT,
                    diag::CAT_CAPABILITY,
                    span,
                    vec![format!(
                        "a capability of class {} on the call path of fn {}",
                        class, self.fn_name
                    )],
                    format!(
                        "call to {} requires effect {} (capability class {}) but no capability of that class is on the call path",
                        callee_name, effect, class
                    ),
                    vec![
                        "there is no ambient authority: a privileged operation requires a capability value present on the call path and declared in the callee signature".to_string(),
                    ],
                    Vec::new(),
                ));
            }
        }
        // Static capability-rights rule: a callee whose grant capability
        // parameter declares `requires RIGHT, ...` may only be called when the
        // caller's live capability binding for that capability holds every
        // required right. An attenuated read-only binding can therefore not be
        // passed to an operation that requires `write` or `call`
        // (THEMIS-LANG-LDS-001 section 8.2; CAP-RIGHT-ABSENT).
        for param in sig.params.iter() {
            if param.modifier != Some(ParamMod::Grant) || param.requires.is_empty() {
                continue;
            }
            let Some(cap_name) = param.cap_name.as_deref() else {
                continue;
            };
            let live: Vec<&Binding> = self
                .bindings
                .values()
                .filter(|b| {
                    !b.consumed
                        && self.active_scopes.contains(&b.origin_scope)
                        && b.cap_name == cap_name
                })
                .collect();
            let live: Vec<&Binding> = if live.is_empty() {
                let class = self.ctx.class_of(cap_name);
                self.bindings
                    .values()
                    .filter(|b| {
                        !b.consumed
                            && self.active_scopes.contains(&b.origin_scope)
                            && b.class == class
                    })
                    .collect()
            } else {
                live
            };
            if live.is_empty() {
                // No capability of this capability/class on the call path:
                // the effect inclusion rule above reports CAP-ABSENT.
                continue;
            }
            let holds_all = |binding: &&Binding| {
                param
                    .requires
                    .iter()
                    .all(|right| binding.rights.contains(right))
            };
            if live.iter().any(holds_all) {
                continue;
            }
            let best = live
                .iter()
                .max_by_key(|binding| {
                    param
                        .requires
                        .iter()
                        .filter(|right| binding.rights.contains(right.as_str()))
                        .count()
                })
                .expect("live is non-empty");
            let missing: Vec<String> = param
                .requires
                .iter()
                .filter(|right| !best.rights.contains(right.as_str()))
                .cloned()
                .collect();
            let held = canonical_rights(&best.rights);
            let held_text = if held.is_empty() {
                "no rights".to_string()
            } else {
                held.join(", ")
            };
            self.diags.push(diag::make_in(
                diag::C_CAP_RIGHT_ABSENT,
                diag::CAT_CAPABILITY,
                span,
                vec![format!(
                    "a capability `{}` on the call path holding the required right(s) {}",
                    cap_name,
                    param.requires.join(", ")
                )],
                format!(
                    "call to {} requires right(s) {} on capability {} but the available capability `{}` holds only {}",
                    callee_name,
                    missing.join(", "),
                    cap_name,
                    best.name,
                    held_text
                ),
                vec![
                    "a capability value holds only the rights it was granted or attenuated to; an operation whose grant parameter requires a right the value does not hold is rejected statically".to_string(),
                ],
                Vec::new(),
            ));
        }
    }

    fn handle_attenuate(&mut self, expr: &Expr, parent_ident: &Ident, rights: &[Right]) -> ExprCap {
        let parent_name = parent_ident.name.clone();
        let Some(parent) = self.bindings.get(&parent_name).cloned() else {
            return ExprCap::default();
        };
        self.present = true;
        if !self.active_scopes.contains(&parent.origin_scope) {
            self.emit_scope_escape(
                &expr.span,
                format!(
                    "attenuate parent `{}` was revoked with its scope",
                    parent_name
                ),
            );
        } else if parent.consumed {
            match parent.consume_kind {
                Some(ConsumeKind::Move) => {
                    self.emit_use_after_move(
                        &expr.span,
                        format!("attenuate of moved capability `{}`", parent_name),
                    );
                }
                _ => {
                    self.emit_duplicate_attenuate(
                        &expr.span,
                        format!("attenuate of already-consumed capability `{}`", parent_name),
                    );
                }
            }
        } else if parent.used {
            self.emit_duplicate_attenuate(
                &expr.span,
                format!("attenuate of already-consumed capability `{}`", parent_name),
            );
        }

        if let Some(class) = parent.class.as_deref() {
            if is_non_attenuable_class(class) {
                self.diags.push(diag::make_in(
                    diag::C_CAP_DERIVED_NON_ATTENUABLE,
                    diag::CAT_CAPABILITY,
                    &expr.span,
                    vec![
                        "a root grant of a non-attenuable class used only as a root (no derivation)"
                            .to_string(),
                    ],
                    format!(
                        "attenuate {} of non-attenuable capability class {}",
                        parent_ident.name, class
                    ),
                    vec![
                        "process_control, ffi and device authority is granted only as non-attenuable root grants".to_string(),
                    ],
                    Vec::new(),
                ));
            }
        }

        let requested: BTreeSet<String> = rights
            .iter()
            .map(|right| right.as_str().to_string())
            .collect();
        for right in rights.iter() {
            let right = right.as_str();
            if !parent.rights.contains(right) {
                self.diags.push(diag::make_in(
                    diag::C_CAP_RIGHTS_WIDEN,
                    diag::CAT_CAPABILITY,
                    &expr.span,
                    vec![format!(
                        "rights subset of parent `{}` holding {}",
                        parent.name,
                        canonical_rights(&parent.rights).join(", ")
                    )],
                    format!(
                        "attenuate requests right `{}` not held by parent `{}`",
                        right, parent.name
                    ),
                    vec![
                        "attenuation mints a capability whose rights are a subset of the parent's rights; no right may be added at any derivation step".to_string(),
                    ],
                    Vec::new(),
                ));
            }
        }

        if let Some(bm) = self.bindings.get_mut(&parent_name) {
            bm.consumed = true;
            bm.consume_kind = Some(ConsumeKind::Attenuate);
            bm.used = true;
        }

        let origin_scope = self.current_scope();
        let requested_vec = canonical_rights(&requested);
        self.attenuations.push(AttenInfo {
            fn_key: self.fn_key,
            span: expr.span.clone(),
            parent: parent_name.clone(),
            capability: parent.cap_name.clone(),
            rights: requested_vec,
            parent_chain: parent.chain.clone(),
            root_boundary: parent.root_boundary.clone(),
        });
        let derived = Derived {
            cap_name: parent.cap_name.clone(),
            class: parent.class.clone(),
            rights: requested,
            parent: parent_name,
            parent_chain: parent.chain.clone(),
            root_boundary: parent.root_boundary.clone(),
            origin_scope,
        };
        ExprCap {
            derived: Some(derived),
            ..ExprCap::default()
        }
    }
}

fn merge_bindings(
    left: &HashMap<String, Binding>,
    right: &HashMap<String, Binding>,
) -> HashMap<String, Binding> {
    let mut merged = left.clone();
    for (name, left_b) in left.iter() {
        if let Some(right_b) = right.get(name) {
            if let Some(target) = merged.get_mut(name) {
                target.consumed = left_b.consumed || right_b.consumed;
                target.consume_kind = left_b.consume_kind.or(right_b.consume_kind);
                target.used = left_b.used || right_b.used;
                target.leak_reported = left_b.leak_reported || right_b.leak_reported;
            }
        }
    }
    merged
}

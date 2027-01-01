// SPDX-License-Identifier: Apache-2.0

//! Region and arena escape checking (Stage B WP-07b, O-06) for LDS 6.4 with
//! the `RGN-*` registry codes (registry version 0.0.4, schema 1.2).
//!
//! Scope decisions (smallest complete model, recorded for review):
//! - Every allocating operation must be lexically inside a `region` or `arena`
//!   block and use that block's declared allocator value; the allocator value
//!   itself must be a declared allocator binding (an `allocator` parameter, a
//!   parameter typed `Allocator`, or an `Allocator`-typed `let` binding).
//! - A value's origin region is tracked syntactically: parameters borrowing in
//!   a region name it, region parameters name themselves, `borrow r e` has
//!   region `r`, `alloc` has the innermost block handle, and move/paren/atomic
//!   propagate. Field reads produce a copy/field and do not carry the record's
//!   region. `if`/`match` merge only when every branch has the same region;
//!   tuples, arrays and record literals merge only when every element has the
//!   same region (so a returned record of a block borrow is an escape while a
//!   record of non-borrowing values is not).
//! - Escape forms checked: storing a block-region value into a `borrow static`
//!   binding, assigning it into a binding declared outside the owning block or
//!   with a `borrow static` annotation, returning it past the block, and
//!   passing it to a callee region parameter that is an outer region of the
//!   caller (a caller lifetime/region parameter, `static`, or another
//!   enclosing block handle).
//! - `RGN-RELEASE-LIVE-VALUE` and `RGN-GENERATION-EXPIRED` are reserved in the
//!   registry for the reachability release gate (D-30); this checker does not
//!   emit them (no release operation exists in this syntax).

use std::collections::{HashMap, HashSet};

use themis_parser::{
    Diagnostic, Exportable, Expr, ExprKind, FnDecl, Ident, ImplDecl, Item, Module, Param, ParamMod,
    Pattern, Prim, Span, Stmt, Type,
};

use crate::{borrow, diag};

pub(crate) const CAT_REGION: &str = "region";

#[derive(Clone, Default)]
struct FnRegionSig {
    regions: Vec<String>,
}

fn fn_regions(f: &FnDecl, inherited: &[String]) -> Vec<String> {
    let mut regions: Vec<String> = inherited.to_vec();
    for param in f.lifetime_params.iter() {
        regions.push(param.name.name.clone());
    }
    for param in f.params.iter() {
        if param.modifier == Some(ParamMod::Region) {
            regions.push(param.name.name.clone());
        }
        let mut borrows = Vec::new();
        borrow::borrow_regions(&param.ty, &mut borrows);
        for (name, _) in borrows {
            regions.push(name);
        }
    }
    regions
}

fn collect_sigs(module: &Module) -> HashMap<String, FnRegionSig> {
    let mut sigs: HashMap<String, FnRegionSig> = HashMap::new();
    let mut items: Vec<&Item> = module.items.iter().collect();
    while let Some(item) = items.pop() {
        match item {
            Item::LowLevel { items: inner, .. } => {
                for i in inner {
                    items.push(i);
                }
            }
            Item::Fn(f) => {
                sigs.insert(
                    f.name.name.clone(),
                    FnRegionSig {
                        regions: fn_regions(f, &[]),
                    },
                );
            }
            Item::Export(e) => {
                if let Exportable::Fn(f) = &e.declaration {
                    sigs.insert(
                        f.name.name.clone(),
                        FnRegionSig {
                            regions: fn_regions(f, &[]),
                        },
                    );
                }
            }
            Item::Impl(decl) => {
                let inherited: Vec<String> = decl
                    .lifetime_params
                    .iter()
                    .map(|p| p.name.name.clone())
                    .collect();
                for method in decl.items.iter() {
                    sigs.insert(
                        method.name.name.clone(),
                        FnRegionSig {
                            regions: fn_regions(method, &inherited),
                        },
                    );
                }
            }
            _ => {}
        }
    }
    sigs
}

pub(crate) fn check_module(module: &Module) -> Vec<Diagnostic> {
    let sigs = collect_sigs(module);
    let mut diags: Vec<Diagnostic> = Vec::new();
    check_items(&module.items, &sigs, &mut diags);
    diags
}

fn check_items(items: &[Item], sigs: &HashMap<String, FnRegionSig>, diags: &mut Vec<Diagnostic>) {
    for item in items {
        match item {
            Item::LowLevel { items: inner, .. } => check_items(inner, sigs, diags),
            Item::Fn(f) => check_fn(f, &[], sigs, diags),
            Item::Export(e) => {
                if let Exportable::Fn(f) = &e.declaration {
                    check_fn(f, &[], sigs, diags);
                }
            }
            Item::Impl(decl) => check_impl(decl, sigs, diags),
            _ => {}
        }
    }
}

fn check_impl(decl: &ImplDecl, sigs: &HashMap<String, FnRegionSig>, diags: &mut Vec<Diagnostic>) {
    let inherited: Vec<String> = decl
        .lifetime_params
        .iter()
        .map(|p| p.name.name.clone())
        .collect();
    for method in decl.items.iter() {
        check_fn(method, &inherited, sigs, diags);
    }
}

fn check_fn(
    f: &FnDecl,
    inherited: &[String],
    sigs: &HashMap<String, FnRegionSig>,
    diags: &mut Vec<Diagnostic>,
) {
    let mut lifetimes: Vec<String> = inherited.to_vec();
    lifetimes.extend(f.lifetime_params.iter().map(|p| p.name.name.clone()));
    let mut ctx = FnCtx {
        sigs,
        lifetimes,
        region_params: Vec::new(),
        allocators: HashSet::new(),
        blocks: Vec::new(),
        scopes: vec![HashMap::new()],
        diags: Vec::new(),
    };
    for param in f.params.iter() {
        ctx.declare_param(param);
    }
    ctx.walk_stmts(&f.body);
    diags.extend(ctx.diags);
}

#[derive(Clone)]
struct Block {
    handle: String,
    alloc: String,
    #[allow(dead_code)]
    arena: bool,
    depth: usize,
}

#[derive(Clone)]
struct BindingInfo {
    origin: Option<String>,
    static_borrow: bool,
    decl_depth: usize,
}

struct FnCtx<'a> {
    sigs: &'a HashMap<String, FnRegionSig>,
    lifetimes: Vec<String>,
    region_params: Vec<String>,
    allocators: HashSet<String>,
    blocks: Vec<Block>,
    scopes: Vec<HashMap<String, BindingInfo>>,
    diags: Vec<Diagnostic>,
}

fn type_region_info(ty: &Type) -> (Option<String>, bool) {
    let mut regions = Vec::new();
    borrow::borrow_regions(ty, &mut regions);
    let first = regions.first().map(|(name, _)| name.clone());
    let static_borrow = regions.iter().any(|(name, _)| name == "static");
    (first, static_borrow)
}

fn merge_same(a: Option<String>, b: Option<String>) -> Option<String> {
    if a.is_some() && a == b {
        a
    } else {
        None
    }
}

impl<'a> FnCtx<'a> {
    fn emit_escape(&mut self, span: &Span, actual: String, constraint: String) {
        self.diags.push(diag::make_in(
            diag::C_RGN_ESCAPE,
            CAT_REGION,
            span,
            vec![
                "a value does not escape the region or arena block that owns its allocation"
                    .to_string(),
            ],
            actual,
            vec![constraint],
            Vec::new(),
        ));
    }

    fn emit_allocator_mismatch(
        &mut self,
        span: &Span,
        expected: String,
        actual: String,
        constraint: String,
    ) {
        self.diags.push(diag::make_in(
            diag::C_RGN_ALLOCATOR_MISMATCH,
            CAT_REGION,
            span,
            vec![expected],
            actual,
            vec![constraint],
            Vec::new(),
        ));
    }

    fn declare_binding(&mut self, name: &str, info: BindingInfo) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), info);
        }
    }

    fn lookup_binding(&self, name: &str) -> Option<BindingInfo> {
        for scope in self.scopes.iter().rev() {
            if let Some(info) = scope.get(name) {
                return Some(info.clone());
            }
        }
        None
    }

    fn set_binding_origin(&mut self, name: &str, origin: Option<String>) {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(info) = scope.get_mut(name) {
                info.origin = origin;
                return;
            }
        }
    }

    fn declare_pattern(&mut self, pattern: &Pattern) {
        match pattern {
            Pattern::Ident { name } => {
                if name.name != "none" {
                    let info = BindingInfo {
                        origin: None,
                        static_borrow: false,
                        decl_depth: self.blocks.len(),
                    };
                    self.declare_binding(&name.name, info);
                }
            }
            Pattern::Variant { payload, .. } => {
                for inner in payload {
                    self.declare_pattern(inner);
                }
            }
            Pattern::Record { fields, .. } => {
                for field in fields {
                    self.declare_pattern(&field.pattern);
                }
            }
            Pattern::Wildcard { .. }
            | Pattern::Int { .. }
            | Pattern::String { .. }
            | Pattern::Bool { .. } => {}
        }
    }

    fn declare_param(&mut self, param: &Param) {
        if param.modifier == Some(ParamMod::Allocator)
            || matches!(
                param.ty,
                Type::Prim {
                    kind: Prim::Allocator,
                    ..
                }
            )
        {
            self.allocators.insert(param.name.name.clone());
        }
        if param.modifier == Some(ParamMod::Region) {
            self.region_params.push(param.name.name.clone());
        }
        let (borrow_region, static_borrow) = type_region_info(&param.ty);
        let origin = if param.modifier == Some(ParamMod::Region) {
            Some(param.name.name.clone())
        } else {
            borrow_region
        };
        self.declare_binding(
            &param.name.name,
            BindingInfo {
                origin,
                static_borrow,
                decl_depth: self.blocks.len(),
            },
        );
    }

    fn active_block(&self, handle: &str) -> Option<Block> {
        self.blocks
            .iter()
            .rev()
            .find(|block| block.handle == handle)
            .cloned()
    }

    fn is_active_block(&self, handle: &str) -> bool {
        self.active_block(handle).is_some()
    }

    fn walk_stmts(&mut self, stmts: &[Stmt]) {
        self.scopes.push(HashMap::new());
        for stmt in stmts.iter() {
            self.walk_stmt(stmt);
        }
        self.scopes.pop();
    }

    fn walk_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Let {
                name,
                ty,
                value,
                span,
                ..
            } => {
                let value_region = self.walk_expr(value);
                let (annotation_region, static_borrow) = match ty {
                    Some(annotation) => type_region_info(annotation),
                    None => (None, false),
                };
                if static_borrow {
                    if let Some(region) = &value_region {
                        if self.is_active_block(region) {
                            self.emit_escape(
                                span,
                                format!(
                                    "value borrowing region `{}` escapes into module-static binding `{}`",
                                    region, name.name
                                ),
                                "a value borrowing an active region block cannot be stored in `borrow static` storage".to_string(),
                            );
                        }
                    }
                }
                if let Some(Type::Prim {
                    kind: Prim::Allocator,
                    ..
                }) = ty
                {
                    self.allocators.insert(name.name.clone());
                }
                let origin = value_region.or(annotation_region);
                self.declare_binding(
                    &name.name,
                    BindingInfo {
                        origin,
                        static_borrow,
                        decl_depth: self.blocks.len(),
                    },
                );
            }
            Stmt::Assign {
                target,
                value,
                span,
            } => {
                let value_region = self.walk_expr(value);
                if let Some(first) = target.parts.first() {
                    let root = first.name.clone();
                    if let Some(binding) = self.lookup_binding(&root) {
                        if let Some(region) = &value_region {
                            if let Some(block) = self.active_block(region) {
                                if binding.decl_depth < block.depth || binding.static_borrow {
                                    self.emit_escape(
                                        span,
                                        format!(
                                            "value borrowing region `{}` escapes region block into outer binding `{}`",
                                            region, root
                                        ),
                                        "a value borrowing a region block cannot be assigned to storage declared outside that block or with a `borrow static` annotation".to_string(),
                                    );
                                }
                            }
                        }
                    }
                    self.set_binding_origin(&root, value_region);
                }
            }
            Stmt::Ret { value, .. } => {
                let value_region = self.walk_expr(value);
                if let Some(region) = value_region {
                    if self.is_active_block(&region) {
                        self.emit_escape(
                            &value.span,
                            format!(
                                "returning value borrowing region `{}` escapes past region block",
                                region
                            ),
                            "a value borrowing an active region block cannot be returned past the block boundary".to_string(),
                        );
                    }
                }
            }
            Stmt::Expr { expr, .. } => {
                self.walk_expr(expr);
            }
            Stmt::Scope { body, .. }
            | Stmt::Task { body, .. }
            | Stmt::DetachedTask { body, .. } => self.walk_stmts(body),
            Stmt::Region {
                name,
                alloc,
                arena,
                body,
                ..
            } => {
                if !self.allocators.contains(&alloc.name) {
                    self.emit_allocator_mismatch(
                        &alloc.span,
                        "a declared allocator value (allocator parameter or Allocator-typed binding)"
                            .to_string(),
                        format!(
                            "region {} allocator `{}` is not declared",
                            name.name, alloc.name
                        ),
                        "a region or arena block requires an allocator parameter or Allocator-typed binding".to_string(),
                    );
                }
                let depth = self.blocks.len() + 1;
                self.blocks.push(Block {
                    handle: name.name.clone(),
                    alloc: alloc.name.clone(),
                    arena: *arena,
                    depth,
                });
                self.walk_stmts(body);
                self.blocks.pop();
            }
            Stmt::Checkpoint { .. } | Stmt::Load { .. } | Stmt::Unload { .. } => {}
        }
    }

    fn check_alloc(&mut self, expr: &Expr, allocator: &Ident) -> Option<String> {
        let innermost = self.blocks.last().cloned();
        let declared = self.allocators.contains(&allocator.name);
        if !declared {
            self.emit_allocator_mismatch(
                &expr.span,
                "a declared allocator value (allocator parameter or Allocator-typed binding)"
                    .to_string(),
                format!(
                    "allocating operation uses allocator `{}` which is not a declared allocator binding",
                    allocator.name
                ),
                "allocating operation requires an explicit declared allocator value".to_string(),
            );
        } else if let Some(block) = &innermost {
            if allocator.name != block.alloc {
                self.emit_allocator_mismatch(
                    &expr.span,
                    format!(
                        "allocation in region `{}` uses its declared allocator `{}`",
                        block.handle, block.alloc
                    ),
                    format!(
                        "allocating operation in region {} uses allocator `{}` instead of declared allocator `{}`",
                        block.handle, allocator.name, block.alloc
                    ),
                    "every allocating operation in a region block uses that block's explicit allocator".to_string(),
                );
            }
        } else {
            self.emit_allocator_mismatch(
                &expr.span,
                "an allocation inside a lexically enclosing region or arena block".to_string(),
                format!(
                    "allocating operation outside any region block uses allocator `{}`",
                    allocator.name
                ),
                "allocating operations are lexically scoped to a region or arena block".to_string(),
            );
        }
        innermost.map(|block| block.handle)
    }

    fn walk_merge(&mut self, exprs: &[Expr]) -> Option<String> {
        let mut merged: Option<Option<String>> = None;
        for expr in exprs {
            let region = self.walk_expr(expr);
            merged = Some(match merged {
                None => region,
                Some(prev) => merge_same(prev, region),
            });
        }
        merged.flatten()
    }

    fn check_call_regions(
        &mut self,
        callee_name: &str,
        arg_regions: &[Option<String>],
        span: &Span,
    ) {
        let Some(sig) = self.sigs.get(callee_name).cloned() else {
            return;
        };
        if sig.regions.is_empty() {
            return;
        }
        for arg_region in arg_regions.iter().flatten() {
            if !self.is_active_block(arg_region) {
                continue;
            }
            for param_region in sig.regions.iter() {
                if param_region == arg_region {
                    continue;
                }
                let outer = param_region == "static"
                    || self.lifetimes.iter().any(|name| name == param_region)
                    || self.region_params.iter().any(|name| name == param_region)
                    || self
                        .blocks
                        .iter()
                        .any(|block| &block.handle == param_region);
                if outer {
                    self.emit_escape(
                        span,
                        format!(
                            "argument borrowing region `{}` is passed to outer region parameter `{}` of fn `{}`",
                            arg_region, param_region, callee_name
                        ),
                        "a value borrowing a region block cannot be passed to a callee parameter in an outer or static region".to_string(),
                    );
                    return;
                }
            }
        }
    }

    fn walk_expr(&mut self, expr: &Expr) -> Option<String> {
        match &expr.kind {
            ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::String { .. }
            | ExprKind::Bool(_)
            | ExprKind::Unit => None,
            ExprKind::Ident(id) => self.lookup_binding(&id.name).and_then(|b| b.origin),
            ExprKind::BinOp { lhs, rhs, .. } => {
                self.walk_expr(lhs);
                self.walk_expr(rhs);
                None
            }
            ExprKind::Not { expr: inner } => {
                self.walk_expr(inner);
                None
            }
            ExprKind::Move { expr: inner } => self.walk_expr(inner),
            ExprKind::Paren { inner } => self.walk_expr(inner),
            ExprKind::Borrow { region, target, .. } => {
                self.walk_expr(target);
                Some(region.name.clone())
            }
            ExprKind::Alloc { allocator, .. } => self.check_alloc(expr, allocator),
            ExprKind::Field { base, .. } => {
                self.walk_expr(base);
                None
            }
            ExprKind::Atomic { inner } => self.walk_expr(inner),
            ExprKind::Load { .. } => None,
            ExprKind::Store { value, .. } => {
                self.walk_expr(value);
                None
            }
            ExprKind::Cas {
                expected, desired, ..
            } => {
                self.walk_expr(expected);
                self.walk_expr(desired);
                None
            }
            ExprKind::Tuple(elems) | ExprKind::ArrayLit(elems) => self.walk_merge(elems),
            ExprKind::RecordLit(fields) => {
                let mut merged: Option<Option<String>> = None;
                for field in fields {
                    let region = self.walk_expr(&field.value);
                    merged = Some(match merged {
                        None => region,
                        Some(prev) => merge_same(prev, region),
                    });
                }
                merged.flatten()
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.walk_expr(cond);
                let then_region = self.walk_expr(then_branch);
                let else_region = self.walk_expr(else_branch);
                merge_same(then_region, else_region)
            }
            ExprKind::Match { scrutinee, arms } => {
                self.walk_expr(scrutinee);
                let mut merged: Option<Option<String>> = None;
                for arm in arms {
                    self.scopes.push(HashMap::new());
                    self.declare_pattern(&arm.pattern);
                    let region = self.walk_expr(&arm.body);
                    self.scopes.pop();
                    merged = Some(match merged {
                        None => region,
                        Some(prev) => merge_same(prev, region),
                    });
                }
                merged.flatten()
            }
            ExprKind::Call { callee, args } => {
                self.walk_expr(callee);
                let mut arg_regions = Vec::new();
                for arg in args {
                    arg_regions.push(self.walk_expr(arg));
                }
                if let ExprKind::Ident(name) = &callee.kind {
                    if let Some(sig) = crate::builtins::lookup(&name.name) {
                        if let Some(index) = sig.allocator_param {
                            match args.get(index).map(|arg| &arg.kind) {
                                Some(ExprKind::Ident(alloc)) => {
                                    let _ = self.check_alloc(expr, alloc);
                                }
                                _ => self.emit_allocator_mismatch(
                                    &expr.span,
                                    "an explicit allocator identifier argument in a lexical region or arena block".to_string(),
                                    format!(
                                        "{} call without an explicit allocator identifier argument",
                                        name.name
                                    ),
                                    "the allocating predeclared functions take the allocator value as an explicit argument (DR-LDS-O06)".to_string(),
                                ),
                            }
                        }
                    }
                    self.check_call_regions(&name.name, &arg_regions, &expr.span);
                }
                None
            }
            ExprKind::Dispatch { name, args } => {
                let mut arg_regions = Vec::new();
                for arg in args {
                    arg_regions.push(self.walk_expr(arg));
                }
                self.check_call_regions(&name.name, &arg_regions, &expr.span);
                None
            }
            ExprKind::Declassify { expr: inner } => self.walk_expr(inner),
            ExprKind::Handler { body, clauses } => {
                self.walk_expr(body);
                for clause in clauses {
                    match clause {
                        themis_parser::HandlerClause::Return { body, .. } => {
                            self.walk_expr(body);
                        }
                        themis_parser::HandlerClause::Op { params, body, .. } => {
                            self.scopes.push(HashMap::new());
                            for param in params {
                                self.declare_binding(
                                    &param.name,
                                    BindingInfo {
                                        origin: None,
                                        static_borrow: false,
                                        decl_depth: self.scopes.len(),
                                    },
                                );
                            }
                            self.walk_expr(body);
                            self.scopes.pop();
                        }
                    }
                }
                None
            }
            ExprKind::Perform { args, .. } => {
                for arg in args {
                    self.walk_expr(arg);
                }
                None
            }
            ExprKind::Resume { value } => self.walk_expr(value),
        }
    }
}

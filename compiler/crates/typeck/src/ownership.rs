// SPDX-License-Identifier: Apache-2.0

//! Ownership, move, linear-resource and borrow/aliasing checking (Stage B
//! WP-07a) for LDS 6.2 and DR-LDS-O05 with the `OWN-*` / `BRW-*` registry
//! codes (registry version 0.0.4, schema 1.2).
//!
//! Scope decisions (smallest complete model, recorded for review):
//! - Moves are explicit: a value is moved only by `move p`, by returning a
//!   place, or by passing a place to a `move` parameter. A plain read of a
//!   binding is not a move.
//! - Field-level moves are tracked for one level of record fields: moving
//!   `x.f` marks `f` moved, a later whole use of `x` or a use of `x.f` is
//!   `OWN-USE-AFTER-MOVE`, other fields of `x` stay usable. Reassignment of the
//!   whole place (or of the moved field) restores it.
//! - A linear binding (`linear T` parameter or `let` annotation, or a `let`
//!   whose value is a moved/read linear place) may be used exactly once and is
//!   consumed by `move`, by `ret`, or by a `move` parameter. Any second use is
//!   `OWN-LINEAR-DUPLICATE`; an unconsumed linear binding at normal return or
//!   when its scope ends is `OWN-LINEAR-LEAK`; overwriting a live linear
//!   binding is `OWN-LINEAR-LEAK` (the old value is dropped). A linear value
//!   that is in scope is never silently dropped: this is the linear
//!   consume-once obligation.
//! - Aliasing model: the module header always declares `tree_borrows` (the
//!   parser accepts no other value). The implemented subset is: a borrow is
//!   live from its creation to its last syntactic use of the binding variable
//!   in the enclosing block; a borrow that is never referenced again dies at
//!   its `let`. Shared+shared overlaps are allowed; mutable+mutable and
//!   shared+mutable overlaps are `BRW-MUTABLE-ALIAS`; a shared creation or a
//!   read while a mutable borrow is live is `BRW-ALIASING-VIOLATION`; moving a
//!   borrowed value is `OWN-MOVE-OF-BORROWED`; assigning a borrowed value is
//!   `BRW-ALIASING-VIOLATION`. Full NLL dataflow and interior mutability are
//!   intentionally omitted.
//! - Creating a reference whose lifetime is a declared function lifetime
//!   parameter or `static` to `let`-local storage is invalid reference
//!   creation / dangling (`BRW-DANGLING-REFERENCE`), unless the lifetime name
//!   is also the enclosing region block handle (region escape is owned by the
//!   region checker). A reference with an undeclared lifetime name is
//!   `BRW-LIFETIME-MISMATCH`.
//! - Returning a reference to local storage is `BRW-DANGLING-REFERENCE`;
//!   returning a reference whose lifetime differs from the declared output
//!   lifetime is `BRW-LIFETIME-MISMATCH`.
//! - Control flow: `if`/`match` branches are walked on a copy of the state and
//!   merged; a value moved or consumed on only one path is moved/partly
//!   consumed at the merge (conservative). Per-path leak beyond this merge is
//!   not analysed; after a `ret` the remaining statements of that path are
//!   still walked (unreachable code is not pruned).
//! - `OWN-UNINITIALIZED-USE` is reserved in the registry for use before
//!   initialization; V1 has no uninitialized `let` binding, so this checker
//!   does not emit it. Uses of a moved binding are `OWN-USE-AFTER-MOVE`.

use std::collections::{BTreeSet, HashMap};

use themis_parser::{
    Diagnostic, Exportable, Expr, ExprKind, FnDecl, Ident, ImplDecl, Item, LValue, Module, Param,
    ParamMod, Pattern, Span, Stmt, Type,
};

use crate::borrow;
use crate::diag;

pub(crate) const C_OWN_USE_AFTER_MOVE: &str = diag::C_OWN_USE_AFTER_MOVE;
pub(crate) const C_OWN_MOVE_OF_BORROWED: &str = diag::C_OWN_MOVE_OF_BORROWED;
pub(crate) const C_OWN_LINEAR_DUPLICATE: &str = diag::C_OWN_LINEAR_DUPLICATE;
pub(crate) const C_OWN_LINEAR_LEAK: &str = diag::C_OWN_LINEAR_LEAK;
#[allow(dead_code)]
pub(crate) const C_OWN_UNINITIALIZED_USE: &str = diag::C_OWN_UNINITIALIZED_USE;

pub(crate) const CAT_OWNERSHIP: &str = "ownership";

#[derive(Clone)]
struct FnSig {
    params: Vec<(bool, Type)>,
    #[allow(dead_code)]
    ret: Type,
}

fn collect_sigs(module: &Module) -> HashMap<String, FnSig> {
    let mut sigs: HashMap<String, FnSig> = HashMap::new();
    let mut items: Vec<&Item> = module.items.iter().collect();
    while let Some(item) = items.pop() {
        match item {
            Item::LowLevel { items: inner, .. } => {
                for i in inner {
                    items.push(i);
                }
            }
            Item::Fn(f) => {
                sigs.insert(f.name.name.clone(), fn_sig(f));
            }
            Item::Export(e) => {
                if let Exportable::Fn(f) = &e.declaration {
                    sigs.insert(f.name.name.clone(), fn_sig(f));
                }
            }
            _ => {}
        }
    }
    sigs
}

fn fn_sig(f: &FnDecl) -> FnSig {
    FnSig {
        params: f
            .params
            .iter()
            .map(|p| (matches!(p.modifier, Some(ParamMod::Move)), p.ty.clone()))
            .collect(),
        ret: f.ret.clone(),
    }
}

/// Entry point: run all ownership, move, linear, borrow and lifetime checks
/// for one module after ordinary type checking.
pub(crate) fn check_module(module: &Module) -> Vec<Diagnostic> {
    let sigs = collect_sigs(module);
    let mut diags: Vec<Diagnostic> = Vec::new();
    check_items(&module.items, &sigs, &mut diags);
    diags
}

fn check_items(items: &[Item], sigs: &HashMap<String, FnSig>, diags: &mut Vec<Diagnostic>) {
    for item in items {
        match item {
            Item::LowLevel { items: inner, .. } => check_items(inner, sigs, diags),
            Item::Fn(f) => {
                diags.extend(borrow::check_fn_decl(f, &[], false));
                check_fn_body(f, &[], sigs, diags);
            }
            Item::Export(e) => {
                if let Exportable::Fn(f) = &e.declaration {
                    diags.extend(borrow::check_fn_decl(f, &[], false));
                    check_fn_body(f, &[], sigs, diags);
                }
            }
            Item::Record(r) => {
                let declared = borrow::lifetime_names(&r.lifetime_params);
                let tys: Vec<&Type> = r.fields.iter().map(|f| &f.ty).collect();
                diags.extend(borrow::check_declared_type_lifetimes(
                    "record",
                    &r.name.name,
                    &declared,
                    &tys,
                ));
            }
            Item::Enum(e) => {
                let declared = borrow::lifetime_names(&e.lifetime_params);
                for variant in e.variants.iter() {
                    let tys: Vec<&Type> = variant.payload.iter().collect();
                    diags.extend(borrow::check_declared_type_lifetimes(
                        "enum variant",
                        &format!("{}::{}", e.name.name, variant.name.name),
                        &declared,
                        &tys,
                    ));
                }
            }
            Item::Trait(t) => {
                let inherited = borrow::lifetime_names(&t.lifetime_params);
                for sig in t.sigs.iter() {
                    diags.extend(borrow::check_trait_sig(sig, &inherited));
                }
            }
            Item::Impl(d) => check_impl(d, sigs, diags),
            Item::Const(_) | Item::Capability(_) | Item::Grant(_) | Item::Effect(_) => {}
        }
    }
}

fn check_impl(decl: &ImplDecl, sigs: &HashMap<String, FnSig>, diags: &mut Vec<Diagnostic>) {
    let inherited = borrow::lifetime_names(&decl.lifetime_params);
    diags.extend(borrow::check_declared_type_lifetimes(
        "impl",
        &decl.trait_name.name,
        &inherited,
        &[&decl.for_type],
    ));
    for method in decl.items.iter() {
        diags.extend(borrow::check_fn_decl(method, &inherited, true));
        check_fn_body(method, &inherited, sigs, diags);
    }
}

fn check_fn_body(
    f: &FnDecl,
    inherited: &[String],
    sigs: &HashMap<String, FnSig>,
    diags: &mut Vec<Diagnostic>,
) {
    let mut lifetimes: Vec<String> = inherited.to_vec();
    lifetimes.extend(borrow::lifetime_names(&f.lifetime_params));
    let mut ctx = FnCtx {
        fn_name: f.name.name.clone(),
        sigs,
        lifetimes,
        ret_type: f.ret.clone(),
        scopes: vec![Vec::new()],
        borrows: Vec::new(),
        rem_names: Vec::new(),
        stmt_idx: 0,
        region_blocks: Vec::new(),
        diags: Vec::new(),
    };
    for param in f.params.iter() {
        ctx.declare_param(param);
    }
    ctx.walk_block(&f.body);
    ctx.leak_check_all();
    diags.extend(ctx.diags);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Storage {
    Param,
    Local,
}

#[derive(Clone)]
struct BorrowVal {
    region: String,
    #[allow(dead_code)]
    mutable: bool,
    from_local: bool,
}

#[derive(Clone)]
struct Binding {
    name: String,
    span: Span,
    linear: bool,
    storage: Storage,
    moved: bool,
    moved_fields: Vec<String>,
    uses: u32,
    consumed: bool,
    partly_consumed: bool,
    borrow: Option<BorrowVal>,
}

#[derive(Clone)]
struct LiveBorrow {
    base: String,
    mutable: bool,
    binding: Option<String>,
    created_idx: u64,
}

#[derive(Clone, Default)]
struct ExprInfo {
    linear: bool,
    borrow: Option<BorrowVal>,
}

struct Snapshot {
    scopes: Vec<Vec<Binding>>,
    borrows: Vec<LiveBorrow>,
}

fn type_is_linear(ty: &Type) -> bool {
    matches!(ty, Type::Linear { .. })
}

fn top_borrow(ty: &Type) -> Option<(String, bool)> {
    match ty {
        Type::Borrow {
            region, mutable, ..
        } => Some((region.name.clone(), *mutable)),
        _ => None,
    }
}

fn unwrap_paren(expr: &Expr) -> &Expr {
    match &expr.kind {
        ExprKind::Paren { inner } => unwrap_paren(inner),
        _ => expr,
    }
}

/// Place path of an expression: base binding name plus the field names of a
/// field chain. Non-place expressions return `None`.
fn place_of(expr: &Expr) -> Option<(String, Vec<String>)> {
    match &expr.kind {
        ExprKind::Ident(id) => Some((id.name.clone(), Vec::new())),
        ExprKind::Field { base, field } => {
            let (root, mut parts) = place_of(base)?;
            parts.push(field.name.clone());
            Some((root, parts))
        }
        ExprKind::Paren { inner } => place_of(inner),
        _ => None,
    }
}

fn stmt_uses(stmt: &Stmt, out: &mut BTreeSet<String>) {
    match stmt {
        Stmt::Let { value, .. } => expr_uses(value, out),
        Stmt::Assign { target, value, .. } => {
            if let Some(first) = target.parts.first() {
                out.insert(first.name.clone());
            }
            expr_uses(value, out);
        }
        Stmt::Ret { value, .. } => expr_uses(value, out),
        Stmt::Scope { body, .. } | Stmt::Task { body, .. } | Stmt::Region { body, .. } => {
            for inner in body.iter() {
                stmt_uses(inner, out);
            }
        }
        Stmt::DetachedTask { body, .. } => {
            for inner in body.iter() {
                stmt_uses(inner, out);
            }
        }
        Stmt::Expr { expr, .. } => expr_uses(expr, out),
        Stmt::Checkpoint { .. } | Stmt::Load { .. } | Stmt::Unload { .. } => {}
    }
}

fn expr_uses(expr: &Expr, out: &mut BTreeSet<String>) {
    match &expr.kind {
        ExprKind::Int { .. }
        | ExprKind::Float { .. }
        | ExprKind::String { .. }
        | ExprKind::Bool(_)
        | ExprKind::Unit
        | ExprKind::Alloc { .. } => {}
        ExprKind::Ident(id) => {
            out.insert(id.name.clone());
        }
        ExprKind::BinOp { lhs, rhs, .. } => {
            expr_uses(lhs, out);
            expr_uses(rhs, out);
        }
        ExprKind::Not { expr: inner } => expr_uses(inner, out),
        ExprKind::Move { expr: inner } => expr_uses(inner, out),
        ExprKind::Borrow { target, .. } => expr_uses(target, out),
        ExprKind::Paren { inner } => expr_uses(inner, out),
        ExprKind::Tuple(elems) | ExprKind::ArrayLit(elems) => {
            for elem in elems {
                expr_uses(elem, out);
            }
        }
        ExprKind::RecordLit(fields) => {
            for field in fields {
                expr_uses(&field.value, out);
            }
        }
        ExprKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            expr_uses(cond, out);
            expr_uses(then_branch, out);
            expr_uses(else_branch, out);
        }
        ExprKind::Match { scrutinee, arms } => {
            expr_uses(scrutinee, out);
            for arm in arms {
                expr_uses(&arm.body, out);
            }
        }
        ExprKind::Atomic { inner } => expr_uses(inner, out),
        ExprKind::Load { place, .. } => {
            if let Some(first) = place.parts.first() {
                out.insert(first.name.clone());
            }
        }
        ExprKind::Store { place, value, .. } => {
            if let Some(first) = place.parts.first() {
                out.insert(first.name.clone());
            }
            expr_uses(value, out);
        }
        ExprKind::Cas {
            place,
            expected,
            desired,
            ..
        } => {
            if let Some(first) = place.parts.first() {
                out.insert(first.name.clone());
            }
            expr_uses(expected, out);
            expr_uses(desired, out);
        }
        ExprKind::Dispatch { args, .. } => {
            for arg in args {
                expr_uses(arg, out);
            }
        }
        ExprKind::Field { base, .. } => expr_uses(base, out),
        ExprKind::Call { callee, args } => {
            expr_uses(callee, out);
            for arg in args {
                expr_uses(arg, out);
            }
        }
        ExprKind::Declassify { expr: inner } => expr_uses(inner, out),
        ExprKind::Handler { body, clauses } => {
            expr_uses(body, out);
            for clause in clauses {
                match clause {
                    themis_parser::HandlerClause::Return { body, .. } => expr_uses(body, out),
                    themis_parser::HandlerClause::Op { body, .. } => expr_uses(body, out),
                }
            }
        }
        ExprKind::Perform { args, .. } => {
            for arg in args {
                expr_uses(arg, out);
            }
        }
        ExprKind::Resume { value } => expr_uses(value, out),
    }
}

fn uses_in_slice(stmts: &[Stmt]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for stmt in stmts.iter() {
        stmt_uses(stmt, &mut out);
    }
    out
}

struct FnCtx<'a> {
    fn_name: String,
    sigs: &'a HashMap<String, FnSig>,
    lifetimes: Vec<String>,
    ret_type: Type,
    scopes: Vec<Vec<Binding>>,
    borrows: Vec<LiveBorrow>,
    rem_names: Vec<BTreeSet<String>>,
    stmt_idx: u64,
    region_blocks: Vec<String>,
    diags: Vec<Diagnostic>,
}

impl<'a> FnCtx<'a> {
    fn emit_own(&mut self, code: &str, span: &Span, expected: String, actual: String, c: String) {
        self.diags.push(diag::make_in(
            code,
            CAT_OWNERSHIP,
            span,
            vec![expected],
            actual,
            vec![c],
            Vec::new(),
        ));
    }

    fn emit_brw(&mut self, code: &str, span: &Span, expected: String, actual: String, c: String) {
        self.diags.push(diag::make_in(
            code,
            borrow::CAT_BORROW,
            span,
            vec![expected],
            actual,
            vec![c],
            Vec::new(),
        ));
    }

    fn declare_param(&mut self, param: &Param) {
        let linear = type_is_linear(&param.ty);
        let borrow_val = top_borrow(&param.ty).map(|(region, mutable)| BorrowVal {
            region,
            mutable,
            from_local: false,
        });
        self.scopes[0].push(Binding {
            name: param.name.name.clone(),
            span: param.name.span.clone(),
            linear,
            storage: Storage::Param,
            moved: false,
            moved_fields: Vec::new(),
            uses: 0,
            consumed: false,
            partly_consumed: false,
            borrow: borrow_val,
        });
    }

    fn lookup(&self, name: &str) -> Option<Binding> {
        for scope in self.scopes.iter().rev() {
            if let Some(b) = scope.iter().find(|b| b.name == name) {
                return Some(b.clone());
            }
        }
        None
    }

    fn binding_mut(&mut self, name: &str) -> Option<&mut Binding> {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(b) = scope.iter_mut().find(|b| b.name == name) {
                return Some(b);
            }
        }
        None
    }

    fn declare(&mut self, binding: Binding) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.push(binding);
        }
    }

    fn region_in_scope(&self, name: &str) -> bool {
        name == "static"
            || self.lifetimes.iter().any(|l| l == name)
            || self.region_blocks.iter().any(|r| r == name)
    }

    fn borrow_live(&self, b: &LiveBorrow) -> bool {
        if b.created_idx == self.stmt_idx {
            return true;
        }
        match &b.binding {
            None => false,
            Some(name) => self.rem_names.iter().any(|set| set.contains(name)),
        }
    }

    fn live_borrows_for(&self, base: &str) -> Vec<LiveBorrow> {
        self.borrows
            .iter()
            .filter(|b| b.base == base && self.borrow_live(b))
            .cloned()
            .collect()
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            scopes: self.scopes.clone(),
            borrows: self.borrows.clone(),
        }
    }

    fn restore(&mut self, snap: &Snapshot) {
        self.scopes = snap.scopes.clone();
        self.borrows = snap.borrows.clone();
    }

    fn merge_scopes(&mut self, a: &[Vec<Binding>], b: &[Vec<Binding>]) {
        for (scope_idx, scope) in self.scopes.iter_mut().enumerate() {
            for (binding_idx, binding) in scope.iter_mut().enumerate() {
                let left = a.get(scope_idx).and_then(|s| s.get(binding_idx)).cloned();
                let right = b.get(scope_idx).and_then(|s| s.get(binding_idx)).cloned();
                if let (Some(left), Some(right)) = (left, right) {
                    binding.moved = left.moved || right.moved;
                    for field in right.moved_fields.iter() {
                        if !binding.moved_fields.contains(field) {
                            binding.moved_fields.push(field.clone());
                        }
                    }
                    binding.uses = binding.uses.max(left.uses).max(right.uses);
                    let consumed = left.consumed && right.consumed;
                    let partly = left.partly_consumed
                        || right.partly_consumed
                        || (left.consumed != right.consumed);
                    binding.consumed = consumed;
                    binding.partly_consumed = partly;
                }
            }
        }
    }

    fn emit_linear_leak(&mut self, span: &Span, name: &str) {
        self.emit_own(
            C_OWN_LINEAR_LEAK,
            span,
            format!("linear value `{}` consumed exactly once", name),
            format!("linear value `{}` is still live", name),
            "a linear value must be consumed exactly once: returned, moved, or passed to a `move` parameter before its scope ends".to_string(),
        );
    }

    fn emit_linear_duplicate(&mut self, span: &Span, name: &str) {
        self.emit_own(
            C_OWN_LINEAR_DUPLICATE,
            span,
            format!("linear value `{}` consumed at most once", name),
            format!("linear value `{}` used more than once", name),
            "a linear value is consumed exactly once; a second use or consume is rejected"
                .to_string(),
        );
    }

    fn leak_check_all(&mut self) {
        let leaks: Vec<(Span, String)> = self
            .scopes
            .iter()
            .flatten()
            .filter(|b| b.linear && !b.consumed)
            .map(|b| (b.span.clone(), b.name.clone()))
            .collect();
        for (span, name) in leaks {
            self.emit_linear_leak(&span, &name);
        }
    }

    fn leak_check_scope(&mut self, popped: &[Binding]) {
        let leaks: Vec<(Span, String)> = popped
            .iter()
            .filter(|b| b.linear && !b.consumed)
            .map(|b| (b.span.clone(), b.name.clone()))
            .collect();
        for (span, name) in leaks {
            self.emit_linear_leak(&span, &name);
        }
    }

    fn check_type_regions(&mut self, ty: &Type) {
        let mut regions = Vec::new();
        borrow::borrow_regions(ty, &mut regions);
        for (name, span) in regions {
            if self.region_in_scope(&name) {
                continue;
            }
            self.emit_brw(
                borrow::C_BRW_LIFETIME_MISMATCH,
                &span,
                format!(
                    "a declared lifetime parameter of fn {} or the module region `static`",
                    self.fn_name
                ),
                format!("undeclared lifetime `{}`", name),
                "a reference type in a function body must name a declared lifetime parameter, an enclosing region block handle, or `static`".to_string(),
            );
        }
    }

    fn walk_block(&mut self, stmts: &[Stmt]) {
        self.scopes.push(Vec::new());
        self.rem_names.push(BTreeSet::new());
        for (index, stmt) in stmts.iter().enumerate() {
            if let Some(top) = self.rem_names.last_mut() {
                *top = uses_in_slice(&stmts[index..]);
            }
            self.stmt_idx += 1;
            self.walk_stmt(stmt);
        }
        self.rem_names.pop();
        if let Some(popped) = self.scopes.pop() {
            self.leak_check_scope(&popped);
        }
    }

    fn walk_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Let {
                name, ty, value, ..
            } => {
                if let Some(annotation) = ty {
                    self.check_type_regions(annotation);
                }
                let info = self.walk_expr(value, Some(&name.name));
                let linear = ty.as_ref().map(type_is_linear).unwrap_or(false)
                    || (ty.is_none() && info.linear);
                let borrow_val = match &info.borrow {
                    Some(b) => Some(b.clone()),
                    None => ty
                        .as_ref()
                        .and_then(top_borrow)
                        .map(|(region, mutable)| BorrowVal {
                            region,
                            mutable,
                            from_local: false,
                        }),
                };
                self.declare(Binding {
                    name: name.name.clone(),
                    span: name.span.clone(),
                    linear,
                    storage: Storage::Local,
                    moved: false,
                    moved_fields: Vec::new(),
                    uses: 0,
                    consumed: false,
                    partly_consumed: false,
                    borrow: borrow_val,
                });
            }
            Stmt::Assign { target, value, .. } => {
                self.walk_expr(value, None);
                let base = target.parts.first();
                let Some(first) = base else { return };
                let parts: Vec<String> = target.parts[1..]
                    .iter()
                    .map(|part| part.name.clone())
                    .collect();
                self.assign_place(&first.name, &parts, &target.span);
            }
            Stmt::Ret { value, .. } => {
                let info = if place_of(value).is_some() {
                    let unwrapped = unwrap_paren(value);
                    match place_of(unwrapped) {
                        Some((base, parts)) => self.move_place(&base, &parts, &value.span),
                        None => self.walk_expr(value, None),
                    }
                } else {
                    self.walk_expr(value, None)
                };
                self.check_return_borrow(&info, &value.span);
                self.leak_check_all();
            }
            Stmt::Expr { expr, .. } => {
                self.walk_expr(expr, None);
            }
            Stmt::Scope { body, .. } | Stmt::Task { body, .. } => self.walk_block(body),
            Stmt::DetachedTask { body, .. } => self.walk_block(body),
            Stmt::Region { name, body, .. } => {
                self.region_blocks.push(name.name.clone());
                self.walk_block(body);
                self.region_blocks.pop();
            }
            Stmt::Checkpoint { .. } | Stmt::Load { .. } | Stmt::Unload { .. } => {}
        }
    }

    fn assign_place(&mut self, base: &str, parts: &[String], span: &Span) {
        let Some(b) = self.lookup(base) else {
            return;
        };
        if !self.live_borrows_for(base).is_empty() {
            self.emit_brw(
                borrow::C_BRW_ALIASING_VIOLATION,
                span,
                format!("an assignment to `{}` with no live borrow of it", base),
                format!("write to `{}` while a borrow is live", base),
                "a value cannot be written while a reference to it is live (declared tree_borrows aliasing model)".to_string(),
            );
        }
        if b.linear {
            if b.consumed || b.uses > 0 || b.partly_consumed {
                self.emit_linear_duplicate(span, base);
            } else {
                self.emit_own(
                    C_OWN_LINEAR_LEAK,
                    span,
                    format!("linear value `{}` consumed before it is rebound", base),
                    format!("assignment overwrites live linear value `{}`", base),
                    "a linear binding cannot be rebound or dropped while it is still live"
                        .to_string(),
                );
            }
            return;
        }
        if let Some(binding) = self.binding_mut(base) {
            if parts.is_empty() {
                binding.moved = false;
                binding.moved_fields.clear();
            } else {
                binding.moved = false;
                binding.moved_fields.retain(|f| f != &parts[0]);
            }
        }
    }

    fn check_return_borrow(&mut self, info: &ExprInfo, span: &Span) {
        let Some(b) = &info.borrow else {
            return;
        };
        let mut out_regions = Vec::new();
        borrow::borrow_regions(&self.ret_type, &mut out_regions);
        if out_regions.is_empty() {
            return;
        }
        if b.from_local {
            // Reference to local storage was already reported as
            // BRW-DANGLING-REFERENCE at its creation site.
            return;
        }
        if !out_regions.iter().any(|(name, _)| name == &b.region) {
            let declared: Vec<String> = out_regions.iter().map(|(name, _)| name.clone()).collect();
            let owner = format!("fn {}", self.fn_name);
            borrow::emit_lifetime_mismatch(
                &mut self.diags,
                span,
                &owner,
                format!("returned reference with lifetime `{}`", b.region),
                format!(
                    "the declared return type borrows in region(s) {}; a returned reference must use the declared output lifetime",
                    declared.join(", ")
                ),
            );
        }
    }

    fn use_place(&mut self, base: &str, parts: &[String], span: &Span) -> ExprInfo {
        let Some(b) = self.lookup(base) else {
            return ExprInfo::default();
        };
        let info = ExprInfo {
            linear: b.linear,
            borrow: b.borrow.clone(),
        };
        if b.linear {
            if b.consumed || b.uses > 0 || b.partly_consumed {
                self.emit_linear_duplicate(span, base);
            } else if let Some(binding) = self.binding_mut(base) {
                binding.uses = 1;
            }
        } else if b.moved
            || (!parts.is_empty() && b.moved_fields.iter().any(|f| f == &parts[0]))
            || (parts.is_empty() && !b.moved_fields.is_empty())
        {
            self.emit_own(
                C_OWN_USE_AFTER_MOVE,
                span,
                format!("value `{}` that has not been moved", base),
                format!("use of moved value `{}`", base),
                "a value is used only after it is moved; reassigning the binding restores it"
                    .to_string(),
            );
            return ExprInfo {
                linear: false,
                borrow: info.borrow,
            };
        } else if !parts.is_empty() && b.moved_fields.iter().any(|f| f == &parts[0]) {
            self.emit_own(
                C_OWN_USE_AFTER_MOVE,
                span,
                format!("field `{}` of `{}` that has not been moved", parts[0], base),
                format!("use of moved field `{}.{}`", base, parts[0]),
                "a moved field is used only after it is reassigned; partial moves make the whole record unusable".to_string(),
            );
            return ExprInfo {
                linear: false,
                borrow: info.borrow,
            };
        }
        if self.live_borrows_for(base).iter().any(|lb| lb.mutable) {
            self.emit_brw(
                borrow::C_BRW_ALIASING_VIOLATION,
                span,
                format!("a read of `{}` with no live mutable borrow", base),
                format!("read of `{}` while a mutable borrow is live", base),
                "declared tree_borrows model: a mutable borrow is unique while live".to_string(),
            );
        }
        info
    }

    fn move_place(&mut self, base: &str, parts: &[String], span: &Span) -> ExprInfo {
        let Some(b) = self.lookup(base) else {
            return ExprInfo::default();
        };
        let borrow_live = !self.live_borrows_for(base).is_empty();
        if b.borrow.is_some() && parts.is_empty() {
            // Returning or passing a reference value copies the reference; the
            // binding holding it is not moved out.
            return ExprInfo {
                linear: false,
                borrow: b.borrow.clone(),
            };
        }
        if b.linear {
            if b.consumed || b.uses > 0 || b.partly_consumed {
                self.emit_linear_duplicate(span, base);
            } else if let Some(binding) = self.binding_mut(base) {
                binding.uses = 1;
                binding.consumed = true;
            }
            if borrow_live {
                self.emit_own(
                    C_OWN_MOVE_OF_BORROWED,
                    span,
                    format!("a move of `{}` with no live borrow of it", base),
                    format!("move of borrowed value `{}`", base),
                    "a value cannot be moved while a reference to it is live".to_string(),
                );
            }
            return ExprInfo {
                linear: true,
                borrow: None,
            };
        }
        if b.moved {
            self.emit_own(
                C_OWN_USE_AFTER_MOVE,
                span,
                format!("value `{}` that has not been moved", base),
                format!("use of already-moved value `{}`", base),
                "a value is moved at most once; reassigning the binding restores it".to_string(),
            );
            return ExprInfo::default();
        }
        if parts.is_empty() && !b.moved_fields.is_empty() {
            self.emit_own(
                C_OWN_USE_AFTER_MOVE,
                span,
                format!("value `{}` with no moved field", base),
                format!("move of partially moved value `{}`", base),
                "a record with a moved field cannot be moved as a whole; move or reassign the remaining fields".to_string(),
            );
            return ExprInfo::default();
        }
        if borrow_live {
            self.emit_own(
                C_OWN_MOVE_OF_BORROWED,
                span,
                format!("a move of `{}` with no live borrow of it", base),
                format!("move of borrowed value `{}`", base),
                "a value cannot be moved while a reference to it is live".to_string(),
            );
        }
        if parts.is_empty() {
            if let Some(binding) = self.binding_mut(base) {
                binding.moved = true;
                binding.moved_fields.clear();
            }
        } else {
            let field = parts[0].clone();
            if b.moved_fields.contains(&field) {
                self.emit_own(
                    C_OWN_USE_AFTER_MOVE,
                    span,
                    format!("field `{}` of `{}` that has not been moved", field, base),
                    format!("move of already-moved field `{}.{}`", base, field),
                    "a field is moved at most once; reassigning the field restores it".to_string(),
                );
            } else if let Some(binding) = self.binding_mut(base) {
                binding.moved_fields.push(field);
            }
        }
        ExprInfo::default()
    }

    fn walk_expr(&mut self, expr: &Expr, bind: Option<&str>) -> ExprInfo {
        match &expr.kind {
            ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::String { .. }
            | ExprKind::Bool(_)
            | ExprKind::Unit
            | ExprKind::Alloc { .. } => ExprInfo::default(),
            ExprKind::Ident(id) => self.use_place(&id.name, &[], &id.span),
            ExprKind::BinOp { lhs, rhs, .. } => {
                self.walk_expr(lhs, None);
                self.walk_expr(rhs, None);
                ExprInfo::default()
            }
            ExprKind::Not { expr: inner } => {
                self.walk_expr(inner, None);
                ExprInfo::default()
            }
            ExprKind::Move { expr: inner } => match place_of(inner) {
                Some((base, parts)) => self.move_place(&base, &parts, &expr.span),
                None => {
                    self.walk_expr(inner, None);
                    ExprInfo::default()
                }
            },
            ExprKind::Borrow {
                region,
                mutable,
                target,
            } => self.check_borrow_expr(region, *mutable, target, &expr.span, bind),
            ExprKind::Paren { inner } => self.walk_expr(inner, bind),
            ExprKind::Tuple(elems) | ExprKind::ArrayLit(elems) => {
                for elem in elems {
                    self.walk_expr(elem, None);
                }
                ExprInfo::default()
            }
            ExprKind::RecordLit(fields) => {
                for field in fields {
                    self.walk_expr(&field.value, None);
                }
                ExprInfo::default()
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.walk_expr(cond, None);
                self.walk_branches(&[then_branch.as_ref(), else_branch.as_ref()]);
                ExprInfo::default()
            }
            ExprKind::Match { scrutinee, arms } => {
                self.walk_expr(scrutinee, None);
                let snap = self.snapshot();
                let mut states: Vec<Snapshot> = Vec::new();
                for arm in arms {
                    self.restore(&snap);
                    self.scopes.push(Vec::new());
                    declare_pattern_bindings(&arm.pattern, self.scopes.last_mut());
                    self.walk_expr(&arm.body, None);
                    self.scopes.pop();
                    states.push(self.snapshot());
                }
                self.restore(&snap);
                merge_snapshots(self, &states);
                ExprInfo::default()
            }
            ExprKind::Atomic { inner } => {
                self.walk_expr(inner, None);
                ExprInfo::default()
            }
            ExprKind::Load { place, .. } => self.place_read(place),
            ExprKind::Store { place, value, .. } => {
                self.walk_expr(value, None);
                self.place_read(place);
                ExprInfo::default()
            }
            ExprKind::Cas {
                place,
                expected,
                desired,
                ..
            } => {
                self.walk_expr(expected, None);
                self.walk_expr(desired, None);
                self.place_read(place);
                ExprInfo::default()
            }
            ExprKind::Dispatch { name, args } => {
                self.walk_named_call(&name.name, args);
                ExprInfo::default()
            }
            ExprKind::Field { base, .. } => match place_of(expr) {
                Some((root, parts)) => self.use_place(&root, &parts, &expr.span),
                None => {
                    self.walk_expr(base, None);
                    ExprInfo::default()
                }
            },
            ExprKind::Call { callee, args } => {
                if let ExprKind::Ident(id) = &callee.kind {
                    if self.sigs.contains_key(&id.name) {
                        self.walk_named_call(&id.name, args);
                        return ExprInfo::default();
                    }
                }
                self.walk_expr(callee, None);
                for arg in args {
                    self.walk_expr(arg, None);
                }
                ExprInfo::default()
            }
            ExprKind::Declassify { expr: inner } => self.walk_expr(inner, bind),
            ExprKind::Handler { body, clauses } => {
                self.walk_expr(body, None);
                for clause in clauses {
                    match clause {
                        themis_parser::HandlerClause::Return { body, .. } => {
                            self.walk_expr(body, None);
                        }
                        themis_parser::HandlerClause::Op { params, body, .. } => {
                            self.scopes.push(Vec::new());
                            for param in params {
                                self.declare(Binding {
                                    name: param.name.clone(),
                                    span: param.span.clone(),
                                    linear: false,
                                    storage: Storage::Local,
                                    moved: false,
                                    moved_fields: Vec::new(),
                                    uses: 0,
                                    consumed: false,
                                    partly_consumed: false,
                                    borrow: None,
                                });
                            }
                            self.walk_expr(body, None);
                            self.scopes.pop();
                        }
                    }
                }
                ExprInfo::default()
            }
            ExprKind::Perform { args, .. } => {
                for arg in args {
                    self.walk_expr(arg, None);
                }
                ExprInfo::default()
            }
            ExprKind::Resume { value } => self.walk_expr(value, None),
        }
    }

    fn place_read(&mut self, place: &themis_parser::Place) -> ExprInfo {
        let Some(first) = place.parts.first() else {
            return ExprInfo::default();
        };
        let parts: Vec<String> = place.parts[1..]
            .iter()
            .map(|part| part.name.clone())
            .collect();
        self.use_place(&first.name, &parts, &place.span)
    }

    fn walk_branches(&mut self, branches: &[&Expr]) {
        let snap = self.snapshot();
        let mut states: Vec<Snapshot> = Vec::new();
        for branch in branches {
            self.restore(&snap);
            self.walk_expr(branch, None);
            states.push(self.snapshot());
        }
        self.restore(&snap);
        merge_snapshots(self, &states);
    }

    fn walk_named_call(&mut self, name: &str, args: &[Expr]) {
        let sig = self.sigs.get(name).cloned();
        for (index, arg) in args.iter().enumerate() {
            let move_flagged = sig
                .as_ref()
                .and_then(|s| s.params.get(index))
                .map(|(m, _)| *m)
                .unwrap_or(false);
            self.walk_arg(arg, move_flagged);
        }
    }

    fn walk_arg(&mut self, arg: &Expr, move_flagged: bool) {
        let unwrapped = unwrap_paren(arg);
        if matches!(unwrapped.kind, ExprKind::Move { .. }) {
            self.walk_expr(arg, None);
            return;
        }
        if move_flagged {
            match place_of(arg) {
                Some((base, parts)) => {
                    self.move_place(&base, &parts, &arg.span);
                }
                None => {
                    self.walk_expr(arg, None);
                }
            }
        } else {
            self.walk_expr(arg, None);
        }
    }

    fn check_borrow_expr(
        &mut self,
        region: &Ident,
        mutable: bool,
        target: &Expr,
        span: &Span,
        bind: Option<&str>,
    ) -> ExprInfo {
        if !self.region_in_scope(&region.name) {
            self.emit_brw(
                borrow::C_BRW_LIFETIME_MISMATCH,
                &region.span,
                format!(
                    "a declared lifetime parameter of fn {} or the module region `static`",
                    self.fn_name
                ),
                format!("undeclared lifetime `{}`", region.name),
                "a borrow expression must name a declared lifetime parameter of the enclosing function, an enclosing region block handle, or `static`".to_string(),
            );
        }
        match place_of(target) {
            Some((base, parts)) => {
                let binding = self.lookup(&base);
                let from_local = binding
                    .as_ref()
                    .map(|b| b.storage == Storage::Local)
                    .unwrap_or(false);
                if let Some(b) = binding {
                    if b.linear {
                        if b.consumed || b.uses > 0 || b.partly_consumed {
                            self.emit_linear_duplicate(&target.span, &base);
                        } else if let Some(binding) = self.binding_mut(&base) {
                            binding.uses = 1;
                        }
                    } else if b.moved
                        || (!parts.is_empty() && b.moved_fields.iter().any(|f| f == &parts[0]))
                    {
                        self.emit_own(
                            C_OWN_USE_AFTER_MOVE,
                            &target.span,
                            format!("a reference to initialized value `{}`", base),
                            format!("reference created to moved value `{}`", base),
                            "a reference cannot be created to a moved or partially moved value; the borrow target must be live".to_string(),
                        );
                    }
                }
                let region_is_block = self.region_blocks.iter().any(|r| r == &region.name);
                let region_is_fn_lifetime =
                    self.lifetimes.iter().any(|l| l == &region.name) || region.name == "static";
                if from_local && region_is_fn_lifetime && !region_is_block {
                    self.diags.push(borrow::emit_dangling(
                        &target.span,
                        &region.name,
                        &base,
                        &format!("fn {}", self.fn_name),
                    ));
                }
                let live = self.live_borrows_for(&base);
                for prior in live {
                    if mutable {
                        self.emit_brw(
                            borrow::C_BRW_MUTABLE_ALIAS,
                            span,
                            format!(
                                "a mutable borrow of `{}` with no other live reference",
                                base
                            ),
                            format!("mutable borrow of `{}` overlaps a live reference", base),
                            "declared tree_borrows model: a mutable borrow is unique while live"
                                .to_string(),
                        );
                    } else if prior.mutable {
                        self.emit_brw(
                            borrow::C_BRW_ALIASING_VIOLATION,
                            span,
                            format!("a shared borrow of `{}` with no live mutable borrow", base),
                            format!(
                                "shared borrow of `{}` created while a mutable borrow is live",
                                base
                            ),
                            "declared tree_borrows model: a read while a mutable borrow is live violates aliasing".to_string(),
                        );
                    }
                }
                self.borrows.push(LiveBorrow {
                    base: base.clone(),
                    mutable,
                    binding: bind.map(|name| name.to_string()),
                    created_idx: self.stmt_idx,
                });
                ExprInfo {
                    linear: false,
                    borrow: Some(BorrowVal {
                        region: region.name.clone(),
                        mutable,
                        from_local,
                    }),
                }
            }
            None => {
                self.walk_expr(target, None);
                ExprInfo {
                    linear: false,
                    borrow: Some(BorrowVal {
                        region: region.name.clone(),
                        mutable,
                        from_local: false,
                    }),
                }
            }
        }
    }
}

fn merge_snapshots(ctx: &mut FnCtx<'_>, states: &[Snapshot]) {
    if states.is_empty() {
        return;
    }
    let mut acc = states[0].scopes.clone();
    for state in states.iter().skip(1) {
        let next: Vec<Vec<Binding>> = acc
            .iter()
            .zip(state.scopes.iter())
            .map(|(left_scope, right_scope)| {
                left_scope
                    .iter()
                    .zip(right_scope.iter())
                    .map(|(left, right)| {
                        let mut merged = left.clone();
                        merged.moved = left.moved || right.moved;
                        for field in right.moved_fields.iter() {
                            if !merged.moved_fields.contains(field) {
                                merged.moved_fields.push(field.clone());
                            }
                        }
                        merged.uses = left.uses.max(right.uses);
                        let consumed = left.consumed && right.consumed;
                        merged.partly_consumed = left.partly_consumed
                            || right.partly_consumed
                            || (left.consumed != right.consumed);
                        merged.consumed = consumed;
                        merged
                    })
                    .collect()
            })
            .collect();
        acc = next;
    }
    ctx.merge_scopes(&acc, &acc);
}

fn declare_pattern_bindings(pattern: &Pattern, scope: Option<&mut Vec<Binding>>) {
    let Some(scope) = scope else { return };
    match pattern {
        Pattern::Ident { name } => {
            if name.name == "none" {
                return;
            }
            scope.push(Binding {
                name: name.name.clone(),
                span: name.span.clone(),
                linear: false,
                storage: Storage::Local,
                moved: false,
                moved_fields: Vec::new(),
                uses: 0,
                consumed: false,
                partly_consumed: false,
                borrow: None,
            });
        }
        Pattern::Variant { payload, .. } => {
            for inner in payload {
                declare_pattern_bindings(inner, Some(scope));
            }
        }
        Pattern::Record { fields, .. } => {
            for field in fields {
                declare_pattern_bindings(&field.pattern, Some(scope));
            }
        }
        Pattern::Wildcard { .. }
        | Pattern::Int { .. }
        | Pattern::String { .. }
        | Pattern::Bool { .. } => {}
    }
}

#[allow(dead_code)]
fn lvalue_parts(target: &LValue) -> Option<(String, Vec<String>)> {
    let first = target.parts.first()?;
    Some((
        first.name.clone(),
        target.parts[1..].iter().map(|p| p.name.clone()).collect(),
    ))
}

// SPDX-License-Identifier: Apache-2.0

//! Static sibling-task data-race checking (Stage B WP-07b, D-04) with
//! `SCP-DATA-RACE` (registry version 0.0.4, category `scope`, schema 1.2).
//!
//! Checked model (recorded for review): static conflict detection over sibling
//! child tasks and parent scope-body statements directly inside the same
//! structured `Stmt::Scope` (policy present). Two accesses to the same shared
//! place root (same identifier root; paths overlap when one path is a prefix of
//! the other) conflict when at least one is a write and the pair is not both
//! atomic; a conflict emits one `SCP-DATA-RACE` per (place root, task pair) or
//! per (place root, parent-statement vs task) naming both sides, access kinds
//! and places, with both spans in `related`.
//!
//! Task lifetime model: grammar v1.1 allows one `join` marker on its own line
//! before `end`, so the join point is always scope exit. A task is spawned at
//! its `task NAME do ... end` statement position and runs until the scope-exit
//! join. Therefore:
//! - Sibling tasks always overlap (all are spawned before the scope-exit join).
//! - A parent scope-body statement at body index `p` (any non-`Task` statement)
//!   conflicts with a direct child task spawned at index `s` iff `p > s`: the
//!   parent statement runs after the spawn while the task is still running.
//!   Parent statements with `p < s` happen-before the spawn and are ordered.
//! - There are no source statements after `join` in the current grammar
//!   (join is scope-exit only).
//! - Nested structured scopes are checked recursively as their own scope.
//!
//! Decisions and skipped D-04 parts:
//! - Task-local and parent scope-body `let` bindings are not shared and are
//!   ignored.
//! - The AST tier enum carries only `seq` and `relaxed`; tier validity is
//!   parser-enforced (`SYN-ATOMIC-TIER-INVALID`), so typeck adds no tier
//!   diagnostic. Both tiers are race-free when both accesses are atomic under
//!   the DRF-SC contract.
//! - Detached spawn and out-of-scope tasks are parser/scope checks
//!   (`SYN-EXCLUDED-CONSTRUCT` / `SYN-TASK-OUTSIDE-SCOPE` / `SCP-TASK-ESCAPE`).
//! - Interior-mutability markers, Send/Sync-like task-boundary classification,
//!   fences, `low_level` restriction and litmus/model checking are not part of
//!   this card's syntax or acceptance criteria and are skipped.

use std::collections::{BTreeSet, HashSet};

use themis_parser::{
    Diagnostic, Exportable, Expr, ExprKind, FnDecl, ImplDecl, Item, Module, Place, Span, Stmt,
};

use crate::diag;

pub(crate) const CAT_SCOPE: &str = "scope";

#[derive(Clone)]
struct Access {
    task: String,
    root: String,
    path: Vec<String>,
    write: bool,
    atomic: bool,
    span: Span,
}

fn collect_fn_names(module: &Module) -> HashSet<String> {
    let mut names = HashSet::new();
    let mut items: Vec<&Item> = module.items.iter().collect();
    while let Some(item) = items.pop() {
        match item {
            Item::LowLevel { items: inner, .. } => {
                for i in inner {
                    items.push(i);
                }
            }
            Item::Fn(f) => {
                names.insert(f.name.name.clone());
            }
            Item::Export(e) => {
                if let Exportable::Fn(f) = &e.declaration {
                    names.insert(f.name.name.clone());
                }
            }
            Item::Impl(decl) => {
                for method in decl.items.iter() {
                    names.insert(method.name.name.clone());
                }
            }
            _ => {}
        }
    }
    names
}

pub(crate) fn check_module(module: &Module) -> Vec<Diagnostic> {
    let fn_names = collect_fn_names(module);
    let mut diags: Vec<Diagnostic> = Vec::new();
    check_items(&module.items, &fn_names, &mut diags);
    diags
}

fn check_items(items: &[Item], fn_names: &HashSet<String>, diags: &mut Vec<Diagnostic>) {
    for item in items {
        match item {
            Item::LowLevel { items: inner, .. } => check_items(inner, fn_names, diags),
            Item::Fn(f) => check_fn(f, fn_names, diags),
            Item::Export(e) => {
                if let Exportable::Fn(f) = &e.declaration {
                    check_fn(f, fn_names, diags);
                }
            }
            Item::Impl(decl) => check_impl(decl, fn_names, diags),
            _ => {}
        }
    }
}

fn check_impl(decl: &ImplDecl, fn_names: &HashSet<String>, diags: &mut Vec<Diagnostic>) {
    for method in decl.items.iter() {
        check_fn(method, fn_names, diags);
    }
}

fn check_fn(f: &FnDecl, fn_names: &HashSet<String>, diags: &mut Vec<Diagnostic>) {
    let mut scopes: Vec<&[Stmt]> = Vec::new();
    collect_structured_scopes(&f.body, &mut scopes);
    for body in scopes {
        check_scope(body, fn_names, diags);
    }
}

fn collect_structured_scopes<'a>(stmts: &'a [Stmt], out: &mut Vec<&'a [Stmt]>) {
    for stmt in stmts.iter() {
        match stmt {
            Stmt::Scope { policy, body, .. } => {
                if policy.is_some() {
                    out.push(body.as_slice());
                }
                collect_structured_scopes(body, out);
            }
            Stmt::Task { body, .. } | Stmt::Region { body, .. } => {
                collect_structured_scopes(body, out);
            }
            _ => {}
        }
    }
}

fn collect_nested_tasks<'a>(stmts: &'a [Stmt], out: &mut Vec<(&'a str, &'a [Stmt])>) {
    for stmt in stmts.iter() {
        match stmt {
            Stmt::Task { name, body, .. } => out.push((name.name.as_str(), body.as_slice())),
            Stmt::Scope { body, .. } | Stmt::Region { body, .. } => collect_nested_tasks(body, out),
            _ => {}
        }
    }
}

fn check_scope(body: &[Stmt], fn_names: &HashSet<String>, diags: &mut Vec<Diagnostic>) {
    let mut tasks: Vec<(usize, &str, &[Stmt])> = Vec::new();
    let mut nested_tasks: Vec<(usize, &str, &[Stmt])> = Vec::new();
    let mut parent_accesses: Vec<(usize, Access)> = Vec::new();
    let mut parent_locals: Vec<HashSet<String>> = vec![HashSet::new()];
    for (idx, stmt) in body.iter().enumerate() {
        match stmt {
            Stmt::Task { name, body, .. } => {
                tasks.push((idx, name.name.as_str(), body.as_slice()));
            }
            _ => {
                if let Stmt::Scope { body, .. } = stmt {
                    let mut inner = Vec::new();
                    collect_nested_tasks(body, &mut inner);
                    for (name, task_body) in inner {
                        nested_tasks.push((idx, name, task_body));
                    }
                }
                let mut stmt_accesses: Vec<Access> = Vec::new();
                collect_task_stmt(
                    stmt,
                    fn_names,
                    &mut parent_locals,
                    &mut stmt_accesses,
                    "scope body",
                );
                for access in stmt_accesses {
                    parent_accesses.push((idx, access));
                }
            }
        }
    }
    let mut per_task: Vec<Vec<Access>> = Vec::new();
    for (_, task_name, task_body) in tasks.iter() {
        let mut locals: Vec<HashSet<String>> = vec![HashSet::new()];
        let mut accesses: Vec<Access> = Vec::new();
        collect_task_stmts(task_body, fn_names, &mut locals, &mut accesses, task_name);
        per_task.push(accesses);
    }
    let mut per_nested_task: Vec<Vec<Access>> = Vec::new();
    for (_, task_name, task_body) in nested_tasks.iter() {
        let mut locals: Vec<HashSet<String>> = vec![HashSet::new()];
        let mut accesses: Vec<Access> = Vec::new();
        collect_task_stmts(task_body, fn_names, &mut locals, &mut accesses, task_name);
        per_nested_task.push(accesses);
    }
    let mut emitted: BTreeSet<(String, usize, usize)> = BTreeSet::new();
    for i in 0..per_task.len() {
        for j in (i + 1)..per_task.len() {
            for a in per_task[i].iter() {
                for b in per_task[j].iter() {
                    if conflict(a, b) && emitted.insert((a.root.clone(), i, j)) {
                        emit_race(a, b, diags);
                    }
                }
            }
        }
    }
    let mut nested_emitted: BTreeSet<(String, usize, usize)> = BTreeSet::new();
    for (ti, (spawn_index, _, _)) in tasks.iter().enumerate() {
        for (ni, (nested_index, _, _)) in nested_tasks.iter().enumerate() {
            if *spawn_index >= *nested_index {
                continue;
            }
            for a in per_task[ti].iter() {
                for b in per_nested_task[ni].iter() {
                    if conflict(a, b) && nested_emitted.insert((a.root.clone(), ti, ni)) {
                        emit_race(a, b, diags);
                    }
                }
            }
        }
    }
    let mut parent_emitted: BTreeSet<(String, usize)> = BTreeSet::new();
    for (idx, p) in parent_accesses.iter() {
        for (ti, (spawn_index, _, _)) in tasks.iter().enumerate() {
            if *spawn_index >= *idx {
                continue;
            }
            for a in per_task[ti].iter() {
                if conflict(p, a) && parent_emitted.insert((p.root.clone(), ti)) {
                    emit_parent_race(a, p, diags);
                }
            }
        }
    }
}

fn paths_overlap(a: &[String], b: &[String]) -> bool {
    let prefix = a.len().min(b.len());
    a[..prefix] == b[..prefix]
}

fn conflict(a: &Access, b: &Access) -> bool {
    a.root == b.root
        && (a.write || b.write)
        && !(a.atomic && b.atomic)
        && paths_overlap(&a.path, &b.path)
}

fn access_kind(access: &Access) -> &'static str {
    if access.write {
        "write"
    } else {
        "read"
    }
}

fn place_text(access: &Access) -> String {
    if access.path.is_empty() {
        access.root.clone()
    } else {
        format!("{}.{}", access.root, access.path.join("."))
    }
}

fn emit_race(a: &Access, b: &Access, diags: &mut Vec<Diagnostic>) {
    let (first, second) = if a.span.start_byte <= b.span.start_byte {
        (a, b)
    } else {
        (b, a)
    };
    diags.push(diag::make_in(
        diag::C_SCP_DATA_RACE,
        CAT_SCOPE,
        &second.span,
        vec![format!(
            "non-conflicting accesses to shared place `{}` (both accesses atomic, or no write, or task-local)",
            first.root
        )],
        format!(
            "task `{}` {} `{}` conflicts with task `{}` {} `{}` at line {}",
            first.task,
            access_kind(first),
            place_text(first),
            second.task,
            access_kind(second),
            place_text(second),
            second.span.start_line
        ),
        vec![format!(
            "shared place `{}` accessed by sibling child tasks `{}` and `{}` of one structured scope",
            first.root, first.task, second.task
        )],
        vec![first.span.clone(), second.span.clone()],
    ));
}

fn emit_parent_race(task: &Access, parent: &Access, diags: &mut Vec<Diagnostic>) {
    diags.push(diag::make_in(
        diag::C_SCP_DATA_RACE,
        CAT_SCOPE,
        &parent.span,
        vec![format!(
            "non-conflicting accesses to shared place `{}` (both accesses atomic, or no write, or local)",
            task.root
        )],
        format!(
            "task `{}` {} `{}` conflicts with the enclosing scope body {} `{}` at line {}",
            task.task,
            access_kind(task),
            place_text(task),
            access_kind(parent),
            place_text(parent),
            parent.span.start_line
        ),
        vec![format!(
            "shared place `{}` accessed by task `{}` and the enclosing scope body while the task runs between spawn and scope-exit join",
            task.root, task.task
        )],
        vec![task.span.clone(), parent.span.clone()],
    ));
}

fn is_local(locals: &[HashSet<String>], root: &str) -> bool {
    locals.iter().any(|scope| scope.contains(root))
}

fn push_access(
    accesses: &mut Vec<Access>,
    locals: &[HashSet<String>],
    task: &str,
    root: &str,
    path: Vec<String>,
    write: bool,
    atomic: bool,
    span: &Span,
) {
    if is_local(locals, root) {
        return;
    }
    accesses.push(Access {
        task: task.to_string(),
        root: root.to_string(),
        path,
        write,
        atomic,
        span: span.clone(),
    });
}

fn place_of(expr: &Expr) -> Option<(String, Vec<String>)> {
    match &expr.kind {
        ExprKind::Ident(id) => Some((id.name.clone(), Vec::new())),
        ExprKind::Field { base, field } => {
            let (root, mut path) = place_of(base)?;
            path.push(field.name.clone());
            Some((root, path))
        }
        ExprKind::Paren { inner } => place_of(inner),
        _ => None,
    }
}

fn place_parts(place: &Place) -> Option<(String, Vec<String>)> {
    let first = place.parts.first()?;
    Some((
        first.name.clone(),
        place.parts[1..]
            .iter()
            .map(|part| part.name.clone())
            .collect(),
    ))
}

fn collect_task_stmts(
    stmts: &[Stmt],
    fn_names: &HashSet<String>,
    locals: &mut Vec<HashSet<String>>,
    accesses: &mut Vec<Access>,
    task: &str,
) {
    for stmt in stmts.iter() {
        collect_task_stmt(stmt, fn_names, locals, accesses, task);
    }
}

fn collect_task_stmt(
    stmt: &Stmt,
    fn_names: &HashSet<String>,
    locals: &mut Vec<HashSet<String>>,
    accesses: &mut Vec<Access>,
    task: &str,
) {
    match stmt {
        Stmt::Let { name, value, .. } => {
            walk_expr(value, fn_names, locals, accesses, task);
            if let Some(scope) = locals.last_mut() {
                scope.insert(name.name.clone());
            }
        }
        Stmt::Assign { target, value, .. } => {
            walk_expr(value, fn_names, locals, accesses, task);
            if let Some(first) = target.parts.first() {
                let path: Vec<String> = target.parts[1..]
                    .iter()
                    .map(|part| part.name.clone())
                    .collect();
                push_access(
                    accesses,
                    locals,
                    task,
                    &first.name,
                    path,
                    true,
                    false,
                    &target.span,
                );
            }
        }
        Stmt::Ret { value, .. } => walk_expr(value, fn_names, locals, accesses, task),
        Stmt::Expr { expr, .. } => walk_expr(expr, fn_names, locals, accesses, task),
        Stmt::Scope { body, .. } => {
            locals.push(HashSet::new());
            for inner in body.iter() {
                if !matches!(inner, Stmt::Task { .. }) {
                    collect_task_stmt(inner, fn_names, locals, accesses, task);
                }
            }
            locals.pop();
        }
        Stmt::Region { body, .. } => {
            locals.push(HashSet::new());
            collect_task_stmts(body, fn_names, locals, accesses, task);
            locals.pop();
        }
        Stmt::Task { .. }
        | Stmt::DetachedTask { .. }
        | Stmt::Checkpoint { .. }
        | Stmt::Load { .. }
        | Stmt::Unload { .. } => {}
    }
}

fn walk_expr(
    expr: &Expr,
    fn_names: &HashSet<String>,
    locals: &[HashSet<String>],
    accesses: &mut Vec<Access>,
    task: &str,
) {
    match &expr.kind {
        ExprKind::Int { .. }
        | ExprKind::Float { .. }
        | ExprKind::String { .. }
        | ExprKind::Bool(_)
        | ExprKind::Unit
        | ExprKind::Alloc { .. } => {}
        ExprKind::Ident(id) => {
            push_access(
                accesses,
                locals,
                task,
                &id.name,
                Vec::new(),
                false,
                false,
                &id.span,
            );
        }
        ExprKind::BinOp { lhs, rhs, .. } => {
            walk_expr(lhs, fn_names, locals, accesses, task);
            walk_expr(rhs, fn_names, locals, accesses, task);
        }
        ExprKind::Not { expr: inner } | ExprKind::Paren { inner } => {
            walk_expr(inner, fn_names, locals, accesses, task);
        }
        ExprKind::Move { expr: inner } => match place_of(inner) {
            Some((root, path)) => {
                push_access(accesses, locals, task, &root, path, true, false, &expr.span);
            }
            None => walk_expr(inner, fn_names, locals, accesses, task),
        },
        ExprKind::Borrow { target, .. } => {
            walk_expr(target, fn_names, locals, accesses, task);
        }
        ExprKind::Tuple(elems) | ExprKind::ArrayLit(elems) => {
            for elem in elems {
                walk_expr(elem, fn_names, locals, accesses, task);
            }
        }
        ExprKind::RecordLit(fields) => {
            for field in fields {
                walk_expr(&field.value, fn_names, locals, accesses, task);
            }
        }
        ExprKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            walk_expr(cond, fn_names, locals, accesses, task);
            walk_expr(then_branch, fn_names, locals, accesses, task);
            walk_expr(else_branch, fn_names, locals, accesses, task);
        }
        ExprKind::Match { scrutinee, arms } => {
            walk_expr(scrutinee, fn_names, locals, accesses, task);
            for arm in arms {
                walk_expr(&arm.body, fn_names, locals, accesses, task);
            }
        }
        ExprKind::Atomic { inner } => {
            walk_expr(inner, fn_names, locals, accesses, task);
        }
        ExprKind::Load { place, .. } => {
            if let Some((root, path)) = place_parts(place) {
                push_access(accesses, locals, task, &root, path, false, true, &expr.span);
            }
        }
        ExprKind::Store { place, value, .. } => {
            if let Some((root, path)) = place_parts(place) {
                push_access(accesses, locals, task, &root, path, true, true, &expr.span);
            }
            walk_expr(value, fn_names, locals, accesses, task);
        }
        ExprKind::Cas {
            place,
            expected,
            desired,
            ..
        } => {
            if let Some((root, path)) = place_parts(place) {
                push_access(accesses, locals, task, &root, path, true, true, &expr.span);
            }
            walk_expr(expected, fn_names, locals, accesses, task);
            walk_expr(desired, fn_names, locals, accesses, task);
        }
        ExprKind::Dispatch { args, .. } => {
            for arg in args {
                walk_expr(arg, fn_names, locals, accesses, task);
            }
        }
        ExprKind::Field { base, .. } => match place_of(expr) {
            Some((root, path)) => {
                push_access(
                    accesses, locals, task, &root, path, false, false, &expr.span,
                );
            }
            None => walk_expr(base, fn_names, locals, accesses, task),
        },
        ExprKind::Call { callee, args } => {
            let skip_callee = match &callee.kind {
                ExprKind::Ident(id) => fn_names.contains(&id.name),
                _ => false,
            };
            if !skip_callee {
                walk_expr(callee, fn_names, locals, accesses, task);
            }
            for arg in args {
                walk_expr(arg, fn_names, locals, accesses, task);
            }
        }
        ExprKind::Declassify { expr: inner } => {
            walk_expr(inner, fn_names, locals, accesses, task);
        }
        ExprKind::Handler { body, clauses } => {
            walk_expr(body, fn_names, locals, accesses, task);
            for clause in clauses {
                match clause {
                    themis_parser::HandlerClause::Return { body, .. } => {
                        walk_expr(body, fn_names, locals, accesses, task);
                    }
                    themis_parser::HandlerClause::Op { params, body, .. } => {
                        let mut inner = locals.to_vec();
                        inner.push(params.iter().map(|p| p.name.clone()).collect());
                        walk_expr(body, fn_names, &inner, accesses, task);
                    }
                }
            }
        }
        ExprKind::Perform { args, .. } => {
            for arg in args {
                walk_expr(arg, fn_names, locals, accesses, task);
            }
        }
        ExprKind::Resume { value } => {
            walk_expr(value, fn_names, locals, accesses, task);
        }
    }
}

// SPDX-License-Identifier: Apache-2.0

//! Post-V1 information-flow control (task-7): `secret T` and `declassify`.
//!
//! The type layer treats `secret T` as its base type `T` (see `tyresolve.rs`),
//! so ordinary V1 typing is unchanged. This pass checks the label discipline
//! over the parsed module build and emits `TYP-MISMATCH` (category `type`) for
//! every flow that is not allowed by the fragment below.
//!
//! # Fragment
//!
//! * A *label* is `Public` or `Secret`. A type is secret-labeled when it is
//!   `secret T`, or when it contains a `secret` anywhere in its value shape
//!   (record fields, enum payloads, tuple/array/slice/linear/atomic/borrow
//!   elements, generic arguments). Function types are not secret data: a
//!   function value is public even when it accepts or returns secret values.
//! * Each expression has a label. Literals are public; identifiers take the
//!   label of their local binding (or of the declared const); compound
//!   expressions join the labels of their operands; `if`/`match` results join
//!   the condition/scrutinee label with the branch labels, so a value selected
//!   by a secret condition is secret; `declassify expr` is the only explicit
//!   lowering and yields a public value.
//! * The *control label* (PC) starts public in every function body. It becomes
//!   secret while evaluating the branches of an `if` whose condition is
//!   secret, the arms of a `match` whose scrutinee is secret, and the clauses
//!   of a `handler` installed under a secret PC.
//! * Sinks: `let` with an annotation, assignment, `ret`, atomic store/CAS,
//!   call arguments, effect-operation arguments, panic payloads and const
//!   initializers. A flow into a sink of label `target` is allowed when both
//!   the source label and the PC are at most `target`:
//!   - source secret at a public sink -> explicit-flow `TYP-MISMATCH`;
//!   - secret PC at a public sink -> implicit-flow `TYP-MISMATCH`.
//!   `secret` sinks accept public and secret values. Unannotated `let`
//!   bindings infer their label from the initializer and the PC.
//! * Calls: a secret argument is allowed only when the corresponding declared
//!   parameter type is secret-labeled (or the declared effect-operation
//!   parameter is secret-labeled). Builtins, indirect calls through function
//!   values and unresolved callees reject secret arguments (fail-closed).
//!   The result label of a named call is the callee's declared return label;
//!   builtin/unknown/indirect results are tainted by their arguments.
//! * Fail-closed: calls, effect `perform`/`resume`, allocation, atomic
//!   store/CAS, module load/unload/checkpoint, task creation and handler
//!   installation are observable operations and are rejected under a secret
//!   PC. `handler` operation clauses receive argument labels from the declared
//!   effect-operation signatures; unknown operation signatures are public
//!   because secret arguments are rejected at every `perform` site. A secret
//!   PC is never cleared except by `declassify` on the value feeding a sink.
//!
//! # Known limitations
//!
//! * Labels are per-value, not per-field: reading any field of a secret record
//!   yields a secret value, and writing one secret field of a public record is
//!   rejected (no field-level declassification).
//! * Generic parameters are not secret-polymorphic: a `secret` argument to a
//!   generic parameter `x` is rejected; write an explicit `secret T` signature.
//! * Label flow is not interprocedural for effects: an effect performed inside
//!   a callee is checked at the callee's `perform` sites.
//! * Secret labels on function values are tracked only from the local's
//!   declared type (`secret fn ...`); the result of an indirect call whose
//!   function type has no local annotation is treated as secret (fail-closed).
//! * The resolved TIR/typed stream erases secret labels, so this is a source
//!   front-end check over the build AST; it is not re-checked by the verifier.

use std::collections::HashMap;

use themis_parser::{
    Diagnostic, Exportable, Expr, ExprExt, ExprKind, HandlerClause, Ident, Item, Module, Pattern,
    Place, Span, Stmt, Type,
};

use crate::diag;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Label {
    Public,
    Secret,
}

impl Label {
    fn join(self, other: Label) -> Label {
        if self.is_secret() || other.is_secret() {
            Label::Secret
        } else {
            Label::Public
        }
    }

    fn is_secret(self) -> bool {
        self == Label::Secret
    }
}

fn join_labels(labels: &[Label]) -> Label {
    let mut out = Label::Public;
    for label in labels {
        out = out.join(*label);
    }
    out
}

#[derive(Debug, Clone)]
struct FnSig {
    params: Vec<Type>,
    ret: Type,
}

#[derive(Debug, Clone)]
struct EffectOpSig {
    effect: String,
    params: Vec<Type>,
    ret: Type,
}

/// Build-wide declarations needed to label calls, consts and nominal record /
/// enum types. Includes every module in the build and `low_level` bodies.
#[derive(Debug, Default)]
struct BuildIndex {
    fns: HashMap<String, Vec<FnSig>>,
    consts: HashMap<String, Vec<Type>>,
    records: HashMap<String, Vec<Type>>,
    /// Record field names paired with their declared types, used to resolve a
    /// function-typed field such as `route.handle` at an indirect call site.
    record_named_fields: HashMap<String, Vec<(String, Type)>>,
    enums: HashMap<String, Vec<Type>>,
    /// Enum variant name -> declared payload type lists (one per declaration).
    variants: HashMap<String, Vec<Vec<Type>>>,
    effect_ops: HashMap<String, Vec<EffectOpSig>>,
}

impl BuildIndex {
    fn build(modules: &[(String, Module)]) -> BuildIndex {
        let mut index = BuildIndex::default();
        for (_, module) in modules {
            index.add_items(&module.items);
        }
        index
    }

    fn add_items(&mut self, items: &[Item]) {
        for item in items {
            match item {
                Item::LowLevel { items: inner, .. } => self.add_items(inner),
                Item::Fn(f) => {
                    self.fns
                        .entry(f.name.name.clone())
                        .or_default()
                        .push(FnSig {
                            params: f.params.iter().map(|p| p.ty.clone()).collect(),
                            ret: f.ret.clone(),
                        });
                }
                Item::Export(e) => match &e.declaration {
                    Exportable::Fn(f) => {
                        self.fns
                            .entry(f.name.name.clone())
                            .or_default()
                            .push(FnSig {
                                params: f.params.iter().map(|p| p.ty.clone()).collect(),
                                ret: f.ret.clone(),
                            });
                    }
                    Exportable::Const(c) => {
                        self.consts
                            .entry(c.name.name.clone())
                            .or_default()
                            .push(c.ty.clone());
                    }
                    Exportable::Capability(_) => {}
                    Exportable::Record(_) | Exportable::Enum(_) => {}
                },
                Item::Const(c) => {
                    self.consts
                        .entry(c.name.name.clone())
                        .or_default()
                        .push(c.ty.clone());
                }
                Item::Record(r) => {
                    let entry = self.records.entry(r.name.name.clone()).or_default();
                    let named = self
                        .record_named_fields
                        .entry(r.name.name.clone())
                        .or_default();
                    for field in r.fields.iter() {
                        entry.push(field.ty.clone());
                        named.push((field.name.name.clone(), field.ty.clone()));
                    }
                }
                Item::Enum(e) => {
                    let entry = self.enums.entry(e.name.name.clone()).or_default();
                    for variant in e.variants.iter() {
                        self.variants
                            .entry(variant.name.name.clone())
                            .or_default()
                            .push(variant.payload.clone());
                        for payload in variant.payload.iter() {
                            entry.push(payload.clone());
                        }
                    }
                }
                Item::Effect(effect) => {
                    for op in effect.ops.iter() {
                        self.effect_ops
                            .entry(op.name.name.clone())
                            .or_default()
                            .push(EffectOpSig {
                                effect: effect.name.name.clone(),
                                params: op.params.iter().map(|p| p.ty.clone()).collect(),
                                ret: op.ret.clone(),
                            });
                    }
                }
                Item::Trait(_) | Item::Impl(_) | Item::Capability(_) | Item::Grant(_) => {}
            }
        }
    }
}

/// True when a value of this AST type carries secret data.
fn type_is_secret(ty: &Type, index: &BuildIndex) -> bool {
    type_is_secret_inner(ty, index, &mut Vec::new())
}

fn type_is_secret_inner(ty: &Type, index: &BuildIndex, visiting: &mut Vec<String>) -> bool {
    match ty {
        Type::Secret { .. } => true,
        Type::Refined { base, .. } => type_is_secret_inner(base, index, visiting),
        Type::Prim { .. } => false,
        Type::Named { name, args, .. } => {
            if args
                .iter()
                .any(|arg| type_is_secret_inner(arg, index, visiting))
            {
                return true;
            }
            if name.name == "Result" || name.name == "Option" {
                return false;
            }
            if visiting.iter().any(|seen| seen == &name.name) {
                return false;
            }
            if let Some(fields) = index.records.get(&name.name) {
                visiting.push(name.name.clone());
                let secret = fields
                    .iter()
                    .any(|field| type_is_secret_inner(field, index, visiting));
                visiting.pop();
                if secret {
                    return true;
                }
            }
            if let Some(payloads) = index.enums.get(&name.name) {
                visiting.push(name.name.clone());
                let secret = payloads
                    .iter()
                    .any(|payload| type_is_secret_inner(payload, index, visiting));
                visiting.pop();
                if secret {
                    return true;
                }
            }
            false
        }
        Type::Tuple { elems, .. } => elems
            .iter()
            .any(|elem| type_is_secret_inner(elem, index, visiting)),
        Type::Record { fields, .. } => fields
            .iter()
            .any(|field| type_is_secret_inner(&field.ty, index, visiting)),
        Type::Array { elem, .. } | Type::Slice { elem, .. } => {
            type_is_secret_inner(elem, index, visiting)
        }
        Type::Linear { inner, .. } | Type::Atomic { inner, .. } => {
            type_is_secret_inner(inner, index, visiting)
        }
        Type::Borrow { target, .. } => type_is_secret_inner(target, index, visiting),
        // A function value is not secret data; its parameters and return type
        // describe flows at call sites, not the label of the function itself.
        Type::Fn { .. } => false,
    }
}

fn label_of_type(ty: &Type, index: &BuildIndex) -> Label {
    if type_is_secret(ty, index) {
        Label::Secret
    } else {
        Label::Public
    }
}

/// Return label of a function-typed value slot, when the AST type is a
/// function type (possibly under `secret`). `None` for non-function types.
fn fn_ret_of_type(ty: &Type, index: &BuildIndex) -> Option<Label> {
    match ty {
        Type::Fn { ret, .. } => Some(label_of_type(ret, index)),
        Type::Secret { inner, .. } => match inner.as_ref() {
            Type::Fn { ret, .. } => Some(Label::Secret.join(label_of_type(ret, index))),
            _ => None,
        },
        _ => None,
    }
}

fn explicit_diag(span: &Span, sink: &str, actual: &str) -> Diagnostic {
    diag::make_in(
        diag::C_MISMATCH,
        "type",
        span,
        vec![format!("no secret data at public sink `{}`", sink)],
        actual.to_string(),
        vec![
            "explicit information flow: a value labeled `secret T` may only reach a `secret`-labeled sink; `declassify expr` is the only explicit lowering".to_string(),
            "IFC is fail-closed: labels propagate through calls, returns, assignments, arrays, records, field access and pattern bindings".to_string(),
        ],
        Vec::new(),
    )
}

fn implicit_diag(span: &Span, sink: &str, action: &str) -> Diagnostic {
    diag::make_in(
        diag::C_MISMATCH,
        "type",
        span,
        vec![format!(
            "control at public sink `{}` independent of secret data",
            sink
        )],
        format!("{} under secret control", action),
        vec![
            "implicit information flow: a public sink cannot depend on a secret condition; declassify the condition or make the sink `secret`-typed".to_string(),
            "IFC is fail-closed: branches, matches, handlers and task scopes under a secret condition are analyzed under secret control".to_string(),
        ],
        Vec::new(),
    )
}

#[derive(Debug, Clone)]
struct Binding {
    label: Label,
    declared_ty: Option<Type>,
    /// Return label of the function value bound here, when known. `None` means
    /// the binding is not a function value or its function type is unknown.
    fn_ret: Option<Label>,
}

#[derive(Debug, Default, Clone)]
struct Env {
    scopes: Vec<Vec<(String, Binding)>>,
}

impl Env {
    fn new() -> Env {
        Env {
            scopes: vec![Vec::new()],
        }
    }

    fn push(&mut self) {
        self.scopes.push(Vec::new());
    }

    fn pop(&mut self) {
        self.scopes.pop();
    }

    fn declare(
        &mut self,
        name: &str,
        label: Label,
        declared_ty: Option<Type>,
        fn_ret: Option<Label>,
    ) {
        if let Some(scope) = self.scopes.last_mut() {
            if let Some((_, binding)) = scope.iter_mut().find(|(key, _)| key == name) {
                binding.label = binding.label.join(label);
                if binding.declared_ty.is_none() {
                    binding.declared_ty = declared_ty;
                }
                if binding.fn_ret.is_none() {
                    binding.fn_ret = fn_ret;
                }
            } else {
                scope.push((
                    name.to_string(),
                    Binding {
                        label,
                        declared_ty,
                        fn_ret,
                    },
                ));
            }
        }
    }

    fn lookup(&self, name: &str) -> Option<&Binding> {
        for scope in self.scopes.iter().rev() {
            if let Some((_, binding)) = scope.iter().find(|(key, _)| key == name) {
                return Some(binding);
            }
        }
        None
    }

    fn set_label(&mut self, name: &str, label: Label) {
        for scope in self.scopes.iter_mut().rev() {
            if let Some((_, binding)) = scope.iter_mut().find(|(key, _)| key == name) {
                binding.label = label;
                return;
            }
        }
    }
}

/// Analyzes one build and returns the IFC diagnostics.
pub(crate) fn check_build(modules: &[(String, Module)]) -> Vec<Diagnostic> {
    let index = BuildIndex::build(modules);
    let mut diags = Vec::new();
    for (_, module) in modules {
        walk_items(&module.items, &index, &mut diags);
    }
    diags
}

fn walk_items(items: &[Item], index: &BuildIndex, diags: &mut Vec<Diagnostic>) {
    for item in items {
        match item {
            Item::Fn(f) => analyze_fn(f, index, diags),
            Item::Export(e) => match &e.declaration {
                Exportable::Fn(f) => analyze_fn(f, index, diags),
                Exportable::Const(c) => analyze_const(c, index, diags),
                Exportable::Capability(_) => {}
                Exportable::Record(_) | Exportable::Enum(_) => {}
            },
            Item::Impl(decl) => {
                for method in decl.items.iter() {
                    analyze_fn(method, index, diags);
                }
            }
            Item::Const(c) => analyze_const(c, index, diags),
            Item::LowLevel { items: inner, .. } => walk_items(inner, index, diags),
            // Trait/effect/record/enum declarations and capability/grant
            // declarations carry no function bodies; record and enum fields
            // enter the build index and are labelled through `type_is_secret`.
            Item::Trait(_)
            | Item::Effect(_)
            | Item::Record(_)
            | Item::Enum(_)
            | Item::Capability(_)
            | Item::Grant(_) => {}
        }
    }
}

fn analyze_fn(f: &themis_parser::FnDecl, index: &BuildIndex, diags: &mut Vec<Diagnostic>) {
    let mut env = Env::new();
    for param in f.params.iter() {
        let label = label_of_type(&param.ty, index);
        let fn_ret = fn_ret_of_type(&param.ty, index);
        env.declare(&param.name.name, label, Some(param.ty.clone()), fn_ret);
    }
    let ret_label = label_of_type(&f.ret, index);
    let mut ctx = FnCtx {
        index,
        diags,
        env,
        pc: Label::Public,
        ret_label,
        fn_name: f.name.name.clone(),
    };
    ctx.walk_block(&f.body);
}

fn analyze_const(c: &themis_parser::ConstDecl, index: &BuildIndex, diags: &mut Vec<Diagnostic>) {
    let target = label_of_type(&c.ty, index);
    let mut ctx = FnCtx {
        index,
        diags,
        env: Env::new(),
        pc: Label::Public,
        ret_label: target,
        fn_name: format!("const {}", c.name.name),
    };
    let source = ctx.eval_expr(&c.value);
    let sink = format!("const `{}`", c.name.name);
    let actual = format!("secret initializer for public const `{}`", c.name.name);
    ctx.check_flow(
        &c.value.span,
        &sink,
        target,
        source,
        "const initializer",
        &actual,
    );
}

struct FnCtx<'a> {
    index: &'a BuildIndex,
    diags: &'a mut Vec<Diagnostic>,
    env: Env,
    pc: Label,
    ret_label: Label,
    fn_name: String,
}

impl<'a> FnCtx<'a> {
    fn local_label(&self, name: &str) -> Label {
        if let Some(binding) = self.env.lookup(name) {
            return binding.label;
        }
        if let Some(types) = self.index.consts.get(name) {
            let mut label = Label::Public;
            for ty in types {
                label = label.join(label_of_type(ty, self.index));
            }
            return label;
        }
        Label::Public
    }

    /// Return label of the function value denoted by `expr`, when it can be
    /// determined from local annotations or declared function/carrier
    /// signatures. `None` means the value is not a known function value or its
    /// function type is unknown.
    fn fn_value_ret_label(&self, expr: &Expr) -> Option<Label> {
        match &expr.kind {
            ExprKind::Ident(id) => {
                if let Some(binding) = self.env.lookup(&id.name) {
                    if let Some(label) = binding.fn_ret {
                        return Some(label);
                    }
                    if let Some(ty) = &binding.declared_ty {
                        // A declared non-function type is not callable; the
                        // type checker reports TYP-NOT-CALLABLE. Do not poison
                        // the result label.
                        return Some(fn_ret_of_type(ty, self.index).unwrap_or(Label::Public));
                    }
                    return None;
                }
                if let Some(sigs) = self.index.fns.get(&id.name) {
                    let mut ret = Label::Public;
                    for sig in sigs {
                        ret = ret.join(label_of_type(&sig.ret, self.index));
                    }
                    return Some(ret);
                }
                if crate::builtins::lookup(&id.name).is_some() {
                    return Some(Label::Public);
                }
                None
            }
            ExprKind::Paren { inner } | ExprKind::Move { expr: inner } => {
                self.fn_value_ret_label(inner)
            }
            ExprKind::Declassify { expr: inner } => self.fn_value_ret_label(inner),
            ExprKind::If {
                then_branch,
                else_branch,
                ..
            } => {
                let then_label = self.fn_value_ret_label(then_branch)?;
                let else_label = self.fn_value_ret_label(else_branch)?;
                Some(then_label.join(else_label))
            }
            ExprKind::Match { arms, .. } => {
                let mut label = Label::Public;
                let mut first = true;
                for arm in arms {
                    let arm_label = self.fn_value_ret_label(&arm.body)?;
                    if first {
                        label = arm_label;
                        first = false;
                    } else {
                        label = label.join(arm_label);
                    }
                }
                Some(label)
            }
            // A function-typed field (for example `route.handle`) has the
            // declared return label of its function type. Resolve the field
            // through the declared record type of its base instead of failing
            // closed on every indirect call through a field.
            ExprKind::Field { .. } => {
                let ty = self.declared_type_of_expr(expr)?;
                fn_ret_of_type(&ty, self.index)
            }
            _ => None,
        }
    }

    /// Declared AST type of a simple lvalue-like expression, when available:
    /// a local or parameter, parentheses/moves around one, or a field chain
    /// whose base has a declared record type. Used only to resolve the return
    /// label of a function-typed field; the type checker owns all type errors.
    fn declared_type_of_expr(&self, expr: &Expr) -> Option<Type> {
        match &expr.kind {
            ExprKind::Ident(id) => self
                .env
                .lookup(&id.name)
                .and_then(|binding| binding.declared_ty.clone()),
            ExprKind::Paren { inner } | ExprKind::Move { expr: inner } => {
                self.declared_type_of_expr(inner)
            }
            ExprKind::Field { base, field } => {
                let base_ty = self.declared_type_of_expr(base)?;
                self.field_declared_type(&base_ty, &field.name)
            }
            _ => None,
        }
    }

    fn field_declared_type(&self, ty: &Type, field: &str) -> Option<Type> {
        match ty {
            Type::Secret { inner, .. } => self.field_declared_type(inner, field),
            Type::Refined { base, .. } => self.field_declared_type(base, field),
            Type::Named { name, .. } => {
                self.index
                    .record_named_fields
                    .get(&name.name)
                    .and_then(|fields| {
                        fields
                            .iter()
                            .find(|(name, _)| name == field)
                            .map(|(_, ty)| ty.clone())
                    })
            }
            Type::Record { fields, .. } => fields
                .iter()
                .find(|candidate| candidate.name.name == field)
                .map(|candidate| candidate.ty.clone()),
            _ => None,
        }
    }

    fn place_label(&self, place: &Place) -> Label {
        match place.parts.first() {
            Some(first) => self.local_label(&first.name),
            None => Label::Public,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn check_flow(
        &mut self,
        span: &Span,
        sink: &str,
        target: Label,
        source: Label,
        action: &str,
        actual: &str,
    ) -> bool {
        if target.is_secret() {
            return true;
        }
        if self.pc.is_secret() {
            self.diags.push(implicit_diag(span, sink, action));
            false
        } else if source.is_secret() {
            self.diags.push(explicit_diag(span, sink, actual));
            false
        } else {
            true
        }
    }

    fn walk_block(&mut self, stmts: &[Stmt]) {
        self.env.push();
        for stmt in stmts.iter() {
            self.walk_stmt(stmt);
        }
        self.env.pop();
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
                let source = self.eval_expr(value);
                if let Some(annotation) = ty {
                    let target = label_of_type(annotation, self.index);
                    let sink = format!("binding `{}`", name.name);
                    let actual = format!("secret initializer for public binding `{}`", name.name);
                    self.check_flow(span, &sink, target, source, "binding initializer", &actual);
                    let fn_ret = fn_ret_of_type(annotation, self.index);
                    self.env
                        .declare(&name.name, target, Some(annotation.clone()), fn_ret);
                } else {
                    let label = source.join(self.pc);
                    let fn_ret = self.fn_value_ret_label(value);
                    self.env.declare(&name.name, label, None, fn_ret);
                }
            }
            Stmt::Assign {
                target,
                value,
                span,
            } => {
                let source = self.eval_expr(value);
                let root = target.parts.first();
                let path: Vec<String> = target.parts.iter().map(|p| p.name.clone()).collect();
                let target_label = match root {
                    Some(first) => self.local_label(&first.name),
                    None => Label::Public,
                };
                let sink = format!("assignment to `{}`", path.join("."));
                let actual = format!(
                    "secret value assigned to public target `{}`",
                    path.join(".")
                );
                let ok = self.check_flow(span, &sink, target_label, source, "assignment", &actual);
                if ok {
                    if let Some(first) = root {
                        let updated = target_label.join(source).join(self.pc);
                        self.env.set_label(&first.name, updated);
                    }
                }
            }
            Stmt::Ret { value, span } => {
                let source = self.eval_expr(value);
                let sink = format!("return of fn `{}`", self.fn_name);
                let actual = format!("secret value returned from fn `{}`", self.fn_name);
                self.check_flow(span, &sink, self.ret_label, source, "return", &actual);
            }
            Stmt::Scope { body, .. } | Stmt::Region { body, .. } => self.walk_block(body),
            Stmt::Task { name, body, span } | Stmt::DetachedTask { name, body, span } => {
                if self.pc.is_secret() {
                    let sink = format!("task `{}`", name.name);
                    self.diags.push(implicit_diag(span, &sink, "task creation"));
                }
                // A task body runs concurrently: it starts with public control
                // and sees the enclosing bindings. Bindings declared inside the
                // task do not escape; the outer labels are unchanged because a
                // task write to a public target from a secret source or under
                // secret control is rejected when it is walked below.
                let saved_env = std::mem::take(&mut self.env);
                let mut task_env = saved_env.clone();
                task_env.push();
                self.env = task_env;
                let saved_pc = self.pc;
                let saved_ret = self.ret_label;
                self.pc = Label::Public;
                self.ret_label = Label::Public;
                for inner in body.iter() {
                    self.walk_stmt(inner);
                }
                self.env = saved_env;
                self.pc = saved_pc;
                self.ret_label = saved_ret;
            }
            Stmt::Checkpoint { span, .. } => {
                if self.pc.is_secret() {
                    self.diags
                        .push(implicit_diag(span, "checkpoint", "checkpoint"));
                }
            }
            Stmt::Load { span, .. } => {
                if self.pc.is_secret() {
                    self.diags
                        .push(implicit_diag(span, "module load", "module load"));
                }
            }
            Stmt::Unload { name, span } => {
                if self.pc.is_secret() {
                    self.diags.push(implicit_diag(
                        span,
                        &format!("module unload `{}`", name.name),
                        "module unload",
                    ));
                }
            }
            Stmt::Expr { expr, .. } => {
                let _ = self.eval_expr(expr);
            }
        }
    }

    fn bind_pattern(&mut self, pattern: &Pattern, label: Label) {
        match pattern {
            Pattern::Ident { name } => {
                if name.name != "none" {
                    self.env.declare(&name.name, label, None, None);
                }
            }
            Pattern::Variant { payload, .. } => {
                for inner in payload.iter() {
                    self.bind_pattern(inner, label);
                }
            }
            Pattern::Record { fields, .. } => {
                for field in fields.iter() {
                    self.bind_pattern(&field.pattern, label);
                }
            }
            Pattern::Wildcard { .. }
            | Pattern::Int { .. }
            | Pattern::String { .. }
            | Pattern::Bool { .. } => {}
        }
    }

    fn eval_expr(&mut self, expr: &Expr) -> Label {
        if let Some(ext) = &expr.ext {
            return match ext {
                ExprExt::Propagate { operand } => self.eval_expr(operand),
                ExprExt::ConvertTo { operand, .. } => self.eval_expr(operand),
                ExprExt::Panic { operand, .. } => {
                    let operand_label = self.eval_expr(operand);
                    if self.pc.is_secret() {
                        self.diags
                            .push(implicit_diag(&expr.span, "panic site", "panic"));
                    } else if operand_label.is_secret() {
                        self.diags.push(explicit_diag(
                            &expr.span,
                            "panic site",
                            "panic payload derived from secret data",
                        ));
                    }
                    Label::Public
                }
                ExprExt::Attenuate { capability, .. } => self.local_label(&capability.name),
            };
        }
        match &expr.kind {
            ExprKind::Int { .. }
            | ExprKind::Float { .. }
            | ExprKind::String { .. }
            | ExprKind::Bool(_)
            | ExprKind::Unit => Label::Public,
            ExprKind::Ident(id) => self.local_label(&id.name),
            ExprKind::BinOp { lhs, rhs, .. } => {
                let left = self.eval_expr(lhs);
                let right = self.eval_expr(rhs);
                left.join(right)
            }
            ExprKind::Not { expr: inner } | ExprKind::Move { expr: inner } => self.eval_expr(inner),
            ExprKind::Borrow { target, .. } => self.eval_expr(target),
            ExprKind::Paren { inner } => self.eval_expr(inner),
            ExprKind::Tuple(elems) | ExprKind::ArrayLit(elems) => {
                let labels: Vec<Label> = elems.iter().map(|e| self.eval_expr(e)).collect();
                join_labels(&labels)
            }
            ExprKind::RecordLit(fields) => {
                let labels: Vec<Label> = fields
                    .iter()
                    .map(|field| self.eval_expr(&field.value))
                    .collect();
                join_labels(&labels)
            }
            ExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let cond_label = self.eval_expr(cond);
                let saved_pc = self.pc;
                self.pc = self.pc.join(cond_label);
                let then_label = self.eval_expr(then_branch);
                let else_label = self.eval_expr(else_branch);
                let branch_pc = self.pc;
                self.pc = saved_pc;
                branch_pc.join(then_label).join(else_label)
            }
            ExprKind::Match { scrutinee, arms } => {
                let scrutinee_label = self.eval_expr(scrutinee);
                let saved_pc = self.pc;
                self.pc = self.pc.join(scrutinee_label);
                let mut result = self.pc;
                for arm in arms.iter() {
                    self.env.push();
                    self.bind_pattern(&arm.pattern, scrutinee_label);
                    let label = self.eval_expr(&arm.body);
                    self.env.pop();
                    result = result.join(label);
                }
                self.pc = saved_pc;
                result
            }
            ExprKind::Atomic { inner } => self.eval_expr(inner),
            ExprKind::Alloc { ty, .. } => {
                if self.pc.is_secret() {
                    self.diags
                        .push(implicit_diag(&expr.span, "allocation", "allocation"));
                }
                label_of_type(ty, self.index)
            }
            ExprKind::Load { place, .. } => self.place_label(place),
            ExprKind::Store { place, value, .. } => {
                let source = self.eval_expr(value);
                let target = self.place_label(place);
                let path: Vec<String> = place.parts.iter().map(|p| p.name.clone()).collect();
                let sink = format!("atomic store to `{}`", path.join("."));
                let actual = format!("secret value stored into public place `{}`", path.join("."));
                self.check_flow(&expr.span, &sink, target, source, "atomic store", &actual);
                Label::Public
            }
            ExprKind::Cas {
                place,
                expected,
                desired,
                ..
            } => {
                let expected_label = self.eval_expr(expected);
                let desired_label = self.eval_expr(desired);
                let source = expected_label.join(desired_label);
                let target = self.place_label(place);
                let path: Vec<String> = place.parts.iter().map(|p| p.name.clone()).collect();
                let sink = format!("atomic cas on `{}`", path.join("."));
                let actual = format!(
                    "secret value in public compare-and-swap on `{}`",
                    path.join(".")
                );
                self.check_flow(&expr.span, &sink, target, source, "atomic cas", &actual);
                Label::Public
            }
            ExprKind::Dispatch { name, args } => self.eval_named_call(&name.name, args, &expr.span),
            ExprKind::Field { base, .. } => self.eval_expr(base),
            ExprKind::Call { callee, args } => {
                if let ExprKind::Ident(id) = &callee.kind {
                    if self.index.fns.contains_key(&id.name)
                        || crate::builtins::lookup(&id.name).is_some()
                    {
                        return self.eval_named_call(&id.name, args, &expr.span);
                    }
                    // Enum variants and predeclared carrier constructors are
                    // pure constructors: their result is labelled by their
                    // payload, not by a call sink.
                    if self.index.variants.contains_key(&id.name) {
                        return self.eval_variant_call(&id.name, args);
                    }
                    if matches!(id.name.as_str(), "ok" | "err" | "some") {
                        let labels: Vec<Label> =
                            args.iter().map(|arg| self.eval_expr(arg)).collect();
                        return join_labels(&labels);
                    }
                }
                self.eval_indirect_call(callee, args, &expr.span)
            }
            ExprKind::Declassify { expr: inner } => {
                // The operand is still analyzed for nested effects and calls;
                // its value label is explicitly lowered to Public.
                let _ = self.eval_expr(inner);
                Label::Public
            }
            ExprKind::Handler { body, clauses } => {
                if self.pc.is_secret() {
                    self.diags.push(implicit_diag(
                        &expr.span,
                        "handler expression",
                        "handler installation",
                    ));
                }
                let body_label = self.eval_expr(body);
                let mut result = self.pc.join(body_label);
                for clause in clauses.iter() {
                    match clause {
                        HandlerClause::Return { binding, body, .. } => {
                            self.env.push();
                            self.env.declare(&binding.name, body_label, None, None);
                            let label = self.eval_expr(body);
                            self.env.pop();
                            result = result.join(label);
                        }
                        HandlerClause::Op {
                            op, params, body, ..
                        } => {
                            self.env.push();
                            for (index, param) in params.iter().enumerate() {
                                let label = self.effect_op_param_label(&op.name, index);
                                self.env.declare(&param.name, label, None, None);
                            }
                            let label = self.eval_expr(body);
                            self.env.pop();
                            result = result.join(label);
                        }
                    }
                }
                result
            }
            ExprKind::Perform { effect, op, args } => {
                self.eval_perform(effect.as_ref(), op, args, &expr.span)
            }
            ExprKind::Resume { value } => {
                let label = self.eval_expr(value);
                if self.pc.is_secret() {
                    self.diags
                        .push(implicit_diag(&expr.span, "handler resumption", "resume"));
                }
                label
            }
        }
    }

    fn effect_op_param_label(&self, op: &str, index: usize) -> Label {
        let Some(sigs) = self.index.effect_ops.get(op) else {
            return Label::Public;
        };
        let mut label = Label::Public;
        let mut found = false;
        for sig in sigs {
            if let Some(ty) = sig.params.get(index) {
                found = true;
                label = label.join(label_of_type(ty, self.index));
            }
        }
        if found {
            label
        } else {
            Label::Public
        }
    }

    fn eval_named_call(&mut self, name: &str, args: &[Expr], span: &Span) -> Label {
        let arg_labels: Vec<Label> = args.iter().map(|arg| self.eval_expr(arg)).collect();
        if self.pc.is_secret() {
            self.diags.push(implicit_diag(
                span,
                &format!("call to `{}`", name),
                "call expression",
            ));
        }
        if let Some(sigs) = self.index.fns.get(name).cloned() {
            let matching: Vec<&FnSig> = sigs
                .iter()
                .filter(|sig| sig.params.len() == args.len())
                .collect();
            if matching.is_empty() {
                for (label, arg) in arg_labels.iter().zip(args.iter()) {
                    if label.is_secret() {
                        self.diags.push(explicit_diag(
                            &arg.span,
                            &format!("call to `{}`", name),
                            &format!(
                                "secret argument to `{}`, which has no matching signature",
                                name
                            ),
                        ));
                    }
                }
                return join_labels(&arg_labels);
            }
            let mut ret = Label::Public;
            for sig in matching.iter() {
                for ((label, arg), param) in
                    arg_labels.iter().zip(args.iter()).zip(sig.params.iter())
                {
                    let param_label = label_of_type(param, self.index);
                    if label.is_secret() && !param_label.is_secret() {
                        self.diags.push(explicit_diag(
                            &arg.span,
                            &format!("parameter of `{}`", name),
                            &format!("secret argument to public parameter of `{}`", name),
                        ));
                    }
                }
                ret = ret.join(label_of_type(&sig.ret, self.index));
            }
            return ret;
        }
        if crate::builtins::lookup(name).is_some() {
            for (label, arg) in arg_labels.iter().zip(args.iter()) {
                if label.is_secret() {
                    self.diags.push(explicit_diag(
                        &arg.span,
                        &format!("builtin call `{}`", name),
                        &format!("secret argument to public builtin `{}`", name),
                    ));
                }
            }
            return join_labels(&arg_labels);
        }
        for (label, arg) in arg_labels.iter().zip(args.iter()) {
            if label.is_secret() {
                self.diags.push(explicit_diag(
                    &arg.span,
                    &format!("call to `{}`", name),
                    &format!("secret argument to unresolved callee `{}`", name),
                ));
            }
        }
        join_labels(&arg_labels)
    }

    fn eval_variant_call(&mut self, name: &str, args: &[Expr]) -> Label {
        let arg_labels: Vec<Label> = args.iter().map(|arg| self.eval_expr(arg)).collect();
        let mut label = join_labels(&arg_labels);
        if let Some(payloads) = self.index.variants.get(name) {
            for payload in payloads {
                for ty in payload {
                    label = label.join(label_of_type(ty, self.index));
                }
            }
        }
        label
    }

    fn eval_indirect_call(&mut self, callee: &Expr, args: &[Expr], span: &Span) -> Label {
        let callee_label = self.eval_expr(callee);
        let arg_labels: Vec<Label> = args.iter().map(|arg| self.eval_expr(arg)).collect();
        if self.pc.is_secret() {
            self.diags
                .push(implicit_diag(span, "indirect call", "call expression"));
        }
        // Resolve the result label. A callee name that resolves to nothing is
        // an unknown-name error reported by the type checker; keep its result
        // public-by-payload to avoid cascading label diagnostics. A call
        // through a local whose function type is unknown is fail-closed secret.
        let mut unresolved_name = false;
        if let ExprKind::Ident(id) = &callee.kind {
            unresolved_name = self.env.lookup(&id.name).is_none()
                && !self.index.fns.contains_key(&id.name)
                && crate::builtins::lookup(&id.name).is_none()
                && !self.index.variants.contains_key(&id.name)
                && !matches!(id.name.as_str(), "ok" | "err" | "some");
        }
        let ret = if unresolved_name {
            join_labels(&arg_labels)
        } else {
            self.fn_value_ret_label(callee).unwrap_or(Label::Secret)
        };
        for (label, arg) in arg_labels.iter().zip(args.iter()) {
            if label.is_secret() {
                self.diags.push(explicit_diag(
                    &arg.span,
                    "indirect call",
                    "secret argument passed through a function value; the parameter label cannot be verified at the call site",
                ));
            }
        }
        callee_label.join(join_labels(&arg_labels)).join(ret)
    }

    fn eval_perform(
        &mut self,
        effect: Option<&Ident>,
        op: &Ident,
        args: &[Expr],
        span: &Span,
    ) -> Label {
        let arg_labels: Vec<Label> = args.iter().map(|arg| self.eval_expr(arg)).collect();
        let sink = format!("effect operation `{}`", op.name);
        if self.pc.is_secret() {
            self.diags.push(implicit_diag(
                span,
                &sink,
                "effect operation under secret control",
            ));
        }
        let sigs: Vec<EffectOpSig> = self
            .index
            .effect_ops
            .get(&op.name)
            .map(|all| {
                all.iter()
                    .filter(|sig| match effect {
                        Some(effect) => &effect.name == &sig.effect,
                        None => true,
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        if sigs.is_empty() {
            for (label, arg) in arg_labels.iter().zip(args.iter()) {
                if label.is_secret() {
                    self.diags.push(explicit_diag(
                        &arg.span,
                        &sink,
                        &format!(
                            "secret argument to effect operation `{}` with no declared signature",
                            op.name
                        ),
                    ));
                }
            }
            return join_labels(&arg_labels);
        }
        let matching: Vec<&EffectOpSig> = sigs
            .iter()
            .filter(|sig| sig.params.len() == args.len())
            .collect();
        if matching.is_empty() {
            for (label, arg) in arg_labels.iter().zip(args.iter()) {
                if label.is_secret() {
                    self.diags.push(explicit_diag(
                        &arg.span,
                        &sink,
                        &format!(
                            "secret argument to effect operation `{}` with no matching arity",
                            op.name
                        ),
                    ));
                }
            }
            return join_labels(&arg_labels);
        }
        let mut ret = Label::Public;
        for sig in matching.iter() {
            for ((label, arg), param) in arg_labels.iter().zip(args.iter()).zip(sig.params.iter()) {
                let param_label = label_of_type(param, self.index);
                if label.is_secret() && !param_label.is_secret() {
                    self.diags.push(explicit_diag(
                        &arg.span,
                        &format!("parameter of effect operation `{}`", op.name),
                        &format!(
                            "secret argument to public parameter of effect operation `{}`",
                            op.name
                        ),
                    ));
                }
            }
            ret = ret.join(label_of_type(&sig.ret, self.index));
        }
        ret
    }
}

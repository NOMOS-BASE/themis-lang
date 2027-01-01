// SPDX-License-Identifier: Apache-2.0

//! Deterministic ANS (typed model) to TIR v0.0.7 lowering.
//!
//! See README.md for the full lowering contract and the CFG-shape table.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use themis_parser::{
    Effects, Exportable, Expr as AstExpr, ExprKind as AstExprKind, FnDecl, GenericParam, Item,
    LifetimeParam, Module, Prim as AstPrim, Stmt as AstStmt, Type as AstType,
};
use themis_tir::{Value, CANONICAL_FORM_VERSION, TIR_SCHEMA_VERSION};
use themis_typeck::{
    CompileTimeBudgets, ConstValue, Limit, MonomorphizationCaps, Prim, SpecializationEntry, Ty,
    TypedArm, TypedDeclaration, TypedDeclarationKind, TypedExpr, TypedExprExt, TypedExprKind,
    TypedFieldPattern, TypedFunction, TypedGenericParam, TypedIdentTarget, TypedModule,
    TypedPattern, TypedPatternKind, TypedPlace, TypedPlaceStep, TypedStmt, TypedStmtKind,
};

use crate::types::{
    parse_type_text, render_tir_type, ty_to_tir, ty_to_tir_annotated, InstIndex, RecordAlias,
};

/// THEMIS-LANG-LDS-001 section 4.6 provisional default recursion depth budget.
const RECURSION_BUDGET_DEFAULT: i64 = 1024;

fn object(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in pairs {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

/// Closed V1 effect keyword set (same list the TIR validator enforces). A
/// declared user effect name in an `effects` list is post-V1 and cannot be
/// represented in V1 TIR.
const V1_EFFECT_KEYWORDS: [&str; 11] = [
    "memory_mutate",
    "filesystem",
    "network",
    "process_control",
    "clock",
    "random",
    "logging",
    "device",
    "environment",
    "task_control",
    "cancel",
];

/// Post-V1 syntax that the V1 TIR lowering cannot represent semantically.
/// Returning a clear error here is deliberate: silently dropping handler
/// clauses, effect declarations, specialization markers or detached task
/// lifetimes would miscompile the program. `secret`/`refine` type wrappers are
/// not listed because they erase to their base type (matching V1 type
/// resolution), and `declassify` is a runtime identity.
pub(crate) fn unsupported_post_v1_construct(module: &Module) -> Option<String> {
    for item in &module.items {
        if let Some(message) = unsupported_in_item(item) {
            return Some(message);
        }
    }
    None
}

fn unsupported_in_item(item: &Item) -> Option<String> {
    match item {
        Item::Effect(decl) => Some(format!(
            "user-defined effect declaration `effect {}` (post-V1 effect handlers have no V1 TIR representation)",
            decl.name.name
        )),
        Item::Fn(function) => unsupported_in_fn(function),
        Item::Record(record) => {
            for field in &record.fields {
                if let Some(message) = unsupported_in_type(&field.ty) {
                    return Some(message);
                }
            }
            None
        }
        Item::Enum(enumeration) => {
            for variant in &enumeration.variants {
                for payload in &variant.payload {
                    if let Some(message) = unsupported_in_type(payload) {
                        return Some(message);
                    }
                }
            }
            None
        }
        Item::Trait(trait_decl) => {
            for sig in &trait_decl.sigs {
                if let Some(message) = unsupported_in_trait_sig(sig) {
                    return Some(message);
                }
            }
            None
        }
        Item::Impl(decl) => {
            if decl.special {
                return Some(
                    "trait specialization `impl special ...` (post-V1 specialization has no V1 TIR representation)"
                        .to_string(),
                );
            }
            if let Some(message) = unsupported_in_type(&decl.for_type) {
                return Some(message);
            }
            for function in &decl.items {
                if let Some(message) = unsupported_in_fn(function) {
                    return Some(message);
                }
            }
            None
        }
        Item::Const(konst) => unsupported_in_type(&konst.ty)
            .or_else(|| unsupported_in_expr(&konst.value)),
        Item::Export(export) => match &export.declaration {
            Exportable::Fn(function) => unsupported_in_fn(function),
            Exportable::Const(konst) => unsupported_in_type(&konst.ty)
                .or_else(|| unsupported_in_expr(&konst.value)),
            Exportable::Capability(_) => None,
            // Exported type declarations are normalized away before lowering;
            // the TIR export table remains limited to fn/capability/const.
            Exportable::Record(_) | Exportable::Enum(_) => None,
        },
        Item::Capability(_) | Item::Grant(_) => None,
        Item::LowLevel { items, .. } => items.iter().find_map(unsupported_in_item),
    }
}

fn unsupported_in_fn(function: &FnDecl) -> Option<String> {
    if function.dependent {
        return Some(
            "dependent fn declaration (post-V1 dependent functions have no V1 TIR representation)"
                .to_string(),
        );
    }
    if let Some(message) = unsupported_in_effects(&function.effects) {
        return Some(message);
    }
    for param in &function.params {
        if let Some(message) = unsupported_in_type(&param.ty) {
            return Some(message);
        }
    }
    unsupported_in_type(&function.ret)
        .or_else(|| function.body.iter().find_map(unsupported_in_stmt))
}

fn unsupported_in_trait_sig(sig: &themis_parser::TraitSig) -> Option<String> {
    if sig.dependent {
        return Some(
            "dependent fn signature (post-V1 dependent functions have no V1 TIR representation)"
                .to_string(),
        );
    }
    if let Some(message) = unsupported_in_effects(&sig.effects) {
        return Some(message);
    }
    for param in &sig.params {
        if let Some(message) = unsupported_in_type(&param.ty) {
            return Some(message);
        }
    }
    unsupported_in_type(&sig.ret)
}

fn unsupported_in_effects(effects: &Effects) -> Option<String> {
    match effects {
        Effects::None { .. } => None,
        Effects::Set { refs, .. } => refs
            .iter()
            .find(|reference| !V1_EFFECT_KEYWORDS.contains(&reference.name.as_str()))
            .map(|reference| {
                format!(
                    "user-defined effect `{}` in an effects list (only the closed V1 effect keyword set is lowerable to V1 TIR)",
                    reference.name
                )
            }),
    }
}

fn unsupported_in_type(ty: &AstType) -> Option<String> {
    match ty {
        AstType::Prim { .. } => None,
        AstType::Named { args, .. } => args.iter().find_map(unsupported_in_type),
        AstType::Tuple { elems, .. } => elems.iter().find_map(unsupported_in_type),
        AstType::Record { fields, .. } => fields
            .iter()
            .find_map(|field| unsupported_in_type(&field.ty)),
        AstType::Array { elem, size, .. } => {
            let numeric = !size.name.is_empty()
                && size.name.chars().all(|ch| ch.is_ascii_digit() || ch == '_');
            if !numeric {
                return Some(format!(
                    "identifier-indexed array size `array ... {}` (post-V1 dependent arrays have no V1 TIR representation)",
                    size.name
                ));
            }
            unsupported_in_type(elem)
        }
        AstType::Slice { elem, .. } | AstType::Linear { inner: elem, .. } => {
            unsupported_in_type(elem)
        }
        AstType::Atomic { inner, .. } => unsupported_in_type(inner),
        AstType::Borrow { target, .. } => unsupported_in_type(target),
        AstType::Fn {
            params,
            ret,
            dependent,
            ..
        } => {
            if *dependent {
                return Some(
                    "dependent fn type (post-V1 dependent functions have no V1 TIR representation)"
                        .to_string(),
                );
            }
            params
                .iter()
                .find_map(unsupported_in_type)
                .or_else(|| unsupported_in_type(ret))
        }
        // `secret T` / `refine T where ...` both erase to their base type in
        // V1 TIR (the V1 resolver unwraps them). The refinement predicate is
        // static metadata and is not lowered, but unsupported post-V1
        // expressions inside it are still rejected so nothing hides there.
        AstType::Secret { inner, .. } => unsupported_in_type(inner),
        AstType::Refined {
            base, predicate, ..
        } => unsupported_in_type(base).or_else(|| unsupported_in_expr(predicate)),
    }
}

fn unsupported_in_stmt(stmt: &AstStmt) -> Option<String> {
    match stmt {
        AstStmt::Let { ty, value, .. } => ty
            .as_ref()
            .and_then(unsupported_in_type)
            .or_else(|| unsupported_in_expr(value)),
        AstStmt::Assign { value, .. } => unsupported_in_expr(value),
        AstStmt::Ret { value, .. } => unsupported_in_expr(value),
        AstStmt::Scope { body, .. } | AstStmt::Task { body, .. } | AstStmt::Region { body, .. } => {
            body.iter().find_map(unsupported_in_stmt)
        }
        AstStmt::DetachedTask { name, .. } => Some(format!(
            "detached task `{}` (post-V1 detached tasks have no V1 TIR representation)",
            name.name
        )),
        AstStmt::Checkpoint { .. } | AstStmt::Load { .. } | AstStmt::Unload { .. } => None,
        AstStmt::Expr { expr, .. } => unsupported_in_expr(expr),
    }
}

fn unsupported_in_expr(expr: &AstExpr) -> Option<String> {
    if let Some(ext) = &expr.ext {
        return match ext {
            themis_parser::ExprExt::Attenuate { .. } => None,
            themis_parser::ExprExt::Propagate { operand }
            | themis_parser::ExprExt::ConvertTo { operand, .. }
            | themis_parser::ExprExt::Panic { operand, .. } => unsupported_in_expr(operand),
        };
    }
    match &expr.kind {
        AstExprKind::Int { .. }
        | AstExprKind::Float { .. }
        | AstExprKind::String { .. }
        | AstExprKind::Bool(_)
        | AstExprKind::Unit
        | AstExprKind::Ident(_)
        | AstExprKind::Alloc { .. } => None,
        AstExprKind::BinOp { lhs, rhs, .. } => {
            unsupported_in_expr(lhs).or_else(|| unsupported_in_expr(rhs))
        }
        AstExprKind::Not { expr }
        | AstExprKind::Move { expr }
        | AstExprKind::Atomic { inner: expr }
        | AstExprKind::Paren { inner: expr }
        | AstExprKind::Declassify { expr } => unsupported_in_expr(expr),
        AstExprKind::Borrow { target, .. } => unsupported_in_expr(target),
        AstExprKind::Tuple(items) | AstExprKind::ArrayLit(items) => {
            items.iter().find_map(unsupported_in_expr)
        }
        AstExprKind::RecordLit(fields) => {
            fields.iter().find_map(|field| unsupported_in_expr(&field.value))
        }
        AstExprKind::If {
            cond,
            then_branch,
            else_branch,
        } => unsupported_in_expr(cond)
            .or_else(|| unsupported_in_expr(then_branch))
            .or_else(|| unsupported_in_expr(else_branch)),
        AstExprKind::Match { scrutinee, arms } => unsupported_in_expr(scrutinee)
            .or_else(|| arms.iter().find_map(|arm| unsupported_in_expr(&arm.body))),
        AstExprKind::Load { .. } => None,
        AstExprKind::Store { value, .. } => unsupported_in_expr(value),
        AstExprKind::Cas {
            expected, desired, ..
        } => unsupported_in_expr(expected).or_else(|| unsupported_in_expr(desired)),
        AstExprKind::Dispatch { args, .. } => args.iter().find_map(unsupported_in_expr),
        AstExprKind::Field { base, .. } => unsupported_in_expr(base),
        AstExprKind::Call { callee, args } => {
            unsupported_in_expr(callee).or_else(|| args.iter().find_map(unsupported_in_expr))
        }
        AstExprKind::Handler { .. } => Some(
            "handler expression (post-V1 effect handlers have no V1 TIR representation)".to_string(),
        ),
        AstExprKind::Perform { op, .. } => Some(format!(
            "perform expression `perform {}` (post-V1 effect operations have no V1 TIR representation)",
            op.name
        )),
        AstExprKind::Resume { .. } => Some(
            "resume expression (post-V1 handler resumption has no V1 TIR representation)"
                .to_string(),
        ),
    }
}

fn string(value: &str) -> Value {
    Value::String(value.to_string())
}

fn coverage_value() -> Value {
    object(vec![
        ("effects", string("incomplete")),
        ("capabilities", string("incomplete")),
    ])
}

/// Typed coverage markers for a function (schema 0.0.7 section 1.8). The
/// optional `obligations` marker is emitted only when the typed model records
/// one.
fn function_coverage_value(coverage: &themis_typeck::TypedCoverage) -> Value {
    let mut pairs = vec![
        ("effects", string(&coverage.effects)),
        ("capabilities", string(&coverage.capabilities)),
        ("regions", string(&coverage.regions)),
    ];
    if let Some(obligations) = &coverage.obligations {
        pairs.push(("obligations", string(obligations)));
    }
    object(pairs)
}

/// AST items in source order with `low_level` blocks omitted (the typed
/// declaration stream skips the block marker itself).
fn aligned_items(module: &Module) -> Vec<&Item> {
    module
        .items
        .iter()
        .filter(|item| !matches!(item, Item::LowLevel { .. }))
        .collect()
}

fn module_has_low_level(module: &Module) -> bool {
    module
        .items
        .iter()
        .any(|item| matches!(item, Item::LowLevel { .. }))
}

/// AST functions declared inside `low_level` blocks, in source order, with
/// their export version when the low-level function is exported.
fn low_level_functions(module: &Module) -> Vec<(&FnDecl, Option<String>)> {
    let mut out = Vec::new();
    fn walk_low<'a>(items: &'a [Item], out: &mut Vec<(&'a FnDecl, Option<String>)>) {
        for item in items {
            match item {
                Item::Fn(f) => out.push((f, None)),
                Item::Export(exp) => {
                    if let Exportable::Fn(f) = &exp.declaration {
                        out.push((f, Some(exp.version.name.clone())));
                    }
                }
                Item::LowLevel { items: inner, .. } => walk_low(inner, out),
                _ => {}
            }
        }
    }
    for item in &module.items {
        if let Item::LowLevel { items: inner, .. } = item {
            walk_low(inner, &mut out);
        }
    }
    out
}

fn ast_type_to_tir(ty: &AstType) -> Result<Value, String> {
    match ty {
        AstType::Prim { kind, .. } => Ok(object(vec![(
            "kind",
            string(match kind {
                AstPrim::Int => "i64",
                AstPrim::Float => "f64",
                AstPrim::Bool => "bool",
                AstPrim::Text => "text",
                AstPrim::Bytes => "bytes",
                AstPrim::Unit => "unit",
                AstPrim::Allocator => "allocator",
            }),
        )])),
        AstType::Named { name, args, .. } => {
            let mut converted = Vec::new();
            for arg in args {
                converted.push(ast_type_to_tir(arg)?);
            }
            match (name.name.as_str(), converted.len()) {
                ("Result", 2) | ("Option", 1) => {
                    if name.name == "Result" {
                        Ok(object(vec![
                            ("kind", string("result")),
                            ("ok", converted[0].clone()),
                            ("error", converted[1].clone()),
                        ]))
                    } else {
                        Ok(object(vec![
                            ("kind", string("option")),
                            ("element", converted[0].clone()),
                        ]))
                    }
                }
                _ => Ok(object(vec![
                    ("kind", string("enum")),
                    ("name", string(&name.name)),
                    ("args", Value::Array(converted)),
                ])),
            }
        }
        AstType::Tuple { elems, .. } => {
            let mut converted = Vec::new();
            for elem in elems {
                converted.push(ast_type_to_tir(elem)?);
            }
            Ok(object(vec![
                ("kind", string("tuple")),
                ("elements", Value::Array(converted)),
            ]))
        }
        AstType::Record { fields, .. } => {
            let mut converted = Vec::new();
            for field in fields {
                converted.push(object(vec![
                    ("name", string(&field.name.name)),
                    ("type", ast_type_to_tir(&field.ty)?),
                ]));
            }
            Ok(object(vec![
                ("kind", string("record")),
                ("fields", Value::Array(converted)),
            ]))
        }
        AstType::Array { elem, size, .. } => {
            let size_value: u64 = size
                .name
                .parse()
                .map_err(|_| format!("low_level array size {:?} is not an integer", size.name))?;
            Ok(object(vec![
                ("kind", string("array")),
                ("element", ast_type_to_tir(elem)?),
                ("size", Value::Int(size_value as i64)),
            ]))
        }
        AstType::Slice { elem, .. } => Ok(object(vec![
            ("kind", string("slice")),
            ("element", ast_type_to_tir(elem)?),
        ])),
        AstType::Linear { inner, .. } => Ok(object(vec![
            ("kind", string("linear")),
            ("element", ast_type_to_tir(inner)?),
        ])),
        AstType::Atomic { inner, .. } => Ok(object(vec![
            ("kind", string("atomic")),
            ("element", ast_type_to_tir(inner)?),
        ])),
        AstType::Borrow {
            region,
            mutable,
            target,
            ..
        } => Ok(object(vec![
            ("kind", string("borrow")),
            ("region", string(&region.name)),
            ("mutable", Value::Bool(*mutable)),
            ("target", ast_type_to_tir(target)?),
        ])),
        AstType::Fn { params, ret, .. } => {
            let mut converted = Vec::new();
            for param in params {
                converted.push(ast_type_to_tir(param)?);
            }
            Ok(object(vec![
                ("kind", string("fn")),
                ("params", Value::Array(converted)),
                ("result", ast_type_to_tir(ret)?),
            ]))
        }
        // Post-V1 information-flow and refinement type wrappers have no TIR
        // type representation in V1: unwrap to the base type, matching the
        // V1 type resolver. The refinement predicate is not lowered.
        AstType::Secret { inner, .. } => ast_type_to_tir(inner),
        AstType::Refined { base, .. } => ast_type_to_tir(base),
    }
}

fn ast_effects_value(effects: &Effects) -> Value {
    match effects {
        Effects::None { .. } => Value::Array(Vec::new()),
        Effects::Set { refs, .. } => Value::Array(refs.iter().map(|r| string(&r.name)).collect()),
    }
}

/// Minimal direct AST lowerer for a `low_level` function (schema 0.0.7 keeps
/// these functions in module.functions with the `low_level` marker and the
/// three incomplete coverage markers). Intentional ponytail scope: straight
/// line let/ret/expressions over scalar literals, parameters, binop, unary,
/// move and paren; control flow inside a low_level function is rejected with
/// a clear error instead of silently dropped.
struct LowLevelLowerer {
    env: BTreeMap<String, (String, Value)>,
    instructions: Vec<Value>,
    next_value: u64,
    terminator: Option<Value>,
}

impl LowLevelLowerer {
    fn new() -> Self {
        LowLevelLowerer {
            env: BTreeMap::new(),
            instructions: Vec::new(),
            next_value: 0,
            terminator: None,
        }
    }

    fn new_value(&mut self) -> String {
        let id = format!("v{}", self.next_value);
        self.next_value += 1;
        id
    }

    fn emit(&mut self, kind: &str, pairs: Vec<(&str, Value)>, ty: Value) -> String {
        let id = self.new_value();
        let mut fields = vec![("kind", string(kind)), ("id", string(&id)), ("type", ty)];
        fields.extend(pairs);
        self.instructions.push(object(fields));
        id
    }

    fn lower_expr(&mut self, expr: &AstExpr) -> Result<(String, Value), String> {
        match &expr.kind {
            AstExprKind::Int { text } => {
                let cleaned: String = text.chars().filter(|c| *c != '_').collect();
                let value: i64 = cleaned
                    .parse()
                    .map_err(|_| format!("low_level integer literal {:?} is out of range", text))?;
                let ty = object(vec![("kind", string("i64"))]);
                let id = self.emit("const", vec![("value", Value::Int(value))], ty.clone());
                Ok((id, ty))
            }
            AstExprKind::Bool(value) => {
                let ty = object(vec![("kind", string("bool"))]);
                let id = self.emit("const", vec![("value", Value::Bool(*value))], ty.clone());
                Ok((id, ty))
            }
            AstExprKind::Unit => {
                let ty = object(vec![("kind", string("unit"))]);
                let id = self.emit("const", vec![("value", Value::Null)], ty.clone());
                Ok((id, ty))
            }
            AstExprKind::String { text } => {
                let ty = object(vec![("kind", string("text"))]);
                let id = self.emit(
                    "const",
                    vec![("value", string(&themis_parser::string_literal_value(text)))],
                    ty.clone(),
                );
                Ok((id, ty))
            }
            AstExprKind::Ident(id) => self
                .env
                .get(&id.name)
                .cloned()
                .ok_or_else(|| format!("low_level identifier {:?} is not bound", id.name)),
            AstExprKind::Paren { inner } => self.lower_expr(inner),
            AstExprKind::Not { expr } => {
                let (operand, _) = self.lower_expr(expr)?;
                let ty = object(vec![("kind", string("bool"))]);
                let id = self.emit(
                    "unary",
                    vec![("op", string("not")), ("operand", string(&operand))],
                    ty.clone(),
                );
                Ok((id, ty))
            }
            AstExprKind::Move { expr } => {
                let (operand, ty) = self.lower_expr(expr)?;
                let id = self.emit("move", vec![("value", string(&operand))], ty.clone());
                Ok((id, ty))
            }
            AstExprKind::BinOp { op, lhs, rhs } => {
                let (left, left_ty) = self.lower_expr(lhs)?;
                let (right, right_ty) = self.lower_expr(rhs)?;
                let op_name = op.as_str();
                let ty = match op_name {
                    "add" | "sub" | "mul" | "div" | "rem" => left_ty.clone(),
                    _ => object(vec![("kind", string("bool"))]),
                };
                let _ = right_ty;
                let id = self.emit(
                    "binop",
                    vec![
                        ("op", string(op_name)),
                        (
                            "operands",
                            Value::Array(vec![string(&left), string(&right)]),
                        ),
                    ],
                    ty.clone(),
                );
                Ok((id, ty))
            }
            _ => Err(
                "low_level function expression kind is outside the minimal direct lowering subset"
                    .to_string(),
            ),
        }
    }

    fn lower_stmt(&mut self, stmt: &AstStmt) -> Result<(), String> {
        match stmt {
            AstStmt::Ret { value, .. } => {
                let (id, _) = self.lower_expr(value)?;
                self.terminator = Some(object(vec![
                    ("kind", string("return")),
                    ("value", string(&id)),
                ]));
                Ok(())
            }
            AstStmt::Let {
                name,
                ty: Some(ty),
                value,
                ..
            } => {
                let (value_id, _) = self.lower_expr(value)?;
                let let_ty = ast_type_to_tir(ty)?;
                let let_id = self.emit(
                    "let",
                    vec![("name", string(&name.name)), ("value", string(&value_id))],
                    let_ty.clone(),
                );
                self.env.insert(name.name.clone(), (let_id, let_ty));
                Ok(())
            }
            _ => Err(
                "low_level function statement kind is outside the minimal direct lowering subset"
                    .to_string(),
            ),
        }
    }
}

fn lower_low_level_function(
    fn_decl: &FnDecl,
    function_id: &str,
    symbol_id: &str,
    export_version: Option<&str>,
) -> Result<Value, String> {
    let mut lowerer = LowLevelLowerer::new();
    let mut arguments = Vec::new();
    for param in &fn_decl.params {
        let value_id = lowerer.new_value();
        let ty = ast_type_to_tir(&param.ty)?;
        let mut pairs = vec![
            ("id", string(&value_id)),
            ("name", string(&param.name.name)),
            ("type", ty.clone()),
        ];
        if let Some(modifier) = &param.modifier {
            let text = match modifier {
                themis_parser::ParamMod::Move => "move",
                themis_parser::ParamMod::Allocator => "allocator",
                themis_parser::ParamMod::Grant => "grant",
                themis_parser::ParamMod::Region => "region",
                themis_parser::ParamMod::Cancel => "cancel",
            };
            pairs.push(("modifier", string(text)));
        }
        if param.modifier == Some(themis_parser::ParamMod::Grant) && !param.requires.is_empty() {
            pairs.push((
                "requires",
                Value::Array(
                    param
                        .requires
                        .iter()
                        .map(|right| string(right.as_str()))
                        .collect(),
                ),
            ));
        }
        lowerer.env.insert(param.name.name.clone(), (value_id, ty));
        arguments.push(object(pairs));
    }
    for stmt in &fn_decl.body {
        lowerer.lower_stmt(stmt)?;
    }
    let terminator = lowerer
        .terminator
        .unwrap_or_else(|| object(vec![("kind", string("unreachable"))]));
    let mut params = Vec::new();
    for param in &fn_decl.params {
        params.push(ast_type_to_tir(&param.ty)?);
    }
    let signature = object(vec![
        ("params", Value::Array(params)),
        ("result", ast_type_to_tir(&fn_decl.ret)?),
    ]);
    let block = object(vec![
        ("id", string("b0")),
        ("instructions", Value::Array(lowerer.instructions)),
        ("terminator", terminator),
    ]);
    let region = object(vec![
        ("id", string("r0")),
        ("kind", string("function_body")),
        ("blocks", Value::Array(vec![block])),
        ("coverage", coverage_value()),
    ]);
    let visibility = if export_version.is_some() {
        "public"
    } else {
        "private"
    };
    let pairs = vec![
        ("id", string(function_id)),
        ("symbol_id", string(symbol_id)),
        ("display_name", string(&fn_decl.name.name)),
        ("visibility", string(visibility)),
        ("signature", signature),
        ("arguments", Value::Array(arguments)),
        ("entry_block", string("b0")),
        ("regions", Value::Array(vec![region])),
        (
            "coverage",
            object(vec![
                ("effects", string("incomplete")),
                ("capabilities", string("incomplete")),
                ("regions", string("incomplete")),
            ]),
        ),
        ("effects", ast_effects_value(&fn_decl.effects)),
        (
            "generic_params",
            ast_generic_params_value(&fn_decl.generic_params),
        ),
        (
            "lifetime_params",
            ast_lifetime_params_value(&fn_decl.lifetime_params),
        ),
        ("low_level", Value::Bool(true)),
    ];
    Ok(object(pairs))
}

/// Deterministic conversion-relation id for an Option propagate, which has no
/// error payload and therefore no declared Convert relation (DR-LDS-O07).
fn option_relation_id(element: &Ty) -> Result<String, String> {
    let text = render_tir_type(element)?;
    let sanitized: String = text
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect();
    Ok(format!("rel_option_{}", sanitized))
}

/// The type checker encodes `capability NAME` as a marker enum.
fn capability_name_of_ty(ty: &Ty) -> Option<String> {
    match ty {
        Ty::Enum { name, args } if args.is_empty() => {
            name.strip_prefix("capability ").map(str::to_string)
        }
        _ => None,
    }
}

/// Whether a type may carry a capability component. Capability values are
/// linear and tracked directly; a capability inside a record, tuple, sum or
/// other composite is outside the linear capability fragment for ownership
/// tracking, but it can still escape through a return, so value escape must
/// look inside such composites.
fn ty_can_carry_capability(ty: &Ty) -> bool {
    match ty {
        Ty::Prim(_) | Ty::Fn { .. } | Ty::Param(_) | Ty::Var(_) | Ty::Error => false,
        Ty::Enum { name, .. } => {
            if matches!(name.as_str(), "Region" | "Arena") {
                false
            } else {
                // A capability type and any user enum (whose payload may carry
                // a capability) are conservatively treated as carriers.
                true
            }
        }
        Ty::Record(fields) => fields
            .iter()
            .any(|(_, field)| ty_can_carry_capability(field)),
        Ty::Tuple(elements) => elements.iter().any(ty_can_carry_capability),
        Ty::Array(element, _) | Ty::Slice(element) | Ty::Option { element } => {
            ty_can_carry_capability(element)
        }
        Ty::Linear(element)
        | Ty::Atomic(element)
        | Ty::Borrow {
            target: element, ..
        } => ty_can_carry_capability(element),
        Ty::Result { ok, error } => ty_can_carry_capability(ok) || ty_can_carry_capability(error),
    }
}

fn push_str_field(out: &mut Vec<String>, value: &Value, key: &str) {
    if let Some(text) = value.get(key).and_then(Value::as_str) {
        out.push(text.to_string());
    }
}

fn push_str_array(out: &mut Vec<String>, value: &Value, key: &str) {
    if let Some(items) = value.get(key).and_then(Value::as_array) {
        for item in items {
            if let Some(text) = item.as_str() {
                out.push(text.to_string());
            }
        }
    }
}

/// Value ids read by one TIR instruction, covering every instruction that can
/// carry or wrap a capability value on a return path.
fn instruction_operand_ids(instruction: &Value) -> Vec<String> {
    let mut out = Vec::new();
    match instruction
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("")
    {
        "let" | "move" | "borrow" | "ok" | "err" | "some" | "atomic" | "unary" | "convert"
        | "propagate" | "panic" => {
            push_str_field(&mut out, instruction, "value");
            push_str_field(&mut out, instruction, "operand");
        }
        "field" => push_str_field(&mut out, instruction, "base"),
        "scrutinee_field" | "variant_payload" | "payload" => {
            push_str_field(&mut out, instruction, "scrutinee")
        }
        "load_atomic" => push_str_field(&mut out, instruction, "place"),
        "store_atomic" => {
            push_str_field(&mut out, instruction, "place");
            push_str_field(&mut out, instruction, "value");
        }
        "cas" => {
            push_str_field(&mut out, instruction, "place");
            push_str_field(&mut out, instruction, "expected");
            push_str_field(&mut out, instruction, "desired");
        }
        "tuple" | "array_literal" => push_str_array(&mut out, instruction, "elements"),
        "call" | "call_indirect" => push_str_array(&mut out, instruction, "arguments"),
        "variant" => push_str_array(&mut out, instruction, "payload"),
        "record_literal" => {
            if let Some(fields) = instruction.get("fields").and_then(Value::as_array) {
                for field in fields {
                    push_str_field(&mut out, field, "value");
                }
            }
        }
        _ => {}
    }
    out
}

fn edge_target_and_args(edge: &Value) -> Option<(String, Vec<String>)> {
    let target = edge.get("target")?.as_str()?.to_string();
    let mut args = Vec::new();
    push_str_array(&mut args, edge, "args");
    Some((target, args))
}

fn terminator_edges(terminator: &Value) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    match terminator.get("kind").and_then(Value::as_str).unwrap_or("") {
        "br" => {
            if let Some(edge) = edge_target_and_args(terminator) {
                out.push(edge);
            }
        }
        "cond_br" => {
            for key in ["then", "else"] {
                if let Some(edge) = terminator.get(key).and_then(edge_target_and_args) {
                    out.push(edge);
                }
            }
        }
        "switch" => {
            if let Some(arms) = terminator.get("arms").and_then(Value::as_array) {
                for arm in arms {
                    if let Some(edge) = edge_target_and_args(arm) {
                        out.push(edge);
                    }
                }
            }
            if let Some(default) = terminator.get("default") {
                if !matches!(default, Value::Null) {
                    if let Some(edge) = edge_target_and_args(default) {
                        out.push(edge);
                    }
                }
            }
        }
        _ => {}
    }
    out
}

fn generic_params_value(params: &[TypedGenericParam]) -> Value {
    let mut out = Vec::new();
    for param in params {
        let mut pairs = vec![("name", string(&param.name))];
        if let Some(bound) = &param.bound {
            pairs.push(("bound", string(bound)));
        }
        out.push(object(pairs));
    }
    Value::Array(out)
}

fn ast_generic_params_value(params: &[GenericParam]) -> Value {
    let mut out = Vec::new();
    for param in params {
        let mut pairs = vec![("name", string(&param.name.name))];
        if let Some(bound) = &param.bound {
            pairs.push(("bound", string(&bound.name)));
        }
        out.push(object(pairs));
    }
    Value::Array(out)
}

fn ast_lifetime_params_value(params: &[LifetimeParam]) -> Value {
    Value::Array(
        params
            .iter()
            .map(|param| string(&param.name.name))
            .collect(),
    )
}

fn effects_value(effects: &[String]) -> Value {
    Value::Array(effects.iter().map(|effect| string(effect)).collect())
}

fn signature_value(
    function: &TypedFunction,
    ast_fn: &FnDecl,
    insts: &InstIndex,
) -> Result<Value, String> {
    if function.params.len() != ast_fn.params.len() {
        return Err(format!(
            "function {:?} has {} typed parameters but {} AST parameters",
            function.name,
            function.params.len(),
            ast_fn.params.len()
        ));
    }
    let mut params = Vec::new();
    for (param, ast_param) in function.params.iter().zip(ast_fn.params.iter()) {
        params.push(ty_to_tir_annotated(&param.ty, &ast_param.ty, insts)?);
    }
    Ok(object(vec![
        ("params", Value::Array(params)),
        (
            "result",
            ty_to_tir_annotated(&function.ret, &ast_fn.ret, insts)?,
        ),
    ]))
}

fn ast_fn_decls(module: &Module) -> Vec<&FnDecl> {
    let mut out = Vec::new();
    for item in &module.items {
        match item {
            Item::Fn(function) => out.push(function),
            Item::Export(export) => {
                if let Exportable::Fn(function) = &export.declaration {
                    out.push(function);
                }
            }
            Item::Impl(decl) => {
                for method in &decl.items {
                    out.push(method);
                }
            }
            _ => {}
        }
    }
    out
}

fn build_inst_index(typed: &TypedModule) -> InstIndex {
    let mut index = InstIndex::new();
    for inst in &typed.type_instantiations {
        if inst.kind != "record" {
            continue;
        }
        let key = (inst.span.start_byte, inst.span.end_byte);
        index.entry(key).or_insert_with(|| RecordAlias {
            name: inst.name.clone(),
            type_args: inst.type_args.clone(),
        });
    }
    index
}

fn check_alignment(
    decl: &TypedDeclaration,
    item: &Item,
    typed: &TypedModule,
) -> Result<(), String> {
    let span = item.span();
    if decl.span.start_byte != span.start_byte || decl.span.end_byte != span.end_byte {
        return Err(format!(
            "typed declaration {:?} span {}..{} does not match AST item span {}..{}",
            decl.name, decl.span.start_byte, decl.span.end_byte, span.start_byte, span.end_byte
        ));
    }
    match (&decl.kind, item) {
        (TypedDeclarationKind::Record { fields, .. }, Item::Record(record)) => {
            if decl.name != record.name.name {
                return Err(format!(
                    "typed record name {:?} does not match AST record {:?}",
                    decl.name, record.name.name
                ));
            }
            if fields.len() != record.fields.len() {
                return Err(format!(
                    "record {:?} has {} typed fields but {} AST fields",
                    decl.name,
                    fields.len(),
                    record.fields.len()
                ));
            }
            for ((field_name, _), ast_field) in fields.iter().zip(record.fields.iter()) {
                if field_name != &ast_field.name.name {
                    return Err(format!(
                        "record {:?} typed field {:?} does not match AST field {:?}",
                        decl.name, field_name, ast_field.name.name
                    ));
                }
            }
        }
        (TypedDeclarationKind::Enum { variants, .. }, Item::Enum(enumeration)) => {
            if decl.name != enumeration.name.name {
                return Err(format!(
                    "typed enum name {:?} does not match AST enum {:?}",
                    decl.name, enumeration.name.name
                ));
            }
            if variants.len() != enumeration.variants.len() {
                return Err(format!(
                    "enum {:?} has {} typed variants but {} AST variants",
                    decl.name,
                    variants.len(),
                    enumeration.variants.len()
                ));
            }
            for ((variant_name, payload), ast_variant) in
                variants.iter().zip(enumeration.variants.iter())
            {
                if variant_name != &ast_variant.name.name {
                    return Err(format!(
                        "enum {:?} typed variant {:?} does not match AST variant {:?}",
                        decl.name, variant_name, ast_variant.name.name
                    ));
                }
                if payload.len() != ast_variant.payload.len() {
                    return Err(format!(
                        "enum {:?} variant {:?} has {} typed payload types but {} AST types",
                        decl.name,
                        variant_name,
                        payload.len(),
                        ast_variant.payload.len()
                    ));
                }
            }
        }
        (TypedDeclarationKind::Trait { methods, .. }, Item::Trait(trait_decl)) => {
            if decl.name != trait_decl.name.name {
                return Err(format!(
                    "typed trait name {:?} does not match AST trait {:?}",
                    decl.name, trait_decl.name.name
                ));
            }
            if methods.len() != trait_decl.sigs.len() {
                return Err(format!(
                    "trait {:?} has {} typed methods but {} AST signatures",
                    decl.name,
                    methods.len(),
                    trait_decl.sigs.len()
                ));
            }
            for (method, sig) in methods.iter().zip(trait_decl.sigs.iter()) {
                if method.name != sig.name.name {
                    return Err(format!(
                        "trait {:?} typed method {:?} does not match AST method {:?}",
                        decl.name, method.name, sig.name.name
                    ));
                }
                if method.params.len() != sig.params.len() {
                    return Err(format!(
                        "trait {:?} method {:?} has {} typed params but {} AST params",
                        decl.name,
                        method.name,
                        method.params.len(),
                        sig.params.len()
                    ));
                }
            }
        }
        (TypedDeclarationKind::Impl { method_fn_ids, .. }, Item::Impl(impl_decl)) => {
            if method_fn_ids.len() != impl_decl.items.len() {
                return Err(format!(
                    "impl declaration has {} typed methods but {} AST methods",
                    method_fn_ids.len(),
                    impl_decl.items.len()
                ));
            }
            for (symbol, method) in method_fn_ids.iter().zip(impl_decl.items.iter()) {
                let function = typed
                    .functions
                    .iter()
                    .find(|function| &function.symbol_id == symbol)
                    .ok_or_else(|| format!("impl method symbol {:?} has no function", symbol))?;
                if function.name != method.name.name {
                    return Err(format!(
                        "impl method symbol {:?} name {:?} does not match AST method {:?}",
                        symbol, function.name, method.name.name
                    ));
                }
            }
        }
        (TypedDeclarationKind::Capability, Item::Capability(capability)) => {
            if decl.name != capability.name.name {
                return Err(format!(
                    "typed capability name {:?} does not match AST capability {:?}",
                    decl.name, capability.name.name
                ));
            }
        }
        (TypedDeclarationKind::Grant { .. }, Item::Grant(grant)) => {
            if decl.name != grant.capability.name {
                return Err(format!(
                    "typed grant name {:?} does not match AST grant {:?}",
                    decl.name, grant.capability.name
                ));
            }
        }
        (TypedDeclarationKind::Const { .. }, Item::Const(konst)) => {
            if decl.name != konst.name.name {
                return Err(format!(
                    "typed const name {:?} does not match AST const {:?}",
                    decl.name, konst.name.name
                ));
            }
        }
        (TypedDeclarationKind::Fn { .. }, Item::Fn(function)) => {
            if decl.name != function.name.name {
                return Err(format!(
                    "typed fn declaration {:?} does not match AST fn {:?}",
                    decl.name, function.name.name
                ));
            }
        }
        (TypedDeclarationKind::Export { name, inner, .. }, Item::Export(export)) => {
            if decl.name != export_name_of(&export.declaration) {
                return Err(format!(
                    "typed export name {:?} does not match AST export {:?}",
                    decl.name,
                    export_name_of(&export.declaration)
                ));
            }
            let matches = match (inner.as_ref(), &export.declaration) {
                (TypedDeclarationKind::Fn { .. }, Exportable::Fn(_)) => true,
                (TypedDeclarationKind::Capability, Exportable::Capability(_)) => true,
                (TypedDeclarationKind::Const { .. }, Exportable::Const(_)) => true,
                _ => false,
            };
            if !matches {
                return Err(format!(
                    "typed export {:?} inner declaration does not match AST export kind",
                    name
                ));
            }
        }
        _ => {
            return Err(format!(
                "typed declaration {:?} kind does not match AST item at {}..{}",
                decl.name, span.start_byte, span.end_byte
            ));
        }
    }
    Ok(())
}

fn export_name_of(exportable: &Exportable) -> &str {
    match exportable {
        Exportable::Fn(function) => &function.name.name,
        Exportable::Capability(capability) => &capability.name.name,
        Exportable::Const(konst) => &konst.name.name,
        Exportable::Record(record) => &record.name.name,
        Exportable::Enum(enumeration) => &enumeration.name.name,
    }
}

fn nested_pattern_value(pattern: &TypedPattern) -> Result<Value, String> {
    match &pattern.kind {
        TypedPatternKind::Wildcard => Ok(object(vec![("kind", string("wildcard"))])),
        TypedPatternKind::Ident { name, target, .. } => match target {
            TypedIdentTarget::Variant { variant_name, .. } => Ok(object(vec![
                ("kind", string("variant")),
                ("variant", string(variant_name)),
                ("payload_count", Value::Int(0)),
                ("payload", Value::Array(Vec::new())),
            ])),
            _ => Ok(object(vec![
                ("kind", string("ident")),
                ("name", string(name)),
            ])),
        },
        TypedPatternKind::Int { text } => {
            let cleaned: String = text.chars().filter(|ch| *ch != '_').collect();
            let value: i64 = cleaned
                .parse()
                .map_err(|_| format!("integer pattern {:?} is out of i64 range", text))?;
            Ok(object(vec![
                ("kind", string("int")),
                ("value", Value::Int(value)),
            ]))
        }
        TypedPatternKind::String { text } => Ok(object(vec![
            ("kind", string("text")),
            ("value", string(&themis_parser::string_literal_value(text))),
        ])),
        TypedPatternKind::Bool(value) => Ok(object(vec![
            ("kind", string("bool")),
            ("value", Value::Bool(*value)),
        ])),
        TypedPatternKind::Variant {
            name,
            payload,
            payload_types,
            ..
        } => {
            if payload_types.len() != payload.len() {
                return Err(format!(
                    "variant pattern {:?} has {} payload types but {} subpatterns",
                    name,
                    payload_types.len(),
                    payload.len()
                ));
            }
            let mut out_payload = Vec::new();
            for subpattern in payload {
                out_payload.push(nested_pattern_value(subpattern)?);
            }
            Ok(object(vec![
                ("kind", string("variant")),
                ("variant", string(name)),
                ("payload_count", Value::Int(payload_types.len() as i64)),
                ("payload", Value::Array(out_payload)),
            ]))
        }
        TypedPatternKind::Record { name, fields } => {
            let mut out_fields = Vec::new();
            for field in fields {
                out_fields.push(object(vec![
                    ("name", string(&field.name)),
                    ("pattern", nested_pattern_value(&field.pattern)?),
                ]));
            }
            Ok(object(vec![
                ("kind", string("record")),
                ("record_name", string(name)),
                ("fields", Value::Array(out_fields)),
            ]))
        }
    }
}

fn pattern_is_irrefutable(pattern: &TypedPattern) -> bool {
    match &pattern.kind {
        TypedPatternKind::Wildcard => true,
        TypedPatternKind::Ident { target, .. } => {
            !matches!(target, TypedIdentTarget::Variant { .. })
        }
        TypedPatternKind::Record { fields, .. } => fields
            .iter()
            .all(|field| pattern_is_irrefutable(&field.pattern)),
        _ => false,
    }
}

fn nested_variant_unrepresentable(pattern: &TypedPattern) -> bool {
    match &pattern.kind {
        TypedPatternKind::Record { .. } => true,
        TypedPatternKind::Variant { .. } => true,
        TypedPatternKind::Ident { target, .. } => {
            matches!(target, TypedIdentTarget::Variant { .. })
        }
        _ => false,
    }
}

fn limit_value(limit: Limit) -> Result<Value, String> {
    let value = i64::try_from(limit.value)
        .map_err(|_| format!("limit {} exceeds the TIR i64 range", limit.value))?;
    Ok(object(vec![
        ("limit", Value::Int(value)),
        ("source", string(limit.source.as_str())),
    ]))
}

fn const_value(value: &Option<ConstValue>) -> Result<Value, String> {
    match value {
        Some(ConstValue::Int(number)) => Ok(Value::Int(*number)),
        Some(ConstValue::Bool(flag)) => Ok(Value::Bool(*flag)),
        Some(ConstValue::Text(text)) => Ok(string(text)),
        Some(ConstValue::Unit) => Ok(Value::Null),
        None => Err("const declaration has no evaluated value".to_string()),
    }
}

fn parse_budget(text: &str) -> Result<Value, String> {
    let cleaned: String = text.chars().filter(|ch| *ch != '_').collect();
    let budget: u64 = cleaned
        .parse()
        .map_err(|_| format!("const budget {:?} is not an unsigned integer", text))?;
    let budget = i64::try_from(budget)
        .map_err(|_| format!("const budget {} exceeds the TIR i64 range", budget))?;
    Ok(Value::Int(budget))
}

fn parse_version(text: &str) -> Result<Value, String> {
    let version: i64 = text
        .parse()
        .map_err(|_| format!("export version {:?} is not an integer", text))?;
    if version < 1 {
        return Err(format!("export version {} is below 1", version));
    }
    Ok(Value::Int(version))
}

fn declarations_and_exports(
    typed: &TypedModule,
    module: &Module,
    insts: &InstIndex,
    fn_ids: &HashMap<String, String>,
    signatures: &HashMap<String, Value>,
) -> Result<(Vec<Value>, Vec<Value>), String> {
    let items = aligned_items(module);
    if typed.declarations.len() != items.len() {
        return Err(format!(
            "typed model has {} declarations but AST has {} items",
            typed.declarations.len(),
            items.len()
        ));
    }
    let functions_by_symbol: HashMap<String, &TypedFunction> = typed
        .functions
        .iter()
        .map(|function| (function.symbol_id.clone(), function))
        .collect();
    let mut declarations: Vec<Value> = Vec::new();
    let mut exports: Vec<Value> = Vec::new();

    for (decl, item) in typed.declarations.iter().zip(items.iter()) {
        check_alignment(decl, item, typed)?;
        let symbol_id = decl.symbol_id.clone();
        let name = decl.name.clone();
        match &decl.kind {
            TypedDeclarationKind::Record {
                generic_params,
                fields,
            } => {
                let Item::Record(record) = item else {
                    return Err(format!(
                        "record declaration {:?} is not an AST record",
                        name
                    ));
                };
                let mut out_fields = Vec::new();
                for ((field_name, field_ty), ast_field) in fields.iter().zip(record.fields.iter()) {
                    out_fields.push(object(vec![
                        ("name", string(field_name)),
                        ("type", ty_to_tir_annotated(field_ty, &ast_field.ty, insts)?),
                    ]));
                }
                let mut pairs = vec![
                    ("kind".to_string(), string("record")),
                    ("symbol_id".to_string(), string(&symbol_id)),
                    ("name".to_string(), string(&name)),
                    (
                        "generic_params".to_string(),
                        generic_params_value(generic_params),
                    ),
                    ("fields".to_string(), Value::Array(out_fields)),
                ];
                if !record.lifetime_params.is_empty() {
                    pairs.push((
                        "lifetime_params".to_string(),
                        ast_lifetime_params_value(&record.lifetime_params),
                    ));
                }
                declarations.push(Value::Object(pairs.into_iter().collect()));
            }
            TypedDeclarationKind::Enum {
                generic_params,
                variants,
            } => {
                let Item::Enum(enumeration) = item else {
                    return Err(format!("enum declaration {:?} is not an AST enum", name));
                };
                let mut out_variants = Vec::new();
                for ((variant_name, payload), ast_variant) in
                    variants.iter().zip(enumeration.variants.iter())
                {
                    let mut payload_values = Vec::new();
                    for (payload_ty, ast_ty) in payload.iter().zip(ast_variant.payload.iter()) {
                        payload_values.push(ty_to_tir_annotated(payload_ty, ast_ty, insts)?);
                    }
                    out_variants.push(object(vec![
                        ("name", string(variant_name)),
                        ("payload", Value::Array(payload_values)),
                    ]));
                }
                let mut pairs = vec![
                    ("kind".to_string(), string("enum")),
                    ("symbol_id".to_string(), string(&symbol_id)),
                    ("name".to_string(), string(&name)),
                    (
                        "generic_params".to_string(),
                        generic_params_value(generic_params),
                    ),
                    ("variants".to_string(), Value::Array(out_variants)),
                ];
                if !enumeration.lifetime_params.is_empty() {
                    pairs.push((
                        "lifetime_params".to_string(),
                        ast_lifetime_params_value(&enumeration.lifetime_params),
                    ));
                }
                declarations.push(Value::Object(pairs.into_iter().collect()));
            }
            TypedDeclarationKind::Trait {
                generic_params,
                methods,
            } => {
                let Item::Trait(trait_decl) = item else {
                    return Err(format!("trait declaration {:?} is not an AST trait", name));
                };
                let mut out_methods = Vec::new();
                for (method, sig) in methods.iter().zip(trait_decl.sigs.iter()) {
                    let mut params = Vec::new();
                    for (param, ast_param) in method.params.iter().zip(sig.params.iter()) {
                        params.push(object(vec![
                            ("name", string(&param.name)),
                            (
                                "type",
                                ty_to_tir_annotated(&param.ty, &ast_param.ty, insts)?,
                            ),
                        ]));
                    }
                    let mut method_pairs = vec![
                        ("name".to_string(), string(&method.name)),
                        (
                            "signature".to_string(),
                            object(vec![
                                ("params", Value::Array(params)),
                                ("result", ty_to_tir_annotated(&method.ret, &sig.ret, insts)?),
                            ]),
                        ),
                        ("effects".to_string(), effects_value(&method.effects)),
                    ];
                    if !sig.lifetime_params.is_empty() {
                        method_pairs.push((
                            "lifetime_params".to_string(),
                            ast_lifetime_params_value(&sig.lifetime_params),
                        ));
                    }
                    out_methods.push(Value::Object(method_pairs.into_iter().collect()));
                }
                let mut pairs = vec![
                    ("kind".to_string(), string("trait")),
                    ("symbol_id".to_string(), string(&symbol_id)),
                    ("name".to_string(), string(&name)),
                    (
                        "generic_params".to_string(),
                        generic_params_value(generic_params),
                    ),
                    ("methods".to_string(), Value::Array(out_methods)),
                ];
                if !trait_decl.lifetime_params.is_empty() {
                    pairs.push((
                        "lifetime_params".to_string(),
                        ast_lifetime_params_value(&trait_decl.lifetime_params),
                    ));
                }
                declarations.push(Value::Object(pairs.into_iter().collect()));
            }
            TypedDeclarationKind::Impl {
                generic_params,
                trait_name,
                for_type,
                method_fn_ids,
            } => {
                let mut method_ids = Vec::new();
                for method_symbol in method_fn_ids {
                    let function_id = fn_ids.get(method_symbol).ok_or_else(|| {
                        format!("impl method symbol {:?} has no function", method_symbol)
                    })?;
                    method_ids.push(string(function_id));
                }
                let Item::Impl(impl_decl) = item else {
                    return Err(format!("impl declaration {:?} is not an AST impl", name));
                };
                let mut pairs = vec![
                    ("kind".to_string(), string("impl")),
                    ("symbol_id".to_string(), string(&symbol_id)),
                    ("name".to_string(), string(&name)),
                    (
                        "generic_params".to_string(),
                        generic_params_value(generic_params),
                    ),
                    ("trait_name".to_string(), string(trait_name)),
                    (
                        "for_type".to_string(),
                        ty_to_tir_annotated(for_type, &impl_decl.for_type, insts)?,
                    ),
                    ("methods".to_string(), Value::Array(method_ids)),
                ];
                if !impl_decl.lifetime_params.is_empty() {
                    pairs.push((
                        "lifetime_params".to_string(),
                        ast_lifetime_params_value(&impl_decl.lifetime_params),
                    ));
                }
                declarations.push(Value::Object(pairs.into_iter().collect()));
                for method_symbol in method_fn_ids {
                    let function_id = fn_ids.get(method_symbol).ok_or_else(|| {
                        format!("impl method symbol {:?} has no function", method_symbol)
                    })?;
                    let function = functions_by_symbol.get(method_symbol).ok_or_else(|| {
                        format!("impl method symbol {:?} has no header", method_symbol)
                    })?;
                    declarations.push(object(vec![
                        ("kind", string("fn")),
                        ("symbol_id", string(method_symbol)),
                        ("name", string(&function.name)),
                        ("function_id", string(function_id)),
                    ]));
                }
            }
            TypedDeclarationKind::Capability => {
                let class = match item {
                    Item::Capability(capability) => capability.class,
                    _ => None,
                };
                let mut pairs = vec![
                    ("kind", string("capability")),
                    ("symbol_id", string(&symbol_id)),
                    ("name", string(&name)),
                ];
                if let Some(class) = class {
                    pairs.push(("class", string(class.as_str())));
                }
                declarations.push(object(pairs));
            }
            TypedDeclarationKind::Grant {
                capability,
                boundary,
            } => {
                let audit = match item {
                    Item::Grant(grant) => grant.audit,
                    _ => false,
                };
                let mut pairs = vec![
                    ("kind", string("grant")),
                    ("symbol_id", string(&symbol_id)),
                    ("name", string(&name)),
                    ("capability", string(capability)),
                    ("boundary", string(boundary)),
                ];
                if audit {
                    pairs.push(("audit", Value::Bool(true)));
                }
                declarations.push(object(pairs));
            }
            TypedDeclarationKind::Const {
                ty, value, budget, ..
            } => {
                let Item::Const(konst) = item else {
                    return Err(format!("const declaration {:?} is not an AST const", name));
                };
                declarations.push(object(vec![
                    ("kind", string("const")),
                    ("symbol_id", string(&symbol_id)),
                    ("name", string(&name)),
                    ("type", ty_to_tir_annotated(ty, &konst.ty, insts)?),
                    ("value", const_value(value)?),
                    ("budget", parse_budget(budget)?),
                ]));
            }
            TypedDeclarationKind::Fn { function_index } => {
                let function_id = format!("f{}", function_index);
                let function = typed.functions.get(*function_index).ok_or_else(|| {
                    format!("fn declaration refers to missing function {}", function_id)
                })?;
                if function.symbol_id != symbol_id {
                    return Err(format!(
                        "fn declaration symbol {:?} does not match function {} symbol {:?}",
                        symbol_id, function_id, function.symbol_id
                    ));
                }
                declarations.push(object(vec![
                    ("kind", string("fn")),
                    ("symbol_id", string(&symbol_id)),
                    ("name", string(&name)),
                    ("function_id", string(&function_id)),
                ]));
            }
            TypedDeclarationKind::Export {
                version,
                kind,
                symbol_id: export_symbol,
                name: export_name,
                function_index,
                inner,
            } => {
                let version_value = parse_version(version)?;
                match inner.as_ref() {
                    TypedDeclarationKind::Fn { .. } => {
                        let index = function_index.ok_or_else(|| {
                            format!("exported fn {:?} has no function index", export_name)
                        })?;
                        let function_id = format!("f{}", index);
                        if fn_ids.get(export_symbol).map(String::as_str)
                            != Some(function_id.as_str())
                        {
                            return Err(format!(
                                "exported fn {:?} symbol mismatch with {}",
                                export_name, function_id
                            ));
                        }
                        let signature = signatures
                            .get(export_symbol)
                            .cloned()
                            .ok_or_else(|| format!("missing signature for {:?}", export_symbol))?;
                        declarations.push(object(vec![
                            ("kind", string("fn")),
                            ("symbol_id", string(export_symbol)),
                            ("name", string(export_name)),
                            ("function_id", string(&function_id)),
                        ]));
                        exports.push(object(vec![
                            ("version", version_value),
                            ("kind", string("fn")),
                            ("symbol_id", string(export_symbol)),
                            ("export_name", string(export_name)),
                            ("signature", signature),
                        ]));
                    }
                    TypedDeclarationKind::Capability => {
                        if kind != "capability" {
                            return Err(format!(
                                "exported capability {:?} has kind {:?}",
                                export_name, kind
                            ));
                        }
                        let Item::Export(export) = item else {
                            return Err(format!(
                                "exported capability {:?} is not an AST export item",
                                export_name
                            ));
                        };
                        let Exportable::Capability(capability) = &export.declaration else {
                            return Err(format!(
                                "exported capability {:?} is not an AST capability",
                                export_name
                            ));
                        };
                        let mut pairs = vec![
                            ("kind", string("capability")),
                            ("symbol_id", string(export_symbol)),
                            ("name", string(export_name)),
                        ];
                        if let Some(class) = capability.class {
                            pairs.push(("class", string(class.as_str())));
                        }
                        declarations.push(object(pairs));
                        exports.push(object(vec![
                            ("version", version_value),
                            ("kind", string("capability")),
                            ("symbol_id", string(export_symbol)),
                            ("export_name", string(export_name)),
                        ]));
                    }
                    TypedDeclarationKind::Const {
                        ty, value, budget, ..
                    } => {
                        if kind != "const" {
                            return Err(format!(
                                "exported const {:?} has kind {:?}",
                                export_name, kind
                            ));
                        }
                        let Item::Export(export) = item else {
                            return Err(format!(
                                "exported const {:?} is not an AST export item",
                                export_name
                            ));
                        };
                        let Exportable::Const(konst) = &export.declaration else {
                            return Err(format!(
                                "exported const {:?} is not an AST const",
                                export_name
                            ));
                        };
                        declarations.push(object(vec![
                            ("kind", string("const")),
                            ("symbol_id", string(export_symbol)),
                            ("name", string(export_name)),
                            ("type", ty_to_tir_annotated(ty, &konst.ty, insts)?),
                            ("value", const_value(value)?),
                            ("budget", parse_budget(budget)?),
                        ]));
                        exports.push(object(vec![
                            ("version", version_value),
                            ("kind", string("const")),
                            ("symbol_id", string(export_symbol)),
                            ("export_name", string(export_name)),
                        ]));
                    }
                    _ => {
                        return Err(format!(
                            "unsupported export inner declaration for {:?}",
                            export_name
                        ));
                    }
                }
            }
        }
    }
    Ok((declarations, exports))
}

fn specializations_value(entries: &[SpecializationEntry]) -> Result<Value, String> {
    let mut sorted: BTreeMap<String, Value> = BTreeMap::new();
    for entry in entries {
        if entry.type_args.is_empty() {
            return Err(format!(
                "specialization {:?} has no type arguments",
                entry.identity
            ));
        }
        let mut types = Vec::new();
        for arg in &entry.type_args {
            types.push(parse_type_text(arg)?);
        }
        let mut type_args = Vec::new();
        let mut rendered = Vec::new();
        for ty in &types {
            type_args.push(ty_to_tir(ty)?);
            rendered.push(render_tir_type(ty)?);
        }
        let identity = format!("{}[{}]", entry.symbol, rendered.join(","));
        sorted.insert(
            identity.clone(),
            object(vec![
                ("identity", string(&identity)),
                ("symbol_id", string(&entry.symbol)),
                ("type_args", Value::Array(type_args)),
            ]),
        );
    }
    Ok(Value::Array(sorted.into_values().collect()))
}

pub(crate) fn lower_typed(
    typed: &TypedModule,
    module: &Module,
    source_revision: &str,
    budgets: CompileTimeBudgets,
    caps: MonomorphizationCaps,
    specializations: &[SpecializationEntry],
) -> Result<Value, String> {
    let mut fn_ids: HashMap<String, String> = HashMap::new();
    for (index, function) in typed.functions.iter().enumerate() {
        fn_ids.insert(function.symbol_id.clone(), format!("f{}", index));
    }
    let low_level_fns = low_level_functions(module);
    if typed.functions.is_empty() && low_level_fns.is_empty() {
        return Err("TIR schema requires at least one function in module.functions".to_string());
    }
    let ast_fns = ast_fn_decls(module);
    if ast_fns.len() != typed.functions.len() {
        return Err(format!(
            "typed model has {} functions but AST has {} function declarations",
            typed.functions.len(),
            ast_fns.len()
        ));
    }
    for (index, (function, ast_fn)) in typed.functions.iter().zip(ast_fns.iter()).enumerate() {
        if function.name != ast_fn.name.name {
            return Err(format!(
                "typed function f{} name {:?} does not match AST function {:?}",
                index, function.name, ast_fn.name.name
            ));
        }
        if function.params.len() != ast_fn.params.len() {
            return Err(format!(
                "function {:?} has {} typed parameters but {} AST parameters",
                function.name,
                function.params.len(),
                ast_fn.params.len()
            ));
        }
    }
    let insts = build_inst_index(typed);

    let mut signatures: HashMap<String, Value> = HashMap::new();
    for (function, ast_fn) in typed.functions.iter().zip(ast_fns.iter()) {
        signatures.insert(
            function.symbol_id.clone(),
            signature_value(function, ast_fn, &insts)?,
        );
    }

    let mut dispatch_exports: HashMap<String, String> = HashMap::new();
    for decl in &typed.declarations {
        if let TypedDeclarationKind::Export { kind, name, .. } = &decl.kind {
            if kind == "fn" {
                dispatch_exports.insert(name.clone(), name.clone());
            }
        }
    }

    let mut functions = Vec::new();
    let mut runtime_checks: Vec<Value> = Vec::new();
    let mut extra_relation_entries: Vec<(String, Value, Value)> = Vec::new();
    let mut capability_boundaries: HashMap<String, String> = HashMap::new();
    for grant in &typed.capability_grants {
        if grant.is_param {
            continue;
        }
        capability_boundaries
            .entry(grant.capability.clone())
            .or_insert_with(|| grant.boundary.clone());
    }
    let mut grant_params: HashMap<String, Vec<(usize, String)>> = HashMap::new();
    for function in typed.functions.iter() {
        let mut entries = Vec::new();
        for (index, param) in function.params.iter().enumerate() {
            if param.modifier.as_deref() == Some("grant") {
                if let Some(cap) = capability_name_of_ty(&param.ty) {
                    entries.push((index, cap));
                }
            }
        }
        if !entries.is_empty() {
            grant_params.insert(function.symbol_id.clone(), entries);
        }
    }
    for declaration in &typed.declarations {
        if let TypedDeclarationKind::Export {
            kind,
            name,
            symbol_id,
            ..
        } = &declaration.kind
        {
            if kind == "fn" {
                if let Some(entries) = grant_params.get(symbol_id).cloned() {
                    grant_params.insert(name.clone(), entries);
                }
            }
        }
    }
    for (index, (function, ast_fn)) in typed.functions.iter().zip(ast_fns.iter()).enumerate() {
        let function_id = format!("f{}", index);
        let (function_value, checks, extras) = lower_function(
            function,
            ast_fn,
            &function_id,
            &fn_ids,
            &insts,
            &dispatch_exports,
            capability_boundaries.clone(),
            &grant_params,
        )?;
        functions.push(function_value);
        runtime_checks.extend(checks);
        extra_relation_entries.extend(extras);
    }

    let mut relation_values: Vec<Value> = Vec::new();
    let mut relation_ids: HashSet<String> = HashSet::new();
    for relation in &typed.conversion_relations {
        relation_ids.insert(relation.id.clone());
        relation_values.push(object(vec![
            ("id", string(&relation.id)),
            ("from", ty_to_tir(&relation.from)?),
            ("to", ty_to_tir(&relation.to)?),
        ]));
    }
    for propagation in &typed.propagations {
        if propagation.conversion_relation_id.is_some() {
            continue;
        }
        if let Ty::Option { element } = &propagation.operand_ty {
            let id = option_relation_id(element)?;
            if relation_ids.insert(id.clone()) {
                relation_values.push(object(vec![
                    ("id", string(&id)),
                    ("from", ty_to_tir(element)?),
                    ("to", ty_to_tir(element)?),
                ]));
            }
        }
    }
    for (id, from, to) in extra_relation_entries {
        if relation_ids.insert(id.clone()) {
            relation_values.push(object(vec![
                ("id", string(&id)),
                ("from", from),
                ("to", to),
            ]));
        }
    }

    let mut declaration_values;
    let mut export_values;
    (declaration_values, export_values) =
        declarations_and_exports(typed, module, &insts, &fn_ids, &signatures)?;

    // Lower `low_level` block functions into module.functions with the
    // low_level marker and incomplete coverage markers (schema 0.0.7).
    let mut used_symbols: HashSet<String> = typed
        .functions
        .iter()
        .map(|f| f.symbol_id.clone())
        .collect();
    let mut low_level_decls: Vec<Value> = Vec::new();
    let mut low_level_exports: Vec<Value> = Vec::new();
    for (offset, (fn_decl, version)) in low_level_fns.iter().enumerate() {
        let function_id = format!("f{}", typed.functions.len() + offset);
        let mut symbol_id = format!("sym.low_level.{}", fn_decl.name.name);
        if used_symbols.contains(&symbol_id) {
            symbol_id = format!("sym.low_level.{}.{}", fn_decl.name.name, offset);
        }
        used_symbols.insert(symbol_id.clone());
        let function_value =
            lower_low_level_function(fn_decl, &function_id, &symbol_id, version.as_deref())?;
        if let Some(version) = version {
            let signature = function_value
                .get("signature")
                .cloned()
                .ok_or_else(|| "low_level function has no signature".to_string())?;
            low_level_exports.push(object(vec![
                ("version", parse_version(version)?),
                ("kind", string("fn")),
                ("symbol_id", string(&symbol_id)),
                ("export_name", string(&fn_decl.name.name)),
                ("signature", signature),
            ]));
        }
        low_level_decls.push(object(vec![
            ("kind", string("fn")),
            ("symbol_id", string(&symbol_id)),
            ("name", string(&fn_decl.name.name)),
            ("function_id", string(&function_id)),
        ]));
        functions.push(function_value);
    }
    declaration_values.extend(low_level_decls);
    export_values.extend(low_level_exports);
    let declarations = declaration_values;
    let exports = export_values;

    let metadata = object(vec![
        (
            "compile_time_budgets",
            object(vec![
                ("recursion_depth", limit_value(budgets.recursion_depth)?),
                ("type_length", limit_value(budgets.type_length)?),
                ("const_eval_fuel", limit_value(budgets.const_eval_fuel)?),
            ]),
        ),
        (
            "monomorphization_caps",
            object(vec![
                (
                    "instantiation_depth",
                    limit_value(caps.instantiation_depth)?,
                ),
                (
                    "specializations_per_item",
                    limit_value(caps.specializations_per_item)?,
                ),
                ("code_size_bytes", limit_value(caps.code_size_bytes)?),
                ("build_time_seconds", limit_value(caps.build_time_seconds)?),
            ]),
        ),
        ("specializations", specializations_value(specializations)?),
        (
            "recursion_budget",
            object(vec![
                ("limit", Value::Int(RECURSION_BUDGET_DEFAULT)),
                ("source", string("default")),
            ]),
        ),
    ]);

    let mut module_pairs = vec![
        ("module_id", string(&typed.module_id)),
        ("generation_id", string(&typed.generation_id)),
        ("module_name", string(&typed.module_name)),
        ("aliasing", string(&typed.aliasing)),
        (
            "export_table",
            object(vec![
                ("schema_version", string(TIR_SCHEMA_VERSION)),
                ("exports", Value::Array(exports)),
            ]),
        ),
        ("declarations", Value::Array(declarations)),
        ("metadata", metadata),
        ("functions", Value::Array(functions)),
    ];
    if let Some(termination) = module.termination {
        module_pairs.push(("termination", string(termination.as_str())));
    }
    if module_has_low_level(module) {
        module_pairs.push(("low_level", Value::Bool(true)));
    }
    if !runtime_checks.is_empty() {
        module_pairs.push(("runtime_checks", Value::Array(runtime_checks)));
    }
    if !relation_values.is_empty() {
        module_pairs.push(("conversion_relations", Value::Array(relation_values)));
    }
    let module = object(module_pairs);

    Ok(object(vec![
        ("tir_schema_version", string(TIR_SCHEMA_VERSION)),
        ("canonical_form_version", string(CANONICAL_FORM_VERSION)),
        ("source_revision", string(source_revision)),
        ("module", module),
    ]))
}

struct BlockBuild {
    id: String,
    params: Vec<Value>,
    scope_name: Option<String>,
    instructions: Vec<Value>,
    terminator: Option<Value>,
}

struct RegionBuild {
    id: String,
    kind: &'static str,
    name: Option<String>,
    allocator: Option<String>,
    policy: Option<String>,
    timeout: Option<Value>,
    cancel_token: Option<String>,
    parent_scope: Option<String>,
    blocks: Vec<BlockBuild>,
}

impl RegionBuild {
    fn to_value(self) -> Value {
        let mut blocks = Vec::new();
        for block in self.blocks {
            let mut pairs = vec![
                ("id", string(&block.id)),
                ("params", Value::Array(block.params)),
                ("instructions", Value::Array(block.instructions)),
                (
                    "terminator",
                    block
                        .terminator
                        .unwrap_or_else(|| object(vec![("kind", string("unreachable"))])),
                ),
            ];
            if let Some(scope_name) = block.scope_name {
                pairs.push(("scope_name", string(&scope_name)));
            }
            blocks.push(object(pairs));
        }
        let mut pairs = vec![
            ("id", string(&self.id)),
            ("kind", string(self.kind)),
            ("blocks", Value::Array(blocks)),
            ("coverage", coverage_value()),
        ];
        if let Some(name) = self.name {
            pairs.push(("name", string(&name)));
        }
        if let Some(allocator) = self.allocator {
            pairs.push(("allocator", string(&allocator)));
        }
        if let Some(policy) = self.policy {
            pairs.push(("policy", string(&policy)));
        }
        if let Some(timeout) = self.timeout {
            pairs.push(("timeout", timeout));
        }
        if let Some(cancel_token) = self.cancel_token {
            pairs.push(("cancel_token", string(&cancel_token)));
        }
        if let Some(parent_scope) = self.parent_scope {
            pairs.push(("parent_scope", string(&parent_scope)));
        }
        object(pairs)
    }
}

struct ScopeFrame {
    name: String,
    source_cancel: String,
    effective_cancel: String,
    structured: bool,
    task_depth: usize,
    ret_blocks: Vec<(usize, usize)>,
}

/// One lexical scope for capability values (function body, region, task or
/// `scope` statement). `derived` holds `capability_derive` instruction ids
/// minted in the scope, which are revoked when the scope exits. The live
/// capability-value map is snapshotted on entry so a derived handle never
/// outlives its lexical binding.
struct CapabilityScope {
    derived: Vec<String>,
    saved_values: HashMap<String, String>,
}

struct Lowerer<'a> {
    function: &'a TypedFunction,
    ast_fn: &'a FnDecl,
    function_id: String,
    fn_ids: &'a HashMap<String, String>,
    insts: &'a InstIndex,
    dispatch_exports: &'a HashMap<String, String>,
    capability_boundaries: HashMap<String, String>,
    /// Capability name -> SSA value id of a capability value of this function
    /// (grant parameters bound to capability_grant results, plain capability
    /// parameters bound to their argument slot, and synthesized grant fetches).
    capability_values: HashMap<String, String>,
    /// Callee grant capability parameters by function symbol id and by export
    /// name: (parameter index, capability name).
    callee_grant_params: &'a HashMap<String, Vec<(usize, String)>>,
    let_types: HashMap<(u64, u64), &'a AstType>,
    next_value: u64,
    next_block: u64,
    next_region: u64,
    regions: Vec<RegionBuild>,
    current: (usize, usize),
    env: Vec<HashMap<String, String>>,
    arguments: Vec<Value>,
    /// Current enclosing lexical region stack: (kind, name, allocator).
    region_stack: Vec<(&'static str, String, String)>,
    /// Current enclosing structured scope name for `task` parent_scope plus
    /// its lexical source cancel token and effective (possibly derived) token.
    scope_stack: Vec<ScopeFrame>,
    task_body_depth: usize,
    /// Set when a scope statement's body had no normal exit (every path
    /// returned), leaving the enclosing continuation block dead.
    scope_terminated: bool,
    /// Effective cancel tokens already claimed by scopes in this function.
    used_cancel_tokens: BTreeSet<String>,
    /// Per enclosing scope, task names awaiting `task_join` at scope exit in
    /// spawn order. Grammar v1.1 places `join` only at scope exit, so tasks
    /// overlap until the enclosing scope body finishes.
    pending_task_joins: Vec<Vec<String>>,
    runtime_checks: Vec<Value>,
    runtime_check_ids: Vec<String>,
    checkpoint_counter: u64,
    /// Set while lowering the body of an err/none match arm so a convert or
    /// propagate instruction on the branch reuses the arm failure path id.
    failure_path_override: Option<String>,
    /// First propagate/convert instruction emitted with the active failure
    /// path id, recorded as the arm failure_path node.
    emitted_failure_node: Option<String>,
    /// Conversion relation id of that node.
    emitted_failure_relation: Option<String>,
    /// Identity relations synthesized for failure-arm nodes, appended to
    /// module.conversion_relations by lower_module.
    extra_relations: Vec<(String, Value, Value)>,
    next_extra_relation: u64,
    /// Lexical capability scopes for source-level `capability_revoke`.
    capability_scopes: Vec<CapabilityScope>,
    /// Inline capability value aliases (`let`/assignment result -> value) so
    /// a returned capability can be recognised even through moves and rebinds.
    capability_aliases: HashMap<String, String>,
    /// Handles placed inside a composite value. Composite capability components
    /// are outside the linear capability fragment: their ownership is not
    /// tracked, so they are never auto-revoked (revoking a handle still held in
    /// a returned or outer composite would be a use-after-revoke).
    composite_handles: HashSet<String>,
    /// Stack of indices into `capability_scopes` at task entry, so a task-local
    /// `ret` revokes only capabilities derived inside the task.
    task_capability_bases: Vec<usize>,
    /// Deferred revocations at return blocks. A function or task return may
    /// leave through blocks whose pending task joins are emitted later; finish
    /// appends these revocations after all joins.
    return_revokes: Vec<((usize, usize), String)>,
}

impl<'a> Lowerer<'a> {
    fn new(
        function: &'a TypedFunction,
        ast_fn: &'a FnDecl,
        function_id: &str,
        fn_ids: &'a HashMap<String, String>,
        insts: &'a InstIndex,
        dispatch_exports: &'a HashMap<String, String>,
        capability_boundaries: HashMap<String, String>,
        callee_grant_params: &'a HashMap<String, Vec<(usize, String)>>,
        let_types: HashMap<(u64, u64), &'a AstType>,
    ) -> Self {
        Lowerer {
            function,
            ast_fn,
            function_id: function_id.to_string(),
            fn_ids,
            insts,
            dispatch_exports,
            capability_boundaries,
            capability_values: HashMap::new(),
            callee_grant_params,
            let_types,
            next_value: 0,
            next_block: 0,
            next_region: 0,
            regions: Vec::new(),
            current: (0, 0),
            env: vec![HashMap::new()],
            arguments: Vec::new(),
            region_stack: Vec::new(),
            scope_stack: Vec::new(),
            task_body_depth: 0,
            scope_terminated: false,
            used_cancel_tokens: BTreeSet::new(),
            pending_task_joins: Vec::new(),
            runtime_checks: Vec::new(),
            runtime_check_ids: Vec::new(),
            checkpoint_counter: 0,
            failure_path_override: None,
            emitted_failure_node: None,
            emitted_failure_relation: None,
            extra_relations: Vec::new(),
            next_extra_relation: 0,
            capability_scopes: Vec::new(),
            capability_aliases: HashMap::new(),
            composite_handles: HashSet::new(),
            task_capability_bases: Vec::new(),
            return_revokes: Vec::new(),
        }
    }

    fn ensure_identity_relation(&mut self, ty: &Ty) -> Result<String, String> {
        let id = format!("rel_fail_{}_{}", self.function_id, self.next_extra_relation);
        self.next_extra_relation += 1;
        let tir_ty = ty_to_tir(ty)?;
        self.extra_relations
            .push((id.clone(), tir_ty.clone(), tir_ty));
        Ok(id)
    }

    fn new_value(&mut self) -> String {
        let id = format!("v{}", self.next_value);
        self.next_value += 1;
        id
    }

    fn push_overflow_check(
        &mut self,
        block_id: &str,
        instruction_id: &str,
        op: &str,
        left: &str,
        right: &str,
    ) {
        let check_index = self.runtime_checks.len();
        let check_id = format!("rc.{}.{}.{}", self.function_id, block_id, check_index);
        self.runtime_check_ids.push(check_id.clone());
        self.runtime_checks.push(object(vec![
            ("check_id", string(&check_id)),
            ("check_kind", string("overflow")),
            (
                "condition",
                string(&format!(
                    "exact i64 {} result lies within the signed 64-bit range",
                    op
                )),
            ),
            (
                "program_point",
                object(vec![
                    ("function", string(&self.function_id)),
                    ("block", string(block_id)),
                    ("instruction", string(instruction_id)),
                ]),
            ),
            (
                "inputs",
                Value::Array(vec![
                    object(vec![("value", string(left)), ("role", string("operand"))]),
                    object(vec![("value", string(right)), ("role", string("operand"))]),
                ]),
            ),
            ("failure_behavior", string("trap")),
            ("mandatory", Value::Bool(true)),
            ("policy_selected", Value::Bool(false)),
            ("removable_under", Value::Null),
            (
                "evidence_ref",
                object(vec![
                    ("artifact", string("themis-tir-lower")),
                    ("section", string("DB-0.1 5.2 checked i64 arithmetic")),
                ]),
            ),
        ]));
    }

    /// THEMIS-LANG-LDS-001 section 4.6 recursion depth budget: the provisional
    /// default is 1024 active frames, recorded in module metadata under
    /// `recursion_budget` as `{limit, source: "default"}`. Exhaustion is a
    /// `resource_exhaustion` panic reported by a `resource_quota` runtime check
    /// with failure behavior `panic_record` (DR-LDS-O09). The capacity input is
    /// left empty because the limit is a constant, not an SSA value.
    fn push_depth_check(&mut self, block_id: &str) {
        let limit = RECURSION_BUDGET_DEFAULT;
        let check_index = self.runtime_checks.len();
        let check_id = format!("rc.{}.{}.{}", self.function_id, block_id, check_index);
        self.runtime_check_ids.push(check_id.clone());
        self.runtime_checks.push(object(vec![
            ("check_id", string(&check_id)),
            ("check_kind", string("resource_quota")),
            (
                "condition",
                string(&format!(
                    "call depth stays at or below {} nested frames",
                    limit
                )),
            ),
            (
                "program_point",
                object(vec![
                    ("function", string(&self.function_id)),
                    ("block", string(block_id)),
                ]),
            ),
            ("inputs", Value::Array(Vec::new())),
            ("failure_behavior", string("panic_record")),
            ("mandatory", Value::Bool(true)),
            ("policy_selected", Value::Bool(false)),
            ("removable_under", Value::Null),
            (
                "evidence_ref",
                object(vec![
                    ("artifact", string("themis-tir-lower")),
                    (
                        "section",
                        string("THEMIS-LANG-LDS-001 4.6 recursion budget"),
                    ),
                ]),
            ),
        ]));
    }

    fn new_block(&mut self, region: usize) -> usize {
        let id = format!("b{}", self.next_block);
        self.next_block += 1;
        self.regions[region].blocks.push(BlockBuild {
            id,
            params: Vec::new(),
            scope_name: None,
            instructions: Vec::new(),
            terminator: None,
        });
        self.regions[region].blocks.len() - 1
    }

    fn new_region(
        &mut self,
        kind: &'static str,
        name: Option<String>,
        allocator: Option<String>,
    ) -> usize {
        let id = format!("r{}", self.next_region);
        self.next_region += 1;
        self.regions.push(RegionBuild {
            id,
            kind,
            name,
            allocator,
            policy: None,
            timeout: None,
            cancel_token: None,
            parent_scope: None,
            blocks: Vec::new(),
        });
        self.regions.len() - 1
    }

    fn block_id(&self, region: usize, block: usize) -> String {
        self.regions[region].blocks[block].id.clone()
    }

    fn current_block(&self) -> &BlockBuild {
        let (region, block) = self.current;
        &self.regions[region].blocks[block]
    }

    fn current_block_mut(&mut self) -> &mut BlockBuild {
        let (region, block) = self.current;
        &mut self.regions[region].blocks[block]
    }

    fn block_terminated(&self) -> bool {
        self.current_block().terminator.is_some()
    }

    fn set_terminator(&mut self, terminator: Value) -> Result<(), String> {
        if self.current_block().terminator.is_some() {
            return Err("internal lowering error: block already has a terminator".to_string());
        }
        self.current_block_mut().terminator = Some(terminator);
        Ok(())
    }

    fn terminate_br(&mut self, target: String, args: Vec<String>) -> Result<(), String> {
        let terminator = object(vec![
            ("kind", string("br")),
            ("target", string(&target)),
            (
                "args",
                Value::Array(args.into_iter().map(Value::String).collect()),
            ),
        ]);
        self.set_terminator(terminator)
    }

    fn ensure_open_block(&mut self) {
        if self.block_terminated() {
            let region = self.current.0;
            let block = self.new_block(region);
            self.current = (region, block);
        }
    }

    fn emit_instr_at(
        &mut self,
        loc: (usize, usize),
        kind: &str,
        extra: Vec<(&str, Value)>,
        ty: Value,
    ) -> String {
        let id = self.new_value();
        let mut pairs = vec![("kind", string(kind)), ("id", string(&id)), ("type", ty)];
        pairs.extend(extra);
        let instruction = object(pairs);
        self.regions[loc.0].blocks[loc.1]
            .instructions
            .push(instruction);
        id
    }

    fn emit_instr(&mut self, kind: &str, extra: Vec<(&str, Value)>, ty: Value) -> String {
        self.emit_instr_at(self.current, kind, extra, ty)
    }

    fn emit_scope_exit_joins_at(
        &mut self,
        loc: (usize, usize),
        pending: &[String],
        structured: bool,
        name: &str,
        revokes: &[String],
    ) {
        for task in pending {
            self.emit_instr_at(
                loc,
                "task_join",
                vec![("task", string(task))],
                Self::unit_type(),
            );
        }
        if structured {
            self.emit_instr_at(
                loc,
                "scope_join",
                vec![("scope", string(name))],
                Self::unit_type(),
            );
        }
        // Lexical revocation runs after the scope's tasks are joined, so a
        // task can still use a capability derived in the enclosing scope.
        for id in revokes.iter().rev() {
            self.emit_instr_at(
                loc,
                "capability_revoke",
                vec![("value", string(id))],
                Self::unit_type(),
            );
        }
    }

    fn unit_type() -> Value {
        object(vec![("kind", string("unit"))])
    }

    fn env_lookup(&self, name: &str) -> Option<String> {
        for scope in self.env.iter().rev() {
            if let Some(value) = scope.get(name) {
                return Some(value.clone());
            }
        }
        None
    }

    fn env_bind(&mut self, name: &str, value: String) {
        self.env
            .last_mut()
            .expect("env scope")
            .insert(name.to_string(), value);
    }

    fn env_assign(&mut self, name: &str, value: String) {
        for scope in self.env.iter_mut().rev() {
            if scope.contains_key(name) {
                scope.insert(name.to_string(), value);
                return;
            }
        }
        self.env_bind(name, value);
    }

    /// Follow `let`, assignment and `move` aliases from an instruction id to
    /// the value that defines the underlying handle or expression.
    fn resolve_alias(&self, id: &str) -> String {
        let mut handle = id.to_string();
        let mut seen = HashSet::new();
        while let Some(source) = self.capability_aliases.get(&handle) {
            if !seen.insert(handle.clone()) {
                break;
            }
            handle = source.clone();
        }
        handle
    }

    fn instruction_operand_ids(&self, id: &str) -> Vec<String> {
        for region in &self.regions {
            for block in &region.blocks {
                for instruction in &block.instructions {
                    if instruction.get("id").and_then(Value::as_str) == Some(id) {
                        return instruction_operand_ids(instruction);
                    }
                }
            }
        }
        Vec::new()
    }

    /// Map each block parameter id to the value ids passed by predecessor
    /// edges, so a return through an if/match join block follows its operands.
    fn block_parameter_sources(&self) -> HashMap<String, Vec<String>> {
        let mut incoming: HashMap<String, Vec<Vec<String>>> = HashMap::new();
        for region in &self.regions {
            for block in &region.blocks {
                if let Some(terminator) = &block.terminator {
                    for (target, args) in terminator_edges(terminator) {
                        incoming.entry(target).or_default().push(args);
                    }
                }
            }
        }
        let mut out = HashMap::new();
        for region in &self.regions {
            for block in &region.blocks {
                let Some(edges) = incoming.get(&block.id) else {
                    continue;
                };
                for (index, param) in block.params.iter().enumerate() {
                    let Some(param_id) = param.get("id").and_then(Value::as_str) else {
                        continue;
                    };
                    let mut sources = Vec::new();
                    for edge in edges {
                        if let Some(source) = edge.get(index) {
                            sources.push(source.clone());
                        }
                    }
                    if !sources.is_empty() {
                        out.insert(param_id.to_string(), sources);
                    }
                }
            }
        }
        out
    }

    /// Handles reachable from a returned value: the value itself, aggregate
    /// operands, call arguments, field bases, and branch/join block arguments.
    fn escape_set(&self, value_id: &str) -> HashSet<String> {
        let parameter_sources = self.block_parameter_sources();
        let mut escaped = HashSet::new();
        let mut pending = vec![self.resolve_alias(value_id)];
        while let Some(handle) = pending.pop() {
            if !escaped.insert(handle.clone()) {
                continue;
            }
            for operand in self.instruction_operand_ids(&handle) {
                pending.push(self.resolve_alias(&operand));
            }
            if let Some(sources) = parameter_sources.get(&handle) {
                for source in sources {
                    pending.push(self.resolve_alias(source));
                }
            }
        }
        escaped
    }

    /// Mark tracked derived handles placed into a composite value. Composite
    /// capability components are outside the linear capability fragment, so
    /// their ownership is not tracked and they are not auto-revoked.
    fn mark_composite_handles(&mut self, ids: &[String]) {
        for id in ids {
            // Follow let/assignment/move aliases, join block parameters,
            // field bases and call arguments, so a capability that reached the
            // composite through a branch or an extraction is also tainted.
            let handles = self.escape_set(id);
            for handle in handles {
                if self
                    .capability_scopes
                    .iter()
                    .any(|frame| frame.derived.iter().any(|derived| derived == &handle))
                {
                    self.composite_handles.insert(handle);
                }
            }
        }
    }

    fn is_auto_revocable(&self, id: &str) -> bool {
        !self.composite_handles.contains(id)
    }

    fn current_derived_len(&self) -> usize {
        self.capability_scopes
            .last()
            .map(|frame| frame.derived.len())
            .unwrap_or(0)
    }

    /// Handles derived inside an if/match branch do not dominate the join
    /// block. Revoking them at the enclosing scope exit would reference a
    /// value that was not defined on every path (and may be a returned/joined
    /// handle). Treat them as opaque, so they are not auto-revoked.
    fn taint_derives_since(&mut self, start: usize) {
        let new_handles: Vec<String> = self
            .capability_scopes
            .last()
            .map(|frame| frame.derived[start..].to_vec())
            .unwrap_or_default();
        for handle in new_handles {
            self.composite_handles.insert(handle);
        }
    }

    fn value_tir_type(&self, id: &str) -> Option<Value> {
        for argument in &self.arguments {
            if argument.get("id").and_then(Value::as_str) == Some(id) {
                return argument.get("type").cloned();
            }
        }
        for region in &self.regions {
            for block in &region.blocks {
                for instruction in &block.instructions {
                    if instruction.get("id").and_then(Value::as_str) == Some(id) {
                        return instruction.get("type").cloned();
                    }
                }
            }
        }
        None
    }

    /// Lower `place.field = value` as nested record rebuilds: read the current
    /// record, replace the selected field (recursively for a nested path) and
    /// rebind the base local to the rebuilt record. TIR has no field-write
    /// instruction, so this is the canonical immutable-record update form.
    fn rebuild_record(
        &mut self,
        base_id: &str,
        steps: &[TypedPlaceStep],
        rhs_id: &str,
    ) -> Result<String, String> {
        let step = steps
            .first()
            .ok_or_else(|| "record field assignment has no field path".to_string())?;
        let base_ty = self
            .value_tir_type(base_id)
            .ok_or_else(|| format!("record field assignment base {:?} has no TIR type", base_id))?;
        if base_ty.get("kind").and_then(Value::as_str) != Some("record") {
            return Err(format!(
                "record field assignment base {:?} is not a record value",
                base_id
            ));
        }
        let fields = base_ty
            .get("fields")
            .and_then(Value::as_array)
            .cloned()
            .ok_or_else(|| "record type has no fields array".to_string())?;
        let mut out_fields = Vec::new();
        let mut found = false;
        for field in fields {
            let name = field
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| "record field has no name".to_string())?
                .to_string();
            let field_ty = field.get("type").cloned().unwrap_or(Value::Null);
            let value_id = if name == step.field {
                found = true;
                if steps.len() == 1 {
                    rhs_id.to_string()
                } else {
                    let old_value = self.emit_instr(
                        "field",
                        vec![("base", string(base_id)), ("field", string(&name))],
                        field_ty,
                    );
                    self.rebuild_record(&old_value, &steps[1..], rhs_id)?
                }
            } else {
                self.emit_instr(
                    "field",
                    vec![("base", string(base_id)), ("field", string(&name))],
                    field_ty,
                )
            };
            out_fields.push(object(vec![
                ("name", string(&name)),
                ("value", string(&value_id)),
            ]));
        }
        if !found {
            return Err(format!(
                "record field {:?} does not exist on the assignment base",
                step.field
            ));
        }
        // Rebuilding a record is a composite construction; any tracked
        // capability handle flowing into it becomes opaque like any other
        // composite component.
        let value_ids: Vec<String> = out_fields
            .iter()
            .filter_map(|field| {
                field
                    .get("value")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .collect();
        self.mark_composite_handles(&value_ids);
        Ok(self.emit_instr(
            "record_literal",
            vec![("fields", Value::Array(out_fields))],
            base_ty,
        ))
    }

    fn lower_stmts(&mut self, stmts: &[TypedStmt]) -> Result<(), String> {
        self.env.push(HashMap::new());
        for stmt in stmts {
            self.scope_terminated = false;
            self.lower_stmt(stmt)?;
            // Ponytail: statements after a `ret` in a scope body are dead;
            // lowering them would create an unreachable block that the
            // printer cannot reconstruct and that would receive duplicate
            // scope-exit joins. Stop at the first terminating statement,
            // including a scope statement whose body has no normal exit.
            if self.block_terminated() || self.scope_terminated {
                break;
            }
        }
        self.env.pop();
        Ok(())
    }

    fn lower_stmt(&mut self, stmt: &TypedStmt) -> Result<(), String> {
        self.ensure_open_block();
        match &stmt.kind {
            TypedStmtKind::Let {
                name, ty, value, ..
            } => {
                let value_id = self.lower_expr(value)?;
                let let_ty = match self
                    .let_types
                    .get(&(stmt.span.start_byte, stmt.span.end_byte))
                {
                    Some(ast_ty) => ty_to_tir_annotated(ty, ast_ty, self.insts)?,
                    None => ty_to_tir(ty)?,
                };
                let capability_binding =
                    if let_ty.get("kind").and_then(Value::as_str) == Some("capability") {
                        let_ty
                            .get("name")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    } else {
                        None
                    };
                let instruction_id = self.emit_instr(
                    "let",
                    vec![("name", string(name)), ("value", string(&value_id))],
                    let_ty,
                );
                self.env_bind(name, instruction_id.clone());
                self.capability_aliases
                    .insert(instruction_id.clone(), value_id);
                // A capability-typed binding (for example a derived capability
                // from `attenuate`) becomes the live capability value for later
                // grant-parameter call arguments of that capability, so the
                // binder passes the derived handle instead of the boundary
                // grant handle.
                if let Some(capability) = capability_binding {
                    self.capability_values.insert(capability, instruction_id);
                }
                Ok(())
            }
            TypedStmtKind::Assign { target, value } => {
                let value_id = self.lower_expr(value)?;
                if !target.steps.is_empty() {
                    let base_id = self.env_lookup(&target.binding.name).ok_or_else(|| {
                        format!(
                            "record field assignment base {:?} is not bound",
                            target.binding.name
                        )
                    })?;
                    let base_ty = self.value_tir_type(&base_id).ok_or_else(|| {
                        format!(
                            "record field assignment base {:?} has no TIR type",
                            target.binding.name
                        )
                    })?;
                    let updated = self.rebuild_record(&base_id, &target.steps, &value_id)?;
                    let instruction_id = self.emit_instr(
                        "let",
                        vec![
                            ("name", string(&target.binding.name)),
                            ("value", string(&updated)),
                        ],
                        base_ty,
                    );
                    self.env_assign(&target.binding.name, instruction_id);
                    return Ok(());
                }
                let ty = ty_to_tir(&value.ty)?;
                let capability_binding =
                    if ty.get("kind").and_then(Value::as_str) == Some("capability") {
                        ty.get("name").and_then(Value::as_str).map(str::to_string)
                    } else {
                        None
                    };
                let instruction_id = self.emit_instr(
                    "let",
                    vec![
                        ("name", string(&target.binding.name)),
                        ("value", string(&value_id)),
                    ],
                    ty,
                );
                self.env_assign(&target.binding.name, instruction_id.clone());
                self.capability_aliases
                    .insert(instruction_id.clone(), value_id);
                if let Some(capability) = capability_binding {
                    self.capability_values.insert(capability, instruction_id);
                }
                Ok(())
            }
            TypedStmtKind::Ret { value } => {
                let value_id = self.lower_expr(value)?;
                // A capability value returned from a task or function is
                // transferred to the caller and must stay live. Follow local
                // bindings, moves, forwarding calls, aggregate operands and
                // join block parameters so a returned composite keeps every
                // capability handle it carries alive.
                let escaped = if ty_can_carry_capability(&value.ty) {
                    self.escape_set(&value_id)
                } else {
                    HashSet::new()
                };
                // Revoke every capability derived in the lexical scopes that
                // this return leaves. Scope frames inside the current task are
                // processed innermost-first; outer tasks keep their values.
                // The instructions are deferred to finish (see return_revokes)
                // so task joins emitted at the return block run first.
                let base = if self.task_body_depth > 0 {
                    self.task_capability_bases.last().copied().unwrap_or(0)
                } else {
                    0
                };
                let loc = self.current;
                let mut revokes: Vec<String> = Vec::new();
                let composite_handles = self.composite_handles.clone();
                for frame in self.capability_scopes[base..].iter_mut().rev() {
                    let derived = std::mem::take(&mut frame.derived);
                    for id in derived.into_iter().rev() {
                        if !escaped.contains(&id) && !composite_handles.contains(&id) {
                            revokes.push(id);
                        }
                    }
                }
                for id in revokes {
                    self.return_revokes.push((loc, id));
                }
                // Every active scope opened in the current task context must
                // join its pending tasks before this return leaves the scope.
                for frame in self.scope_stack.iter_mut().rev() {
                    if frame.task_depth == self.task_body_depth {
                        frame.ret_blocks.push(self.current);
                    } else {
                        break;
                    }
                }
                // A task-local `ret` ends the task body. TIR `return` requires
                // the function result type and task joins bind no result, so
                // the task body exits with an `unreachable` terminator.
                let terminator = if self.task_body_depth > 0 {
                    object(vec![("kind", string("unreachable"))])
                } else {
                    object(vec![
                        ("kind", string("return")),
                        ("value", string(&value_id)),
                    ])
                };
                self.set_terminator(terminator)
            }
            TypedStmtKind::Scope {
                name,
                policy,
                timeout,
                cancel_token,
                body,
            } => self.lower_scope(
                name,
                policy.as_deref(),
                timeout
                    .as_ref()
                    .map(|clause| (clause.value.as_str(), clause.unit.as_str())),
                cancel_token.as_deref(),
                body,
            ),
            TypedStmtKind::Task { name, body } => self.lower_task(name, body),
            TypedStmtKind::Checkpoint { token } => self.lower_checkpoint(token),
            TypedStmtKind::Region {
                name,
                alloc,
                arena,
                body,
            } => self.lower_region(name, alloc, *arena, body),
            TypedStmtKind::Load { module_id, .. } => {
                if module_id.is_empty() || module_id.contains('"') || module_id.contains('\n') {
                    return Err(format!(
                        "load path {:?} cannot be rendered as canonical unsupported_construct source_text",
                        module_id
                    ));
                }
                let source_text = format!("load \"{}\"", module_id);
                self.emit_instr(
                    "unsupported_construct",
                    vec![
                        ("construct", string("load")),
                        ("source_text", string(&source_text)),
                    ],
                    Self::unit_type(),
                );
                Ok(())
            }
            TypedStmtKind::Unload { name } => {
                let source_text = format!("unload {}", name);
                self.emit_instr(
                    "unsupported_construct",
                    vec![
                        ("construct", string("unload")),
                        ("source_text", string(&source_text)),
                    ],
                    Self::unit_type(),
                );
                Ok(())
            }
            TypedStmtKind::Expr { expr } => {
                let _ = self.lower_expr(expr)?;
                Ok(())
            }
        }
    }

    fn lower_scope(
        &mut self,
        name: &str,
        policy: Option<&str>,
        timeout: Option<(&str, &str)>,
        cancel_token: Option<&str>,
        body: &[TypedStmt],
    ) -> Result<(), String> {
        let enclosing = self.current.0;
        let structured = policy.is_some() || cancel_token.is_some() || timeout.is_some();
        let (policy_text, timeout_value, timeout_unit, cancel_text) = if structured {
            let policy_text =
                policy.ok_or_else(|| format!("structured scope {:?} has no policy", name))?;
            let (value_text, unit) =
                timeout.ok_or_else(|| format!("structured scope {:?} has no timeout", name))?;
            let cleaned: String = value_text.chars().filter(|ch| *ch != '_').collect();
            let value: i64 = cleaned
                .parse()
                .map_err(|_| format!("scope timeout {:?} is not an integer", value_text))?;
            if value < 1 {
                return Err(format!("scope timeout {} must be at least 1", value));
            }
            let cancel = cancel_token
                .ok_or_else(|| format!("structured scope {:?} has no cancel token", name))?;
            (
                policy_text.to_string(),
                value,
                unit.to_string(),
                cancel.to_string(),
            )
        } else {
            // Legacy `scope NAME do ... end` compatibility form: keep the
            // historical default marker triple used by the printer.
            (
                "fail_fast".to_string(),
                1,
                "milliseconds".to_string(),
                name.to_string(),
            )
        };
        let effective_cancel = if structured {
            if self.used_cancel_tokens.contains(&cancel_text) {
                let mut n = 2u64;
                loop {
                    let candidate = format!("{}_{}", cancel_text, n);
                    if !self.used_cancel_tokens.contains(&candidate)
                        && !self
                            .ast_fn
                            .params
                            .iter()
                            .any(|param| param.name.name == candidate)
                    {
                        break candidate;
                    }
                    n += 1;
                }
            } else {
                cancel_text.clone()
            }
        } else {
            cancel_text.clone()
        };
        self.used_cancel_tokens.insert(effective_cancel.clone());
        let region = self.new_region("scope", None, None);
        self.regions[region].policy = Some(policy_text);
        self.regions[region].timeout = Some(object(vec![
            ("value", Value::Int(timeout_value)),
            ("unit", string(&timeout_unit)),
        ]));
        self.regions[region].cancel_token = Some(effective_cancel.clone());
        let block = self.new_block(region);
        self.regions[region].blocks[block].scope_name = Some(name.to_string());
        let entry_id = self.block_id(region, block);
        self.terminate_br(entry_id, Vec::new())?;
        self.current = (region, block);
        self.scope_stack.push(ScopeFrame {
            name: name.to_string(),
            source_cancel: cancel_text,
            effective_cancel,
            structured,
            task_depth: self.task_body_depth,
            ret_blocks: Vec::new(),
        });
        self.pending_task_joins.push(Vec::new());
        self.capability_scopes.push(CapabilityScope {
            derived: Vec::new(),
            saved_values: self.capability_values.clone(),
        });
        self.lower_stmts(body)?;
        let body_terminated = self.block_terminated() || self.scope_terminated;
        let frame = self.scope_stack.pop().expect("scope frame");
        let pending = self.pending_task_joins.pop().unwrap_or_default();
        let capability_scope = self.capability_scopes.pop().expect("capability scope");
        let revocable: Vec<String> = capability_scope
            .derived
            .iter()
            .filter(|id| self.is_auto_revocable(id))
            .cloned()
            .collect();
        let mut emitted_blocks: Vec<(usize, usize)> = Vec::new();
        let had_ret_blocks = !frame.ret_blocks.is_empty();
        for loc in frame.ret_blocks {
            if !emitted_blocks.contains(&loc) {
                self.emit_scope_exit_joins_at(
                    loc,
                    &pending,
                    frame.structured,
                    &frame.name,
                    &revocable,
                );
                emitted_blocks.push(loc);
            }
        }
        let current = self.current;
        // When the scope body already exited through `ret` (possibly from a
        // nested scope), the enclosing continuation block is unreachable; do
        // not duplicate the exit joins there.
        if !had_ret_blocks && !emitted_blocks.contains(&current) {
            self.emit_scope_exit_joins_at(
                current,
                &pending,
                frame.structured,
                &frame.name,
                &revocable,
            );
        }
        self.capability_values = capability_scope.saved_values;
        let continuation = self.new_block(enclosing);
        let continuation_id = self.block_id(enclosing, continuation);
        if !self.block_terminated() {
            self.terminate_br(continuation_id, Vec::new())?;
        }
        self.current = (enclosing, continuation);
        self.scope_terminated = body_terminated;
        Ok(())
    }

    fn lower_task(&mut self, name: &str, body: &[TypedStmt]) -> Result<(), String> {
        let parent_scope = self
            .scope_stack
            .last()
            .map(|frame| frame.name.clone())
            .ok_or_else(|| format!("task {:?} is outside any structured scope", name))?;
        if let Some(pending) = self.pending_task_joins.last_mut() {
            pending.push(name.to_string());
        }
        let enclosing = self.current.0;
        self.emit_instr(
            "task_spawn",
            vec![("task", string(name))],
            Self::unit_type(),
        );
        let region = self.new_region("task", Some(name.to_string()), None);
        self.regions[region].parent_scope = Some(parent_scope);
        let block = self.new_block(region);
        let entry_id = self.block_id(region, block);
        self.terminate_br(entry_id, Vec::new())?;
        self.current = (region, block);
        self.env.push(HashMap::new());
        self.task_capability_bases
            .push(self.capability_scopes.len());
        self.capability_scopes.push(CapabilityScope {
            derived: Vec::new(),
            saved_values: self.capability_values.clone(),
        });
        self.task_body_depth += 1;
        let mut lower_error: Result<(), String> = Ok(());
        for stmt in body {
            self.scope_terminated = false;
            if let Err(err) = self.lower_stmt(stmt) {
                lower_error = Err(err);
                break;
            }
            // Task-local `ret` terminates the task body; trailing statements
            // are dead and would form an unreachable block.
            if self.block_terminated() || self.scope_terminated {
                break;
            }
        }
        self.task_body_depth -= 1;
        lower_error?;
        self.task_capability_bases.pop();
        let capability_scope = self.capability_scopes.pop().expect("capability scope");
        if !self.block_terminated() {
            let revokes: Vec<String> = capability_scope
                .derived
                .iter()
                .rev()
                .filter(|id| self.is_auto_revocable(id))
                .cloned()
                .collect();
            for id in revokes {
                self.emit_instr(
                    "capability_revoke",
                    vec![("value", string(&id))],
                    Self::unit_type(),
                );
            }
        }
        self.capability_values = capability_scope.saved_values;
        self.env.pop();
        let continuation = self.new_block(enclosing);
        let continuation_id = self.block_id(enclosing, continuation);
        if !self.block_terminated() {
            self.terminate_br(continuation_id, Vec::new())?;
        }
        self.current = (enclosing, continuation);
        self.scope_terminated = false;
        Ok(())
    }

    fn lower_checkpoint(&mut self, token: &str) -> Result<(), String> {
        let block_id = self.current_block().id.clone();
        let path_id = format!(
            "p.{}.{}.checkpoint{}",
            self.function_id, block_id, self.checkpoint_counter
        );
        self.checkpoint_counter += 1;
        let effective = self
            .scope_stack
            .iter()
            .rev()
            .find(|frame| frame.source_cancel == token)
            .map(|frame| frame.effective_cancel.clone())
            .unwrap_or_else(|| token.to_string());
        self.emit_instr(
            "cancel",
            vec![("token", string(&effective)), ("path_id", string(&path_id))],
            Self::unit_type(),
        );
        Ok(())
    }

    fn lower_region(
        &mut self,
        name: &str,
        allocator: &str,
        arena: bool,
        body: &[TypedStmt],
    ) -> Result<(), String> {
        let enclosing = self.current.0;
        let kind = if arena { "arena" } else { "region_alloc" };
        if !arena {
            self.emit_instr(
                "region_alloc",
                vec![("region", string(name)), ("allocator", string(allocator))],
                Self::unit_type(),
            );
        }
        let region = self.new_region(kind, Some(name.to_string()), Some(allocator.to_string()));
        let block = self.new_block(region);
        let entry_id = self.block_id(region, block);
        self.terminate_br(entry_id, Vec::new())?;
        self.current = (region, block);
        self.region_stack
            .push((kind, name.to_string(), allocator.to_string()));
        self.env.push(HashMap::new());
        self.capability_scopes.push(CapabilityScope {
            derived: Vec::new(),
            saved_values: self.capability_values.clone(),
        });
        for stmt in body {
            self.lower_stmt(stmt)?;
        }
        self.env.pop();
        self.region_stack.pop();
        let capability_scope = self.capability_scopes.pop().expect("capability scope");
        if !self.block_terminated() {
            let revokes: Vec<String> = capability_scope
                .derived
                .iter()
                .rev()
                .filter(|id| self.is_auto_revocable(id))
                .cloned()
                .collect();
            for id in revokes {
                self.emit_instr(
                    "capability_revoke",
                    vec![("value", string(&id))],
                    Self::unit_type(),
                );
            }
        }
        self.capability_values = capability_scope.saved_values;
        let continuation = self.new_block(enclosing);
        let continuation_id = self.block_id(enclosing, continuation);
        if !self.block_terminated() {
            self.terminate_br(continuation_id, Vec::new())?;
        }
        self.current = (enclosing, continuation);
        self.scope_terminated = false;
        Ok(())
    }

    /// Lower one predeclared core function call of THEMIS-LANG-LDS-001 section
    /// 4.5 to its schema 0.0.9 primitive instruction. Allocating primitives
    /// carry the explicit allocator identifier and the enclosing region
    /// (region_alloc or arena) under the same rules as the `alloc` instruction.
    fn lower_builtin_call(
        &mut self,
        name: &str,
        args: &[TypedExpr],
        ty: &Ty,
    ) -> Result<String, String> {
        let result_ty = ty_to_tir(ty)?;
        match name {
            "text_len" => {
                let text = self.lower_expr(&args[0])?;
                Ok(self.emit_instr("text_len", vec![("text", string(&text))], result_ty))
            }
            "text_byte_at" => {
                let text = self.lower_expr(&args[0])?;
                let index = self.lower_expr(&args[1])?;
                Ok(self.emit_instr(
                    "text_byte_at",
                    vec![("text", string(&text)), ("index", string(&index))],
                    result_ty,
                ))
            }
            "text_slice" => {
                let text = self.lower_expr(&args[0])?;
                let start = self.lower_expr(&args[1])?;
                let end = self.lower_expr(&args[2])?;
                let allocator = Self::allocator_ident(&args[3], name)?;
                let region = self.allocating_region(&allocator, name)?;
                Ok(self.emit_instr(
                    "text_slice",
                    vec![
                        ("text", string(&text)),
                        ("start", string(&start)),
                        ("end", string(&end)),
                        ("allocator", string(&allocator)),
                        ("region", string(&region)),
                    ],
                    result_ty,
                ))
            }
            "text_concat" => {
                let left = self.lower_expr(&args[0])?;
                let right = self.lower_expr(&args[1])?;
                let allocator = Self::allocator_ident(&args[2], name)?;
                let region = self.allocating_region(&allocator, name)?;
                Ok(self.emit_instr(
                    "text_concat",
                    vec![
                        ("left", string(&left)),
                        ("right", string(&right)),
                        ("allocator", string(&allocator)),
                        ("region", string(&region)),
                    ],
                    result_ty,
                ))
            }
            "bytes_len" => {
                let bytes = self.lower_expr(&args[0])?;
                Ok(self.emit_instr("bytes_len", vec![("bytes", string(&bytes))], result_ty))
            }
            "bytes_get" => {
                let bytes = self.lower_expr(&args[0])?;
                let index = self.lower_expr(&args[1])?;
                Ok(self.emit_instr(
                    "bytes_get",
                    vec![("bytes", string(&bytes)), ("index", string(&index))],
                    result_ty,
                ))
            }
            "bytes_slice" => {
                let bytes = self.lower_expr(&args[0])?;
                let start = self.lower_expr(&args[1])?;
                let end = self.lower_expr(&args[2])?;
                let allocator = Self::allocator_ident(&args[3], name)?;
                let region = self.allocating_region(&allocator, name)?;
                Ok(self.emit_instr(
                    "bytes_slice",
                    vec![
                        ("bytes", string(&bytes)),
                        ("start", string(&start)),
                        ("end", string(&end)),
                        ("allocator", string(&allocator)),
                        ("region", string(&region)),
                    ],
                    result_ty,
                ))
            }
            "bytes_concat" => {
                let left = self.lower_expr(&args[0])?;
                let right = self.lower_expr(&args[1])?;
                let allocator = Self::allocator_ident(&args[2], name)?;
                let region = self.allocating_region(&allocator, name)?;
                Ok(self.emit_instr(
                    "bytes_concat",
                    vec![
                        ("left", string(&left)),
                        ("right", string(&right)),
                        ("allocator", string(&allocator)),
                        ("region", string(&region)),
                    ],
                    result_ty,
                ))
            }
            "bytes_from_text" => {
                let text = self.lower_expr(&args[0])?;
                let allocator = Self::allocator_ident(&args[1], name)?;
                let region = self.allocating_region(&allocator, name)?;
                Ok(self.emit_instr(
                    "bytes_from_text",
                    vec![
                        ("text", string(&text)),
                        ("allocator", string(&allocator)),
                        ("region", string(&region)),
                    ],
                    result_ty,
                ))
            }
            "text_from_bytes" => {
                let bytes = self.lower_expr(&args[0])?;
                let allocator = Self::allocator_ident(&args[1], name)?;
                let region = self.allocating_region(&allocator, name)?;
                Ok(self.emit_instr(
                    "text_from_bytes",
                    vec![
                        ("bytes", string(&bytes)),
                        ("allocator", string(&allocator)),
                        ("region", string(&region)),
                    ],
                    result_ty,
                ))
            }
            "byte_text" => {
                let n = self.lower_expr(&args[0])?;
                let allocator = Self::allocator_ident(&args[1], name)?;
                let region = self.allocating_region(&allocator, name)?;
                Ok(self.emit_instr(
                    "byte_text",
                    vec![
                        ("n", string(&n)),
                        ("allocator", string(&allocator)),
                        ("region", string(&region)),
                    ],
                    result_ty,
                ))
            }
            "int_not" => {
                let operand = self.lower_expr(&args[0])?;
                Ok(self.emit_instr(
                    "int_bitwise",
                    vec![
                        ("op", string("not")),
                        ("operands", Value::Array(vec![string(&operand)])),
                    ],
                    result_ty,
                ))
            }
            "int_xor" | "int_and" | "int_or" | "int_shl" | "int_shr" => {
                let op = name
                    .strip_prefix("int_")
                    .ok_or_else(|| format!("unknown bitwise primitive {:?}", name))?;
                let left = self.lower_expr(&args[0])?;
                let right = self.lower_expr(&args[1])?;
                Ok(self.emit_instr(
                    "int_bitwise",
                    vec![
                        ("op", string(op)),
                        (
                            "operands",
                            Value::Array(vec![string(&left), string(&right)]),
                        ),
                    ],
                    result_ty,
                ))
            }
            other => Err(format!(
                "unknown predeclared primitive {:?} reached TIR lowering",
                other
            )),
        }
    }

    fn allocator_ident(arg: &TypedExpr, what: &str) -> Result<String, String> {
        match &arg.kind {
            TypedExprKind::Ident { name, .. } => Ok(name.clone()),
            _ => Err(format!(
                "{} allocator argument must be an allocator identifier",
                what
            )),
        }
    }

    fn allocating_region(&self, allocator: &str, what: &str) -> Result<String, String> {
        let (kind, region_name, region_allocator) =
            self.region_stack.last().cloned().ok_or_else(|| {
                format!("{} call is not inside a region_alloc or arena block", what)
            })?;
        if kind != "region_alloc" && kind != "arena" {
            return Err(format!(
                "{} call is not inside a region_alloc or arena block",
                what
            ));
        }
        if allocator != region_allocator {
            return Err(format!(
                "{} allocator {:?} does not match enclosing region allocator {:?}",
                what, allocator, region_allocator
            ));
        }
        Ok(region_name)
    }

    fn lower_place(&mut self, place: &TypedPlace) -> Result<String, String> {
        let mut value_id = self
            .env_lookup(&place.binding.name)
            .ok_or_else(|| format!("local place base {:?} is not bound", place.binding.name))?;
        for step in &place.steps {
            value_id = self.emit_instr(
                "field",
                vec![("base", string(&value_id)), ("field", string(&step.field))],
                ty_to_tir(&step.ty)?,
            );
        }
        Ok(value_id)
    }

    fn lower_expr(&mut self, expr: &TypedExpr) -> Result<String, String> {
        if let Some(ext) = &expr.ext {
            return self.lower_ext(expr, ext);
        }
        match &expr.kind {
            TypedExprKind::Int { text } => {
                let cleaned: String = text.chars().filter(|ch| *ch != '_').collect();
                let value: i64 = cleaned
                    .parse()
                    .map_err(|_| format!("integer literal {:?} is out of i64 range", text))?;
                Ok(self.emit_instr(
                    "const",
                    vec![("value", Value::Int(value))],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Float { text } => {
                let canonical = normalize_float_text(text)?;
                Ok(self.emit_instr(
                    "const",
                    vec![("value", string(&canonical))],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::String { text } => {
                let decoded = themis_parser::string_literal_value(text);
                Ok(self.emit_instr(
                    "const",
                    vec![("value", string(&decoded))],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Bool(value) => Ok(self.emit_instr(
                "const",
                vec![("value", Value::Bool(*value))],
                ty_to_tir(&expr.ty)?,
            )),
            TypedExprKind::Unit => {
                Ok(self.emit_instr("const", vec![("value", Value::Null)], ty_to_tir(&expr.ty)?))
            }
            TypedExprKind::Alloc {
                allocator,
                allocator_target,
                ..
            } => {
                let (_, region_name, region_allocator) =
                    self.region_stack.last().cloned().ok_or_else(|| {
                        "alloc expression is not inside a region_alloc or arena block".to_string()
                    })?;
                if allocator != &region_allocator {
                    return Err(format!(
                        "alloc allocator {:?} does not match enclosing region allocator {:?}",
                        allocator, region_allocator
                    ));
                }
                match allocator_target {
                    TypedIdentTarget::Local { .. } | TypedIdentTarget::Unresolved => {}
                    _ => {
                        return Err(format!(
                            "alloc allocator {:?} is not the enclosing region allocator parameter",
                            allocator
                        ))
                    }
                }
                Ok(self.emit_instr(
                    "alloc",
                    vec![
                        ("allocator", string(allocator)),
                        ("region", string(&region_name)),
                    ],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Ident { name, target } => self.lower_ident(name, target, &expr.ty),
            TypedExprKind::BinOp { op, lhs, rhs } => {
                let left = self.lower_expr(lhs)?;
                let right = self.lower_expr(rhs)?;
                // Bytes equality is not an i64/scalar binop: bytes values are
                // fat pointers, so `eq`/`ne` on Bytes lowers to the closed
                // `bytes_eq` instruction (TIR 0.0.9) with the byte-wise
                // equality of the two byte sequences. The type checker already
                // admits Bytes equality and rejects ordering comparisons.
                if matches!((&lhs.ty, op.as_str()), (Ty::Prim(Prim::Bytes), "eq" | "ne")) {
                    return Ok(self.emit_instr(
                        "bytes_eq",
                        vec![
                            ("op", string(op.as_str())),
                            (
                                "operands",
                                Value::Array(vec![string(&left), string(&right)]),
                            ),
                        ],
                        ty_to_tir(&expr.ty)?,
                    ));
                }
                let block_id = self.current_block().id.clone();
                let instruction_id = self.emit_instr(
                    "binop",
                    vec![
                        ("op", string(op.as_str())),
                        (
                            "operands",
                            Value::Array(vec![string(&left), string(&right)]),
                        ),
                    ],
                    ty_to_tir(&expr.ty)?,
                );
                // DB-0.1 5.2: i64 add/sub/mul is exact checked arithmetic and
                // traps VM-07 on overflow. A binop instruction has no
                // runtime_check_id field in TIR 0.0.7, so the check is linked
                // through program_point.instruction and the function-level
                // runtime_check_ids list.
                if matches!(&expr.ty, Ty::Prim(Prim::Int))
                    && matches!(op.as_str(), "add" | "sub" | "mul")
                {
                    self.push_overflow_check(
                        &block_id,
                        &instruction_id,
                        op.as_str(),
                        &left,
                        &right,
                    );
                }
                Ok(instruction_id)
            }
            TypedExprKind::Not { expr: inner } => {
                let operand = self.lower_expr(inner)?;
                Ok(self.emit_instr(
                    "unary",
                    vec![("op", string("not")), ("operand", string(&operand))],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Move { expr: inner } => {
                let value = self.lower_expr(inner)?;
                let id = self.emit_instr(
                    "move",
                    vec![("value", string(&value))],
                    ty_to_tir(&expr.ty)?,
                );
                self.capability_aliases.insert(id.clone(), value);
                Ok(id)
            }
            TypedExprKind::Borrow {
                region,
                mutable,
                target,
            } => {
                let value = self.lower_expr(target)?;
                Ok(self.emit_instr(
                    "borrow",
                    vec![
                        ("region", string(region)),
                        ("mutable", Value::Bool(*mutable)),
                        ("value", string(&value)),
                    ],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Paren { inner } => self.lower_expr(inner),
            TypedExprKind::Tuple(elements) => {
                let mut values = Vec::new();
                let mut value_ids = Vec::new();
                for element in elements {
                    let value = self.lower_expr(element)?;
                    value_ids.push(value.clone());
                    values.push(string(&value));
                }
                if ty_can_carry_capability(&expr.ty) {
                    self.mark_composite_handles(&value_ids);
                }
                Ok(self.emit_instr(
                    "tuple",
                    vec![("elements", Value::Array(values))],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::RecordLit { fields } => {
                let type_fields = match &expr.ty {
                    Ty::Record(fields) => fields.clone(),
                    other => return Err(format!("record literal has non-record type {:?}", other)),
                };
                let mut lowered: HashMap<String, String> = HashMap::new();
                for field in fields {
                    let value = self.lower_expr(&field.value)?;
                    lowered.insert(field.name.clone(), value);
                }
                if lowered.len() != fields.len() {
                    return Err("record literal has duplicate field names".to_string());
                }
                let mut out_fields = Vec::new();
                for (name, field_ty) in &type_fields {
                    let value = lowered
                        .get(name)
                        .ok_or_else(|| format!("record literal is missing field {:?}", name))?;
                    let _ = ty_to_tir(field_ty)?;
                    out_fields.push(object(vec![
                        ("name", string(name)),
                        ("value", string(value)),
                    ]));
                }
                if out_fields.len() != lowered.len() {
                    return Err("record literal has fields outside the record type".to_string());
                }
                if ty_can_carry_capability(&expr.ty) {
                    let value_ids: Vec<String> = out_fields
                        .iter()
                        .filter_map(|field| {
                            field
                                .get("value")
                                .and_then(Value::as_str)
                                .map(str::to_string)
                        })
                        .collect();
                    self.mark_composite_handles(&value_ids);
                }
                Ok(self.emit_instr(
                    "record_literal",
                    vec![("fields", Value::Array(out_fields))],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::ArrayLit(elements) => {
                let element_ty = match &expr.ty {
                    Ty::Array(element, _) => (**element).clone(),
                    other => return Err(format!("array literal has non-array type {:?}", other)),
                };
                let mut values = Vec::new();
                let mut value_ids = Vec::new();
                for element in elements {
                    let value = self.lower_expr(element)?;
                    value_ids.push(value.clone());
                    values.push(string(&value));
                }
                if ty_can_carry_capability(&expr.ty) {
                    self.mark_composite_handles(&value_ids);
                }
                let size = i64::try_from(values.len())
                    .map_err(|_| "array literal is too long".to_string())?;
                Ok(self.emit_instr(
                    "array_literal",
                    vec![
                        ("elements", Value::Array(values)),
                        ("element_type", ty_to_tir(&element_ty)?),
                        ("size", Value::Int(size)),
                    ],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::If {
                cond,
                then_branch,
                else_branch,
            } => self.lower_if(cond, then_branch, else_branch, &expr.ty),
            TypedExprKind::Match { scrutinee, arms } => self.lower_match(scrutinee, arms, &expr.ty),
            TypedExprKind::Atomic { inner } => {
                let value = self.lower_expr(inner)?;
                Ok(self.emit_instr(
                    "atomic",
                    vec![("value", string(&value))],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Load { tier, place } => {
                let place_value = self.lower_place(place)?;
                Ok(self.emit_instr(
                    "load_atomic",
                    vec![
                        ("tier", string(tier.as_str())),
                        ("place", string(&place_value)),
                    ],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Store { tier, place, value } => {
                let place_value = self.lower_place(place)?;
                let value_id = self.lower_expr(value)?;
                Ok(self.emit_instr(
                    "store_atomic",
                    vec![
                        ("tier", string(tier.as_str())),
                        ("place", string(&place_value)),
                        ("value", string(&value_id)),
                    ],
                    Self::unit_type(),
                ))
            }
            TypedExprKind::Cas {
                tier,
                place,
                expected,
                desired,
            } => {
                let place_value = self.lower_place(place)?;
                let expected_id = self.lower_expr(expected)?;
                let desired_id = self.lower_expr(desired)?;
                Ok(self.emit_instr(
                    "cas",
                    vec![
                        ("tier", string(tier.as_str())),
                        ("place", string(&place_value)),
                        ("expected", string(&expected_id)),
                        ("desired", string(&desired_id)),
                    ],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Dispatch { name, args, .. } => {
                let callee = self.dispatch_exports.get(name).cloned().ok_or_else(|| {
                    format!(
                        "dispatch target {:?} is not an exported fn declaration",
                        name
                    )
                })?;
                let arguments = self.call_arguments(&callee, args)?;
                Ok(self.emit_instr(
                    "dispatch",
                    vec![
                        ("callee", string(&callee)),
                        ("arguments", Value::Array(arguments)),
                    ],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Field { base, field, .. } => {
                let base_id = self.lower_expr(base)?;
                Ok(self.emit_instr(
                    "field",
                    vec![("base", string(&base_id)), ("field", string(field))],
                    ty_to_tir(&expr.ty)?,
                ))
            }
            TypedExprKind::Call {
                callee,
                args,
                target,
            } => {
                if let TypedExprKind::Ident { name, .. } = &callee.kind {
                    if matches!(name.as_str(), "ok" | "err" | "some")
                        && matches!(target, themis_typeck::TypedCallTarget::Indirect { .. })
                    {
                        if args.len() != 1 {
                            return Err(format!(
                                "carrier constructor {:?} takes exactly one payload value",
                                name
                            ));
                        }
                        let payload = self.lower_expr(&args[0])?;
                        if ty_can_carry_capability(&expr.ty) {
                            self.mark_composite_handles(&[payload.clone()]);
                        }
                        return Ok(self.emit_instr(
                            name,
                            vec![("value", string(&payload))],
                            ty_to_tir(&expr.ty)?,
                        ));
                    }
                }
                match target {
                    themis_typeck::TypedCallTarget::Fn {
                        symbol_id,
                        type_args,
                        ..
                    } => {
                        let arguments = self.call_arguments(symbol_id, args)?;
                        let argument_ids: Vec<String> = arguments
                            .iter()
                            .filter_map(|value| value.as_str().map(str::to_string))
                            .collect();
                        let callee = if type_args.is_empty() {
                            self.fn_ids.get(symbol_id).cloned().ok_or_else(|| {
                                format!("call target symbol {:?} has no function", symbol_id)
                            })?
                        } else {
                            let mut rendered = Vec::new();
                            for ty in type_args {
                                rendered.push(render_tir_type(ty)?);
                            }
                            format!("{}[{}]", symbol_id, rendered.join(","))
                        };
                        let id = self.emit_instr(
                            "call",
                            vec![
                                ("callee", string(&callee)),
                                ("arguments", Value::Array(arguments)),
                            ],
                            ty_to_tir(&expr.ty)?,
                        );
                        // A capability returned from a call can alias a
                        // provisioned root grant or a handle already owned by
                        // an outer scope. Its provenance is not visible here,
                        // so it is not auto-revoked; only composites carrying
                        // handles are tainted as opaque. This avoids revoking
                        // a root grant while still keeping direct returned
                        // handles live for the caller.
                        if capability_name_of_ty(&expr.ty).is_none()
                            && ty_can_carry_capability(&expr.ty)
                        {
                            self.mark_composite_handles(&argument_ids);
                        }
                        Ok(id)
                    }
                    themis_typeck::TypedCallTarget::Variant {
                        enum_name,
                        variant_name,
                        ..
                    } => {
                        let mut payload = Vec::new();
                        let mut payload_ids = Vec::new();
                        for arg in args {
                            let value = self.lower_expr(arg)?;
                            payload_ids.push(value.clone());
                            payload.push(string(&value));
                        }
                        if ty_can_carry_capability(&expr.ty) {
                            self.mark_composite_handles(&payload_ids);
                        }
                        Ok(self.emit_instr(
                            "variant",
                            vec![
                                ("enum", string(enum_name)),
                                ("variant", string(variant_name)),
                                ("payload", Value::Array(payload)),
                            ],
                            ty_to_tir(&expr.ty)?,
                        ))
                    }
                    themis_typeck::TypedCallTarget::Builtin { name, .. } => {
                        self.lower_builtin_call(name, args, &expr.ty)
                    }
                    themis_typeck::TypedCallTarget::Indirect { .. } => {
                        // A call through a function value: the callee is lowered
                        // to a value of static `fn (...)` type and the call uses
                        // TIR 0.0.9 `call_indirect` (callee value + arguments,
                        // result type; the fn type carries the signature).
                        let callee_id = self.lower_expr(callee)?;
                        let mut arguments = Vec::new();
                        let mut argument_ids = Vec::new();
                        for arg in args {
                            let argument_id = self.lower_expr(arg)?;
                            argument_ids.push(argument_id.clone());
                            arguments.push(string(&argument_id));
                        }
                        let id = self.emit_instr(
                            "call_indirect",
                            vec![
                                ("callee", string(&callee_id)),
                                ("arguments", Value::Array(arguments)),
                            ],
                            ty_to_tir(&expr.ty)?,
                        );
                        if capability_name_of_ty(&expr.ty).is_none()
                            && ty_can_carry_capability(&expr.ty)
                        {
                            self.mark_composite_handles(&argument_ids);
                        }
                        Ok(id)
                    }
                }
            }
        }
    }

    /// Value for a callee `grant` capability parameter slot: the caller's live
    /// capability value of the same capability when one exists, otherwise a
    /// capability_grant at the declared boundary. The grant parameter is
    /// host-provisioned; the slot only keeps the TIR call arity equal to the
    /// callee signature (W4 drops grant slots when emitting C).
    fn grant_argument_value(&mut self, capability: &str) -> Result<String, String> {
        if let Some(id) = self.capability_values.get(capability) {
            return Ok(id.clone());
        }
        let boundary = self
            .capability_boundaries
            .get(capability)
            .cloned()
            .unwrap_or_else(|| "entry".to_string());
        let ty = object(vec![
            ("kind", string("capability")),
            ("name", string(capability)),
        ]);
        let id = self.emit_instr(
            "capability_grant",
            vec![
                ("capability", string(capability)),
                ("boundary", string(&boundary)),
            ],
            ty,
        );
        self.capability_values
            .insert(capability.to_string(), id.clone());
        Ok(id)
    }

    /// Call argument list in callee parameter order: caller arguments for plain
    /// parameters, grant_argument_value for grant capability parameters.
    fn call_arguments(
        &mut self,
        callee_key: &str,
        args: &[TypedExpr],
    ) -> Result<Vec<Value>, String> {
        let grant_params = self
            .callee_grant_params
            .get(callee_key)
            .cloned()
            .unwrap_or_default();
        if grant_params.is_empty() {
            let mut arguments = Vec::new();
            for arg in args {
                arguments.push(string(&self.lower_expr(arg)?));
            }
            return Ok(arguments);
        }
        let mut arguments = Vec::new();
        let mut remaining = args.iter();
        let total = args.len() + grant_params.len();
        for index in 0..total {
            if let Some((_, capability)) = grant_params
                .iter()
                .find(|(param_index, _)| *param_index == index)
            {
                let value = self.grant_argument_value(capability)?;
                arguments.push(string(&value));
            } else if let Some(arg) = remaining.next() {
                arguments.push(string(&self.lower_expr(arg)?));
            } else {
                return Err(format!(
                    "callee {:?} grant parameters do not match its call arguments",
                    callee_key
                ));
            }
        }
        Ok(arguments)
    }

    fn lower_ext(&mut self, expr: &TypedExpr, ext: &TypedExprExt) -> Result<String, String> {
        match ext {
            TypedExprExt::Propagate {
                operand,
                conversion_relation_id,
                failure_path_id,
                ..
            } => {
                let operand_id = self.lower_expr(operand)?;
                let relation_id = match conversion_relation_id {
                    Some(id) => id.clone(),
                    None => match &operand.ty {
                        Ty::Option { element } => option_relation_id(element)?,
                        other => {
                            return Err(format!(
                                "propagate on {:?} has no conversion relation",
                                other
                            ))
                        }
                    },
                };
                let path_id = self
                    .failure_path_override
                    .clone()
                    .unwrap_or_else(|| failure_path_id.clone());
                let instruction_id = self.emit_instr(
                    "propagate",
                    vec![
                        ("operand", string(&operand_id)),
                        ("conversion_relation_id", string(&relation_id)),
                        ("path_id", string(&path_id)),
                    ],
                    ty_to_tir(&expr.ty)?,
                );
                if self.failure_path_override.as_deref() == Some(path_id.as_str()) {
                    self.emitted_failure_node = Some(instruction_id.clone());
                    self.emitted_failure_relation = Some(relation_id.clone());
                }
                Ok(instruction_id)
            }
            TypedExprExt::ConvertTo {
                target,
                operand,
                conversion_relation_id,
                ..
            } => {
                let operand_id = self.lower_expr(operand)?;
                let target_ty = ty_to_tir(target)?;
                let path_id = self
                    .failure_path_override
                    .clone()
                    .unwrap_or_else(|| format!("p.conv.{}", expr.span.start_byte));
                let instruction_id = self.emit_instr(
                    "convert",
                    vec![
                        ("operand", string(&operand_id)),
                        ("conversion_relation_id", string(conversion_relation_id)),
                        ("path_id", string(&path_id)),
                    ],
                    target_ty,
                );
                if self.failure_path_override.as_deref() == Some(path_id.as_str()) {
                    self.emitted_failure_node = Some(instruction_id.clone());
                    self.emitted_failure_relation = Some(conversion_relation_id.clone());
                }
                Ok(instruction_id)
            }
            TypedExprExt::Panic {
                class,
                termination,
                operand,
                path_id,
                ..
            } => {
                let operand_id = self.lower_expr(operand)?;
                let block_id = self.current_block().id.clone();
                let check_index = self.runtime_checks.len();
                let runtime_check_id =
                    format!("rc.{}.{}.{}", self.function_id, block_id, check_index);
                let instruction_id = self.emit_instr(
                    "panic",
                    vec![
                        ("class", string(class)),
                        ("operand", string(&operand_id)),
                        ("termination", string(termination)),
                        ("runtime_check_id", string(&runtime_check_id)),
                        ("path_id", string(path_id)),
                    ],
                    Self::unit_type(),
                );
                let check_kind = if class == "resource_exhaustion" {
                    "resource_quota"
                } else {
                    "external_condition"
                };
                self.runtime_check_ids.push(runtime_check_id.clone());
                self.runtime_checks.push(object(vec![
                    ("check_id", string(&runtime_check_id)),
                    ("check_kind", string(check_kind)),
                    (
                        "condition",
                        string(&format!("panic {} at source site", class)),
                    ),
                    (
                        "program_point",
                        object(vec![
                            ("function", string(&self.function_id)),
                            ("block", string(&block_id)),
                            ("instruction", string(&instruction_id)),
                        ]),
                    ),
                    (
                        "inputs",
                        Value::Array(vec![object(vec![
                            ("value", string(&operand_id)),
                            ("role", string("operand")),
                        ])]),
                    ),
                    ("failure_behavior", string("panic_record")),
                    ("mandatory", Value::Bool(true)),
                    ("policy_selected", Value::Bool(false)),
                    ("removable_under", Value::Null),
                    (
                        "evidence_ref",
                        object(vec![
                            ("artifact", string("themis-tir-lower")),
                            ("section", string(&format!("panic {}", class))),
                        ]),
                    ),
                ]));
                Ok(instruction_id)
            }
            TypedExprExt::Attenuate {
                parent,
                capability,
                rights,
            } => {
                let parent_id = self.env_lookup(parent).ok_or_else(|| {
                    format!("attenuate parent {:?} is not bound during lowering", parent)
                })?;
                let id = self.emit_instr(
                    "capability_derive",
                    vec![
                        ("parent", string(&parent_id)),
                        ("capability", string(capability)),
                        (
                            "rights",
                            Value::Array(rights.iter().map(|right| string(right)).collect()),
                        ),
                    ],
                    ty_to_tir(&expr.ty)?,
                );
                if let Some(frame) = self.capability_scopes.last_mut() {
                    frame.derived.push(id.clone());
                }
                Ok(id)
            }
        }
    }

    fn lower_ident(
        &mut self,
        name: &str,
        target: &TypedIdentTarget,
        ty: &Ty,
    ) -> Result<String, String> {
        if name == "none" && matches!(ty, Ty::Option { .. }) {
            return Ok(self.emit_instr("none", Vec::new(), ty_to_tir(ty)?));
        }
        match target {
            TypedIdentTarget::Local { .. } => self
                .env_lookup(name)
                .ok_or_else(|| format!("local variable {:?} is not bound during lowering", name)),
            TypedIdentTarget::Const { symbol_id, .. } => Ok(self.emit_instr(
                "const_ref",
                vec![("symbol", string(symbol_id))],
                ty_to_tir(ty)?,
            )),
            TypedIdentTarget::Fn { symbol_id, .. } => {
                // A function name used as a value is a first-class function
                // reference: TIR 0.0.9 `fn_ref` names the module function id;
                // the result type is the static `fn (...)` type.
                let function_id = self.fn_ids.get(symbol_id).cloned().ok_or_else(|| {
                    format!(
                        "function value {:?} ({}) has no TIR function",
                        name, symbol_id
                    )
                })?;
                Ok(self.emit_instr(
                    "fn_ref",
                    vec![("symbol", string(&function_id))],
                    ty_to_tir(ty)?,
                ))
            }
            TypedIdentTarget::Variant {
                enum_name,
                variant_name,
                ..
            } => Ok(self.emit_instr(
                "variant",
                vec![
                    ("enum", string(enum_name)),
                    ("variant", string(variant_name)),
                    ("payload", Value::Array(Vec::new())),
                ],
                ty_to_tir(ty)?,
            )),
            TypedIdentTarget::Unresolved => Err(format!(
                "unresolved identifier {:?} reached TIR lowering",
                name
            )),
        }
    }

    fn lower_if(
        &mut self,
        cond: &TypedExpr,
        then_branch: &TypedExpr,
        else_branch: &TypedExpr,
        result_ty: &Ty,
    ) -> Result<String, String> {
        let cond_id = self.lower_expr(cond)?;
        let derived_start = self.current_derived_len();
        let region = self.current.0;
        let then_block = self.new_block(region);
        let else_block = self.new_block(region);
        let join_block = self.new_block(region);
        let then_id = self.block_id(region, then_block);
        let else_id = self.block_id(region, else_block);
        let join_id = self.block_id(region, join_block);
        let terminator = object(vec![
            ("kind", string("cond_br")),
            ("cond", string(&cond_id)),
            (
                "then",
                object(vec![
                    ("target", string(&then_id)),
                    ("args", Value::Array(Vec::new())),
                ]),
            ),
            (
                "else",
                object(vec![
                    ("target", string(&else_id)),
                    ("args", Value::Array(Vec::new())),
                ]),
            ),
        ]);
        self.set_terminator(terminator)?;

        self.current = (region, then_block);
        let then_value = self.lower_expr(then_branch)?;
        self.terminate_br(join_id.clone(), vec![then_value])?;

        self.current = (region, else_block);
        let else_value = self.lower_expr(else_branch)?;
        self.terminate_br(join_id, vec![else_value])?;

        let param_id = self.new_value();
        self.regions[region].blocks[join_block]
            .params
            .push(object(vec![
                ("id", string(&param_id)),
                ("type", ty_to_tir(result_ty)?),
            ]));
        self.current = (region, join_block);
        self.taint_derives_since(derived_start);
        Ok(param_id)
    }

    fn switch_pattern_entry(&self, pattern: &TypedPattern, target: &str) -> Result<Value, String> {
        let edge_target = string(target);
        match &pattern.kind {
            TypedPatternKind::Wildcard => Ok(object(vec![
                ("pattern_kind", string("wildcard")),
                ("target", edge_target),
                ("args", Value::Array(Vec::new())),
            ])),
            TypedPatternKind::Ident { name, target, .. } => match target {
                TypedIdentTarget::Variant {
                    enum_name,
                    variant_name,
                    payload_types,
                    ..
                } if enum_name == "Result" || enum_name == "Option" => {
                    let pattern_kind = match variant_name.as_str() {
                        "ok" => "ok",
                        "err" => "err",
                        "some" => "some",
                        "none" => "none",
                        other => {
                            return Err(format!(
                                "unexpected {} pattern variant {:?}",
                                enum_name, other
                            ))
                        }
                    };
                    let _ = payload_types;
                    Ok(object(vec![
                        ("pattern_kind", string(pattern_kind)),
                        ("target", edge_target),
                        ("args", Value::Array(Vec::new())),
                    ]))
                }
                TypedIdentTarget::Variant { variant_name, .. } => Ok(object(vec![
                    ("pattern_kind", string("variant")),
                    ("variant", string(variant_name)),
                    ("payload_count", Value::Int(0)),
                    ("target", edge_target),
                    ("args", Value::Array(Vec::new())),
                ])),
                _ => Ok(object(vec![
                    ("pattern_kind", string("ident")),
                    ("value", string(name)),
                    ("target", edge_target),
                    ("args", Value::Array(Vec::new())),
                ])),
            },
            TypedPatternKind::Int { text } => {
                let cleaned: String = text.chars().filter(|ch| *ch != '_').collect();
                let value: i64 = cleaned
                    .parse()
                    .map_err(|_| format!("integer pattern {:?} is out of i64 range", text))?;
                Ok(object(vec![
                    ("pattern_kind", string("int")),
                    ("value", Value::Int(value)),
                    ("target", edge_target),
                    ("args", Value::Array(Vec::new())),
                ]))
            }
            TypedPatternKind::String { text } => Ok(object(vec![
                ("pattern_kind", string("text")),
                ("value", string(&themis_parser::string_literal_value(text))),
                ("target", edge_target),
                ("args", Value::Array(Vec::new())),
            ])),
            TypedPatternKind::Bool(value) => Ok(object(vec![
                ("pattern_kind", string("bool")),
                ("value", Value::Bool(*value)),
                ("target", edge_target),
                ("args", Value::Array(Vec::new())),
            ])),
            TypedPatternKind::Variant {
                name,
                enum_name,
                variant_symbol_id,
                payload_types,
                ..
            } => {
                if enum_name == "Result" || enum_name == "Option" {
                    let variant_name = if variant_symbol_id.is_empty() {
                        name.clone()
                    } else {
                        variant_symbol_id.clone()
                    };
                    let pattern_kind = variant_name.as_str();
                    if !matches!(pattern_kind, "ok" | "err" | "some" | "none") {
                        return Err(format!(
                            "unexpected {} pattern variant {:?}",
                            enum_name, variant_name
                        ));
                    }
                    let mut pairs = vec![
                        ("pattern_kind", string(pattern_kind)),
                        ("target", edge_target.clone()),
                        ("args", Value::Array(Vec::new())),
                    ];
                    if let TypedPatternKind::Variant { payload, .. } = &pattern.kind {
                        if let Some(TypedPattern {
                            kind:
                                TypedPatternKind::Ident {
                                    name: binder,
                                    target: TypedIdentTarget::Local { .. },
                                    ..
                                },
                            ..
                        }) = payload.first()
                        {
                            pairs.push(("binding", string(binder)));
                        }
                    }
                    return Ok(object(pairs));
                }
                Ok(object(vec![
                    ("pattern_kind", string("variant")),
                    ("variant", string(name)),
                    ("payload_count", Value::Int(payload_types.len() as i64)),
                    ("target", edge_target),
                    ("args", Value::Array(Vec::new())),
                ]))
            }
            TypedPatternKind::Record { name, fields } => {
                let mut out_fields = Vec::new();
                for field in fields {
                    out_fields.push(object(vec![
                        ("name", string(&field.name)),
                        ("pattern", nested_pattern_value(&field.pattern)?),
                    ]));
                }
                Ok(object(vec![
                    ("pattern_kind", string("record")),
                    ("record_name", string(name)),
                    ("fields", Value::Array(out_fields)),
                    ("target", edge_target),
                    ("args", Value::Array(Vec::new())),
                ]))
            }
        }
    }

    fn bind_pattern(&mut self, pattern: &TypedPattern, value_id: &str) -> Result<(), String> {
        match &pattern.kind {
            TypedPatternKind::Wildcard => Ok(()),
            TypedPatternKind::Ident { name, target, .. } => match target {
                TypedIdentTarget::Variant { .. } => Ok(()),
                TypedIdentTarget::Local { .. } => {
                    self.env_bind(name, value_id.to_string());
                    Ok(())
                }
                _ => Ok(()),
            },
            TypedPatternKind::Int { .. }
            | TypedPatternKind::String { .. }
            | TypedPatternKind::Bool(_) => Ok(()),
            TypedPatternKind::Variant { enum_name, .. }
                if enum_name == "Result" || enum_name == "Option" =>
            {
                self.bind_result_option_pattern(pattern, value_id)
            }
            TypedPatternKind::Variant { .. } => self.bind_variant_pattern(pattern, value_id),
            TypedPatternKind::Record { fields, .. } => {
                self.bind_record_fields(fields, value_id, &[])
            }
        }
    }

    fn bind_result_option_pattern(
        &mut self,
        pattern: &TypedPattern,
        value_id: &str,
    ) -> Result<(), String> {
        let TypedPatternKind::Variant {
            name,
            enum_name,
            variant_symbol_id,
            payload,
            payload_types,
            ..
        } = &pattern.kind
        else {
            return Err("internal lowering error: expected a Result/Option pattern".to_string());
        };
        if payload_types.is_empty() {
            return Ok(());
        }
        let case = if variant_symbol_id.is_empty() {
            name.as_str()
        } else {
            variant_symbol_id.as_str()
        };
        let subpattern = payload.first().ok_or_else(|| {
            format!(
                "{} pattern {:?} has a payload type but no subpattern",
                enum_name, name
            )
        })?;
        let binder = match &subpattern.kind {
            TypedPatternKind::Ident {
                name: binder,
                target: TypedIdentTarget::Local { .. },
                ..
            } => Some(binder.clone()),
            _ => None,
        };
        let mut extra = vec![("scrutinee", string(value_id)), ("case", string(case))];
        if let Some(binder) = &binder {
            extra.push(("name", string(binder)));
        }
        let payload_id = self.emit_instr("payload", extra, ty_to_tir(&payload_types[0])?);
        self.bind_pattern(subpattern, &payload_id)
    }

    fn bind_variant_pattern(
        &mut self,
        pattern: &TypedPattern,
        value_id: &str,
    ) -> Result<(), String> {
        let TypedPatternKind::Variant {
            name,
            payload,
            payload_types,
            ..
        } = &pattern.kind
        else {
            return Err("internal lowering error: expected a variant pattern".to_string());
        };
        for (index, subpattern) in payload.iter().enumerate() {
            let payload_ty = payload_types.get(index).ok_or_else(|| {
                format!(
                    "variant pattern {:?} payload index {} has no recorded type",
                    name, index
                )
            })?;
            let mut extra = vec![
                ("scrutinee", string(value_id)),
                ("variant", string(name)),
                ("index", Value::Int(index as i64)),
            ];
            if let TypedPatternKind::Ident {
                name: binder,
                target: TypedIdentTarget::Local { .. },
                ..
            } = &subpattern.kind
            {
                extra.push(("name", string(binder)));
            }
            let payload_id = self.emit_instr("variant_payload", extra, ty_to_tir(payload_ty)?);
            self.bind_pattern(subpattern, &payload_id)?;
        }
        Ok(())
    }

    fn bind_record_fields(
        &mut self,
        fields: &[TypedFieldPattern],
        root_id: &str,
        base_path: &[String],
    ) -> Result<(), String> {
        for field in fields {
            let mut path = base_path.to_vec();
            path.push(field.name.clone());
            match &field.pattern.kind {
                TypedPatternKind::Ident {
                    name,
                    target: TypedIdentTarget::Local { .. },
                    ..
                } => {
                    let field_id = self.emit_scrutinee_field(root_id, &path, &field.ty)?;
                    self.env_bind(name, field_id);
                }
                TypedPatternKind::Record {
                    fields: subfields, ..
                } => {
                    self.bind_record_fields(subfields, root_id, &path)?;
                }
                TypedPatternKind::Variant {
                    payload,
                    payload_types,
                    ..
                } => {
                    if !payload.is_empty() || !payload_types.is_empty() {
                        let field_id = self.emit_scrutinee_field(root_id, &path, &field.ty)?;
                        self.bind_variant_pattern(&field.pattern, &field_id)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn emit_scrutinee_field(
        &mut self,
        scrutinee: &str,
        path: &[String],
        ty: &Ty,
    ) -> Result<String, String> {
        let path_value = Value::Array(path.iter().map(|step| string(step)).collect());
        Ok(self.emit_instr(
            "scrutinee_field",
            vec![("scrutinee", string(scrutinee)), ("path", path_value)],
            ty_to_tir(ty)?,
        ))
    }

    fn lower_match(
        &mut self,
        scrutinee: &TypedExpr,
        arms: &[TypedArm],
        result_ty: &Ty,
    ) -> Result<String, String> {
        let derived_start = self.current_derived_len();
        for arm in arms {
            if let TypedPatternKind::Variant { payload, .. } = &arm.pattern.kind {
                for subpattern in payload {
                    if nested_variant_unrepresentable(subpattern) {
                        return Err(
                            "TIR 0.0.7 cannot represent a record or nested variant subpattern inside a top-level variant switch arm".to_string()
                        );
                    }
                }
            }
        }
        let scrutinee_ty = scrutinee.ty.clone();
        let is_result_option = matches!(scrutinee_ty, Ty::Result { .. } | Ty::Option { .. });
        let scrutinee_id = self.lower_expr(scrutinee)?;
        let region = self.current.0;
        let origin_block = self.current.1;
        let mut arm_blocks = Vec::new();
        for _ in arms {
            arm_blocks.push(self.new_block(region));
        }
        let join_block = self.new_block(region);
        let join_id = self.block_id(region, join_block);

        let mut entries = Vec::new();
        let mut catch_all = false;
        let mut seen_result_option: HashSet<String> = HashSet::new();
        for (index, arm) in arms.iter().enumerate() {
            let block_id = self.block_id(region, arm_blocks[index]);
            let mut entry = self.switch_pattern_entry(&arm.pattern, &block_id)?;
            let pattern_kind = match &entry {
                Value::Object(map) => map
                    .get("pattern_kind")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                _ => String::new(),
            };
            let is_failure_arm = pattern_kind == "err" || pattern_kind == "none";
            if pattern_kind == "ok"
                || pattern_kind == "err"
                || pattern_kind == "some"
                || pattern_kind == "none"
            {
                seen_result_option.insert(pattern_kind.clone());
            }
            // Lower the arm block first so a failure branch knows its
            // propagate/convert node id before the switch terminator is built.
            self.current = (region, arm_blocks[index]);
            self.env.push(HashMap::new());
            let saved_override = self.failure_path_override.clone();
            let saved_node = self.emitted_failure_node.clone();
            let saved_relation = self.emitted_failure_relation.clone();
            let mut failure = arm.failure_path.clone();
            if let Some(failure) = &failure {
                self.failure_path_override = Some(failure.path_id.clone());
            } else if is_failure_arm {
                failure = Some(themis_typeck::TypedFailurePath {
                    path_id: format!("p.fail.{}.{}", self.function_id, index),
                    category: "result_failure_return".to_string(),
                    exit_kind: "return_error".to_string(),
                    node: None,
                    conversion_relation_id: None,
                    branch: pattern_kind.clone(),
                    arm_span: Some(arm.span.clone()),
                });
                self.failure_path_override =
                    failure.as_ref().map(|failure| failure.path_id.clone());
            }
            self.emitted_failure_node = None;
            self.emitted_failure_relation = None;
            self.bind_pattern(&arm.pattern, &scrutinee_id)?;
            let value = self.lower_expr(&arm.body)?;
            let mut node = self.emitted_failure_node.clone();
            let mut relation = self.emitted_failure_relation.clone();
            if let Some(failure) = &failure {
                if node.is_none() {
                    let rel_id = self.ensure_identity_relation(&scrutinee_ty)?;
                    let convert_id = self.emit_instr(
                        "convert",
                        vec![
                            ("operand", string(&scrutinee_id)),
                            ("conversion_relation_id", string(&rel_id)),
                            ("path_id", string(&failure.path_id)),
                        ],
                        ty_to_tir(&scrutinee_ty)?,
                    );
                    node = Some(convert_id);
                    relation = Some(rel_id);
                }
                let mut pairs: Vec<(String, Value)> = Vec::new();
                pairs.push(("path_id".to_string(), string(&failure.path_id)));
                pairs.push(("category".to_string(), string(&failure.category)));
                pairs.push(("exit_kind".to_string(), string(&failure.exit_kind)));
                if let Some(node) = &node {
                    pairs.push(("node".to_string(), string(node)));
                }
                if let Some(relation) = relation
                    .clone()
                    .or_else(|| failure.conversion_relation_id.clone())
                {
                    pairs.push(("conversion_relation_id".to_string(), string(&relation)));
                }
                if let Value::Object(map) = &mut entry {
                    map.insert(
                        "failure_path".to_string(),
                        object(
                            pairs
                                .iter()
                                .map(|(key, value)| (key.as_str(), value.clone()))
                                .collect(),
                        ),
                    );
                }
            }
            self.failure_path_override = saved_override;
            self.emitted_failure_node = saved_node;
            self.emitted_failure_relation = saved_relation;
            self.env.pop();
            self.terminate_br(join_id.clone(), vec![value])?;
            entries.push(entry);
            match &arm.pattern.kind {
                TypedPatternKind::Wildcard => catch_all = true,
                TypedPatternKind::Record { .. } => {
                    if pattern_is_irrefutable(&arm.pattern) {
                        catch_all = true;
                    }
                }
                TypedPatternKind::Ident { target, .. } => {
                    if !matches!(target, TypedIdentTarget::Variant { .. }) {
                        catch_all = true;
                    }
                }
                _ => {}
            }
        }
        let result_option_exhaustive = match &scrutinee_ty {
            Ty::Result { .. } => {
                seen_result_option.contains("ok") && seen_result_option.contains("err")
            }
            Ty::Option { .. } => {
                seen_result_option.contains("some") && seen_result_option.contains("none")
            }
            _ => false,
        };
        let exhaustive = catch_all
            || matches!(scrutinee_ty, Ty::Enum { .. })
            || matches!(scrutinee_ty, Ty::Prim(Prim::Bool))
            || (is_result_option && result_option_exhaustive);
        if !exhaustive {
            return Err(
                "non-exhaustive match reached TIR lowering without a catch-all arm".to_string(),
            );
        }
        self.current = (region, origin_block);
        let terminator = object(vec![
            ("kind", string("switch")),
            ("scrutinee", string(&scrutinee_id)),
            ("arms", Value::Array(entries)),
        ]);
        self.set_terminator(terminator)?;

        let param_id = self.new_value();
        self.regions[region].blocks[join_block]
            .params
            .push(object(vec![
                ("id", string(&param_id)),
                ("type", ty_to_tir(result_ty)?),
            ]));
        self.current = (region, join_block);
        self.taint_derives_since(derived_start);
        Ok(param_id)
    }

    fn finish(
        mut self,
        function_id: &str,
    ) -> Result<(Value, Vec<Value>, Vec<(String, Value, Value)>), String> {
        // Deferred lexical revocations at return blocks are appended after all
        // task joins and scope joins that lower_scope recorded on those blocks.
        let return_revokes = std::mem::take(&mut self.return_revokes);
        for (loc, id) in return_revokes {
            let value_id = self.new_value();
            self.regions[loc.0].blocks[loc.1]
                .instructions
                .push(object(vec![
                    ("kind", string("capability_revoke")),
                    ("id", string(&value_id)),
                    ("value", string(&id)),
                    ("type", Self::unit_type()),
                ]));
        }
        // A function body that falls through without `ret` revokes the
        // capabilities derived in the function scope before the unreachable
        // terminator that finish installs.
        if let Some(frame) = self.capability_scopes.pop() {
            let loc = self.current;
            if self.regions[loc.0].blocks[loc.1].terminator.is_none() {
                for id in frame.derived.into_iter().rev() {
                    if !self.is_auto_revocable(&id) {
                        continue;
                    }
                    let value_id = self.new_value();
                    self.regions[loc.0].blocks[loc.1]
                        .instructions
                        .push(object(vec![
                            ("kind", string("capability_revoke")),
                            ("id", string(&value_id)),
                            ("value", string(&id)),
                            ("type", Self::unit_type()),
                        ]));
                }
            }
        }
        for region in &mut self.regions {
            for block in &mut region.blocks {
                if block.terminator.is_none() {
                    block.terminator = Some(object(vec![("kind", string("unreachable"))]));
                }
            }
        }
        let regions: Vec<Value> = self
            .regions
            .into_iter()
            .map(RegionBuild::to_value)
            .collect();
        let signature = signature_value(self.function, self.ast_fn, self.insts)?;
        // AST is the authority: for impl methods it carries the method's own
        // generic params only (impl params live on the impl declaration and
        // are in scope per schema 1.4.1); typeck merges them instead.
        let generic_params = ast_generic_params_value(&self.ast_fn.generic_params);
        let lifetime_params = ast_lifetime_params_value(&self.ast_fn.lifetime_params);
        let effects = effects_value(&self.function.effects);
        let coverage = function_coverage_value(&self.function.coverage);
        let mut pairs = vec![
            ("id", string(function_id)),
            ("symbol_id", string(&self.function.symbol_id)),
            ("display_name", string(&self.function.name)),
            ("visibility", string(&self.function.visibility)),
            ("signature", signature),
            ("arguments", Value::Array(self.arguments)),
            ("entry_block", string("b0")),
            ("regions", Value::Array(regions)),
            ("coverage", coverage),
            ("effects", effects),
            ("generic_params", generic_params),
            ("lifetime_params", lifetime_params),
        ];
        if !self.runtime_check_ids.is_empty() {
            pairs.push((
                "runtime_check_ids",
                Value::Array(self.runtime_check_ids.iter().map(|id| string(id)).collect()),
            ));
        }
        let checks = std::mem::take(&mut self.runtime_checks);
        let extra_relations = std::mem::take(&mut self.extra_relations);
        if self.ast_fn.name.name.is_empty() {
            return Err("function has empty name".to_string());
        }
        Ok((object(pairs), checks, extra_relations))
    }

    fn run(
        mut self,
        function_id: &str,
    ) -> Result<(Value, Vec<Value>, Vec<(String, Value, Value)>), String> {
        let body_region = self.new_region("function_body", None, None);
        let entry_block = self.new_block(body_region);
        self.current = (body_region, entry_block);
        let entry_block_id = self.block_id(body_region, entry_block);
        self.push_depth_check(&entry_block_id);
        self.capability_scopes.push(CapabilityScope {
            derived: Vec::new(),
            saved_values: HashMap::new(),
        });
        let mut seen_names: HashSet<String> = HashSet::new();
        if self.function.params.len() != self.ast_fn.params.len() {
            return Err(format!(
                "function {:?} has {} typed parameters but {} AST parameters",
                self.function.name,
                self.function.params.len(),
                self.ast_fn.params.len()
            ));
        }
        for (index, param) in self.function.params.iter().enumerate() {
            if !seen_names.insert(param.name.clone()) {
                return Err(format!(
                    "duplicate parameter name {:?} in function {:?}",
                    param.name, self.function.name
                ));
            }
            let value_id = self.new_value();
            let ty = ty_to_tir_annotated(&param.ty, &self.ast_fn.params[index].ty, self.insts)?;
            let mut pairs = vec![
                ("id", string(&value_id)),
                ("name", string(&param.name)),
                ("type", ty),
            ];
            if let Some(modifier) = &param.modifier {
                pairs.push(("modifier", string(modifier)));
            }
            let ast_param = &self.ast_fn.params[index];
            if param.modifier.as_deref() == Some("grant") && !ast_param.requires.is_empty() {
                pairs.push((
                    "requires",
                    Value::Array(
                        ast_param
                            .requires
                            .iter()
                            .map(|right| string(right.as_str()))
                            .collect(),
                    ),
                ));
            }
            self.arguments.push(object(pairs));
            let mut bound = value_id.clone();
            if param.modifier.as_deref() == Some("grant") {
                if let Some(capability) = capability_name_of_ty(&param.ty) {
                    let boundary = self
                        .capability_boundaries
                        .get(&capability)
                        .cloned()
                        .unwrap_or_else(|| "entry".to_string());
                    let grant_id = self.emit_instr(
                        "capability_grant",
                        vec![
                            ("capability", string(&capability)),
                            ("boundary", string(&boundary)),
                        ],
                        ty_to_tir(&param.ty)?,
                    );
                    self.capability_values.insert(capability, grant_id.clone());
                    bound = grant_id;
                }
            } else if let Some(capability) = capability_name_of_ty(&param.ty) {
                self.capability_values.insert(capability, value_id.clone());
            }
            self.env_bind(&param.name, bound);
        }
        for stmt in &self.function.body.stmts {
            self.scope_terminated = false;
            self.lower_stmt(stmt)?;
            // A top-level scope whose body always returns leaves the function
            // continuation dead; stop so trailing statements are not lowered.
            if self.block_terminated() || self.scope_terminated {
                break;
            }
        }
        self.finish(function_id)
    }
}

fn collect_let_types<'a>(stmts: &'a [AstStmt], out: &mut HashMap<(u64, u64), &'a AstType>) {
    for stmt in stmts {
        match stmt {
            AstStmt::Let {
                ty: Some(ty), span, ..
            } => {
                out.insert((span.start_byte, span.end_byte), ty);
            }
            AstStmt::Let { .. } => {}
            AstStmt::Scope { body, .. } | AstStmt::Region { body, .. } => {
                collect_let_types(body, out);
            }
            _ => {}
        }
    }
}

fn lower_function(
    function: &TypedFunction,
    ast_fn: &FnDecl,
    function_id: &str,
    fn_ids: &HashMap<String, String>,
    insts: &InstIndex,
    dispatch_exports: &HashMap<String, String>,
    capability_boundaries: HashMap<String, String>,
    callee_grant_params: &HashMap<String, Vec<(usize, String)>>,
) -> Result<(Value, Vec<Value>, Vec<(String, Value, Value)>), String> {
    let mut let_types = HashMap::new();
    collect_let_types(&ast_fn.body, &mut let_types);
    Lowerer::new(
        function,
        ast_fn,
        function_id,
        fn_ids,
        insts,
        dispatch_exports,
        capability_boundaries,
        callee_grant_params,
        let_types,
    )
    .run(function_id)
}

fn normalize_float_text(text: &str) -> Result<String, String> {
    let cleaned: String = text.chars().filter(|ch| *ch != '_').collect();
    let mut parts = cleaned.splitn(2, '.');
    let int_part = parts.next().unwrap_or("");
    let frac_part = parts.next();
    if int_part.is_empty() || !int_part.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(format!(
            "float literal {:?} has an invalid integer part",
            text
        ));
    }
    let trimmed = int_part.trim_start_matches('0');
    let normalized_int = if trimmed.is_empty() { "0" } else { trimmed };
    match frac_part {
        Some(frac) => {
            if frac.is_empty() || !frac.chars().all(|ch| ch.is_ascii_digit()) {
                return Err(format!("float literal {:?} has an invalid fraction", text));
            }
            Ok(format!("{}.{}", normalized_int, frac))
        }
        None => Ok(normalized_int.to_string()),
    }
}

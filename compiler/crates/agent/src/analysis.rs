// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

//! AST analysis used by the query, inspect and semantic-diff operations.

use std::collections::BTreeMap;

use themis_lexer::Span;
use themis_parser::{
    collect_symbols, string_literal_value, ConstDecl, Effects, EnumDecl, Exportable, Expr, ExprExt,
    ExprKind, FieldDecl, FnDecl, GrantDecl, ImplDecl, Item, LifetimeParam, Module, Param, ParamMod,
    Prim, RecordDecl, Stmt, Symbol, SymbolKind, TraitDecl, Type,
};

pub struct FnInfo {
    pub id: String,
    pub name: String,
    pub top_level: bool,
    pub lifetime_params: Vec<String>,
    pub params: Vec<Param>,
    pub ret: Type,
    pub effects: Effects,
    pub body: Vec<Stmt>,
}

pub struct RecordInfo {
    pub id: String,
    pub name: String,
    pub fields: Vec<FieldDecl>,
}

pub struct EnumInfo {
    pub id: String,
    pub name: String,
}

pub struct ConstInfo {
    pub id: String,
    pub ty: Type,
}

pub struct CapabilityInfo {
    pub id: String,
    pub name: String,
    pub class: Option<String>,
}

pub struct GrantInfo {
    pub id: String,
    pub capability_name: String,
}

pub struct Model {
    pub root_id: String,
    pub symbols: Vec<Symbol>,
    pub fns: Vec<FnInfo>,
    pub records: Vec<RecordInfo>,
    pub enums: Vec<EnumInfo>,
    pub consts: Vec<ConstInfo>,
    pub capabilities: Vec<CapabilityInfo>,
    pub grants: Vec<GrantInfo>,
}

struct Counts {
    fn_: usize,
    record: usize,
    enum_: usize,
    trait_: usize,
    impl_: usize,
    capability: usize,
    grant: usize,
    const_: usize,
}

impl Counts {
    fn new() -> Counts {
        Counts {
            fn_: 0,
            record: 0,
            enum_: 0,
            trait_: 0,
            impl_: 0,
            capability: 0,
            grant: 0,
            const_: 0,
        }
    }
}

impl Model {
    pub fn has_symbol(&self, id: &str) -> bool {
        self.symbols.iter().any(|symbol| symbol.id == id)
    }
}

pub fn build_model(module: &Module) -> Model {
    let root_id = string_literal_value(&module.id.name);
    let symbols = collect_symbols(module);
    let mut model = Model {
        root_id: root_id.clone(),
        symbols,
        fns: Vec::new(),
        records: Vec::new(),
        enums: Vec::new(),
        consts: Vec::new(),
        capabilities: Vec::new(),
        grants: Vec::new(),
    };
    let mut counts = Counts::new();
    for item in &module.items {
        add_item(item, &root_id, true, &mut counts, &mut model);
    }
    model
}

fn add_item(item: &Item, parent: &str, top_level: bool, counts: &mut Counts, model: &mut Model) {
    match item {
        Item::Fn(decl) => {
            let ordinal = counts.fn_;
            counts.fn_ += 1;
            let id = format!("{}/fn#{}", parent, ordinal);
            add_fn(decl, id, top_level, model);
        }
        Item::Record(decl) => add_record(decl, parent, counts, model),
        Item::Enum(decl) => add_enum(decl, parent, counts, model),
        Item::Trait(decl) => add_trait(decl, parent, counts, model),
        Item::Impl(decl) => add_impl(decl, parent, counts, model),
        Item::Capability(decl) => {
            let ordinal = counts.capability;
            counts.capability += 1;
            let id = format!("{}/capability#{}", parent, ordinal);
            model.capabilities.push(CapabilityInfo {
                id,
                name: decl.name.name.clone(),
                class: decl.class.map(|class| class.as_str().to_string()),
            });
        }
        Item::Grant(decl) => add_grant(decl, parent, counts, model),
        Item::Const(decl) => add_const(decl, parent, counts, model),
        // Post-V1 user effect declarations are not part of the V1 analysis
        // model; they are accepted by the parser and ignored here.
        Item::Effect(_) => {}
        Item::Export(decl) => match &decl.declaration {
            Exportable::Fn(f) => {
                let ordinal = counts.fn_;
                counts.fn_ += 1;
                let id = format!("{}/fn#{}", parent, ordinal);
                add_fn(f, id, top_level, model);
            }
            Exportable::Capability(c) => {
                let ordinal = counts.capability;
                counts.capability += 1;
                let id = format!("{}/capability#{}", parent, ordinal);
                model.capabilities.push(CapabilityInfo {
                    id,
                    name: c.name.name.clone(),
                    class: c.class.map(|class| class.as_str().to_string()),
                });
            }
            Exportable::Const(c) => add_const(c, parent, counts, model),
            Exportable::Record(r) => add_record(r, parent, counts, model),
            Exportable::Enum(e) => add_enum(e, parent, counts, model),
        },
        Item::LowLevel { items, .. } => {
            for inner in items {
                match inner {
                    Item::LowLevel { .. } => {}
                    _ => add_item(inner, parent, top_level, counts, model),
                }
            }
        }
    }
}

fn add_fn(decl: &FnDecl, id: String, top_level: bool, model: &mut Model) {
    model.fns.push(FnInfo {
        id,
        name: decl.name.name.clone(),
        top_level,
        lifetime_params: decl
            .lifetime_params
            .iter()
            .map(|param| param.name.name.clone())
            .collect(),
        params: decl.params.clone(),
        ret: decl.ret.clone(),
        effects: decl.effects.clone(),
        body: decl.body.clone(),
    });
}

fn add_record(decl: &RecordDecl, parent: &str, counts: &mut Counts, model: &mut Model) {
    let ordinal = counts.record;
    counts.record += 1;
    let id = format!("{}/record#{}", parent, ordinal);
    model.records.push(RecordInfo {
        id,
        name: decl.name.name.clone(),
        fields: decl.fields.clone(),
    });
}

fn add_enum(decl: &EnumDecl, parent: &str, counts: &mut Counts, model: &mut Model) {
    let ordinal = counts.enum_;
    counts.enum_ += 1;
    let id = format!("{}/enum#{}", parent, ordinal);
    model.enums.push(EnumInfo {
        id,
        name: decl.name.name.clone(),
    });
}

fn add_trait(decl: &TraitDecl, parent: &str, counts: &mut Counts, model: &mut Model) {
    let ordinal = counts.trait_;
    counts.trait_ += 1;
    let trait_id = format!("{}/trait#{}", parent, ordinal);
    for (index, sig) in decl.sigs.iter().enumerate() {
        let id = format!("{}/fn#{}", trait_id, index);
        model.fns.push(FnInfo {
            id,
            name: sig.name.name.clone(),
            top_level: false,
            lifetime_params: sig
                .lifetime_params
                .iter()
                .chain(decl.lifetime_params.iter())
                .map(|param: &LifetimeParam| param.name.name.clone())
                .collect(),
            params: sig.params.clone(),
            ret: sig.ret.clone(),
            effects: sig.effects.clone(),
            body: Vec::new(),
        });
    }
}

fn add_impl(decl: &ImplDecl, parent: &str, counts: &mut Counts, model: &mut Model) {
    let ordinal = counts.impl_;
    counts.impl_ += 1;
    let impl_id = format!("{}/impl#{}", parent, ordinal);
    for (index, method) in decl.items.iter().enumerate() {
        let id = format!("{}/fn#{}", impl_id, index);
        model.fns.push(FnInfo {
            id,
            name: method.name.name.clone(),
            top_level: false,
            lifetime_params: method
                .lifetime_params
                .iter()
                .chain(decl.lifetime_params.iter())
                .map(|param: &LifetimeParam| param.name.name.clone())
                .collect(),
            params: method.params.clone(),
            ret: method.ret.clone(),
            effects: method.effects.clone(),
            body: method.body.clone(),
        });
    }
}

fn add_grant(decl: &GrantDecl, parent: &str, counts: &mut Counts, model: &mut Model) {
    let ordinal = counts.grant;
    counts.grant += 1;
    let id = format!("{}/grant#{}", parent, ordinal);
    model.grants.push(GrantInfo {
        id,
        capability_name: decl.capability.name.clone(),
    });
}

fn add_const(decl: &ConstDecl, parent: &str, counts: &mut Counts, model: &mut Model) {
    let ordinal = counts.const_;
    counts.const_ += 1;
    let id = format!("{}/const#{}", parent, ordinal);
    model.consts.push(ConstInfo {
        id,
        ty: decl.ty.clone(),
    });
}

pub fn type_to_text(ty: &Type) -> String {
    match ty {
        Type::Prim { kind, .. } => match kind {
            Prim::Int => "Int".to_string(),
            Prim::Float => "Float".to_string(),
            Prim::Bool => "Bool".to_string(),
            Prim::Text => "Text".to_string(),
            Prim::Bytes => "Bytes".to_string(),
            Prim::Unit => "Unit".to_string(),
            Prim::Allocator => "Allocator".to_string(),
        },
        Type::Named { name, args, .. } => {
            if args.is_empty() {
                name.name.clone()
            } else {
                let rendered: Vec<String> = args.iter().map(type_to_text).collect();
                format!("{}<{}>", name.name, rendered.join(","))
            }
        }
        Type::Tuple { elems, .. } => {
            let rendered: Vec<String> = elems.iter().map(type_to_text).collect();
            format!("({})", rendered.join(","))
        }
        Type::Record { fields, .. } => {
            if fields.is_empty() {
                "record { }".to_string()
            } else {
                let rendered: Vec<String> = fields
                    .iter()
                    .map(|field| format!("{}: {}", field.name.name, type_to_text(&field.ty)))
                    .collect();
                format!("record {{ {} }}", rendered.join(", "))
            }
        }
        Type::Array { elem, size, .. } => {
            format!("array {} {}", type_to_text(elem), size.name)
        }
        Type::Slice { elem, .. } => format!("slice {}", type_to_text(elem)),
        Type::Linear { inner, .. } => format!("linear {}", type_to_text(inner)),
        Type::Atomic { inner, .. } => format!("atomic {}", type_to_text(inner)),
        Type::Borrow {
            region,
            mutable,
            target,
            ..
        } => {
            if *mutable {
                format!("borrow {} mut {}", region.name, type_to_text(target))
            } else {
                format!("borrow {} {}", region.name, type_to_text(target))
            }
        }
        Type::Fn { params, ret, .. } => {
            let rendered: Vec<String> = params.iter().map(type_to_text).collect();
            format!("fn ({}) -> {}", rendered.join(","), type_to_text(ret))
        }
        // Post-V1 type wrappers erase to their base type in the V1 analysis
        // model, matching the V1 type resolver.
        Type::Secret { inner, .. } => type_to_text(inner),
        Type::Refined { base, .. } => type_to_text(base),
    }
}

pub fn visit_type<F: FnMut(&Type)>(ty: &Type, f: &mut F) {
    f(ty);
    match ty {
        Type::Prim { .. } => {}
        Type::Named { args, .. } => {
            for arg in args {
                visit_type(arg, f);
            }
        }
        Type::Tuple { elems, .. } => {
            for elem in elems {
                visit_type(elem, f);
            }
        }
        Type::Record { fields, .. } => {
            for field in fields {
                visit_type(&field.ty, f);
            }
        }
        Type::Array { elem, .. } => visit_type(elem, f),
        Type::Slice { elem, .. } => visit_type(elem, f),
        Type::Linear { inner, .. } => visit_type(inner, f),
        Type::Atomic { inner, .. } => visit_type(inner, f),
        Type::Borrow { target, .. } => visit_type(target, f),
        Type::Fn { params, ret, .. } => {
            for param in params {
                visit_type(param, f);
            }
            visit_type(ret, f);
        }
        Type::Secret { inner, .. } => visit_type(inner, f),
        Type::Refined { base, .. } => visit_type(base, f),
    }
}

pub fn visit_expr<F: FnMut(&Expr)>(expr: &Expr, f: &mut F) {
    f(expr);
    match &expr.kind {
        ExprKind::Int { .. }
        | ExprKind::Float { .. }
        | ExprKind::String { .. }
        | ExprKind::Bool(_)
        | ExprKind::Unit
        | ExprKind::Ident(_)
        | ExprKind::Load { .. }
        | ExprKind::Alloc { .. } => {}
        ExprKind::BinOp { lhs, rhs, .. } => {
            visit_expr(lhs, f);
            visit_expr(rhs, f);
        }
        ExprKind::Not { expr } => visit_expr(expr, f),
        ExprKind::Move { expr } => visit_expr(expr, f),
        ExprKind::Borrow { target, .. } => visit_expr(target, f),
        ExprKind::Paren { inner } => visit_expr(inner, f),
        ExprKind::Tuple(items) => {
            for item in items {
                visit_expr(item, f);
            }
        }
        ExprKind::RecordLit(fields) => {
            for field in fields {
                visit_expr(&field.value, f);
            }
        }
        ExprKind::ArrayLit(items) => {
            for item in items {
                visit_expr(item, f);
            }
        }
        ExprKind::If {
            cond,
            then_branch,
            else_branch,
        } => {
            visit_expr(cond, f);
            visit_expr(then_branch, f);
            visit_expr(else_branch, f);
        }
        ExprKind::Match { scrutinee, arms } => {
            visit_expr(scrutinee, f);
            for arm in arms {
                visit_expr(&arm.body, f);
            }
        }
        ExprKind::Atomic { inner } => visit_expr(inner, f),
        ExprKind::Store { value, .. } => visit_expr(value, f),
        ExprKind::Cas {
            expected, desired, ..
        } => {
            visit_expr(expected, f);
            visit_expr(desired, f);
        }
        ExprKind::Dispatch { args, .. } => {
            for arg in args {
                visit_expr(arg, f);
            }
        }
        ExprKind::Field { base, .. } => visit_expr(base, f),
        ExprKind::Call { callee, args } => {
            visit_expr(callee, f);
            for arg in args {
                visit_expr(arg, f);
            }
        }
        ExprKind::Declassify { expr } => visit_expr(expr, f),
        ExprKind::Handler { body, clauses } => {
            visit_expr(body, f);
            for clause in clauses {
                match clause {
                    themis_parser::HandlerClause::Return { body, .. }
                    | themis_parser::HandlerClause::Op { body, .. } => visit_expr(body, f),
                }
            }
        }
        ExprKind::Perform { args, .. } => {
            for arg in args {
                visit_expr(arg, f);
            }
        }
        ExprKind::Resume { value } => visit_expr(value, f),
    }
    if let Some(ext) = &expr.ext {
        match ext {
            ExprExt::Propagate { operand } => visit_expr(operand, f),
            ExprExt::Attenuate { .. } => {}
            ExprExt::ConvertTo { operand, .. } => visit_expr(operand, f),
            ExprExt::Panic { operand, .. } => visit_expr(operand, f),
        }
    }
}

pub fn walk_stmt_exprs<F: FnMut(&Expr)>(stmts: &[Stmt], f: &mut F) {
    for stmt in stmts {
        match stmt {
            Stmt::Let { value, .. } => visit_expr(value, f),
            Stmt::Assign { value, .. } => visit_expr(value, f),
            Stmt::Ret { value, .. } => visit_expr(value, f),
            Stmt::Scope { body, .. } | Stmt::Task { body, .. } | Stmt::Region { body, .. } => {
                walk_stmt_exprs(body, f)
            }
            Stmt::DetachedTask { body, .. } => walk_stmt_exprs(body, f),
            Stmt::Expr { expr, .. } => visit_expr(expr, f),
            Stmt::Checkpoint { .. } | Stmt::Load { .. } | Stmt::Unload { .. } => {}
        }
    }
}

fn walk_stmt_type_roots<F: FnMut(&Type)>(stmts: &[Stmt], f: &mut F) {
    for stmt in stmts {
        match stmt {
            Stmt::Let { ty: Some(ty), .. } => f(ty),
            Stmt::Scope { body, .. } | Stmt::Task { body, .. } | Stmt::Region { body, .. } => {
                walk_stmt_type_roots(body, f)
            }
            Stmt::DetachedTask { body, .. } => walk_stmt_type_roots(body, f),
            _ => {}
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub from_symbol_id: String,
    pub to_symbol_id: String,
    pub kind: String,
    pub span: Span,
}

fn collect_ref_types(
    ty: &Type,
    from: &str,
    type_map: &BTreeMap<String, String>,
    out: &mut Vec<Reference>,
) {
    visit_type(ty, &mut |node| {
        if let Type::Named { name, .. } = node {
            if let Some(target) = type_map.get(&name.name) {
                out.push(Reference {
                    from_symbol_id: from.to_string(),
                    to_symbol_id: target.clone(),
                    kind: "type_reference".to_string(),
                    span: node.span().clone(),
                });
            }
        }
    });
}

pub fn build_references(model: &Model) -> Vec<Reference> {
    let mut out = Vec::new();
    for symbol in &model.symbols {
        out.push(Reference {
            from_symbol_id: symbol.id.clone(),
            to_symbol_id: symbol.id.clone(),
            kind: "declaration".to_string(),
            span: symbol.span.clone(),
        });
    }
    let mut fn_by_name: BTreeMap<String, String> = BTreeMap::new();
    for info in &model.fns {
        if info.top_level {
            fn_by_name
                .entry(info.name.clone())
                .or_insert_with(|| info.id.clone());
        }
    }
    let mut type_map: BTreeMap<String, String> = BTreeMap::new();
    for record in &model.records {
        type_map
            .entry(record.name.clone())
            .or_insert_with(|| record.id.clone());
    }
    for enum_info in &model.enums {
        type_map
            .entry(enum_info.name.clone())
            .or_insert_with(|| enum_info.id.clone());
    }
    for info in &model.fns {
        for param in &info.params {
            collect_ref_types(&param.ty, &info.id, &type_map, &mut out);
        }
        collect_ref_types(&info.ret, &info.id, &type_map, &mut out);
        walk_stmt_type_roots(&info.body, &mut |ty| {
            collect_ref_types(ty, &info.id, &type_map, &mut out);
        });
        walk_stmt_exprs(&info.body, &mut |expr| {
            match &expr.kind {
                ExprKind::Alloc { ty, .. } => collect_ref_types(ty, &info.id, &type_map, &mut out),
                ExprKind::Call { callee, .. } => {
                    if let ExprKind::Ident(ident) = &callee.kind {
                        if let Some(target) = fn_by_name.get(&ident.name) {
                            out.push(Reference {
                                from_symbol_id: info.id.clone(),
                                to_symbol_id: target.clone(),
                                kind: "call".to_string(),
                                span: expr.span.clone(),
                            });
                        }
                    }
                }
                _ => {}
            }
            if let Some(ExprExt::ConvertTo { target, .. }) = &expr.ext {
                collect_ref_types(target, &info.id, &type_map, &mut out);
            }
        });
    }
    out.sort_by(|a, b| {
        (
            a.from_symbol_id.as_str(),
            a.to_symbol_id.as_str(),
            a.kind.as_str(),
            a.span.start_byte,
            a.span.end_byte,
            a.span.start_line,
            a.span.start_col,
            a.span.end_line,
            a.span.end_col,
            a.span.file.as_str(),
        )
            .cmp(&(
                b.from_symbol_id.as_str(),
                b.to_symbol_id.as_str(),
                b.kind.as_str(),
                b.span.start_byte,
                b.span.end_byte,
                b.span.start_line,
                b.span.start_col,
                b.span.end_line,
                b.span.end_col,
                b.span.file.as_str(),
            ))
    });
    out.dedup();
    out
}

pub fn fn_effects(info: &FnInfo) -> Vec<String> {
    let mut out = match &info.effects {
        Effects::None { .. } => Vec::new(),
        Effects::Set { refs, .. } => refs.iter().map(|ident| ident.name.clone()).collect(),
    };
    out.sort();
    out.dedup();
    out
}

fn collect_type_capabilities(ty: &Type, out: &mut Vec<String>) {
    visit_type(ty, &mut |node| {
        if let Type::Named { name, args, .. } = node {
            if name.name == "capability" {
                if let Some(Type::Named { name: cap, .. }) = args.first() {
                    out.push(cap.name.clone());
                }
            }
        }
    });
}

pub fn fn_capabilities(info: &FnInfo) -> Vec<String> {
    let mut out = Vec::new();
    for param in &info.params {
        collect_type_capabilities(&param.ty, &mut out);
        if matches!(param.modifier, Some(ParamMod::Grant)) {
            out.push(param.name.name.clone());
        }
    }
    collect_type_capabilities(&info.ret, &mut out);
    walk_stmt_type_roots(&info.body, &mut |ty| {
        collect_type_capabilities(ty, &mut out)
    });
    walk_stmt_exprs(&info.body, &mut |expr| match &expr.kind {
        ExprKind::Alloc { ty, .. } => collect_type_capabilities(ty, &mut out),
        _ => {}
    });
    walk_stmt_exprs(&info.body, &mut |expr| {
        if let Some(ExprExt::ConvertTo { target, .. }) = &expr.ext {
            collect_type_capabilities(target, &mut out);
        }
    });
    walk_stmt_exprs(&info.body, &mut |expr| {
        if let Some(ExprExt::Attenuate { capability, .. }) = &expr.ext {
            out.push(capability.name.clone());
        }
    });
    out.sort();
    out.dedup();
    out
}

fn collect_regions(stmts: &[Stmt], out: &mut Vec<String>) {
    for stmt in stmts {
        match stmt {
            Stmt::Region { name, body, .. } => {
                out.push(name.name.clone());
                collect_regions(body, out);
            }
            Stmt::Scope { body, .. } | Stmt::Task { body, .. } => collect_regions(body, out),
            _ => {}
        }
    }
}

pub fn fn_regions(info: &FnInfo) -> Vec<String> {
    let mut out = info.lifetime_params.clone();
    collect_regions(&info.body, &mut out);
    out.sort();
    out.dedup();
    out
}

pub fn ownership_state(info: &FnInfo) -> &'static str {
    for param in &info.params {
        if let Some(modifier) = &param.modifier {
            return match modifier {
                ParamMod::Move => "moved",
                ParamMod::Region => "borrowed_shared",
                ParamMod::Grant | ParamMod::Allocator | ParamMod::Cancel => "owned",
            };
        }
    }
    "owned"
}

pub fn ownership_region(info: &FnInfo) -> Option<String> {
    if info.lifetime_params.is_empty() {
        None
    } else {
        Some(info.lifetime_params.join(","))
    }
}

pub fn ownership_summary(info: &FnInfo) -> String {
    let modifiers: Vec<&str> = info
        .params
        .iter()
        .map(|param| match &param.modifier {
            Some(ParamMod::Move) => "move",
            Some(ParamMod::Allocator) => "allocator",
            Some(ParamMod::Grant) => "grant",
            Some(ParamMod::Region) => "region",
            Some(ParamMod::Cancel) => "cancel",
            None => "-",
        })
        .collect();
    format!(
        "modifiers:{};lifetimes:{}",
        modifiers.join(","),
        info.lifetime_params.join(",")
    )
}

pub struct BorrowInfo {
    pub borrowed_symbol_id: String,
    pub mode: String,
    pub span: Span,
}

fn symbol_for_local(model: &Model, fn_id: &str, name: &str, only_param: bool) -> Option<String> {
    model
        .symbols
        .iter()
        .find(|symbol| {
            symbol.parent.as_deref() == Some(fn_id)
                && symbol.name == name
                && (if only_param {
                    symbol.kind == SymbolKind::Param
                } else {
                    matches!(symbol.kind, SymbolKind::Param | SymbolKind::Local)
                })
        })
        .map(|symbol| symbol.id.clone())
}

fn collect_type_borrows(ty: &Type, param_symbol_id: &str, out: &mut Vec<BorrowInfo>) {
    visit_type(ty, &mut |node| {
        if let Type::Borrow { mutable, span, .. } = node {
            out.push(BorrowInfo {
                borrowed_symbol_id: param_symbol_id.to_string(),
                mode: if *mutable { "mutable" } else { "shared" }.to_string(),
                span: span.clone(),
            });
        }
    });
}

fn ident_target_name(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Ident(ident) => Some(ident.name.clone()),
        ExprKind::Paren { inner } => ident_target_name(inner),
        _ => None,
    }
}

pub fn fn_borrows(info: &FnInfo, model: &Model) -> Vec<BorrowInfo> {
    let mut out = Vec::new();
    for param in &info.params {
        let param_id = symbol_for_local(model, &info.id, &param.name.name, true)
            .unwrap_or_else(|| param.name.name.clone());
        collect_type_borrows(&param.ty, &param_id, &mut out);
    }
    walk_stmt_exprs(&info.body, &mut |expr| {
        if let ExprKind::Borrow {
            mutable, target, ..
        } = &expr.kind
        {
            if let Some(name) = ident_target_name(target) {
                let borrowed =
                    symbol_for_local(model, &info.id, &name, false).unwrap_or_else(|| name.clone());
                out.push(BorrowInfo {
                    borrowed_symbol_id: borrowed,
                    mode: if *mutable { "mutable" } else { "shared" }.to_string(),
                    span: expr.span.clone(),
                });
            }
        }
    });
    out.sort_by(|a, b| {
        (
            a.borrowed_symbol_id.as_str(),
            a.mode.as_str(),
            a.span.start_byte,
            a.span.end_byte,
            a.span.file.as_str(),
        )
            .cmp(&(
                b.borrowed_symbol_id.as_str(),
                b.mode.as_str(),
                b.span.start_byte,
                b.span.end_byte,
                b.span.file.as_str(),
            ))
    });
    out.dedup_by(|a, b| {
        a.borrowed_symbol_id == b.borrowed_symbol_id
            && a.mode == b.mode
            && a.span.start_byte == b.span.start_byte
            && a.span.end_byte == b.span.end_byte
            && a.span.file == b.span.file
    });
    out
}

pub struct TypeEntry {
    pub symbol_id: String,
    pub subject_kind: &'static str,
    pub type_text: String,
    pub type_kind: String,
}

pub fn fn_type_text(info: &FnInfo) -> String {
    let params: Vec<String> = info
        .params
        .iter()
        .map(|param| type_to_text(&param.ty))
        .collect();
    format!("fn({}) -> {}", params.join(", "), type_to_text(&info.ret))
}

impl FnInfo {
    pub fn signature_fact(&self) -> String {
        let params: Vec<String> = self
            .params
            .iter()
            .map(|param| type_to_text(&param.ty))
            .collect();
        format!("fn({})->{}", params.join(","), type_to_text(&self.ret))
    }
}

pub fn record_type_text(info: &RecordInfo) -> String {
    if info.fields.is_empty() {
        "record { }".to_string()
    } else {
        let rendered: Vec<String> = info
            .fields
            .iter()
            .map(|field| format!("{}: {}", field.name.name, type_to_text(&field.ty)))
            .collect();
        format!("record {{ {} }}", rendered.join(", "))
    }
}

pub fn type_entries(model: &Model) -> Vec<TypeEntry> {
    let mut out = Vec::new();
    for info in &model.fns {
        out.push(TypeEntry {
            symbol_id: info.id.clone(),
            subject_kind: "function",
            type_text: fn_type_text(info),
            type_kind: "fn".to_string(),
        });
    }
    for record in &model.records {
        out.push(TypeEntry {
            symbol_id: record.id.clone(),
            subject_kind: "symbol",
            type_text: record_type_text(record),
            type_kind: "record".to_string(),
        });
    }
    for enum_info in &model.enums {
        out.push(TypeEntry {
            symbol_id: enum_info.id.clone(),
            subject_kind: "symbol",
            type_text: enum_info.name.clone(),
            type_kind: "enum".to_string(),
        });
    }
    for const_info in &model.consts {
        out.push(TypeEntry {
            symbol_id: const_info.id.clone(),
            subject_kind: "symbol",
            type_text: type_to_text(&const_info.ty),
            type_kind: "const".to_string(),
        });
    }
    out.sort_by(|a, b| a.symbol_id.cmp(&b.symbol_id));
    out
}

pub fn find_symbols_by_name(model: &Model, kind: SymbolKind) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for symbol in &model.symbols {
        if symbol.kind == kind {
            out.entry(symbol.name.clone())
                .or_insert_with(|| symbol.id.clone());
        }
    }
    out
}

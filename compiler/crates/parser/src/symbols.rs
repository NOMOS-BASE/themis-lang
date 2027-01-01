// SPDX-License-Identifier: Apache-2.0

//! Deterministic structural-path symbol table.
//!
//! The V1 spec says stable symbol IDs (not names) are authoritative for semantic
//! transformations and that TIR preserves symbol IDs, but it gives no normative
//! derivation rule. This module chooses one deterministic scheme:
//!
//! - Root module symbol id is the decoded module id string (for example
//!   `themis.demo.core`), its name is the module name identifier.
//! - Every child id is `<parent_id>/<kind>#<ordinal>` where ordinal is 0-based
//!   among siblings of the same kind in source order within that parent.
//! - Module items are counted per kind in source order; an `export` creates no
//!   symbol and its inner declaration joins the same per-kind counter as plain
//!   declarations.
//! - Impl symbols have no name identifier in the grammar, so their name and span
//!   use the trait-name identifier. Grant symbols use the capability identifier.
//! - Scope/region statement names and pattern bindings are not symbols (they are
//!   not in the declaration kind list).
//!
//! IDs contain no spans or source formatting, so whitespace and line edits do not
//! change them. Trade-off: they are rename-stable but inserting a declaration in a
//! sibling list shifts the ordinals of later siblings. The spec has no normative
//! derivation yet; flag this scheme for techlead review.

use crate::ast::{
    ConstDecl, EnumDecl, Exportable, FnDecl, Ident, ImplDecl, Item, Module, RecordDecl, Stmt,
    TraitDecl,
};
use crate::json::json_string;
use crate::string_literal_value;
use themis_lexer::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SymbolKind {
    Module,
    Fn,
    Record,
    Enum,
    Trait,
    Impl,
    Capability,
    Grant,
    Const,
    Effect,
    GenericParam,
    Param,
    Field,
    Variant,
    Local,
}

impl SymbolKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            SymbolKind::Module => "module",
            SymbolKind::Fn => "fn",
            SymbolKind::Record => "record",
            SymbolKind::Enum => "enum",
            SymbolKind::Trait => "trait",
            SymbolKind::Impl => "impl",
            SymbolKind::Capability => "capability",
            SymbolKind::Grant => "grant",
            SymbolKind::Const => "const",
            SymbolKind::Effect => "effect",
            SymbolKind::GenericParam => "generic_param",
            SymbolKind::Param => "param",
            SymbolKind::Field => "field",
            SymbolKind::Variant => "variant",
            SymbolKind::Local => "local",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub id: String,
    pub kind: SymbolKind,
    pub name: String,
    pub span: Span,
    pub parent: Option<String>,
}

const KIND_COUNT: usize = 10;

fn kind_slot(kind: &SymbolKind) -> Option<usize> {
    match kind {
        SymbolKind::Fn => Some(0),
        SymbolKind::Record => Some(1),
        SymbolKind::Enum => Some(2),
        SymbolKind::Trait => Some(3),
        SymbolKind::Impl => Some(4),
        SymbolKind::Capability => Some(5),
        SymbolKind::Grant => Some(6),
        SymbolKind::Const => Some(7),
        SymbolKind::Effect => Some(8),
        _ => None,
    }
}

pub fn collect_symbols(module: &Module) -> Vec<Symbol> {
    let root_id = string_literal_value(&module.id.name);
    let mut symbols = Vec::new();
    symbols.push(Symbol {
        id: root_id.clone(),
        kind: SymbolKind::Module,
        name: module.name.name.clone(),
        span: module.name.span.clone(),
        parent: None,
    });
    let mut counts = [0usize; KIND_COUNT];
    for item in &module.items {
        match item {
            Item::Fn(f) => emit_module_fn(&mut symbols, &root_id, f, &mut counts),
            Item::Record(r) => emit_module_record(&mut symbols, &root_id, r, &mut counts),
            Item::Enum(e) => emit_module_enum(&mut symbols, &root_id, e, &mut counts),
            Item::Trait(t) => emit_module_trait(&mut symbols, &root_id, t, &mut counts),
            Item::Impl(i) => emit_module_impl(&mut symbols, &root_id, i, &mut counts),
            Item::Capability(c) => emit_module_capability(&mut symbols, &root_id, c, &mut counts),
            Item::Grant(g) => emit_module_grant(&mut symbols, &root_id, g, &mut counts),
            Item::Const(c) => emit_module_const(&mut symbols, &root_id, c, &mut counts),
            Item::Effect(e) => emit_module_effect(&mut symbols, &root_id, e, &mut counts),
            Item::Export(e) => match &e.declaration {
                Exportable::Fn(f) => emit_module_fn(&mut symbols, &root_id, f, &mut counts),
                Exportable::Capability(c) => {
                    emit_module_capability(&mut symbols, &root_id, c, &mut counts)
                }
                Exportable::Const(c) => emit_module_const(&mut symbols, &root_id, c, &mut counts),
                Exportable::Record(r) => emit_module_record(&mut symbols, &root_id, r, &mut counts),
                Exportable::Enum(e) => emit_module_enum(&mut symbols, &root_id, e, &mut counts),
            },
            Item::LowLevel { items, .. } => {
                for inner in items {
                    match inner {
                        Item::Fn(f) => emit_module_fn(&mut symbols, &root_id, f, &mut counts),
                        Item::Record(r) => {
                            emit_module_record(&mut symbols, &root_id, r, &mut counts)
                        }
                        Item::Enum(e) => emit_module_enum(&mut symbols, &root_id, e, &mut counts),
                        Item::Trait(t) => emit_module_trait(&mut symbols, &root_id, t, &mut counts),
                        Item::Impl(i) => emit_module_impl(&mut symbols, &root_id, i, &mut counts),
                        Item::Capability(c) => {
                            emit_module_capability(&mut symbols, &root_id, c, &mut counts)
                        }
                        Item::Grant(g) => emit_module_grant(&mut symbols, &root_id, g, &mut counts),
                        Item::Const(c) => emit_module_const(&mut symbols, &root_id, c, &mut counts),
                        Item::Effect(e) => {
                            emit_module_effect(&mut symbols, &root_id, e, &mut counts)
                        }
                        Item::Export(e) => match &e.declaration {
                            Exportable::Fn(f) => {
                                emit_module_fn(&mut symbols, &root_id, f, &mut counts)
                            }
                            Exportable::Capability(c) => {
                                emit_module_capability(&mut symbols, &root_id, c, &mut counts)
                            }
                            Exportable::Const(c) => {
                                emit_module_const(&mut symbols, &root_id, c, &mut counts)
                            }
                            Exportable::Record(r) => {
                                emit_module_record(&mut symbols, &root_id, r, &mut counts)
                            }
                            Exportable::Enum(e) => {
                                emit_module_enum(&mut symbols, &root_id, e, &mut counts)
                            }
                        },
                        Item::LowLevel { .. } => {}
                    }
                }
            }
        }
    }
    symbols
}

fn next_ordinal(counts: &mut [usize], kind: &SymbolKind) -> usize {
    let slot = kind_slot(kind).expect("module item kind");
    let ordinal = counts[slot];
    counts[slot] += 1;
    ordinal
}

fn push_symbol(
    symbols: &mut Vec<Symbol>,
    parent_id: &str,
    kind: SymbolKind,
    ordinal: usize,
    name: &str,
    span: &Span,
) -> String {
    let id = format!("{}/{}#{}", parent_id, kind.as_str(), ordinal);
    symbols.push(Symbol {
        id: id.clone(),
        kind,
        name: name.to_string(),
        span: span.clone(),
        parent: Some(parent_id.to_string()),
    });
    id
}

fn emit_module_fn(symbols: &mut Vec<Symbol>, parent: &str, f: &FnDecl, counts: &mut [usize]) {
    let ordinal = next_ordinal(counts, &SymbolKind::Fn);
    emit_fn(symbols, parent, f, ordinal);
}

fn emit_fn(symbols: &mut Vec<Symbol>, parent: &str, f: &FnDecl, ordinal: usize) {
    let id = push_symbol(
        symbols,
        parent,
        SymbolKind::Fn,
        ordinal,
        &f.name.name,
        &f.name.span,
    );
    for (index, param) in f.generic_params.iter().enumerate() {
        push_symbol(
            symbols,
            &id,
            SymbolKind::GenericParam,
            index,
            &param.name.name,
            &param.name.span,
        );
    }
    for (index, param) in f.params.iter().enumerate() {
        push_symbol(
            symbols,
            &id,
            SymbolKind::Param,
            index,
            &param.name.name,
            &param.name.span,
        );
    }
    let mut locals = Vec::new();
    collect_lets(&f.body, &mut locals);
    for (index, ident) in locals.iter().enumerate() {
        push_symbol(
            symbols,
            &id,
            SymbolKind::Local,
            index,
            &ident.name,
            &ident.span,
        );
    }
}

fn collect_lets<'a>(stmts: &'a [Stmt], out: &mut Vec<&'a Ident>) {
    for stmt in stmts {
        match stmt {
            Stmt::Let { name, .. } => out.push(name),
            Stmt::Scope { body, .. } => collect_lets(body, out),
            Stmt::Task { body, .. } => collect_lets(body, out),
            Stmt::Region { body, .. } => collect_lets(body, out),
            Stmt::DetachedTask { body, .. } => collect_lets(body, out),
            _ => {}
        }
    }
}

fn emit_module_record(
    symbols: &mut Vec<Symbol>,
    parent: &str,
    r: &RecordDecl,
    counts: &mut [usize],
) {
    let ordinal = next_ordinal(counts, &SymbolKind::Record);
    let id = push_symbol(
        symbols,
        parent,
        SymbolKind::Record,
        ordinal,
        &r.name.name,
        &r.name.span,
    );
    for (index, param) in r.generic_params.iter().enumerate() {
        push_symbol(
            symbols,
            &id,
            SymbolKind::GenericParam,
            index,
            &param.name.name,
            &param.name.span,
        );
    }
    for (index, field) in r.fields.iter().enumerate() {
        push_symbol(
            symbols,
            &id,
            SymbolKind::Field,
            index,
            &field.name.name,
            &field.name.span,
        );
    }
}

fn emit_module_enum(symbols: &mut Vec<Symbol>, parent: &str, e: &EnumDecl, counts: &mut [usize]) {
    let ordinal = next_ordinal(counts, &SymbolKind::Enum);
    let id = push_symbol(
        symbols,
        parent,
        SymbolKind::Enum,
        ordinal,
        &e.name.name,
        &e.name.span,
    );
    for (index, param) in e.generic_params.iter().enumerate() {
        push_symbol(
            symbols,
            &id,
            SymbolKind::GenericParam,
            index,
            &param.name.name,
            &param.name.span,
        );
    }
    for (index, variant) in e.variants.iter().enumerate() {
        push_symbol(
            symbols,
            &id,
            SymbolKind::Variant,
            index,
            &variant.name.name,
            &variant.name.span,
        );
    }
}

fn emit_module_trait(symbols: &mut Vec<Symbol>, parent: &str, t: &TraitDecl, counts: &mut [usize]) {
    let ordinal = next_ordinal(counts, &SymbolKind::Trait);
    let id = push_symbol(
        symbols,
        parent,
        SymbolKind::Trait,
        ordinal,
        &t.name.name,
        &t.name.span,
    );
    for (index, param) in t.generic_params.iter().enumerate() {
        push_symbol(
            symbols,
            &id,
            SymbolKind::GenericParam,
            index,
            &param.name.name,
            &param.name.span,
        );
    }
    for (index, sig) in t.sigs.iter().enumerate() {
        let sig_id = push_symbol(
            symbols,
            &id,
            SymbolKind::Fn,
            index,
            &sig.name.name,
            &sig.name.span,
        );
        for (param_index, param) in sig.params.iter().enumerate() {
            push_symbol(
                symbols,
                &sig_id,
                SymbolKind::Param,
                param_index,
                &param.name.name,
                &param.name.span,
            );
        }
    }
}

fn emit_module_impl(
    symbols: &mut Vec<Symbol>,
    parent: &str,
    decl: &ImplDecl,
    counts: &mut [usize],
) {
    let ordinal = next_ordinal(counts, &SymbolKind::Impl);
    let id = push_symbol(
        symbols,
        parent,
        SymbolKind::Impl,
        ordinal,
        &decl.trait_name.name,
        &decl.trait_name.span,
    );
    for (index, param) in decl.generic_params.iter().enumerate() {
        push_symbol(
            symbols,
            &id,
            SymbolKind::GenericParam,
            index,
            &param.name.name,
            &param.name.span,
        );
    }
    for (index, item) in decl.items.iter().enumerate() {
        emit_fn(symbols, &id, item, index);
    }
}

fn emit_module_capability(
    symbols: &mut Vec<Symbol>,
    parent: &str,
    decl: &crate::ast::CapabilityDecl,
    counts: &mut [usize],
) {
    let ordinal = next_ordinal(counts, &SymbolKind::Capability);
    push_symbol(
        symbols,
        parent,
        SymbolKind::Capability,
        ordinal,
        &decl.name.name,
        &decl.name.span,
    );
}

fn emit_module_grant(
    symbols: &mut Vec<Symbol>,
    parent: &str,
    decl: &crate::ast::GrantDecl,
    counts: &mut [usize],
) {
    let ordinal = next_ordinal(counts, &SymbolKind::Grant);
    push_symbol(
        symbols,
        parent,
        SymbolKind::Grant,
        ordinal,
        &decl.capability.name,
        &decl.capability.span,
    );
}

fn emit_module_const(
    symbols: &mut Vec<Symbol>,
    parent: &str,
    decl: &ConstDecl,
    counts: &mut [usize],
) {
    let ordinal = next_ordinal(counts, &SymbolKind::Const);
    push_symbol(
        symbols,
        parent,
        SymbolKind::Const,
        ordinal,
        &decl.name.name,
        &decl.name.span,
    );
}

fn emit_module_effect(
    symbols: &mut Vec<Symbol>,
    parent: &str,
    decl: &crate::ast::EffectDecl,
    counts: &mut [usize],
) {
    let ordinal = next_ordinal(counts, &SymbolKind::Effect);
    let id = push_symbol(
        symbols,
        parent,
        SymbolKind::Effect,
        ordinal,
        &decl.name.name,
        &decl.name.span,
    );
    for (index, op) in decl.ops.iter().enumerate() {
        let op_id = push_symbol(
            symbols,
            &id,
            SymbolKind::Fn,
            index,
            &op.name.name,
            &op.name.span,
        );
        for (param_index, param) in op.params.iter().enumerate() {
            push_symbol(
                symbols,
                &op_id,
                SymbolKind::Param,
                param_index,
                &param.name.name,
                &param.name.span,
            );
        }
    }
}

pub fn symbols_to_json(symbols: &[Symbol]) -> String {
    let mut out = String::from("[");
    for (index, symbol) in symbols.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"id\":");
        out.push_str(&json_string(&symbol.id));
        out.push_str(",\"kind\":");
        out.push_str(&json_string(symbol.kind.as_str()));
        out.push_str(",\"name\":");
        out.push_str(&json_string(&symbol.name));
        out.push_str(",\"parent\":");
        match &symbol.parent {
            Some(parent) => out.push_str(&json_string(parent)),
            None => out.push_str("null"),
        }
        out.push_str(",\"span\":");
        out.push_str(&span_json(&symbol.span));
        out.push('}');
    }
    out.push(']');
    out
}

fn span_json(span: &Span) -> String {
    format!(
        "{{\"end_byte\":{},\"end_col\":{},\"end_line\":{},\"file\":{},\"start_byte\":{},\"start_col\":{},\"start_line\":{}}}",
        span.end_byte,
        span.end_col,
        span.end_line,
        json_string(&span.file),
        span.start_byte,
        span.start_col,
        span.start_line
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_module;

    #[test]
    fn symbol_kind_strings_match_schema() {
        assert_eq!(SymbolKind::Module.as_str(), "module");
        assert_eq!(SymbolKind::GenericParam.as_str(), "generic_param");
        assert_eq!(SymbolKind::Local.as_str(), "local");
    }

    #[test]
    fn symbols_json_has_deterministic_shape() {
        let source = "module m id \"m.core\" generation 1 aliasing tree_borrows do\nend\n";
        let result = parse_module(source.as_bytes(), "main");
        assert!(result.ok);
        let json = symbols_to_json(&result.symbols);
        assert!(json.starts_with(
            "[{\"id\":\"m.core\",\"kind\":\"module\",\"name\":\"m\",\"parent\":null,\"span\":"
        ));
    }
}

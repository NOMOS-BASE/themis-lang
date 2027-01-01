// SPDX-License-Identifier: Apache-2.0
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use themis_parser::{canonical_text, parse_module, SymbolKind};
use themis_tir::{
    canonical_json, sha256_hex, tir_hash_record, validate_document, Value, CANONICAL_FORM_VERSION,
    TIR_SCHEMA_VERSION,
};
use themis_tir_lower::lower_source;
use themis_tir_opt::optimize_document;
use themis_typeck::check_module_typed;
use themis_verify::{verify_bytes, Verdict};

use crate::analysis::{
    build_model, build_references, find_symbols_by_name, fn_borrows, fn_capabilities, fn_effects,
    fn_regions, ownership_region, ownership_state, ownership_summary, type_entries, Model,
    Reference,
};
use crate::diagnostics::{
    check_registered, lexer_span_value, project_diag_diagnostic, project_lexer_diagnostic,
    RegistryInfo,
};
use crate::json::N;
use crate::{object, revision_for, AgentErr, AgentHost, Patch, PatchTarget};

fn project_lexer_or_err(
    diagnostics: &[themis_lexer::Diagnostic],
    registry: &RegistryInfo,
) -> Result<Vec<Value>, AgentErr> {
    crate::diagnostics::project_lexer_diagnostics(diagnostics, registry)
        .map_err(|message| AgentErr::schema_stage(7, vec![message]))
}

fn parse_model(src: &str) -> Option<Model> {
    let parsed = parse_module(src.as_bytes(), "main.ans");
    if !parsed.ok {
        return None;
    }
    parsed.module.as_ref().map(build_model)
}

fn span_value(span: &themis_lexer::Span) -> Value {
    lexer_span_value(span)
}

pub fn parse_validate(
    host: &mut AgentHost,
    source: &str,
    registry: &RegistryInfo,
) -> Result<Value, AgentErr> {
    let source_revision = revision_for(source);
    host.revisions
        .insert(source_revision.clone(), source.to_string());
    let parsed = parse_module(source.as_bytes(), "main.ans");
    let (valid, diagnostics, canonical_source) = match parsed.module.as_ref() {
        Some(module) if parsed.ok => {
            let checked = check_module_typed(module);
            let type_ok = checked.result.ok
                && checked
                    .result
                    .diagnostics
                    .iter()
                    .all(|diag| diag.severity != "error");
            let canonical = canonical_text(module);
            let valid = parsed.ok && type_ok;
            (valid, checked.result.diagnostics, Some(canonical))
        }
        _ => (false, parsed.diagnostics.clone(), None),
    };
    let projected = project_lexer_or_err(&diagnostics, registry)?;
    Ok(object(vec![
        ("valid", Value::Bool(valid)),
        ("source_revision", Value::String(source_revision)),
        ("diagnostics", Value::Array(projected)),
        (
            "canonical_source",
            match canonical_source {
                Some(text) => Value::String(text),
                None => Value::Null,
            },
        ),
    ]))
}

fn symbol_kind_name(kind: &SymbolKind) -> Option<&'static str> {
    match kind {
        SymbolKind::Module => Some("module"),
        SymbolKind::Fn => Some("function"),
        SymbolKind::Record => Some("record"),
        SymbolKind::Enum => Some("type"),
        SymbolKind::Trait => Some("type"),
        SymbolKind::Impl => Some("type"),
        SymbolKind::Capability => Some("type"),
        SymbolKind::Const => Some("constant"),
        SymbolKind::Effect => Some("type"),
        SymbolKind::Field => Some("field"),
        SymbolKind::Variant => Some("variant"),
        SymbolKind::Grant | SymbolKind::GenericParam | SymbolKind::Param | SymbolKind::Local => {
            None
        }
    }
}

pub fn query_symbols(
    source_revision: &str,
    source: &str,
    module_filter: Option<&str>,
) -> Result<Value, AgentErr> {
    let mut symbols = Vec::new();
    if let Some(model) = parse_model(source) {
        for symbol in &model.symbols {
            if let Some(kind) = symbol_kind_name(&symbol.kind) {
                if let Some(prefix) = module_filter {
                    if !symbol.id.starts_with(prefix) {
                        continue;
                    }
                }
                symbols.push(object(vec![
                    ("symbol_id", Value::String(symbol.id.clone())),
                    ("name", Value::String(symbol.name.clone())),
                    ("kind", Value::String(kind.to_string())),
                    ("signature", Value::Null),
                    ("span", span_value(&symbol.span)),
                ]));
            }
        }
    }
    symbols.sort_by(|a, b| {
        let a_id = a.get("symbol_id").and_then(Value::as_str).unwrap_or("");
        let b_id = b.get("symbol_id").and_then(Value::as_str).unwrap_or("");
        a_id.cmp(b_id)
    });
    symbols.dedup_by(|a, b| {
        a.get("symbol_id").and_then(Value::as_str) == b.get("symbol_id").and_then(Value::as_str)
    });
    Ok(object(vec![
        (
            "source_revision",
            Value::String(source_revision.to_string()),
        ),
        ("symbols", Value::Array(symbols)),
    ]))
}

fn reference_value(reference: &Reference) -> Value {
    object(vec![
        (
            "from_symbol_id",
            Value::String(reference.from_symbol_id.clone()),
        ),
        (
            "to_symbol_id",
            Value::String(reference.to_symbol_id.clone()),
        ),
        ("kind", Value::String(reference.kind.clone())),
        ("span", span_value(&reference.span)),
    ])
}

pub fn query_references(
    source_revision: &str,
    source: &str,
    symbol_id: &str,
    direction: &str,
) -> Result<Value, AgentErr> {
    let model = parse_model(source).ok_or_else(|| AgentErr::not_found("symbol_id", symbol_id))?;
    if !model.has_symbol(symbol_id) {
        return Err(AgentErr::not_found("symbol_id", symbol_id));
    }
    let references: Vec<Value> = build_references(&model)
        .into_iter()
        .filter(|reference| {
            if direction == "incoming" {
                reference.to_symbol_id == symbol_id
            } else {
                reference.from_symbol_id == symbol_id
            }
        })
        .map(|reference| reference_value(&reference))
        .collect();
    Ok(object(vec![
        (
            "source_revision",
            Value::String(source_revision.to_string()),
        ),
        ("symbol_id", Value::String(symbol_id.to_string())),
        ("references", Value::Array(references)),
    ]))
}

#[derive(Debug, Clone)]
struct CallEdge {
    caller: String,
    callee: String,
    span: themis_lexer::Span,
}

fn call_edges(model: &Model) -> Vec<CallEdge> {
    let mut edges: Vec<CallEdge> = build_references(model)
        .into_iter()
        .filter(|reference| reference.kind == "call")
        .map(|reference| CallEdge {
            caller: reference.from_symbol_id,
            callee: reference.to_symbol_id,
            span: reference.span,
        })
        .collect();
    edges.sort_by(|a, b| {
        (
            a.caller.as_str(),
            a.callee.as_str(),
            a.span.start_byte,
            a.span.end_byte,
            a.span.start_line,
            a.span.start_col,
            a.span.end_line,
            a.span.end_col,
            a.span.file.as_str(),
        )
            .cmp(&(
                b.caller.as_str(),
                b.callee.as_str(),
                b.span.start_byte,
                b.span.end_byte,
                b.span.start_line,
                b.span.start_col,
                b.span.end_line,
                b.span.end_col,
                b.span.file.as_str(),
            ))
    });
    edges.dedup_by(|a, b| {
        a.caller == b.caller
            && a.callee == b.callee
            && a.span.start_byte == b.span.start_byte
            && a.span.end_byte == b.span.end_byte
    });
    edges
}

fn reachable(edges: &[CallEdge], root: &str, outgoing: bool) -> BTreeSet<String> {
    let mut reached = BTreeSet::new();
    reached.insert(root.to_string());
    loop {
        let mut changed = false;
        for edge in edges {
            if outgoing {
                if reached.contains(&edge.caller) && reached.insert(edge.callee.clone()) {
                    changed = true;
                }
            } else if reached.contains(&edge.callee) && reached.insert(edge.caller.clone()) {
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    reached
}

pub fn query_call_graph(
    source_revision: &str,
    source: &str,
    root_symbol_id: Option<&str>,
    direction: &str,
) -> Result<Value, AgentErr> {
    let model = parse_model(source);
    let edges_all = match &model {
        Some(model) => call_edges(model),
        None => Vec::new(),
    };
    let (nodes, edges): (BTreeSet<String>, Vec<CallEdge>) = match root_symbol_id {
        None => {
            let mut nodes = BTreeSet::new();
            for edge in &edges_all {
                nodes.insert(edge.caller.clone());
                nodes.insert(edge.callee.clone());
            }
            (nodes, edges_all)
        }
        Some(root) => {
            let model = model
                .as_ref()
                .ok_or_else(|| AgentErr::not_found("symbol_id", root))?;
            if !model.has_symbol(root) {
                return Err(AgentErr::not_found("symbol_id", root));
            }
            let out_set = reachable(&edges_all, root, true);
            let in_set = reachable(&edges_all, root, false);
            let mut nodes = BTreeSet::new();
            nodes.insert(root.to_string());
            let selected: Vec<CallEdge> = match direction {
                "outgoing" => {
                    for node in &out_set {
                        nodes.insert(node.clone());
                    }
                    edges_all
                        .iter()
                        .filter(|edge| out_set.contains(&edge.caller))
                        .cloned()
                        .collect()
                }
                "incoming" => {
                    for node in &in_set {
                        nodes.insert(node.clone());
                    }
                    edges_all
                        .iter()
                        .filter(|edge| in_set.contains(&edge.callee))
                        .cloned()
                        .collect()
                }
                _ => {
                    for node in out_set.iter().chain(in_set.iter()) {
                        nodes.insert(node.clone());
                    }
                    edges_all
                        .iter()
                        .filter(|edge| {
                            out_set.contains(&edge.caller) || in_set.contains(&edge.callee)
                        })
                        .cloned()
                        .collect()
                }
            };
            for edge in &selected {
                nodes.insert(edge.caller.clone());
                nodes.insert(edge.callee.clone());
            }
            (nodes, selected)
        }
    };
    let edge_values: Vec<Value> = edges
        .iter()
        .map(|edge| {
            object(vec![
                ("caller_symbol_id", Value::String(edge.caller.clone())),
                ("callee_symbol_id", Value::String(edge.callee.clone())),
                ("site_span", span_value(&edge.span)),
            ])
        })
        .collect();
    let node_values: Vec<Value> = nodes.into_iter().map(Value::String).collect();
    Ok(object(vec![
        (
            "source_revision",
            Value::String(source_revision.to_string()),
        ),
        (
            "root_symbol_id",
            match root_symbol_id {
                Some(root) => Value::String(root.to_string()),
                None => Value::Null,
            },
        ),
        ("nodes", Value::Array(node_values)),
        ("edges", Value::Array(edge_values)),
    ]))
}

fn add_dependency(
    set: &mut BTreeSet<(String, String, String)>,
    dependent: &str,
    dependency: &str,
    kind: &str,
) {
    set.insert((
        dependent.to_string(),
        dependency.to_string(),
        kind.to_string(),
    ));
}

pub fn query_dependencies(
    source_revision: &str,
    source: &str,
    symbol_id: Option<&str>,
) -> Result<Value, AgentErr> {
    let model = parse_model(source);
    if let Some(sid) = symbol_id {
        let model = model
            .as_ref()
            .ok_or_else(|| AgentErr::not_found("symbol_id", sid))?;
        if !model.has_symbol(sid) {
            return Err(AgentErr::not_found("symbol_id", sid));
        }
    }
    let mut deps: BTreeSet<(String, String, String)> = BTreeSet::new();
    if let Some(model) = model.as_ref() {
        for reference in build_references(model) {
            match reference.kind.as_str() {
                "call" => add_dependency(
                    &mut deps,
                    &reference.from_symbol_id,
                    &reference.to_symbol_id,
                    "call",
                ),
                "type_reference" => add_dependency(
                    &mut deps,
                    &reference.from_symbol_id,
                    &reference.to_symbol_id,
                    "type",
                ),
                _ => {}
            }
        }
        let capability_ids = find_symbols_by_name(model, SymbolKind::Capability);
        let grant_map: BTreeMap<String, String> = model
            .grants
            .iter()
            .map(|grant| (grant.capability_name.clone(), grant.id.clone()))
            .collect();
        for info in &model.fns {
            for capability in fn_capabilities(info) {
                if let Some(target) = capability_ids.get(&capability) {
                    add_dependency(&mut deps, &info.id, target, "capability");
                } else if let Some(target) = grant_map.get(&capability) {
                    add_dependency(&mut deps, &info.id, target, "capability");
                }
            }
            for effect in fn_effects(info) {
                let target = model
                    .capabilities
                    .iter()
                    .find(|capability| {
                        capability.name == effect
                            || capability.class.as_deref() == Some(effect.as_str())
                    })
                    .map(|capability| capability.id.clone())
                    .or_else(|| {
                        model
                            .grants
                            .iter()
                            .find(|grant| grant.capability_name == effect)
                            .map(|grant| grant.id.clone())
                    })
                    .or_else(|| {
                        model
                            .symbols
                            .iter()
                            .find(|symbol| symbol.name == effect)
                            .map(|symbol| symbol.id.clone())
                    });
                if let Some(target) = target {
                    add_dependency(&mut deps, &info.id, &target, "effect");
                }
            }
        }
    }
    let filtered: Vec<Value> = deps
        .into_iter()
        .filter(|(dependent, _, _)| match symbol_id {
            Some(sid) => dependent == sid,
            None => true,
        })
        .map(|(dependent, dependency, kind)| {
            object(vec![
                ("dependent_symbol_id", Value::String(dependent)),
                ("dependency_symbol_id", Value::String(dependency)),
                ("kind", Value::String(kind)),
            ])
        })
        .collect();
    Ok(object(vec![
        (
            "source_revision",
            Value::String(source_revision.to_string()),
        ),
        ("dependencies", Value::Array(filtered)),
    ]))
}

fn ensure_symbol_exists(model: &Option<Model>, symbol_id: Option<&str>) -> Result<(), AgentErr> {
    if let Some(sid) = symbol_id {
        let model = model
            .as_ref()
            .ok_or_else(|| AgentErr::not_found("symbol_id", sid))?;
        if !model.has_symbol(sid) {
            return Err(AgentErr::not_found("symbol_id", sid));
        }
    }
    Ok(())
}

pub fn inspect_types(
    source_revision: &str,
    source: &str,
    symbol_id: Option<&str>,
) -> Result<Value, AgentErr> {
    let model = parse_model(source);
    ensure_symbol_exists(&model, symbol_id)?;
    let mut entries: Vec<Value> = Vec::new();
    if let Some(model) = model.as_ref() {
        for entry in type_entries(model) {
            if let Some(filter) = symbol_id {
                if entry.symbol_id != filter {
                    continue;
                }
            }
            entries.push(object(vec![
                ("symbol_id", Value::String(entry.symbol_id.clone())),
                (
                    "subject_kind",
                    Value::String(entry.subject_kind.to_string()),
                ),
                ("type_text", Value::String(entry.type_text.clone())),
                ("type_kind", Value::String(entry.type_kind.clone())),
            ]));
        }
    }
    Ok(object(vec![
        (
            "source_revision",
            Value::String(source_revision.to_string()),
        ),
        ("entries", Value::Array(entries)),
    ]))
}

pub fn inspect_effects_capabilities(
    source_revision: &str,
    source: &str,
    symbol_id: Option<&str>,
) -> Result<Value, AgentErr> {
    let model = parse_model(source);
    ensure_symbol_exists(&model, symbol_id)?;
    let mut entries = Vec::new();
    if let Some(model) = model.as_ref() {
        for info in &model.fns {
            if let Some(filter) = symbol_id {
                if info.id != filter {
                    continue;
                }
            }
            entries.push(object(vec![
                ("symbol_id", Value::String(info.id.clone())),
                (
                    "effects",
                    Value::Array(fn_effects(info).into_iter().map(Value::String).collect()),
                ),
                (
                    "capabilities",
                    Value::Array(
                        fn_capabilities(info)
                            .into_iter()
                            .map(Value::String)
                            .collect(),
                    ),
                ),
                (
                    "regions",
                    Value::Array(fn_regions(info).into_iter().map(Value::String).collect()),
                ),
            ]));
        }
    }
    entries.sort_by(|a, b| {
        let a_id = a.get("symbol_id").and_then(Value::as_str).unwrap_or("");
        let b_id = b.get("symbol_id").and_then(Value::as_str).unwrap_or("");
        a_id.cmp(b_id)
    });
    Ok(object(vec![
        (
            "source_revision",
            Value::String(source_revision.to_string()),
        ),
        ("entries", Value::Array(entries)),
    ]))
}

pub fn inspect_ownership_lifetimes(
    source_revision: &str,
    source: &str,
    symbol_id: Option<&str>,
) -> Result<Value, AgentErr> {
    let model = parse_model(source);
    ensure_symbol_exists(&model, symbol_id)?;
    let mut entries = Vec::new();
    if let Some(model) = model.as_ref() {
        for info in &model.fns {
            if let Some(filter) = symbol_id {
                if info.id != filter {
                    continue;
                }
            }
            let borrows: Vec<Value> = fn_borrows(info, model)
                .into_iter()
                .map(|borrow| {
                    object(vec![
                        (
                            "borrowed_symbol_id",
                            Value::String(borrow.borrowed_symbol_id),
                        ),
                        ("mode", Value::String(borrow.mode)),
                        ("span", span_value(&borrow.span)),
                    ])
                })
                .collect();
            entries.push(object(vec![
                ("symbol_id", Value::String(info.id.clone())),
                (
                    "ownership_state",
                    Value::String(ownership_state(info).to_string()),
                ),
                ("scope", Value::String(info.name.clone())),
                (
                    "region",
                    match ownership_region(info) {
                        Some(region) => Value::String(region),
                        None => Value::Null,
                    },
                ),
                ("borrows", Value::Array(borrows)),
            ]));
        }
    }
    entries.sort_by(|a, b| {
        let a_id = a.get("symbol_id").and_then(Value::as_str).unwrap_or("");
        let b_id = b.get("symbol_id").and_then(Value::as_str).unwrap_or("");
        a_id.cmp(b_id)
    });
    Ok(object(vec![
        (
            "source_revision",
            Value::String(source_revision.to_string()),
        ),
        ("entries", Value::Array(entries)),
    ]))
}

fn invalid_patch(patch_index: usize, diagnostics: Vec<Value>) -> AgentErr {
    AgentErr::invalid_patch(patch_index, diagnostics)
}

pub fn apply_typed_patch(
    host: &mut AgentHost,
    _source_revision: &str,
    source: &str,
    patches: &[Patch],
    registry: &RegistryInfo,
) -> Result<Value, AgentErr> {
    let mut current: Vec<u8> = source.as_bytes().to_vec();
    let mut applied = Vec::new();
    for (index, patch) in patches.iter().enumerate() {
        let (start, end) = match &patch.target {
            PatchTarget::SymbolId(symbol_id) => {
                let parsed = parse_module(&current, "main.ans");
                if !parsed.ok || parsed.module.is_none() {
                    let diagnostics = project_lexer_or_err(&parsed.diagnostics, registry)?;
                    return Err(invalid_patch(index, diagnostics));
                }
                match parsed.symbols.iter().find(|symbol| symbol.id == *symbol_id) {
                    Some(symbol) => (symbol.span.start_byte, symbol.span.end_byte),
                    None => return Err(invalid_patch(index, Vec::new())),
                }
            }
            PatchTarget::Span(span) => (span.start_byte, span.end_byte),
            PatchTarget::Path(_) => return Err(invalid_patch(index, Vec::new())),
        };
        let len = current.len() as u64;
        if start > end || end > len {
            return Err(invalid_patch(index, Vec::new()));
        }
        let start = start as usize;
        let end = end as usize;
        let old_bytes: Vec<u8> = if patch.op == "insert" {
            Vec::new()
        } else {
            current[start..end].to_vec()
        };
        let old_hash = sha256_hex(&old_bytes);
        if let Some(expected) = &patch.expected_old_hash {
            if &old_hash != expected {
                return Err(invalid_patch(index, Vec::new()));
            }
        }
        let replacement: Vec<u8> = match &patch.text {
            Some(text) => text.as_bytes().to_vec(),
            None => Vec::new(),
        };
        let new_hash = sha256_hex(&replacement);
        match patch.op.as_str() {
            "replace" => {
                let _: Vec<u8> = current.splice(start..end, replacement).collect();
            }
            "insert" => {
                let _: Vec<u8> = current.splice(end..end, replacement).collect();
            }
            "delete" => {
                let _: Vec<u8> = current
                    .splice(start..end, std::iter::empty::<u8>())
                    .collect();
            }
            _ => return Err(invalid_patch(index, Vec::new())),
        }
        applied.push(object(vec![
            ("patch_index", Value::Int(index as i64)),
            ("target", patch.target.to_value()),
            ("old_hash", Value::String(old_hash)),
            ("new_hash", Value::String(new_hash)),
        ]));
    }
    let last_index = patches.len().saturating_sub(1);
    let new_source = match String::from_utf8(current) {
        Ok(text) => text,
        Err(_) => return Err(invalid_patch(last_index, Vec::new())),
    };
    let parsed = parse_module(new_source.as_bytes(), "main.ans");
    if !parsed.ok || parsed.module.is_none() {
        let diagnostics = project_lexer_or_err(&parsed.diagnostics, registry)?;
        return Err(invalid_patch(last_index, diagnostics));
    }
    let module = parsed.module.as_ref().expect("module checked");
    let checked = check_module_typed(module);
    if !checked.result.ok
        || checked
            .result
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == "error")
    {
        let diagnostics = project_lexer_or_err(&checked.result.diagnostics, registry)?;
        return Err(invalid_patch(last_index, diagnostics));
    }
    let diagnostics = project_lexer_or_err(&checked.result.diagnostics, registry)?;
    let new_revision = revision_for(&new_source);
    host.revisions.insert(new_revision.clone(), new_source);
    Ok(object(vec![
        ("source_revision", Value::String(new_revision)),
        ("applied_patches", Value::Array(applied)),
        ("diagnostics", Value::Array(diagnostics)),
    ]))
}

fn symbols_map(model: Option<&Model>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Some(model) = model {
        for symbol in &model.symbols {
            map.insert(
                symbol.id.clone(),
                format!("{}:{}", symbol.kind.as_str(), symbol.name),
            );
        }
    }
    map
}

fn signatures_map(model: Option<&Model>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Some(model) = model {
        for info in &model.fns {
            map.insert(info.id.clone(), info.signature_fact());
        }
    }
    map
}

fn types_map(model: Option<&Model>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Some(model) = model {
        for entry in type_entries(model) {
            map.insert(entry.symbol_id, entry.type_text);
        }
    }
    map
}

fn effects_map(model: Option<&Model>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Some(model) = model {
        for info in &model.fns {
            map.insert(info.id.clone(), fn_effects(info).join(","));
        }
    }
    map
}

fn capabilities_map(model: Option<&Model>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Some(model) = model {
        for info in &model.fns {
            map.insert(info.id.clone(), fn_capabilities(info).join(","));
        }
    }
    map
}

fn ownership_map(model: Option<&Model>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Some(model) = model {
        for info in &model.fns {
            map.insert(info.id.clone(), ownership_summary(info));
        }
    }
    map
}

fn build_facts(
    before: &BTreeMap<String, String>,
    after: &BTreeMap<String, String>,
) -> (Vec<Value>, bool) {
    let keys: BTreeSet<String> = before.keys().chain(after.keys()).cloned().collect();
    let mut facts = Vec::new();
    let mut any_changed = false;
    for key in keys {
        let before_value = before.get(&key).cloned();
        let after_value = after.get(&key).cloned();
        let changed = before_value != after_value;
        if changed {
            any_changed = true;
        }
        facts.push(object(vec![
            ("subject_id", Value::String(key)),
            (
                "before",
                match before_value {
                    Some(value) => Value::String(value),
                    None => Value::Null,
                },
            ),
            (
                "after",
                match after_value {
                    Some(value) => Value::String(value),
                    None => Value::Null,
                },
            ),
            ("changed", Value::Bool(changed)),
            ("semantic_equivalent", Value::Bool(!changed)),
        ]));
    }
    (facts, any_changed)
}

enum DiffOp {
    Eq,
    Del(usize),
    Ins(usize),
}

fn line_diff(old_text: &str, new_text: &str) -> Vec<DiffOp> {
    let old_lines: Vec<&str> = old_text.split('\n').collect();
    let new_lines: Vec<&str> = new_text.split('\n').collect();
    let n = old_lines.len();
    let m = new_lines.len();
    if n.saturating_mul(m) > 4_000_000 {
        let mut ops = Vec::new();
        for i in 0..n {
            ops.push(DiffOp::Del(i));
        }
        for j in 0..m {
            ops.push(DiffOp::Ins(j));
        }
        return ops;
    }
    let mut dp = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if old_lines[i] == new_lines[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }
    let mut ops = Vec::new();
    let mut i = 0;
    let mut j = 0;
    while i < n && j < m {
        if old_lines[i] == new_lines[j] {
            ops.push(DiffOp::Eq);
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            ops.push(DiffOp::Del(i));
            i += 1;
        } else {
            ops.push(DiffOp::Ins(j));
            j += 1;
        }
    }
    while i < n {
        ops.push(DiffOp::Del(i));
        i += 1;
    }
    while j < m {
        ops.push(DiffOp::Ins(j));
        j += 1;
    }
    ops
}

fn nearest_symbol_id(model: Option<&Model>, line: usize) -> String {
    if let Some(model) = model {
        let mut best: Option<(u64, u64, &str)> = None;
        for symbol in &model.symbols {
            if matches!(
                symbol.kind,
                SymbolKind::Module
                    | SymbolKind::Grant
                    | SymbolKind::GenericParam
                    | SymbolKind::Param
                    | SymbolKind::Local
                    | SymbolKind::Field
                    | SymbolKind::Variant
            ) {
                continue;
            }
            if symbol.span.start_line <= line as u64 {
                let candidate = (
                    symbol.span.start_line,
                    symbol.span.start_byte,
                    symbol.id.as_str(),
                );
                if best.map_or(true, |current| {
                    (candidate.0, candidate.1) > (current.0, current.1)
                }) {
                    best = Some(candidate);
                }
            }
        }
        if let Some((_, _, id)) = best {
            return id.to_string();
        }
        return model.root_id.clone();
    }
    "sym:source".to_string()
}

fn fallback_subject(new_model: Option<&Model>, old_model: Option<&Model>) -> String {
    if let Some(model) = new_model {
        model.root_id.clone()
    } else if let Some(model) = old_model {
        model.root_id.clone()
    } else {
        "sym:source".to_string()
    }
}

pub fn semantic_diff(
    base_revision: &str,
    target_revision: &str,
    base_source: &str,
    target_source: &str,
) -> Result<Value, AgentErr> {
    let old_parsed = parse_module(base_source.as_bytes(), "main.ans");
    let old_module = if old_parsed.ok {
        old_parsed.module.as_ref()
    } else {
        None
    };
    let new_parsed = parse_module(target_source.as_bytes(), "main.ans");
    let new_module = if new_parsed.ok {
        new_parsed.module.as_ref()
    } else {
        None
    };
    let old_model = old_module.map(build_model);
    let new_model = new_module.map(build_model);
    let old_canon = old_module.map(canonical_text);
    let new_canon = new_module.map(canonical_text);
    let semantic_equivalent = match (&old_canon, &new_canon) {
        (Some(a), Some(b)) => a == b,
        (None, None) => base_source == target_source,
        _ => false,
    };
    let old_symbols = symbols_map(old_model.as_ref());
    let new_symbols = symbols_map(new_model.as_ref());
    let symbols_added_or_removed = old_symbols.keys().any(|key| !new_symbols.contains_key(key))
        || new_symbols.keys().any(|key| !old_symbols.contains_key(key));
    let (symbol_facts, _symbols_changed) = build_facts(&old_symbols, &new_symbols);
    let (signature_facts, signatures_changed) = build_facts(
        &signatures_map(old_model.as_ref()),
        &signatures_map(new_model.as_ref()),
    );
    let (type_facts, types_changed) = build_facts(
        &types_map(old_model.as_ref()),
        &types_map(new_model.as_ref()),
    );
    let (effect_facts, effects_changed) = build_facts(
        &effects_map(old_model.as_ref()),
        &effects_map(new_model.as_ref()),
    );
    let (capability_facts, capabilities_changed) = build_facts(
        &capabilities_map(old_model.as_ref()),
        &capabilities_map(new_model.as_ref()),
    );
    let (ownership_facts, ownership_changed) = build_facts(
        &ownership_map(old_model.as_ref()),
        &ownership_map(new_model.as_ref()),
    );
    let mut semantic_kinds: BTreeSet<String> = BTreeSet::new();
    if signatures_changed || types_changed || symbols_added_or_removed {
        semantic_kinds.insert("contract_change".to_string());
    }
    if effects_changed || capabilities_changed {
        semantic_kinds.insert("capability_effect_change".to_string());
    }
    if ownership_changed {
        semantic_kinds.insert("resource_behavior_change".to_string());
    }
    if !semantic_equivalent {
        semantic_kinds.insert("observable_semantic_change".to_string());
    }
    let facts = object(vec![
        ("symbols", Value::Array(symbol_facts)),
        ("signatures", Value::Array(signature_facts)),
        ("types", Value::Array(type_facts)),
        ("effects", Value::Array(effect_facts)),
        ("capabilities", Value::Array(capability_facts)),
        ("ownership_lifetimes", Value::Array(ownership_facts)),
    ]);
    let semantic = object(vec![
        ("semantic_equivalent", Value::Bool(semantic_equivalent)),
        (
            "change_kinds",
            Value::Array(semantic_kinds.into_iter().map(Value::String).collect()),
        ),
        ("facts", facts),
    ]);

    let mut textual_entries = Vec::new();
    let mut textual_kinds: BTreeSet<String> = BTreeSet::new();
    if base_source != target_source {
        let wording_only = matches!((&old_canon, &new_canon), (Some(a), Some(b)) if a == b);
        let change_kind = if wording_only {
            "wording_only_change"
        } else {
            "textual_source_change"
        };
        let semantic_equiv = if wording_only {
            true
        } else {
            semantic_equivalent
        };
        let subject_model = new_model.as_ref().or(old_model.as_ref());
        let mut hunk_line: Option<usize> = None;
        let mut entry_index = 0usize;
        for op in line_diff(base_source, target_source) {
            match op {
                DiffOp::Eq => {
                    if let Some(line) = hunk_line.take() {
                        entry_index += 1;
                        let subject = nearest_symbol_id(subject_model, line);
                        textual_entries.push(object(vec![
                            ("entry_id", Value::String(format!("e{}", entry_index))),
                            ("change_kind", Value::String(change_kind.to_string())),
                            ("subject_id", Value::String(subject)),
                            ("semantic_equivalent", Value::Bool(semantic_equiv)),
                        ]));
                        textual_kinds.insert(change_kind.to_string());
                    }
                }
                DiffOp::Del(i) => {
                    if hunk_line.is_none() {
                        hunk_line = Some(i + 1);
                    }
                }
                DiffOp::Ins(j) => {
                    if hunk_line.is_none() {
                        hunk_line = Some(j + 1);
                    }
                }
            }
        }
        if let Some(line) = hunk_line.take() {
            entry_index += 1;
            let subject = nearest_symbol_id(subject_model, line);
            textual_entries.push(object(vec![
                ("entry_id", Value::String(format!("e{}", entry_index))),
                ("change_kind", Value::String(change_kind.to_string())),
                ("subject_id", Value::String(subject)),
                ("semantic_equivalent", Value::Bool(semantic_equiv)),
            ]));
            textual_kinds.insert(change_kind.to_string());
        }
        if textual_entries.is_empty() {
            textual_entries.push(object(vec![
                ("entry_id", Value::String("e1".to_string())),
                ("change_kind", Value::String(change_kind.to_string())),
                (
                    "subject_id",
                    Value::String(fallback_subject(new_model.as_ref(), old_model.as_ref())),
                ),
                ("semantic_equivalent", Value::Bool(semantic_equiv)),
            ]));
            textual_kinds.insert(change_kind.to_string());
        }
    }
    let textual = object(vec![
        (
            "change_kinds",
            Value::Array(textual_kinds.into_iter().map(Value::String).collect()),
        ),
        ("entries", Value::Array(textual_entries)),
    ]);
    Ok(object(vec![
        (
            "base_source_revision",
            Value::String(base_revision.to_string()),
        ),
        (
            "target_source_revision",
            Value::String(target_revision.to_string()),
        ),
        ("semantic", semantic),
        ("textual", textual),
    ]))
}

fn digest_value(digest: &themis_tir::DigestRecord) -> Value {
    object(vec![
        (
            "canonicalization_version",
            Value::String(digest.canonicalization_version.clone()),
        ),
        (
            "hash_algorithm",
            Value::String(digest.hash_algorithm.as_str().to_string()),
        ),
        ("digest", Value::String(digest.digest.clone())),
    ])
}

pub fn run_compiler(
    source_revision: &str,
    source: &str,
    target: &str,
    optimization: &str,
    registry: &RegistryInfo,
) -> Result<Value, AgentErr> {
    if target != "tir" {
        return Err(AgentErr::unsupported("run_compiler", target));
    }
    let outcome = lower_source("main.ans", source, Some(source_revision));
    if !outcome.ok {
        if outcome.diagnostics.is_empty() {
            return Err(AgentErr::internal("tir-lower"));
        }
        let diagnostics = project_lexer_or_err(&outcome.diagnostics, registry)?;
        return Ok(object(vec![
            ("success", Value::Bool(false)),
            (
                "source_revision",
                Value::String(source_revision.to_string()),
            ),
            ("target", Value::String(target.to_string())),
            ("tir_schema_version", Value::Null),
            ("tir_hash", Value::Null),
            ("artifact_hash", Value::Null),
            ("diagnostics", Value::Array(diagnostics)),
        ]));
    }
    let mut document = match outcome.tir {
        Some(document) => document,
        None => return Err(AgentErr::internal("tir-lower")),
    };
    if optimization == "tir-opt" {
        let optimized = optimize_document(&document);
        document = optimized.document;
        let errors = validate_document(&document);
        if !errors.is_empty() {
            return Err(AgentErr::internal("tir-opt"));
        }
    }
    if let Err(_) = canonical_json(&document) {
        return Err(AgentErr::internal("tir-canonicalize"));
    }
    let digest = tir_hash_record(&document).map_err(|_| AgentErr::internal("tir-hash"))?;
    Ok(object(vec![
        ("success", Value::Bool(true)),
        (
            "source_revision",
            Value::String(source_revision.to_string()),
        ),
        ("target", Value::String(target.to_string())),
        (
            "tir_schema_version",
            Value::String(TIR_SCHEMA_VERSION.to_string()),
        ),
        ("tir_hash", digest_value(&digest)),
        ("artifact_hash", Value::Null),
        ("diagnostics", Value::Array(Vec::new())),
    ]))
}

fn canonical_tir_error(violations: Vec<String>) -> AgentErr {
    AgentErr::non_canonical_tir(violations)
}

fn map_assurance_domain(domain: &str) -> &'static str {
    match domain {
        "structural" => "struct",
        "ownership" => "mem",
        "lifetime" => "life",
        "region" => "mem",
        "scope" => "res",
        "concurrency" => "conc",
        "effect" => "eff",
        "capability" => "cap",
        "error" => "errpath",
        _ => "runtime",
    }
}

fn map_assurance_status(verdict: &str) -> &'static str {
    match verdict {
        "proven_static" => "proven_static",
        "failed" => "rejected",
        "unknown" => "unknown",
        _ => "unknown",
    }
}

pub fn run_verifier(
    tir_node: &N,
    source_revision: &str,
    registry: &RegistryInfo,
) -> Result<Value, AgentErr> {
    let tir_value = tir_node.to_value();
    let canonical = canonical_json(&tir_value)
        .map_err(|_| canonical_tir_error(vec!["TIR object cannot be canonicalized".to_string()]))?;
    if canonical.as_slice() != tir_node.raw.as_bytes() {
        return Err(canonical_tir_error(vec![
            "TIR object is not in canonical form".to_string(),
        ]));
    }
    let validation_errors = validate_document(&tir_value);
    let verifier = object(vec![
        ("verifier_version", Value::String("0.0.1".to_string())),
        (
            "ruleset",
            Value::String("themis-verify.obligations.v1".to_string()),
        ),
    ]);
    if let Some(first) = validation_errors.first() {
        let span = themis_tir::whole_file_range("main.ans", &canonical);
        let diagnostic =
            themis_diag::Diagnostic::new(first.code, span).with_actual(first.message.clone());
        let projected = project_diag_diagnostic(&diagnostic);
        if let Err(message) = check_registered(diagnostic.code.as_str(), registry) {
            return Err(AgentErr::schema_stage(7, vec![message]));
        }
        return Ok(object(vec![
            ("success", Value::Bool(false)),
            (
                "source_revision",
                Value::String(source_revision.to_string()),
            ),
            ("verifier", verifier),
            ("claims", Value::Array(Vec::new())),
            ("evidence_refs", Value::Array(Vec::new())),
            ("diagnostics", Value::Array(vec![projected])),
        ]));
    }
    let report = verify_bytes(&canonical);
    let mut claims: Vec<(String, Value)> = report
        .claims
        .iter()
        .map(|claim| {
            let value = object(vec![
                ("claim_id", Value::String(claim.claim_id.clone())),
                (
                    "domain",
                    Value::String(map_assurance_domain(claim.domain).to_string()),
                ),
                (
                    "status",
                    Value::String(map_assurance_status(claim.verdict).to_string()),
                ),
            ]);
            (claim.claim_id.clone(), value)
        })
        .collect();
    claims.sort_by(|a, b| a.0.cmp(&b.0));
    let claim_values: Vec<Value> = claims.into_iter().map(|(_, value)| value).collect();
    let mut diagnostics = Vec::new();
    for diagnostic in &report.diagnostics {
        if let Err(message) = check_registered(diagnostic.code.as_str(), registry) {
            return Err(AgentErr::schema_stage(7, vec![message]));
        }
        diagnostics.push(project_diag_diagnostic(diagnostic));
    }
    Ok(object(vec![
        ("success", Value::Bool(report.verdict == Verdict::Pass)),
        (
            "source_revision",
            Value::String(source_revision.to_string()),
        ),
        ("verifier", verifier),
        ("claims", Value::Array(claim_values)),
        ("evidence_refs", Value::Array(Vec::new())),
        ("diagnostics", Value::Array(diagnostics)),
    ]))
}

fn first_diagnostic_code(diagnostics: &[themis_lexer::Diagnostic]) -> Option<String> {
    diagnostics
        .first()
        .map(|diagnostic| diagnostic.code.clone())
}

pub fn run_tests(
    source_revision: &str,
    source: &str,
    filter: Option<&str>,
) -> Result<Value, AgentErr> {
    let parsed = parse_module(source.as_bytes(), "main.ans");
    let parse_ok = parsed.ok && parsed.module.is_some();
    let parse_code = first_diagnostic_code(&parsed.diagnostics);
    let typecheck = if parsed.ok {
        match parsed.module.as_ref() {
            Some(module) => {
                let checked = check_module_typed(module);
                (
                    checked.result.ok,
                    first_diagnostic_code(&checked.result.diagnostics)
                        .or_else(|| parse_code.clone()),
                )
            }
            None => (false, parse_code.clone()),
        }
    } else {
        (false, parse_code.clone())
    };
    let lower = lower_source("main.ans", source, Some(source_revision));
    let lower_ok = lower.ok;
    let lower_code = first_diagnostic_code(&lower.diagnostics);
    let (validate_ok, validate_code) = match lower.tir.as_ref() {
        Some(document) => {
            let errors = validate_document(document);
            match errors.first() {
                Some(error) => (false, Some(error.code.as_str().to_string())),
                None => (true, None),
            }
        }
        None => (false, lower_code.clone()),
    };
    let (verify_ok, verify_code) = match lower.tir.as_ref() {
        Some(document) => match canonical_json(document) {
            Ok(bytes) => {
                let report = verify_bytes(&bytes);
                if report.verdict == Verdict::Pass {
                    (true, None)
                } else {
                    (
                        false,
                        report
                            .diagnostics
                            .first()
                            .map(|diagnostic| diagnostic.code.as_str().to_string()),
                    )
                }
            }
            Err(_) => (false, None),
        },
        None => (false, lower_code.clone()),
    };
    let all_tests: [(&str, bool, Option<String>); 5] = [
        ("parse", parse_ok, parse_code),
        ("typecheck", typecheck.0, typecheck.1),
        ("tir-lower", lower_ok, lower_code),
        ("tir-validate", validate_ok, validate_code),
        ("verify", verify_ok, verify_code),
    ];
    let mut passed = 0i64;
    let mut failed = 0i64;
    let mut failures: Vec<Value> = Vec::new();
    for (test_id, ok, code) in all_tests.iter() {
        if let Some(filter) = filter {
            if !test_id.contains(filter) {
                continue;
            }
        }
        if *ok {
            passed += 1;
        } else {
            failed += 1;
            failures.push(object(vec![
                ("test_id", Value::String(test_id.to_string())),
                (
                    "diagnostic_code",
                    match code {
                        Some(code) => Value::String(code.clone()),
                        None => Value::Null,
                    },
                ),
            ]));
        }
    }
    failures.sort_by(|a, b| {
        let a_id = a.get("test_id").and_then(Value::as_str).unwrap_or("");
        let b_id = b.get("test_id").and_then(Value::as_str).unwrap_or("");
        a_id.cmp(b_id)
    });
    let totals = object(vec![
        ("passed", Value::Int(passed)),
        ("failed", Value::Int(failed)),
        ("skipped", Value::Int(0)),
    ]);
    Ok(object(vec![
        ("success", Value::Bool(failed == 0)),
        (
            "source_revision",
            Value::String(source_revision.to_string()),
        ),
        ("totals", totals),
        ("failures", Value::Array(failures)),
    ]))
}

fn severity_rank(severity: &str) -> i64 {
    match severity {
        "error" => 3,
        "warning" => 2,
        "info" => 1,
        "hint" => 0,
        _ => 0,
    }
}

pub fn query_diagnostics_remediation(
    source_revision: &str,
    source: &str,
    codes: &[String],
    severity_min: Option<&str>,
    registry: &RegistryInfo,
) -> Result<Value, AgentErr> {
    for code in codes {
        if let Err(message) = check_registered(code, registry) {
            return Err(AgentErr::schema_stage(7, vec![message]));
        }
    }
    let parsed = parse_module(source.as_bytes(), "main.ans");
    let diagnostics: Vec<themis_lexer::Diagnostic> = match parsed.module.as_ref() {
        Some(module) if parsed.ok => check_module_typed(module).result.diagnostics,
        _ => parsed.diagnostics.clone(),
    };
    for diagnostic in &diagnostics {
        if let Err(message) = check_registered(&diagnostic.code, registry) {
            return Err(AgentErr::schema_stage(7, vec![message]));
        }
    }
    let min_rank = severity_min.map(severity_rank);
    let filtered: Vec<themis_lexer::Diagnostic> = diagnostics
        .into_iter()
        .filter(|diagnostic| {
            if !codes.is_empty() && !codes.iter().any(|code| code == &diagnostic.code) {
                return false;
            }
            if let Some(min) = min_rank {
                if severity_rank(&diagnostic.severity) < min {
                    return false;
                }
            }
            true
        })
        .collect();
    let projected: Vec<Value> = filtered.iter().map(project_lexer_diagnostic).collect();
    let grades: Vec<Value> = themis_diag_adapt::diagnostic::APPLICABILITY_GRADES
        .iter()
        .map(|grade| Value::String(grade.to_string()))
        .collect();
    Ok(object(vec![
        (
            "source_revision",
            Value::String(source_revision.to_string()),
        ),
        (
            "diagnostics_schema_version",
            Value::String("1.2".to_string()),
        ),
        ("registry_version", Value::String(registry.version.clone())),
        ("diagnostics", Value::Array(projected)),
        ("remediation_grades", Value::Array(grades)),
    ]))
}

pub fn tir_validate_canonicalize(
    tir_node: &N,
    source_revision: &str,
    producer: &str,
    producer_version: &str,
) -> Result<Value, AgentErr> {
    let tir_value = tir_node.to_value();
    let canonical = canonical_json(&tir_value)
        .map_err(|_| canonical_tir_error(vec!["TIR object cannot be canonicalized".to_string()]))?;
    if canonical.as_slice() != tir_node.raw.as_bytes() {
        return Err(canonical_tir_error(vec![
            "TIR object is not in canonical form".to_string(),
        ]));
    }
    let errors = validate_document(&tir_value);
    if !errors.is_empty() {
        let violations: Vec<String> = errors
            .iter()
            .map(|error| format!("{} {}: {}", error.code.as_str(), error.path, error.message))
            .collect();
        return Err(canonical_tir_error(violations));
    }
    let digest = tir_hash_record(&tir_value).map_err(|_| AgentErr::internal("tir-hash"))?;
    let provenance = object(vec![
        ("producer", Value::String(producer.to_string())),
        (
            "producer_version",
            Value::String(producer_version.to_string()),
        ),
        (
            "source_revision",
            Value::String(source_revision.to_string()),
        ),
    ]);
    Ok(object(vec![
        (
            "tir_schema_version",
            Value::String(TIR_SCHEMA_VERSION.to_string()),
        ),
        (
            "canonical_form_version",
            Value::String(CANONICAL_FORM_VERSION.to_string()),
        ),
        (
            "source_revision",
            Value::String(source_revision.to_string()),
        ),
        ("tir_hash", digest.to_value()),
        ("canonical_tir", tir_value),
        ("provenance", provenance),
    ]))
}

pub fn translator_report() -> Value {
    object(vec![
        ("supported", Value::Bool(false)),
        (
            "reason",
            Value::String(
                "translator bridge is not enabled in themis-agent v1: report records are not exposed through this build"
                    .to_string(),
            ),
        ),
        ("report", Value::Null),
    ])
}

pub fn runtime_state_trace() -> Value {
    object(vec![
        ("supported", Value::Bool(false)),
        (
            "reason",
            Value::String(
                "runtime bridge is not enabled in themis-agent v1: runtime traces are not exposed through this build"
                    .to_string(),
            ),
        ),
        ("trace", Value::Null),
    ])
}

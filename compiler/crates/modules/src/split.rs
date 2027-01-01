// SPDX-License-Identifier: Apache-2.0

//! Per-module TIR emission (stage 2b prototype).
//!
//! The workspace driver still type checks the linked merged module (stage 2a
//! checks the exported interfaces and the linker's visibility rules). For
//! per-module TIR emission this module splits the merged TIR document along
//! the deterministic link prefixes:
//!
//! - each non-entry module keeps its own functions/declarations, with linked
//!   names restored to their source names;
//! - direct calls that cross a module edge become `dispatch_external` against
//!   the provider's exported function contract;
//! - every module gains `module.imports` with the provider interface hash and
//!   the referenced exported-function contracts;
//! - the export table of every module is rebuilt from its extracted interface.
//!
//! This is a bridge to the separate-object/link stage: type checking still
//! uses the merged module, and the first increment only supports modules whose
//! exported surface is functions (no exported constants, capabilities,
//! records, enums or traits). Those cases are rejected with
//! `MOD-ERR-UNSUPPORTED` instead of producing an unsound split. Documents are
//! emitted with the additive TIR 0.0.10 tuple; V1 merged lowering stays on
//! 0.0.9.

use std::collections::{BTreeMap, BTreeSet};

use themis_parser::Diagnostic;
use themis_tir::Value;

use crate::diag::{diagnostic, file_span};
use crate::graph::LinkedWorkspace;
use crate::interface::ExportKind;

/// Adapter TIR tuple for documents with `module.imports` / external refs.
const TIR_SCHEMA_0_10: &str = "0.0.10";
const ABI_PROFILE_VERSION: &str = "0.0.1";

#[derive(Debug, Clone)]
pub struct ModuleTirSet {
    pub entry_id: String,
    /// Reachable module IDs in deterministic dependency order.
    pub order: Vec<String>,
    pub documents: BTreeMap<String, Value>,
    /// Canonical JCS JSON per module (single line, no trailing newline).
    pub json: BTreeMap<String, String>,
}

fn unsupported(display: &str, message: String) -> Vec<Diagnostic> {
    vec![diagnostic(
        "MOD-ERR-UNSUPPORTED",
        &file_span(display),
        vec!["a module graph representable in per-module TIR 0.0.10".to_string()],
        message,
        vec![
            "per-module TIR emission currently supports exported functions only; constants, capabilities, exported records/enums, traits, impls, conversion relations and cross-module function values are rejected until the following stage"
                .to_string(),
        ],
        Vec::new(),
    )]
}

pub fn split_per_module_tir(
    linked: &LinkedWorkspace,
    merged_tir: &Value,
) -> Result<ModuleTirSet, Vec<Diagnostic>> {
    let Some(merged_module) = merged_tir.get("module") else {
        return Err(unsupported(
            "themis.workspace",
            "merged TIR has no module object".to_string(),
        ));
    };
    let entry_id = linked.entry_id.clone();
    let modules = &linked.modules;
    let entry_module_display = linked
        .displays
        .get(&entry_id)
        .cloned()
        .unwrap_or_else(|| entry_id.clone());

    // Export surface restriction for this increment.
    for id in &linked.order {
        let interface = &linked.interfaces[id];
        if interface.type_exports().next().is_some() {
            return Err(unsupported(
                &linked.displays[id],
                format!("module `{}` exports a record or enum type", id),
            ));
        }
        for export in interface.value_exports() {
            if export.kind != ExportKind::Fn {
                return Err(unsupported(
                    &linked.displays[id],
                    format!(
                        "module `{}` exports {} `{}`",
                        id,
                        export.kind.as_str(),
                        export.name
                    ),
                ));
            }
        }
    }

    // Link-prefix map: linked name -> (owner module, source name).
    let mut mangled: BTreeMap<String, (String, String)> = BTreeMap::new();
    for id in &linked.order {
        let Some(prefix) = linked.prefixes.get(id) else {
            continue;
        };
        if prefix.is_empty() {
            continue;
        }
        let facts = &linked.facts[id];
        for name in facts.values.iter().chain(facts.types.iter()) {
            mangled.insert(format!("{}{}", prefix, name), (id.clone(), name.clone()));
        }
    }

    let entry_facts = &linked.facts[&entry_id];
    let entry_names: BTreeSet<String> = entry_facts
        .values
        .iter()
        .chain(entry_facts.types.iter())
        .cloned()
        .collect();

    let merged_functions: Vec<&Value> = merged_module
        .get("functions")
        .and_then(Value::as_array)
        .map(|items| items.iter().collect())
        .unwrap_or_default();
    let merged_declarations: Vec<&Value> = merged_module
        .get("declarations")
        .and_then(Value::as_array)
        .map(|items| items.iter().collect())
        .unwrap_or_default();

    let owner_for_name = |name: &str| -> Option<String> {
        if let Some((owner, _)) = mangled.get(name) {
            return Some(owner.clone());
        }
        if entry_names.contains(name) {
            return Some(entry_id.clone());
        }
        None
    };

    // Traits/impls and function values are outside this increment: they can
    // carry method names that the merged link intentionally does not mangle.
    for declaration in &merged_declarations {
        let kind = declaration.get("kind").and_then(Value::as_str);
        if matches!(kind, Some("trait" | "impl")) {
            return Err(unsupported(
                &entry_module_display,
                format!("merged TIR contains a declaration of kind `{}`", kind.unwrap_or("")),
            ));
        }
    }
    // TIR function objects have no `name` field: ownership and source names
    // come from the `fn` declarations keyed by function_id.
    let mut fn_owner: BTreeMap<String, String> = BTreeMap::new();
    let mut fn_name: BTreeMap<String, String> = BTreeMap::new();
    for declaration in &merged_declarations {
        if declaration.get("kind").and_then(Value::as_str) != Some("fn") {
            continue;
        }
        let Some(id) = declaration.get("function_id").and_then(Value::as_str) else {
            continue;
        };
        let name = declaration.get("name").and_then(Value::as_str).unwrap_or("");
        let Some(owner) = owner_for_name(name) else {
            return Err(unsupported(
                &entry_module_display,
                format!("cannot attribute fn declaration `{}` ({}) to a module", name, id),
            ));
        };
        fn_owner.insert(id.to_string(), owner);
        fn_name.insert(
            id.to_string(),
            mangled.get(name).map(|(_, orig)| orig.clone()).unwrap_or_else(|| name.to_string()),
        );
    }
    for function in &merged_functions {
        let id = function.get("id").and_then(Value::as_str).unwrap_or("");
        if !fn_owner.contains_key(id) {
            return Err(unsupported(
                &entry_module_display,
                format!(
                    "cannot attribute function {} to a module; trait impl methods are not yet supported",
                    id
                ),
            ));
        }
    }

    let mut symbol_owner: BTreeMap<String, String> = BTreeMap::new();
    for function in &merged_functions {
        if let (Some(id), Some(symbol)) = (
            function.get("id").and_then(Value::as_str),
            function.get("symbol_id").and_then(Value::as_str),
        ) {
            if let Some(owner) = fn_owner.get(id) {
                symbol_owner.insert(symbol.to_string(), owner.clone());
            }
        }
    }
    for declaration in &merged_declarations {
        if let (Some(name), Some(symbol)) = (
            declaration.get("name").and_then(Value::as_str),
            declaration.get("symbol_id").and_then(Value::as_str),
        ) {
            if let Some(owner) = owner_for_name(name) {
                symbol_owner.insert(symbol.to_string(), owner);
            }
        }
    }
    // Specialization identity -> defining module (generic calls).
    let mut spec_owner: BTreeMap<String, String> = BTreeMap::new();
    if let Some(specs) = merged_module
        .get("metadata")
        .and_then(|metadata| metadata.get("specializations"))
        .and_then(Value::as_array)
    {
        for spec in specs {
            if let (Some(identity), Some(symbol)) = (
                spec.get("identity").and_then(Value::as_str),
                spec.get("symbol_id").and_then(Value::as_str),
            ) {
                if let Some(owner) = symbol_owner.get(symbol) {
                    spec_owner.insert(identity.to_string(), owner.clone());
                }
            }
        }
    }

    let ctx = Ctx {
        linked,
        entry_id: entry_id.clone(),
        mangled,
        fn_owner,
        fn_name,
        symbol_owner,
        spec_owner,
    };

    // Pass 1: per-module functions/declarations and export tables.
    let mut functions_by_module: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut declarations_by_module: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut exports_by_module: BTreeMap<String, Value> = BTreeMap::new();
    let mut fn_signatures: BTreeMap<String, BTreeMap<String, (Value, Value)>> = BTreeMap::new();
    for target in &linked.order {
        let mut functions: Vec<Value> = Vec::new();
        let mut signatures: BTreeMap<String, (Value, Value)> = BTreeMap::new();
        for function in &merged_functions {
            let id = function.get("id").and_then(Value::as_str).unwrap_or("");
            if ctx.fn_owner.get(id).map(String::as_str) != Some(target.as_str()) {
                continue;
            }
            let rewritten = ctx
                .rewrite_function(function, target)
                .map_err(|message| unsupported(&linked.displays[target], message))?;
            let name = ctx.fn_name.get(id).cloned().unwrap_or_default();
            let signature = rewritten.get("signature").cloned().unwrap_or(Value::Null);
            let effects = rewritten
                .get("effects")
                .cloned()
                .unwrap_or(Value::Array(Vec::new()));
            signatures.insert(name, (signature, effects));
            functions.push(rewritten);
        }
        let mut declarations: Vec<Value> = Vec::new();
        for declaration in &merged_declarations {
            let name = declaration.get("name").and_then(Value::as_str).unwrap_or("");
            if ctx.owner_for_name(name).as_deref() != Some(target.as_str()) {
                continue;
            }
            let rewritten = ctx
                .rewrite_declaration(declaration, target)
                .map_err(|message| unsupported(&linked.displays[target], message))?;
            declarations.push(rewritten);
        }
        // Export table from the extracted interface and the rewritten function
        // header signature.
        let interface = &linked.interfaces[target];
        let mut exports: Vec<Value> = Vec::new();
        for export in interface.value_exports() {
            let Some((signature, _)) = signatures.get(&export.name) else {
                return Err(unsupported(
                    &linked.displays[target],
                    format!(
                        "exported fn `{}` has no matching function in the split TIR",
                        export.name
                    ),
                ));
            };
            let Some(declaration) = declarations.iter().find(|declaration| {
                declaration.get("kind").and_then(Value::as_str) == Some("fn")
                    && declaration.get("name").and_then(Value::as_str)
                        == Some(export.name.as_str())
            }) else {
                return Err(unsupported(
                    &linked.displays[target],
                    format!("exported fn `{}` is missing from the split declarations", export.name),
                ));
            };
            let symbol_id = declaration
                .get("symbol_id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if !functions.iter().any(|function| {
                function.get("symbol_id").and_then(Value::as_str) == Some(symbol_id.as_str())
            }) {
                return Err(unsupported(
                    &linked.displays[target],
                    format!("exported fn `{}` has no function body in the split TIR", export.name),
                ));
            }
            exports.push(object(vec![
                ("version", Value::Int(export.version)),
                ("kind", string("fn")),
                ("symbol_id", string(&symbol_id)),
                ("export_name", string(&export.name)),
                ("signature", signature.clone()),
            ]));
        }
        exports.sort_by(|left, right| {
            let left_name = left.get("export_name").and_then(Value::as_str).unwrap_or("");
            let right_name = right.get("export_name").and_then(Value::as_str).unwrap_or("");
            left_name.cmp(right_name)
        });
        exports_by_module.insert(target.clone(), Value::Array(exports));
        functions_by_module.insert(target.clone(), functions);
        declarations_by_module.insert(target.clone(), declarations);
        fn_signatures.insert(target.clone(), signatures);
    }

    // Pass 2: documents with import contracts, external calls and metadata.
    let mut documents: BTreeMap<String, Value> = BTreeMap::new();
    let mut json: BTreeMap<String, String> = BTreeMap::new();
    for target in &linked.order {
        let interface = &linked.interfaces[target];
        let mut imports: Vec<Value> = Vec::new();
        for (provider_id, provider_hash) in &interface.imports {
            let provider_interface = linked.interfaces.get(provider_id).ok_or_else(|| {
                unsupported(
                    &linked.displays[target],
                    format!("missing provider interface for `{}`", provider_id),
                )
            })?;
            let provider_signatures = fn_signatures.get(provider_id).cloned().unwrap_or_default();
            let mut contract_exports: Vec<Value> = Vec::new();
            for export in provider_interface.value_exports() {
                let Some((signature, effects)) = provider_signatures.get(&export.name) else {
                    return Err(unsupported(
                        &linked.displays[target],
                        format!(
                            "provider `{}` export `{}` has no per-module function signature",
                            provider_id, export.name
                        ),
                    ));
                };
                contract_exports.push(object(vec![
                    ("kind", string("fn")),
                    ("export_name", string(&export.name)),
                    ("export_version", Value::Int(export.version)),
                    ("signature", signature.clone()),
                    ("effects", effects.clone()),
                ]));
            }
            imports.push(object(vec![
                ("module_id", string(provider_id)),
                ("interface_hash", provider_hash.to_value()),
                ("abi_profile_version", string(ABI_PROFILE_VERSION)),
                ("exports", Value::Array(contract_exports)),
            ]));
        }
        imports.sort_by(|left, right| {
            let left_id = left.get("module_id").and_then(Value::as_str).unwrap_or("");
            let right_id = right.get("module_id").and_then(Value::as_str).unwrap_or("");
            left_id.cmp(right_id)
        });

        let source_module = &modules[target];
        let module_id = themis_parser::string_literal_value(&source_module.id.name);
        let module_name = source_module.name.name.clone();
        let generation_id = source_module.generation.name.clone();
        let source_revision = format!(
            "sha256:{}",
            themis_tir::sha256_hex(
                themis_parser::canonical_text(source_module).as_bytes()
            )
        );

        // Metadata specializations owned by this module.
        let mut metadata = merged_module
            .get("metadata")
            .cloned()
            .unwrap_or(Value::Null);
        if let Value::Object(map) = &mut metadata {
            if let Some(Value::Array(specs)) = map.get("specializations") {
                let mut filtered = Vec::new();
                for spec in specs {
                    let symbol = spec.get("symbol_id").and_then(Value::as_str).unwrap_or("");
                    if ctx.symbol_owner.get(symbol).map(String::as_str) == Some(target.as_str()) {
                        filtered.push(
                            ctx.rewrite_value(spec, target)
                                .map_err(|message| unsupported(&linked.displays[target], message))?,
                        );
                    }
                }
                map.insert("specializations".to_string(), Value::Array(filtered));
            }
        }

        // Runtime checks owned by this module's functions.
        let mut runtime_checks: Vec<Value> = Vec::new();
        if let Some(checks) = merged_module.get("runtime_checks").and_then(Value::as_array) {
            for check in checks {
                let function = check
                    .get("program_point")
                    .and_then(|point| point.get("function"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if ctx.fn_owner.get(function).map(String::as_str) == Some(target.as_str()) {
                    runtime_checks.push(
                        ctx.rewrite_value(check, target)
                            .map_err(|message| unsupported(&linked.displays[target], message))?,
                    );
                }
            }
        }
        if merged_module
            .get("conversion_relations")
            .and_then(Value::as_array)
            .map(|items| !items.is_empty())
            .unwrap_or(false)
        {
            return Err(unsupported(
                &linked.displays[target],
                format!("module `{}` uses conversion relations", target),
            ));
        }

        let mut module_pairs = vec![
            ("module_id", string(&module_id)),
            ("generation_id", string(&generation_id)),
            ("module_name", string(&module_name)),
            ("aliasing", string("tree_borrows")),
            (
                "export_table",
                object(vec![
                    ("schema_version", string(TIR_SCHEMA_0_10)),
                    (
                        "exports",
                        exports_by_module.get(target).cloned().unwrap_or(Value::Array(Vec::new())),
                    ),
                ]),
            ),
            (
                "declarations",
                Value::Array(declarations_by_module.get(target).cloned().unwrap_or_default()),
            ),
            ("metadata", metadata),
            (
                "functions",
                Value::Array(functions_by_module.get(target).cloned().unwrap_or_default()),
            ),
        ];
        if let Some(termination) = source_module.termination {
            module_pairs.push(("termination", string(termination.as_str())));
        }
        let has_low_level = source_module
            .items
            .iter()
            .any(|item| matches!(item, themis_parser::Item::LowLevel { .. }));
        if has_low_level {
            module_pairs.push(("low_level", Value::Bool(true)));
        }
        if !runtime_checks.is_empty() {
            module_pairs.push(("runtime_checks", Value::Array(runtime_checks)));
        }
        if !imports.is_empty() {
            module_pairs.push(("imports", Value::Array(imports)));
        }
        let document = object(vec![
            ("tir_schema_version", string(TIR_SCHEMA_0_10)),
            ("canonical_form_version", string(TIR_SCHEMA_0_10)),
            ("source_revision", string(&source_revision)),
            ("module", object(module_pairs)),
        ]);
        let errors = themis_tir::validate_document(&document);
        if let Some(first) = errors.first() {
            return Err(unsupported(
                &linked.displays[target],
                format!(
                    "per-module TIR for `{}` failed validation: {} {}: {}",
                    target,
                    first.code.as_str(),
                    first.path,
                    first.message
                ),
            ));
        }
        let record_json = String::from_utf8(themis_tir::canonical_json(&document).unwrap_or_default())
            .unwrap_or_default();
        documents.insert(target.clone(), document);
        json.insert(target.clone(), record_json);
    }

    Ok(ModuleTirSet {
        entry_id,
        order: linked.order.clone(),
        documents,
        json,
    })
}

struct Ctx<'a> {
    linked: &'a LinkedWorkspace,
    entry_id: String,
    mangled: BTreeMap<String, (String, String)>,
    fn_owner: BTreeMap<String, String>,
    fn_name: BTreeMap<String, String>,
    symbol_owner: BTreeMap<String, String>,
    spec_owner: BTreeMap<String, String>,
}

impl<'a> Ctx<'a> {
    fn owner_for_name(&self, name: &str) -> Option<String> {
        if let Some((owner, _)) = self.mangled.get(name) {
            return Some(owner.clone());
        }
        self.linked
            .facts
            .get(&self.entry_id)
            .filter(|facts| facts.values.contains(name) || facts.types.contains(name))
            .map(|_| self.entry_id.clone())
    }

    fn local_name(&self, name: &str, target: &str) -> Result<String, String> {
        match self.mangled.get(name) {
            Some((owner, original)) if owner == target => Ok(original.clone()),
            Some((owner, _)) if owner != target => Err(format!(
                "TIR for `{}` references linked name `{}` owned by `{}`; cross-module named types/values are not supported by per-module TIR emission yet",
                target, name, owner
            )),
            _ => Ok(name.to_string()),
        }
    }

    fn export_version(&self, owner: &str, name: &str) -> Option<i64> {
        self.linked
            .interfaces
            .get(owner)
            .and_then(|interface| interface.export_value(name))
            .filter(|export| export.kind == ExportKind::Fn)
            .map(|export| export.version)
    }

    fn rewrite_function(&self, function: &Value, target: &str) -> Result<Value, String> {
        let Some(map) = function.as_object() else {
            return Ok(function.clone());
        };
        let mut out = BTreeMap::new();
        for (key, value) in map {
            match key.as_str() {
                "display_name" => {
                    let name = value.as_str().unwrap_or("");
                    let display = self.local_name(name, target).unwrap_or_else(|_| name.to_string());
                    out.insert(key.clone(), string(&display));
                }
                "symbol_id" => {
                    out.insert(key.clone(), value.clone());
                }
                _ => {
                    out.insert(key.clone(), self.rewrite_value(value, target)?);
                }
            }
        }
        Ok(Value::Object(out))
    }

    fn rewrite_declaration(&self, declaration: &Value, target: &str) -> Result<Value, String> {
        let Some(map) = declaration.as_object() else {
            return Ok(declaration.clone());
        };
        let kind = map.get("kind").and_then(Value::as_str).unwrap_or("");
        let mut out = BTreeMap::new();
        for (key, value) in map {
            match (kind, key.as_str()) {
                (_, "name") => {
                    let name = value.as_str().unwrap_or("");
                    out.insert(key.clone(), string(&self.local_name(name, target)?));
                }
                ("grant", "capability") => {
                    let name = value.as_str().unwrap_or("");
                    out.insert(key.clone(), string(&self.local_name(name, target)?));
                }
                (_, "symbol_id") => {
                    out.insert(key.clone(), value.clone());
                }
                ("enum", "variants") => {
                    let mut variants = Vec::new();
                    if let Some(items) = value.as_array() {
                        for variant in items {
                            let mut vout = BTreeMap::new();
                            if let Some(vmap) = variant.as_object() {
                                for (vkey, vvalue) in vmap {
                                    if vkey == "name" {
                                        let name = vvalue.as_str().unwrap_or("");
                                        vout.insert(
                                            vkey.clone(),
                                            string(&self.local_name(name, target)?),
                                        );
                                    } else {
                                        vout.insert(
                                            vkey.clone(),
                                            self.rewrite_value(vvalue, target)?,
                                        );
                                    }
                                }
                            }
                            variants.push(Value::Object(vout));
                        }
                    }
                    out.insert(key.clone(), Value::Array(variants));
                }
                _ => {
                    // Declarations may carry per-item `name` keys that are
                    // field/method/variant names (not linked names); they are
                    // left untouched by `rewrite_value`.
                    out.insert(key.clone(), self.rewrite_value(value, target)?);
                }
            }
        }
        Ok(Value::Object(out))
    }

    fn rewrite_value(&self, value: &Value, target: &str) -> Result<Value, String> {
        match value {
            Value::Array(items) => {
                let mut out = Vec::new();
                for item in items {
                    out.push(self.rewrite_value(item, target)?);
                }
                Ok(Value::Array(out))
            }
            Value::Object(map) => {
                if is_type_object(map) {
                    return self.rewrite_type(map, target);
                }
                if !map.contains_key("kind") && !map.contains_key("id") {
                    // Generic object (patterns, metadata, spec entries).
                    let mut out = BTreeMap::new();
                    for (key, child) in map {
                        if (key == "variant" || key == "enum") && child.as_str().is_some() {
                            let name = child.as_str().unwrap_or("");
                            out.insert(key.clone(), string(&self.local_name(name, target)?));
                        } else {
                            out.insert(key.clone(), self.rewrite_value(child, target)?);
                        }
                    }
                    return Ok(Value::Object(out));
                }
                let kind = map.get("kind").and_then(Value::as_str).unwrap_or("");
                match kind {
                    "call" => self.rewrite_call(map, target),
                    "dispatch" => {
                        let mut out = BTreeMap::new();
                        for (key, child) in map {
                            if key == "callee" {
                                let name = child.as_str().unwrap_or("");
                                out.insert(key.clone(), string(&self.local_name(name, target)?));
                            } else {
                                out.insert(key.clone(), self.rewrite_value(child, target)?);
                            }
                        }
                        Ok(Value::Object(out))
                    }
                    "variant" => {
                        let mut out = BTreeMap::new();
                        for (key, child) in map {
                            if key == "enum" || key == "variant" {
                                let name = child.as_str().unwrap_or("");
                                out.insert(key.clone(), string(&self.local_name(name, target)?));
                            } else {
                                out.insert(key.clone(), self.rewrite_value(child, target)?);
                            }
                        }
                        Ok(Value::Object(out))
                    }
                    "fn_ref" => {
                        if let Some(symbol) = map.get("symbol").and_then(Value::as_str) {
                            if let Some(owner) = self.symbol_owner.get(symbol) {
                                if owner != target {
                                    return Err(format!(
                                        "cross-module function reference `{}` (owned by `{}`) is not supported yet",
                                        symbol, owner
                                    ));
                                }
                            }
                        }
                        let mut out = BTreeMap::new();
                        for (key, child) in map {
                            out.insert(key.clone(), self.rewrite_value(child, target)?);
                        }
                        Ok(Value::Object(out))
                    }
                    _ => {
                        let mut out = BTreeMap::new();
                        for (key, child) in map {
                            if (key == "variant" || key == "enum") && child.as_str().is_some() {
                                let name = child.as_str().unwrap_or("");
                                out.insert(key.clone(), string(&self.local_name(name, target)?));
                            } else {
                                out.insert(key.clone(), self.rewrite_value(child, target)?);
                            }
                        }
                        Ok(Value::Object(out))
                    }
                }
            }
            _ => Ok(value.clone()),
        }
    }

    fn rewrite_call(
        &self,
        map: &BTreeMap<String, Value>,
        target: &str,
    ) -> Result<Value, String> {
        let callee = map.get("callee").and_then(Value::as_str).unwrap_or("");
        let owner = self.fn_owner.get(callee).cloned().or_else(|| {
            self.spec_owner.get(callee).cloned()
        });
        let Some(owner) = owner else {
            return Err(format!(
                "TIR call target `{}` cannot be attributed to a module",
                callee
            ));
        };
        let id = map.get("id").cloned().unwrap_or(Value::Null);
        let arguments = map
            .get("arguments")
            .map(|value| self.rewrite_value(value, target))
            .transpose()?
            .unwrap_or(Value::Array(Vec::new()));
        let ty = map
            .get("type")
            .map(|value| self.rewrite_value(value, target))
            .transpose()?
            .unwrap_or(Value::Null);
        if owner == target {
            return Ok(object(vec![
                ("kind", string("call")),
                ("id", id),
                ("callee", string(callee)),
                ("arguments", arguments),
                ("type", ty),
            ]));
        }
        let export_name = self
            .fn_name
            .get(callee)
            .cloned()
            .ok_or_else(|| format!("cross-module call target `{}` has no source name", callee))?;
        let Some(version) = self.export_version(&owner, &export_name) else {
            return Err(format!(
                "cross-module call target `{}` is not an exported function of `{}`",
                export_name, owner
            ));
        };
        Ok(object(vec![
            ("kind", string("dispatch_external")),
            ("id", id),
            ("module_id", string(&owner)),
            ("export_name", string(&export_name)),
            ("export_version", Value::Int(version)),
            ("arguments", arguments),
            ("type", ty),
        ]))
    }

    fn rewrite_type(
        &self,
        map: &BTreeMap<String, Value>,
        target: &str,
    ) -> Result<Value, String> {
        let kind = map.get("kind").and_then(Value::as_str).unwrap_or("");
        let mut out = BTreeMap::new();
        match kind {
            "enum" => {
                for (key, child) in map {
                    match key.as_str() {
                        "name" => {
                            out.insert(
                                key.clone(),
                                string(&self.local_name(child.as_str().unwrap_or(""), target)?),
                            );
                        }
                        "args" => {
                            out.insert(key.clone(), self.rewrite_value(child, target)?);
                        }
                        _ => {
                            out.insert(key.clone(), child.clone());
                        }
                    }
                }
            }
            "record" => {
                for (key, child) in map {
                    match key.as_str() {
                        "name" if child.as_str().is_some() => {
                            out.insert(
                                key.clone(),
                                string(&self.local_name(child.as_str().unwrap_or(""), target)?),
                            );
                        }
                        "args" | "fields" => {
                            out.insert(key.clone(), self.rewrite_value(child, target)?);
                        }
                        _ => {
                            out.insert(key.clone(), child.clone());
                        }
                    }
                }
            }
            "capability" => {
                if map.contains_key("module_id") {
                    return Err(format!(
                        "external capability type `{}` is not supported by per-module TIR emission yet",
                        map.get("name").and_then(Value::as_str).unwrap_or("")
                    ));
                }
                for (key, child) in map {
                    if key == "name" {
                        out.insert(
                            key.clone(),
                            string(&self.local_name(child.as_str().unwrap_or(""), target)?),
                        );
                    } else {
                        out.insert(key.clone(), child.clone());
                    }
                }
            }
            "result" => {
                out.insert("kind".to_string(), string("result"));
                for key in ["ok", "error"] {
                    if let Some(child) = map.get(key) {
                        out.insert(key.to_string(), self.rewrite_value(child, target)?);
                    }
                }
            }
            "option" => {
                out.insert("kind".to_string(), string("option"));
                if let Some(child) = map.get("element") {
                    out.insert("element".to_string(), self.rewrite_value(child, target)?);
                }
            }
            "tuple" => {
                out.insert("kind".to_string(), string("tuple"));
                if let Some(child) = map.get("elements") {
                    out.insert("elements".to_string(), self.rewrite_value(child, target)?);
                }
            }
            "array" => {
                out.insert("kind".to_string(), string("array"));
                if let Some(child) = map.get("element") {
                    out.insert("element".to_string(), self.rewrite_value(child, target)?);
                }
                if let Some(size) = map.get("size") {
                    out.insert("size".to_string(), size.clone());
                }
            }
            "slice" | "linear" | "atomic" => {
                out.insert("kind".to_string(), string(kind));
                if let Some(child) = map.get("element") {
                    out.insert("element".to_string(), self.rewrite_value(child, target)?);
                }
            }
            "borrow" => {
                out.insert("kind".to_string(), string("borrow"));
                for key in ["region", "mutable"] {
                    if let Some(child) = map.get(key) {
                        out.insert(key.to_string(), child.clone());
                    }
                }
                if let Some(child) = map.get("target") {
                    out.insert("target".to_string(), self.rewrite_value(child, target)?);
                }
            }
            "fn" => {
                out.insert("kind".to_string(), string("fn"));
                for key in ["params", "result", "dependent"] {
                    if let Some(child) = map.get(key) {
                        out.insert(key.to_string(), self.rewrite_value(child, target)?);
                    }
                }
            }
            "param" => {
                out.insert("kind".to_string(), string("param"));
                if let Some(child) = map.get("name") {
                    out.insert("name".to_string(), child.clone());
                }
            }
            _ => {
                // Scalar type kinds carry only `kind`.
                out.insert("kind".to_string(), string(kind));
            }
        }
        Ok(Value::Object(out))
    }
}

fn is_type_object(map: &BTreeMap<String, Value>) -> bool {
    let Some(kind) = map.get("kind").and_then(Value::as_str) else {
        return false;
    };
    const TYPE_KINDS: [&str; 22] = [
        "i64",
        "bool",
        "unit",
        "f64",
        "text",
        "bytes",
        "allocator",
        "region",
        "arena",
        "capability",
        "result",
        "option",
        "record",
        "enum",
        "tuple",
        "array",
        "slice",
        "linear",
        "atomic",
        "borrow",
        "fn",
        "param",
    ];
    if !TYPE_KINDS.contains(&kind) {
        return false;
    }
    // Instructions carry an `id`; declarations carry `symbol_id` or
    // `function_id`; type objects carry neither.
    !map.contains_key("id") && !map.contains_key("symbol_id") && !map.contains_key("function_id")
}

fn object(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in pairs {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

fn string(value: &str) -> Value {
    Value::String(value.to_string())
}

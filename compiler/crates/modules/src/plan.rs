// SPDX-License-Identifier: Apache-2.0

//! Build plan record and link verifier for the per-module TIR/object bridge
//! (stage 2c prototype).
//!
//! `themis.build_plan.v1` is a canonical JSON summary of the resolved graph:
//! entry module, ABI/target/TIR pins, link order and one entry per module with
//! its source path, interface hash and direct imports. It is deterministic and
//! independent of file order and import declaration order.
//!
//! The link verifier re-checks the per-module TIR set against the extracted
//! provider interfaces: each `module.imports` hash and contract must equal the
//! provider interface, each export table must equal the module's own exported
//! functions, the entry module must export `themis_main` and no other module
//! may. It fails closed before any object is linked.

use std::collections::BTreeMap;

use themis_parser::Diagnostic;
use themis_tir::Value;

use crate::diag::{diagnostic, file_span, sort_diagnostics};
use crate::graph::LinkedWorkspace;
use crate::interface::{InterfaceHash, ABI_PROFILE_VERSION, TARGET_TRIPLE};
use crate::split::ModuleTirSet;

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

fn array(items: Vec<Value>) -> Value {
    Value::Array(items)
}

/// Deterministic `themis.build_plan.v1` record.
pub fn build_plan_value(linked: &LinkedWorkspace) -> Value {
    let mut modules: Vec<Value> = Vec::new();
    for (module_id, interface) in &linked.interfaces {
        let imports: Vec<Value> = interface
            .imports
            .iter()
            .map(|(provider, hash)| {
                object(vec![
                    ("module_id", string(provider)),
                    ("interface_hash", hash.to_value()),
                ])
            })
            .collect();
        let direct_imports: Vec<Value> = interface
            .imports
            .iter()
            .map(|(provider, _)| string(provider))
            .collect();
        modules.push(object(vec![
            ("module_id", string(module_id)),
            (
                "source",
                string(
                    linked
                        .displays
                        .get(module_id)
                        .map(String::as_str)
                        .unwrap_or(module_id.as_str()),
                ),
            ),
            ("interface_hash", interface.hash.to_value()),
            ("imports", array(imports)),
            ("direct_imports", array(direct_imports)),
        ]));
    }
    object(vec![
        ("schema_version", string("themis.build_plan.v1")),
        ("entry_module", string(&linked.entry_id)),
        ("abi_profile_version", string(ABI_PROFILE_VERSION)),
        ("target_triple", string(TARGET_TRIPLE)),
        ("tir_schema_version", string("0.0.10")),
        (
            "link_order",
            array(linked.order.iter().map(|id| string(id)).collect()),
        ),
        ("modules", array(modules)),
    ])
}

/// Canonical JCS JSON of the build plan (single line, no trailing newline).
pub fn build_plan_json(linked: &LinkedWorkspace) -> String {
    let value = build_plan_value(linked);
    String::from_utf8(themis_tir::canonical_json(&value).unwrap_or_default()).unwrap_or_default()
}

fn mismatch(display: &str, actual: String, constraint: &str) -> Diagnostic {
    diagnostic(
        "MOD-ERR-INTERFACE-MISMATCH",
        &file_span(display),
        vec!["per-module TIR consistent with the extracted provider interfaces".to_string()],
        actual,
        vec![constraint.to_string()],
        Vec::new(),
    )
}

fn function_signature(module: &Value, export_name: &str) -> Option<Value> {
    let declarations = module.get("declarations").and_then(Value::as_array)?;
    let function_id = declarations.iter().find_map(|declaration| {
        if declaration.get("kind").and_then(Value::as_str) == Some("fn")
            && declaration.get("name").and_then(Value::as_str) == Some(export_name)
        {
            declaration.get("function_id").and_then(Value::as_str)
        } else {
            None
        }
    })?;
    let functions = module.get("functions").and_then(Value::as_array)?;
    functions.iter().find_map(|function| {
        if function.get("id").and_then(Value::as_str) == Some(function_id) {
            function.get("signature").cloned()
        } else {
            None
        }
    })
}

/// Verify a per-module TIR set against the linked graph's interfaces. Returns
/// sorted diagnostics on the first inconsistencies (all modules are checked;
/// the caller reports them and must not link).
pub fn verify_module_tir_set(
    linked: &LinkedWorkspace,
    set: &ModuleTirSet,
) -> Result<(), Vec<Diagnostic>> {
    let mut diags: Vec<Diagnostic> = Vec::new();
    if set.entry_id != linked.entry_id {
        diags.push(mismatch(
            "themis.build_plan.v1",
            format!(
                "per-module TIR entry `{}` differs from linked entry `{}`",
                set.entry_id, linked.entry_id
            ),
            "the per-module TIR set must be split from the same linked graph",
        ));
    }
    if set.order != linked.order {
        diags.push(mismatch(
            "themis.build_plan.v1",
            format!(
                "per-module TIR order {:?} differs from link order {:?}",
                set.order, linked.order
            ),
            "per-module TIR modules are emitted in deterministic link order",
        ));
    }
    for module_id in &linked.order {
        let display = linked
            .displays
            .get(module_id)
            .map(String::as_str)
            .unwrap_or(module_id.as_str());
        let Some(document) = set.documents.get(module_id) else {
            diags.push(mismatch(
                display,
                format!("per-module TIR for `{}` is missing", module_id),
                "every reachable module must have a per-module TIR document",
            ));
            continue;
        };
        let Some(module) = document.get("module") else {
            diags.push(mismatch(
                display,
                format!("per-module TIR for `{}` has no module object", module_id),
                "a per-module TIR document carries one module object",
            ));
            continue;
        };
        if module.get("module_id").and_then(Value::as_str) != Some(module_id.as_str()) {
            diags.push(mismatch(
                display,
                format!(
                    "per-module TIR module_id {:?} differs from `{}`",
                    module.get("module_id"),
                    module_id
                ),
                "the module object identity must match the module table",
            ));
        }
        let interface = &linked.interfaces[module_id];

        // -- export table equals the module's own exported functions ---------
        let exports = module
            .get("export_table")
            .and_then(|table| table.get("exports"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut export_map: BTreeMap<String, (i64, String)> = BTreeMap::new();
        for export in &exports {
            if export.get("kind").and_then(Value::as_str) != Some("fn") {
                diags.push(mismatch(
                    display,
                    format!(
                        "per-module TIR for `{}` has a non-fn export table entry",
                        module_id
                    ),
                    "the first per-module increment exports functions only",
                ));
                continue;
            }
            let name = export.get("export_name").and_then(Value::as_str).unwrap_or("");
            let version = export.get("version").and_then(Value::as_i64).unwrap_or(0);
            let symbol = export.get("symbol_id").and_then(Value::as_str).unwrap_or("");
            let declared = module
                .get("declarations")
                .and_then(Value::as_array)
                .map(|decls| {
                    decls.iter().any(|decl| {
                        decl.get("kind").and_then(Value::as_str) == Some("fn")
                            && decl.get("name").and_then(Value::as_str) == Some(name)
                            && decl.get("symbol_id").and_then(Value::as_str) == Some(symbol)
                    })
                })
                .unwrap_or(false);
            if !declared {
                diags.push(mismatch(
                    display,
                    format!(
                        "export `{}` in `{}` does not resolve to a matching fn declaration",
                        name, module_id
                    ),
                    "export_table symbol_id must resolve to the exported function declaration",
                ));
            }
            export_map.insert(name.to_string(), (version, symbol.to_string()));
        }
        let mut expected_exports: BTreeMap<String, i64> = BTreeMap::new();
        for export in interface.value_exports() {
            expected_exports.insert(export.name.clone(), export.version);
        }
        if export_map.len() != expected_exports.len()
            || expected_exports.iter().any(|(name, version)| {
                export_map.get(name).map(|(got, _)| got) != Some(version)
            })
        {
            diags.push(mismatch(
                display,
                format!(
                    "export table of `{}` does not equal its extracted interface exports",
                    module_id
                ),
                "the per-module export table is rebuilt from the module interface",
            ));
        }
        let is_entry = module_id == &linked.entry_id;
        let has_main = export_map.contains_key("themis_main");
        if is_entry != has_main {
            diags.push(mismatch(
                display,
                format!(
                    "module `{}` {} export themis_main",
                    module_id,
                    if has_main { "must not" } else { "must" }
                ),
                "exactly the entry module exports the program entry themis_main",
            ));
        }

        // -- imports equal the module's interface imports ---------------------
        let doc_imports = module
            .get("imports")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut doc_import_hashes: BTreeMap<String, String> = BTreeMap::new();
        for import in &doc_imports {
            let Some(provider_id) = import.get("module_id").and_then(Value::as_str) else {
                continue;
            };
            let Some(provider_interface) = linked.interfaces.get(provider_id) else {
                diags.push(mismatch(
                    display,
                    format!(
                        "per-module TIR for `{}` imports undeclared module `{}`",
                        module_id, provider_id
                    ),
                    "every TIR import must be a direct import of the module interface",
                ));
                continue;
            };
            let recorded = import
                .get("interface_hash")
                .cloned()
                .and_then(|value| InterfaceHash::from_value(&value).ok());
            match &recorded {
                Some(hash) if hash == &provider_interface.hash => {}
                _ => {
                    diags.push(mismatch(
                        display,
                        format!(
                            "TIR import contract for `{}` in `{}` does not carry the provider interface hash {}",
                            provider_id, module_id, provider_interface.hash.digest
                        ),
                        "module.imports binds every direct import to the provider interface hash",
                    ));
                }
            }
            if let Some(hash) = &recorded {
                doc_import_hashes.insert(provider_id.to_string(), hash.digest.clone());
            }
            // Contract exports equal the provider interface exports.
            let mut contract: BTreeMap<String, i64> = BTreeMap::new();
            for export in import
                .get("exports")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
            {
                if export.get("kind").and_then(Value::as_str) != Some("fn") {
                    diags.push(mismatch(
                        display,
                        format!(
                            "TIR import contract for `{}` in `{}` carries a non-fn export",
                            provider_id, module_id
                        ),
                        "the first per-module increment imports functions only",
                    ));
                    continue;
                }
                let name = export.get("export_name").and_then(Value::as_str).unwrap_or("");
                let version = export.get("export_version").and_then(Value::as_i64).unwrap_or(0);
                contract.insert(name.to_string(), version);
                let provider_document = set.documents.get(provider_id);
                let provider_signature = provider_document
                    .and_then(|document| document.get("module"))
                    .and_then(|provider| function_signature(provider, name));
                again_if_different(
                    &mut diags,
                    display,
                    &format!(
                        "contract signature for `{}.{}` differs from the provider TIR function signature",
                        provider_id, name
                    ),
                    export.get("signature"),
                    provider_signature.as_ref(),
                );
            }
            let mut expected: BTreeMap<String, i64> = BTreeMap::new();
            for export in provider_interface.value_exports() {
                expected.insert(export.name.clone(), export.version);
            }
            if contract != expected {
                diags.push(mismatch(
                    display,
                    format!(
                        "TIR import contract for `{}` in `{}` does not equal the provider interface exports",
                        provider_id, module_id
                    ),
                    "module.imports exports are copied from the provider interface",
                ));
            }
        }
        let mut expected_imports: BTreeMap<String, String> = BTreeMap::new();
        for (provider, hash) in &interface.imports {
            expected_imports.insert(provider.clone(), hash.digest.clone());
        }
        if doc_import_hashes != expected_imports {
            diags.push(mismatch(
                display,
                format!(
                    "TIR import table of `{}` differs from its interface imports",
                    module_id
                ),
                "module.imports records exactly the direct imports of the module interface",
            ));
        }
    }
    if !diags.is_empty() {
        sort_diagnostics(&mut diags);
        return Err(diags);
    }
    Ok(())
}

fn again_if_different(
    diags: &mut Vec<Diagnostic>,
    display: &str,
    actual: &str,
    contract: Option<&Value>,
    provider: Option<&Value>,
) {
    if let (Some(contract), Some(provider)) = (contract, provider) {
        if contract != provider {
            diags.push(mismatch(
                display,
                actual.to_string(),
                "import contracts copy the provider function signature exactly",
            ));
        }
    }
}

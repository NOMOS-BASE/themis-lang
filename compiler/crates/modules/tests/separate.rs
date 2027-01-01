// SPDX-License-Identifier: Apache-2.0

//! Stage 2c build-plan and link-verifier tests for the per-module TIR bridge.

use std::path::PathBuf;

use themis_modules::{
    build_plan_json, build_plan_value, lower_workspace, split_per_module_tir,
    verify_module_tir_set, ModuleTirSet,
};

fn case_dir(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/imports/cases/positive")
        .join(name)
}

fn split_case(name: &str) -> (ModuleTirSet, themis_modules::LinkedWorkspace) {
    let lower = lower_workspace(&case_dir(name), None);
    assert!(lower.ok, "merged lowering failed: {:?}", lower.diagnostics);
    let linked = lower.linked.expect("linked");
    let merged = lower.tir.expect("merged TIR");
    let set = split_per_module_tir(&linked, &merged).expect("split");
    (set, linked)
}

#[test]
fn build_plan_v1_is_deterministic_and_links_in_topological_order() {
    let (_, linked) = split_case("three_module_chain");
    let first = build_plan_json(&linked);
    let second = build_plan_json(&linked);
    assert_eq!(first, second);
    let value = themis_tir::parse_json_strict(first.as_bytes()).expect("plan parses");
    assert_eq!(
        value.get("schema_version").and_then(themis_tir::Value::as_str),
        Some("themis.build_plan.v1")
    );
    assert_eq!(
        value.get("entry_module").and_then(themis_tir::Value::as_str),
        Some("imports.chain.app")
    );
    assert_eq!(
        value.get("tir_schema_version").and_then(themis_tir::Value::as_str),
        Some("0.0.10")
    );
    let link_order: Vec<&str> = value
        .get("link_order")
        .and_then(themis_tir::Value::as_array)
        .unwrap()
        .iter()
        .filter_map(themis_tir::Value::as_str)
        .collect();
    assert_eq!(
        link_order,
        vec!["imports.chain.base", "imports.chain.middle", "imports.chain.app"]
    );
    let modules = value
        .get("modules")
        .and_then(themis_tir::Value::as_array)
        .unwrap();
    let ids: Vec<&str> = modules
        .iter()
        .filter_map(|module| module.get("module_id").and_then(themis_tir::Value::as_str))
        .collect();
    assert_eq!(ids, vec!["imports.chain.app", "imports.chain.base", "imports.chain.middle"]);
    // Every module entry carries the same interface hash as the linked graph.
    for module in modules {
        let id = module.get("module_id").and_then(themis_tir::Value::as_str).unwrap();
        let digest = module
            .get("interface_hash")
            .and_then(|hash| hash.get("digest"))
            .and_then(themis_tir::Value::as_str)
            .unwrap();
        assert_eq!(digest, linked.interfaces[id].hash.digest);
    }
    // The canonical JSON round-trips and has no trailing newline.
    assert!(!first.ends_with('\n'));
    assert_eq!(build_plan_json(&linked), first);
    let _ = build_plan_value(&linked);
}

#[test]
fn link_verifier_accepts_consistent_per_module_tir() {
    let (set, linked) = split_case("three_module_chain");
    verify_module_tir_set(&linked, &set).expect("consistent set verifies");
    let (set, linked) = split_case("two_module_fn");
    verify_module_tir_set(&linked, &set).expect("consistent set verifies");
}

fn as_object_mut(value: &mut themis_tir::Value) -> Option<&mut std::collections::BTreeMap<String, themis_tir::Value>> {
    match value {
        themis_tir::Value::Object(map) => Some(map),
        _ => None,
    }
}

fn tamper(document: &themis_tir::Value, mutate: impl FnOnce(&mut themis_tir::Value)) -> themis_tir::Value {
    let mut copy = document.clone();
    mutate(&mut copy);
    copy
}

#[test]
fn link_verifier_rejects_interface_hash_and_contract_tampering() {
    let (set, linked) = split_case("three_module_chain");
    let entry = "imports.chain.app";

    // Tampered provider interface hash in the entry module's import table.
    let mut bad = set.clone();
    bad.documents.insert(
        entry.to_string(),
        tamper(&set.documents[entry], |document| {
            if let Some(themis_tir::Value::Object(module)) = as_object_mut(document).and_then(|root| root.get_mut("module")) {
                if let Some(themis_tir::Value::Array(imports)) = module.get_mut("imports") {
                    if let themis_tir::Value::Object(first) = &mut imports[0] {
                        if let Some(themis_tir::Value::Object(hash)) = first.get_mut("interface_hash") {
                            hash.insert(
                                "digest".to_string(),
                                themis_tir::Value::String("0".repeat(64)),
                            );
                        }
                    }
                }
            }
        }),
    );
    let diagnostics = verify_module_tir_set(&linked, &bad).expect_err("hash tamper rejected");
    assert!(
        diagnostics
            .iter()
            .any(|diag| diag.code == "MOD-ERR-INTERFACE-MISMATCH"),
        "{:?}",
        diagnostics
    );

    // Tampered export table: drop the entry module's export.
    let mut bad = set.clone();
    bad.documents.insert(
        entry.to_string(),
        tamper(&set.documents[entry], |document| {
            if let Some(themis_tir::Value::Object(module)) = as_object_mut(document).and_then(|root| root.get_mut("module")) {
                if let Some(themis_tir::Value::Object(table)) = module.get_mut("export_table") {
                    table.insert(
                        "exports".to_string(),
                        themis_tir::Value::Array(Vec::new()),
                    );
                }
            }
        }),
    );
    let diagnostics = verify_module_tir_set(&linked, &bad).expect_err("export tamper rejected");
    assert!(diagnostics.iter().any(|diag| diag.code == "MOD-ERR-INTERFACE-MISMATCH"));

    // A non-entry module claiming themis_main is rejected.
    let middle = "imports.chain.middle";
    let mut bad = set.clone();
    bad.documents.insert(
        middle.to_string(),
        tamper(&set.documents[middle], |document| {
            if let Some(themis_tir::Value::Object(module)) = as_object_mut(document).and_then(|root| root.get_mut("module")) {
                if let Some(themis_tir::Value::Object(table)) = module.get_mut("export_table") {
                    if let Some(themis_tir::Value::Array(exports)) = table.get_mut("exports") {
                        if let themis_tir::Value::Object(first) = &mut exports[0] {
                            first.insert(
                                "export_name".to_string(),
                                themis_tir::Value::String("themis_main".to_string()),
                            );
                        }
                    }
                }
            }
        }),
    );
    let diagnostics = verify_module_tir_set(&linked, &bad).expect_err("entry uniqueness rejected");
    assert!(diagnostics.iter().any(|diag| diag.code == "MOD-ERR-INTERFACE-MISMATCH"));

    // Missing per-module document is rejected.
    let mut bad = set.clone();
    bad.documents.remove("imports.chain.base");
    let diagnostics = verify_module_tir_set(&linked, &bad).expect_err("missing module rejected");
    assert_eq!(diagnostics[0].code, "MOD-ERR-INTERFACE-MISMATCH");
}

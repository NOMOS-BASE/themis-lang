// SPDX-License-Identifier: Apache-2.0

//! Stage 2b per-module TIR emission tests. The merged module remains the
//! type-checking oracle; the splitter emits one TIR 0.0.10 document per
//! module with `module.imports` and `dispatch_external` external calls.

use std::path::PathBuf;

use themis_modules::{link_workspace, lower_workspace, split_per_module_tir};

fn case_dir(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/imports/cases/positive")
        .join(name)
}

fn split_case(name: &str) -> (themis_modules::ModuleTirSet, themis_modules::LinkedWorkspace) {
    let dir = case_dir(name);
    let lower = lower_workspace(&dir, None);
    assert!(lower.ok, "merged lowering failed: {:?}", lower.diagnostics);
    let linked = lower.linked.expect("linked workspace");
    let tir = lower.tir.expect("merged TIR");
    let set = split_per_module_tir(&linked, &tir).expect("split");
    (set, linked)
}

fn count_kind(value: &themis_tir::Value, kind: &str) -> usize {
    match value {
        themis_tir::Value::Array(items) => items.iter().map(|item| count_kind(item, kind)).sum(),
        themis_tir::Value::Object(map) => {
            let own = usize::from(map.get("kind").and_then(themis_tir::Value::as_str) == Some(kind));
            own + map.values().map(|child| count_kind(child, kind)).sum::<usize>()
        }
        _ => 0,
    }
}

#[test]
fn per_module_tir_is_valid_deterministic_and_externalizes_calls() {
    for name in ["two_module_fn", "three_module_chain", "manifest_modules"] {
        let (first, linked) = split_case(name);
        let (second, _) = split_case(name);
        assert_eq!(first.order, linked.order);
        assert_eq!(first.json, second.json, "{}: split must be deterministic", name);
        assert_eq!(first.documents.len(), linked.order.len());
        let entry = &first.entry_id;
        for module_id in &first.order {
            let document = &first.documents[module_id];
            assert_eq!(
                document.get("tir_schema_version").and_then(themis_tir::Value::as_str),
                Some("0.0.10")
            );
            assert_eq!(
                document.get("canonical_form_version").and_then(themis_tir::Value::as_str),
                Some("0.0.10")
            );
            let module = document.get("module").expect("module");
            assert_eq!(
                module.get("module_id").and_then(themis_tir::Value::as_str),
                Some(module_id.as_str())
            );
            assert_eq!(
                module
                    .get("export_table")
                    .and_then(|table| table.get("schema_version"))
                    .and_then(themis_tir::Value::as_str),
                Some("0.0.10")
            );
            let errors = themis_tir::validate_document(document);
            assert!(errors.is_empty(), "{} {}: {:?}", name, module_id, errors);
            let json = first.json.get(module_id).expect("json");
            let parsed = themis_tir::parse_json_strict(json.as_bytes()).expect("canonical json parses");
            let canonical = String::from_utf8(themis_tir::canonical_json(&parsed).unwrap()).unwrap();
            assert_eq!(&canonical, json, "{}: emitted JSON must be canonical", module_id);
            assert!(
                !json.contains("__themis_lk"),
                "{}: linked names leaked into per-module TIR",
                module_id
            );
            // The document hash is stable across the two independent splits.
            let a = themis_tir::tir_hash_record(document).expect("hash");
            let b = themis_tir::tir_hash_record(&second.documents[module_id]).expect("hash");
            assert_eq!(a.digest, b.digest);
        }
        let entry_json = &first.json[entry];
        assert!(
            entry_json.contains("dispatch_external") || linked.order.len() == 1,
            "{}: entry must call imported functions externally",
            name
        );
        if linked.order.len() > 1 {
            let with_imports = first
                .json
                .values()
                .filter(|json| json.contains("\"imports\""))
                .count();
            assert!(
                with_imports >= 1,
                "{}: at least one module must carry module.imports",
                name
            );
        }
        // Every module keeps only its own functions: total functions across
        // the split equal the merged function count.
        let merged = lower_workspace(&case_dir(name), None).tir.expect("merged");
        let merged_functions = merged
            .get("module")
            .and_then(|module| module.get("functions"))
            .and_then(themis_tir::Value::as_array)
            .map(|items| items.len())
            .unwrap_or(0);
        let split_functions: usize = first
            .documents
            .values()
            .map(|document| {
                document
                    .get("module")
                    .and_then(|module| module.get("functions"))
                    .and_then(themis_tir::Value::as_array)
                    .map(|items| items.len())
                    .unwrap_or(0)
            })
            .sum();
        assert_eq!(split_functions, merged_functions, "{}", name);
    }
}

#[test]
fn three_module_chain_external_contracts_are_well_formed() {
    let (set, _) = split_case("three_module_chain");
    assert_eq!(
        set.order,
        vec!["imports.chain.base", "imports.chain.middle", "imports.chain.app"]
    );
    let base = &set.documents["imports.chain.base"];
    let middle = &set.documents["imports.chain.middle"];
    let app = &set.documents["imports.chain.app"];
    assert_eq!(count_kind(base, "dispatch_external"), 0);
    assert_eq!(count_kind(middle, "dispatch_external"), 1);
    assert_eq!(count_kind(app, "dispatch_external"), 1);
    let middle_imports = middle
        .get("module")
        .and_then(|module| module.get("imports"))
        .and_then(themis_tir::Value::as_array)
        .expect("middle imports");
    assert_eq!(middle_imports.len(), 1);
    assert_eq!(
        middle_imports[0].get("module_id").and_then(themis_tir::Value::as_str),
        Some("imports.chain.base")
    );
    let exports = middle_imports[0]
        .get("exports")
        .and_then(themis_tir::Value::as_array)
        .expect("contract exports");
    assert_eq!(exports.len(), 1);
    assert_eq!(
        exports[0].get("export_name").and_then(themis_tir::Value::as_str),
        Some("base_value")
    );
    // Linked state is not mutated: the merged document remains 0.0.9.
    let lower = lower_workspace(&case_dir("three_module_chain"), None);
    assert_eq!(
        lower
            .tir
            .as_ref()
            .and_then(|tir| tir.get("tir_schema_version"))
            .and_then(themis_tir::Value::as_str),
        Some("0.0.9")
    );
    // Each module's per-module source revision differs where source differs.
    let revision = |document: &themis_tir::Value| {
        document
            .get("source_revision")
            .and_then(themis_tir::Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    assert_ne!(revision(base), revision(middle));
    assert_ne!(revision(middle), revision(app));
}

#[test]
fn unsupported_export_surfaces_are_rejected_not_silently_split() {
    for name in ["import_types", "import_values", "alias_disambiguation", "interface_pins"] {
        let dir = case_dir(name);
        let lower = lower_workspace(&dir, None);
        assert!(lower.ok, "{}: merged lowering must stay green", name);
        let linked = lower.linked.expect("linked");
        let tir = lower.tir.expect("merged TIR");
        let diagnostics = match split_per_module_tir(&linked, &tir) {
            Ok(_) => panic!("{}: expected MOD-ERR-UNSUPPORTED", name),
            Err(diagnostics) => diagnostics,
        };
        assert_eq!(diagnostics.len(), 1, "{}", name);
        assert_eq!(diagnostics[0].code, "MOD-ERR-UNSUPPORTED", "{}", name);
        assert_eq!(diagnostics[0].category, "module", "{}", name);
    }
    let _ = link_workspace(&case_dir("two_module_fn"), None).expect("link");
}

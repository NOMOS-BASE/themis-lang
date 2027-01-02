// SPDX-License-Identifier: Apache-2.0

//! Stage 3a per-module checker tests: each module is checked and lowered
//! against provider interface records only (no merged whole-program typeck).

use std::collections::BTreeMap;
use std::path::PathBuf;

use themis_modules::{
    build_per_module_tir, link_workspace, per_module_tir_for, verify_module_tir_set,
};
use themis_tir::Value;

fn case_dir(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/imports/cases/positive")
        .join(name)
}

fn workspace_dir(name: &str) -> PathBuf {
    let base = case_dir(name);
    if base.join("a").is_dir() {
        base.join("a")
    } else {
        base
    }
}

const CASES: [&str; 11] = [
    "two_module_fn",
    "three_module_chain",
    "manifest_modules",
    "alias_disambiguation",
    "import_values",
    "import_types",
    "interface_pins",
    "entry_flag",
    "import_order_independent",
    "external_enum_order",
    "external_enum_collision",
];

#[test]
fn per_module_tir_builds_for_every_positive_case() {
    let dump = std::env::var_os("THEMIS_DUMP_PERMODULE");
    for name in CASES {
        let dir = workspace_dir(name);
        let entry = if name == "entry_flag" { Some("imports.entry.b") } else { None };
        let linked = link_workspace(&dir, entry).expect("link");
        let set = build_per_module_tir(&linked)
            .unwrap_or_else(|diags| panic!("{}: {:?}", name, diags.iter().map(|d| d.rendered.clone()).collect::<Vec<_>>()));
        assert_eq!(set.order, linked.order, "{}: order", name);
        verify_module_tir_set(&linked, &set).unwrap_or_else(|diags| {
            panic!(
                "{}: verifier rejected consistent set: {:?}",
                name,
                diags.iter().map(|d| d.rendered.clone()).collect::<Vec<_>>()
            )
        });
        for module_id in &set.order {
            let document = &set.documents[module_id];
            let errors = themis_tir::validate_document(document);
            assert!(errors.is_empty(), "{} {}: {:?}", name, module_id, errors);
            if let Some(dir) = &dump {
                let out = PathBuf::from(dir).join(name).join(module_id);
                std::fs::create_dir_all(&out).unwrap();
                std::fs::write(out.join("tir.json"), &set.json[module_id]).unwrap();
            }
        }
        // Every module can be rebuilt independently and deterministically.
        for module_id in &set.order {
            let again = per_module_tir_for(&linked, module_id).expect("per module");
            assert_eq!(again.1, set.json[module_id], "{} {}: deterministic", name, module_id);
        }
    }
}


fn object_mut(value: &mut Value) -> &mut BTreeMap<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => panic!("expected object"),
    }
}

fn module_mut(document: &mut Value) -> &mut BTreeMap<String, Value> {
    object_mut(object_mut(document).get_mut("module").expect("module"))
}

fn import_export_mut<'a>(
    document: &'a mut Value,
    provider: &str,
    kind: &str,
    name: &str,
) -> &'a mut BTreeMap<String, Value> {
    let module = module_mut(document);
    let imports = match module.get_mut("imports").expect("imports") {
        Value::Array(items) => items,
        _ => panic!("imports array"),
    };
    let import = imports
        .iter_mut()
        .find(|import| import.get("module_id").and_then(Value::as_str) == Some(provider))
        .expect("import entry");
    let exports = match object_mut(import).get_mut("exports").expect("exports") {
        Value::Array(items) => items,
        _ => panic!("exports array"),
    };
    let export = exports
        .iter_mut()
        .find(|export| {
            export.get("kind").and_then(Value::as_str) == Some(kind)
                && export.get("export_name").and_then(Value::as_str) == Some(name)
        })
        .expect("contract export");
    object_mut(export)
}

fn provider_function_mut<'a>(
    document: &'a mut Value,
    name: &str,
) -> &'a mut BTreeMap<String, Value> {
    let module = module_mut(document);
    let declarations = match module.get("declarations").and_then(Value::as_array) {
        Some(items) => items.clone(),
        None => panic!("declarations"),
    };
    let function_id = declarations
        .iter()
        .find(|declaration| {
            declaration.get("kind").and_then(Value::as_str) == Some("fn")
                && declaration.get("name").and_then(Value::as_str) == Some(name)
        })
        .and_then(|declaration| declaration.get("function_id"))
        .and_then(Value::as_str)
        .expect("fn declaration")
        .to_string();
    let functions = match module.get_mut("functions").expect("functions") {
        Value::Array(items) => items,
        _ => panic!("functions array"),
    };
    let function = functions
        .iter_mut()
        .find(|function| function.get("id").and_then(Value::as_str) == Some(function_id.as_str()))
        .expect("function");
    object_mut(function)
}

fn verify_rejects(linked: &themis_modules::LinkedWorkspace, set: &themis_modules::ModuleTirSet, needle: &str) {
    let diags = verify_module_tir_set(linked, set).expect_err("tampered set must be rejected");
    assert!(
        diags
            .iter()
            .any(|diagnostic| diagnostic.code == "MOD-ERR-INTERFACE-MISMATCH"
                && diagnostic.actual.contains(needle)),
        "expected MOD-ERR-INTERFACE-MISMATCH mentioning {:?}, got {:?}",
        needle,
        diags.iter().map(|d| d.rendered.clone()).collect::<Vec<_>>()
    );
}

#[test]
fn verifier_rejects_tampered_import_contract_effects_and_signature() {
    let dir = case_dir("two_module_fn");
    let linked = link_workspace(&dir, None).expect("link");
    let set = build_per_module_tir(&linked).expect("per-module");

    let mut tampered = set.clone();
    let document = tampered.documents.get_mut("imports.pos.app").expect("app document");
    let export = import_export_mut(document, "imports.pos.math", "fn", "add_one");
    export.insert(
        "effects".to_string(),
        Value::Array(vec![Value::String("memory_mutate".to_string())]),
    );
    verify_rejects(&linked, &tampered, "effects for `imports.pos.math.add_one`");

    let mut tampered = set.clone();
    let document = tampered.documents.get_mut("imports.pos.app").expect("app document");
    let export = import_export_mut(document, "imports.pos.math", "fn", "add_one");
    let signature = object_mut(export.get_mut("signature").expect("signature"));
    let result = object_mut(signature.get_mut("result").expect("result"));
    result.insert("kind".to_string(), Value::String("bool".to_string()));
    verify_rejects(&linked, &tampered, "contract signature for `imports.pos.math.add_one`");
}

#[test]
fn verifier_rejects_tampered_provider_tir_signature_effects_and_layout() {
    // Provider TIR is compared with the pinned provider interface, so a
    // mutated provider document cannot pass while its interface hash is
    // unchanged.
    let dir = case_dir("two_module_fn");
    let linked = link_workspace(&dir, None).expect("link");
    let set = build_per_module_tir(&linked).expect("per-module");

    let mut tampered = set.clone();
    let document = tampered.documents.get_mut("imports.pos.math").expect("math document");
    let function = provider_function_mut(document, "add_one");
    function.insert(
        "effects".to_string(),
        Value::Array(vec![Value::String("memory_mutate".to_string())]),
    );
    verify_rejects(&linked, &tampered, "provider TIR effects for `add_one`");

    let mut tampered = set.clone();
    let document = tampered.documents.get_mut("imports.pos.math").expect("math document");
    let function = provider_function_mut(document, "add_one");
    let signature = object_mut(function.get_mut("signature").expect("signature"));
    let result = object_mut(signature.get_mut("result").expect("result"));
    result.insert("kind".to_string(), Value::String("bool".to_string()));
    verify_rejects(&linked, &tampered, "provider TIR signature for `add_one`");

    // Record layout tampering: change the provider's `pair` field type from
    // Int to Bool while the pinned interface still says Int.
    let dir = case_dir("import_types");
    let linked = link_workspace(&dir, None).expect("link");
    let set = build_per_module_tir(&linked).expect("per-module");
    let mut tampered = set.clone();
    let document = tampered.documents.get_mut("imports.types.core").expect("core document");
    let module = module_mut(document);
    let declarations = match module.get_mut("declarations").expect("declarations") {
        Value::Array(items) => items,
        _ => panic!("declarations array"),
    };
    let record = declarations
        .iter_mut()
        .find(|declaration| {
            declaration.get("kind").and_then(Value::as_str) == Some("record")
                && declaration.get("name").and_then(Value::as_str) == Some("pair")
        })
        .expect("pair record");
    let fields = match object_mut(record).get_mut("fields").expect("fields") {
        Value::Array(items) => items,
        _ => panic!("fields array"),
    };
    let first_field = object_mut(&mut fields[0]);
    let field_type = object_mut(first_field.get_mut("type").expect("field type"));
    field_type.insert("kind".to_string(), Value::String("bool".to_string()));
    verify_rejects(&linked, &tampered, "provider TIR record `pair`");
}

#[test]
fn consumer_is_checked_against_provider_interfaces_only() {
    let baseline_dir = case_dir("two_module_fn");
    let baseline_linked = link_workspace(&baseline_dir, None).expect("baseline link");
    let baseline = build_per_module_tir(&baseline_linked).expect("baseline per-module");
    let baseline_app = baseline.json["imports.pos.app"].clone();
    let baseline_provider_hash = baseline_linked.interfaces["imports.pos.math"].hash.clone();

    // Copy the workspace and inject a provider body type error. The provider's
    // interface (signature) is unchanged, so the consumer's per-module TIR
    // must be identical: the consumer is never checked against the provider's
    // body. The provider module itself still fails its own check.
    let root = std::env::temp_dir().join(format!(
        "themis-permodule-independence-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));
    let src = root.join("src");
    std::fs::create_dir_all(&src).expect("temp src");
    std::fs::copy(baseline_dir.join("src/app.themis"), src.join("app.themis")).expect("copy app");
    let provider = std::fs::read_to_string(baseline_dir.join("src/math.themis")).expect("read math");
    let broken_provider = provider.replace(
        "    ret n add 1\n",
        "    let wrong: Int = \"not an int\"\n    ret n add 1\n",
    );
    assert_ne!(broken_provider, provider, "provider body change applied");
    std::fs::write(src.join("math.themis"), broken_provider).expect("write math");

    let linked = link_workspace(&root, None).expect("link broken workspace");
    assert_eq!(
        linked.interfaces["imports.pos.math"].hash, baseline_provider_hash,
        "private provider body change must not change the interface hash"
    );
    let consumer = per_module_tir_for(&linked, "imports.pos.app").expect("consumer per-module TIR");
    assert_eq!(consumer.1, baseline_app, "consumer TIR is independent of provider bodies");
    assert!(
        per_module_tir_for(&linked, "imports.pos.math").is_err(),
        "provider's own module check must still report its body error"
    );
    let whole = build_per_module_tir(&linked).expect_err("whole set must fail on provider body");
    assert!(
        whole.iter().any(|diagnostic| diagnostic.code == "C-ERR-MISMATCH" || diagnostic.actual.contains("Int") || diagnostic.rendered.contains("Int")),
        "expected a provider type diagnostic, got {:?}",
        whole.iter().map(|d| d.rendered.clone()).collect::<Vec<_>>()
    );

    // Conversely a consumer misuse of the imported signature is caught by the
    // per-module checker against the materialized interface stub.
    let app = std::fs::read_to_string(baseline_dir.join("src/app.themis")).expect("read app");
    let broken_app = app.replace("math.add_one(41)", "math.add_one(\"oops\")");
    assert_ne!(broken_app, app);
    std::fs::write(src.join("app.themis"), broken_app).expect("write app");
    std::fs::write(src.join("math.themis"), &provider).expect("restore math");
    let linked = link_workspace(&root, None).expect("link broken app workspace");
    let diagnostics = per_module_tir_for(&linked, "imports.pos.app")
        .expect_err("consumer argument type error must be rejected");
    assert!(
        !diagnostics.is_empty(),
        "consumer misuse must produce a type diagnostic"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn per_module_tir_removes_stubs_and_externalizes_calls() {
    let dir = case_dir("two_module_fn");
    let linked = link_workspace(&dir, None).expect("link");
    let set = build_per_module_tir(&linked).expect("per-module");
    let app = &set.documents["imports.pos.app"];
    let module = app.get("module").expect("module");
    let functions = module.get("functions").and_then(Value::as_array).expect("functions");
    assert_eq!(functions.len(), 1, "stub function must not be emitted");
    assert_eq!(functions[0].get("display_name").and_then(Value::as_str), Some("themis_main"));
    let declarations = module.get("declarations").and_then(Value::as_array).expect("declarations");
    assert!(
        declarations.iter().all(|declaration| {
            !(declaration.get("kind").and_then(Value::as_str) == Some("fn")
                && declaration.get("name").and_then(Value::as_str) == Some("__themis_lkab9e9a46d1_m0_add_one"))
        }),
        "materialized stub function declaration must be removed"
    );
    let rendered = set.json["imports.pos.app"].clone();
    assert!(rendered.contains("dispatch_external"), "imported call becomes dispatch_external");
    assert!(!rendered.contains("__themis_lkab9e9a46d1_m0_add_one("), "no direct call to stub fn");
}

fn enum_variants_mut<'a>(document: &'a mut Value, name: &str) -> &'a mut Vec<Value> {
    let module = module_mut(document);
    let declarations = match module.get_mut("declarations").expect("declarations") {
        Value::Array(items) => items,
        _ => panic!("declarations array"),
    };
    let declaration = declarations
        .iter_mut()
        .find(|declaration| {
            declaration.get("kind").and_then(Value::as_str) == Some("enum")
                && declaration.get("name").and_then(Value::as_str) == Some(name)
        })
        .unwrap_or_else(|| panic!("enum declaration {name}"));
    match object_mut(declaration).get_mut("variants").expect("variants") {
        Value::Array(items) => items,
        _ => panic!("variants array"),
    }
}

fn failed_variant_mut<'a>(document: &'a mut Value, name: &str) -> &'a mut Value {
    enum_variants_mut(document, name)
        .iter_mut()
        .find(|variant| {
            variant
                .get("name")
                .and_then(Value::as_str)
                .map(|name| name == "failed" || name.ends_with("_failed"))
                .unwrap_or(false)
        })
        .expect("failed variant")
}

#[test]
fn verifier_rejects_tampered_external_enum_layout_witness() {
    let dir = case_dir("external_enum_order").join("a");
    let linked = link_workspace(&dir, None).expect("link");
    let set = build_per_module_tir(&linked).expect("per-module");
    verify_module_tir_set(&linked, &set).expect("consistent external-enum set");

    let app = &set.documents["imports.enum.app"];
    let declarations = app
        .get("module")
        .and_then(|module| module.get("declarations"))
        .and_then(Value::as_array)
        .expect("declarations");
    let names: Vec<(&str, &str)> = declarations
        .iter()
        .filter_map(|declaration| {
            Some((
                declaration.get("kind").and_then(Value::as_str)?,
                declaration.get("name").and_then(Value::as_str)?,
            ))
        })
        .collect();
    assert!(names.contains(&("enum", "alpha_state")), "alpha witness: {names:?}");
    assert!(names.contains(&("enum", "beta_state")), "beta witness: {names:?}");

    // The consumer uses the real external enum type form in its exported
    // function signatures and in its import contracts.
    let serialized = set.json["imports.enum.app"].clone();
    assert!(serialized.contains(r#""module_id":"imports.enum.alpha""#));
    assert!(serialized.contains(r#""kind":"enum","module_id":"imports.enum.alpha","name":"alpha_state""#));

    // Dragging the local layout witness to another payload layout must fail
    // the link verifier against the pinned provider interface/TIR.
    let mut tampered = set.clone();
    let document = tampered.documents.get_mut("imports.enum.app").expect("app document");
    let failed = failed_variant_mut(document, "alpha_state");
    let payload = match object_mut(failed).get_mut("payload").expect("payload") {
        Value::Array(items) => items,
        _ => panic!("payload array"),
    };
    object_mut(&mut payload[0]).insert("kind".to_string(), Value::String("bool".to_string()));
    verify_rejects(&linked, &tampered, "layout declaration `alpha_state`");

    // Removing the witness declaration entirely also fails closed: external
    // enum types cannot be lowered or verified without layout evidence.
    let mut tampered = set.clone();
    let document = tampered.documents.get_mut("imports.enum.app").expect("app document");
    let module = module_mut(document);
    let declarations = match module.get_mut("declarations").expect("declarations") {
        Value::Array(items) => items,
        _ => panic!("declarations array"),
    };
    declarations.retain(|declaration| {
        !(declaration.get("kind").and_then(Value::as_str) == Some("enum")
            && declaration.get("name").and_then(Value::as_str) == Some("alpha_state"))
    });
    let diags = verify_module_tir_set(&linked, &tampered).expect_err("missing witness must fail");
    assert!(
        diags
            .iter()
            .any(|diagnostic| diagnostic.code == "MOD-ERR-INTERFACE-MISMATCH"),
        "expected verifier mismatch, got {:?}",
        diags.iter().map(|d| d.rendered.clone()).collect::<Vec<_>>()
    );

    // Provider TIR layout tampering is also caught: the provider's enum
    // declaration must match its pinned interface record.
    let mut tampered = set.clone();
    let document = tampered.documents.get_mut("imports.enum.alpha").expect("alpha document");
    let failed = failed_variant_mut(document, "alpha_state");
    let payload = match object_mut(failed).get_mut("payload").expect("payload") {
        Value::Array(items) => items,
        _ => panic!("payload array"),
    };
    object_mut(&mut payload[0]).insert("kind".to_string(), Value::String("bool".to_string()));
    verify_rejects(&linked, &tampered, "provider TIR enum `alpha_state`");
}

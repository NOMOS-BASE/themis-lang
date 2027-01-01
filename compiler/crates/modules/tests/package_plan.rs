// SPDX-License-Identifier: Apache-2.0

//! Tests for source-resolved linking and the package-aware
//! `themis.build_plan.v2` record.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use themis_modules::{
    build_plan_v2_json, build_plan_v2_value, link_workspace, link_workspace_from_sources,
    SourceModule,
};
use themis_tir::Value;

fn positive_dir(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/imports/cases/positive")
        .join(name)
}

fn object(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in pairs {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

fn string(text: &str) -> Value {
    Value::String(text.to_string())
}

fn digest(hex: &str) -> Value {
    object(vec![
        ("canonicalization_version", string("jcs-rfc8785-1")),
        ("hash_algorithm", string("sha-256")),
        ("digest", string(hex)),
    ])
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "themis-package-plan-{}-{}-{}",
        tag,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn resolved_sources_link_and_check_header_ids() {
    let dir = temp_dir("sources");
    let app = dir.join("app.themis");
    let lib = dir.join("lib.themis");
    std::fs::write(
        &app,
        "module app id \"pkg.app\" generation 1 aliasing tree_borrows do\n  import \"pkg.lib\" as lib\n  export version 1 fn themis_main () -> Int effects none do\n    ret lib.value() add 1\n  end\nend\n",
    )
    .unwrap();
    std::fs::write(
        &lib,
        "module lib id \"pkg.lib\" generation 1 aliasing tree_borrows do\n  export version 1 fn value () -> Int effects none do\n    ret 4\n  end\nend\n",
    )
    .unwrap();
    let sources = vec![
        SourceModule {
            id: "pkg.lib".to_string(),
            path: lib.clone(),
            display: "pkg.lib:src/lib.themis".to_string(),
            interface_hash: None,
        },
        SourceModule {
            id: "pkg.app".to_string(),
            path: app.clone(),
            display: "pkg.app:src/app.themis".to_string(),
            interface_hash: None,
        },
    ];
    let linked = link_workspace_from_sources(&dir, Some("pkg.app"), &sources).expect("link");
    assert_eq!(
        linked.order,
        vec!["pkg.lib".to_string(), "pkg.app".to_string()]
    );
    assert_eq!(linked.displays["pkg.lib"], "pkg.lib:src/lib.themis");
    assert_eq!(linked.interfaces.len(), 2);

    // A file whose header id differs from the resolved module-table id is
    // rejected before import resolution.
    let wrong = vec![SourceModule {
        id: "pkg.other".to_string(),
        path: lib.clone(),
        display: "pkg.other:src/lib.themis".to_string(),
        interface_hash: None,
    }];
    let diags = match link_workspace_from_sources(&dir, Some("pkg.other"), &wrong) {
        Ok(_) => panic!("header mismatch must fail"),
        Err(diags) => diags,
    };
    assert!(
        diags.iter().any(|diag| diag.code == "MOD-ERR-ID-MISMATCH"),
        "expected MOD-ERR-ID-MISMATCH, got {:?}",
        diags
            .iter()
            .map(|diag| diag.code.clone())
            .collect::<Vec<_>>()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn package_build_plan_v2_records_package_and_table_bindings() {
    let dir = positive_dir("two_module_fn");
    let linked = link_workspace(&dir, None).expect("link");
    let provider_hash = linked.interfaces["imports.pos.math"].hash.to_value();
    let app_hash = linked.interfaces["imports.pos.app"].hash.to_value();
    let table = object(vec![
        ("schema_version", string("themis.package_module_table.v1")),
        ("record_kind", string("package_module_table")),
        ("build_profile", string("release")),
        (
            "root",
            object(vec![
                ("name", string("pkg_app")),
                ("version", string("0.1.0")),
                ("manifest_hash", digest(&"1".repeat(64))),
                ("content_hash", digest(&"2".repeat(64))),
            ]),
        ),
        ("lock_hash", digest(&"3".repeat(64))),
        (
            "modules",
            Value::Array(vec![
                object(vec![
                    ("module_id", string("imports.pos.app")),
                    ("package", string("pkg_app")),
                    ("version", string("0.1.0")),
                    ("content_hash", digest(&"2".repeat(64))),
                    ("source_kind", string("local_path")),
                    ("source_locator", string(".")),
                    ("path", string("src/app.themis")),
                    ("resolved_path", string("/tmp/checkout-a/src/app.themis")),
                ]),
                object(vec![
                    ("module_id", string("imports.pos.math")),
                    ("package", string("pkg_math")),
                    ("version", string("1.2.0")),
                    ("content_hash", digest(&"4".repeat(64))),
                    ("source_kind", string("store")),
                    (
                        "source_locator",
                        string(&format!("sha-256:{}", "4".repeat(64))),
                    ),
                    ("path", string("src/math.themis")),
                    (
                        "resolved_path",
                        string(&format!(
                            "/tmp/store/sha-256/44/{}/content/src/math.themis",
                            "4".repeat(64)
                        )),
                    ),
                ]),
            ]),
        ),
        ("table_hash", digest(&"5".repeat(64))),
    ]);
    let plan = build_plan_v2_value(&linked, &table).expect("plan");
    assert_eq!(
        plan.get("schema_version").and_then(Value::as_str),
        Some("themis.build_plan.v2")
    );
    assert_eq!(
        plan.get("entry_module").and_then(Value::as_str),
        Some("imports.pos.app")
    );
    assert_eq!(
        plan.get("root").and_then(|root| root.get("manifest_hash")),
        Some(&digest(&"1".repeat(64)))
    );
    assert_eq!(plan.get("lock_hash"), Some(&digest(&"3".repeat(64))));
    assert_eq!(
        plan.get("module_table_hash"),
        Some(&digest(&"5".repeat(64)))
    );
    let packages = plan
        .get("packages")
        .and_then(Value::as_array)
        .expect("packages");
    assert_eq!(
        packages.len(),
        2,
        "root package plus module-owning dependency"
    );
    let math_package = packages
        .iter()
        .find(|package| package.get("name").and_then(Value::as_str) == Some("pkg_math"))
        .expect("pkg_math package");
    assert_eq!(
        math_package.get("source_kind").and_then(Value::as_str),
        Some("store")
    );
    assert_eq!(
        math_package.get("source_locator").and_then(Value::as_str),
        Some(format!("sha-256:{}", "4".repeat(64)).as_str())
    );
    let modules = plan
        .get("modules")
        .and_then(Value::as_array)
        .expect("modules");
    assert_eq!(modules.len(), 2);
    let app = modules
        .iter()
        .find(|module| module.get("module_id").and_then(Value::as_str) == Some("imports.pos.app"))
        .expect("app module");
    assert_eq!(app.get("package").and_then(Value::as_str), Some("pkg_app"));
    assert_eq!(
        app.get("package_version").and_then(Value::as_str),
        Some("0.1.0")
    );
    assert_eq!(
        app.get("source_kind").and_then(Value::as_str),
        Some("local_path")
    );
    assert_eq!(app.get("source_locator").and_then(Value::as_str), Some("."));
    assert_eq!(
        app.get("package_path").and_then(Value::as_str),
        Some("src/app.themis")
    );
    assert_eq!(app.get("interface_hash"), Some(&app_hash));
    let math = modules
        .iter()
        .find(|module| module.get("module_id").and_then(Value::as_str) == Some("imports.pos.math"))
        .expect("math module");
    assert_eq!(
        math.get("package").and_then(Value::as_str),
        Some("pkg_math")
    );
    assert_eq!(
        math.get("package_version").and_then(Value::as_str),
        Some("1.2.0")
    );
    assert_eq!(
        math.get("source_kind").and_then(Value::as_str),
        Some("store")
    );
    assert_eq!(math.get("interface_hash"), Some(&provider_hash));
    let direct = app
        .get("direct_imports")
        .and_then(Value::as_array)
        .expect("direct imports");
    assert_eq!(direct, &vec![string("imports.pos.math")]);
    let imports = app
        .get("imports")
        .and_then(Value::as_array)
        .expect("imports");
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].get("interface_hash"), Some(&provider_hash));

    // The resolved checkout/store paths are not part of the deterministic plan.
    let json = build_plan_v2_json(&linked, &table).expect("plan json");
    assert!(!json.ends_with('\n'));
    assert!(!json.contains("/tmp/checkout-a"));
    assert!(!json.contains("/tmp/store"));
    assert_eq!(
        json,
        build_plan_v2_json(&linked, &table).expect("deterministic")
    );
    let parsed = themis_tir::parse_json_strict(json.as_bytes()).expect("canonical JSON");
    assert_eq!(
        parsed.get("schema_version").and_then(Value::as_str),
        Some("themis.build_plan.v2")
    );

    // A missing module binding fails closed.
    let mut mut_table = table.clone();
    if let Value::Object(map) = &mut mut_table {
        if let Some(Value::Array(modules)) = map.get_mut("modules") {
            modules.pop();
        }
    }
    let err = match build_plan_v2_value(&linked, &mut_table) {
        Ok(_) => panic!("missing binding must fail"),
        Err(err) => err,
    };
    assert!(err.contains("imports.pos.math"), "error: {}", err);
}

#[test]
fn package_build_plan_v2_json_has_canonical_bytes() {
    let dir = positive_dir("two_module_fn");
    let linked = link_workspace(&dir, None).expect("link");
    let table = object(vec![
        ("schema_version", string("themis.package_module_table.v1")),
        ("record_kind", string("package_module_table")),
        ("build_profile", string("release")),
        (
            "root",
            object(vec![
                ("name", string("pkg_app")),
                ("version", string("0.1.0")),
                ("manifest_hash", digest(&"a".repeat(64))),
                ("content_hash", digest(&"b".repeat(64))),
            ]),
        ),
        ("lock_hash", digest(&"c".repeat(64))),
        (
            "modules",
            Value::Array(vec![
                object(vec![
                    ("module_id", string("imports.pos.app")),
                    ("package", string("pkg_app")),
                    ("version", string("0.1.0")),
                    ("content_hash", digest(&"b".repeat(64))),
                    ("source_kind", string("local_path")),
                    ("source_locator", string(".")),
                    ("path", string("src/app.themis")),
                    ("resolved_path", string("src/app.themis")),
                ]),
                object(vec![
                    ("module_id", string("imports.pos.math")),
                    ("package", string("pkg_math")),
                    ("version", string("1.2.0")),
                    ("content_hash", digest(&"d".repeat(64))),
                    ("source_kind", string("store")),
                    (
                        "source_locator",
                        string(&format!("sha-256:{}", "d".repeat(64))),
                    ),
                    ("path", string("src/math.themis")),
                    ("resolved_path", string("store/content/src/math.themis")),
                ]),
            ]),
        ),
        ("table_hash", digest(&"e".repeat(64))),
    ]);
    let json = build_plan_v2_json(&linked, &table).expect("plan json");
    let document = themis_tir::parse_json_strict(json.as_bytes()).expect("parse");
    let canonical = String::from_utf8(themis_tir::canonical_json(&document).unwrap()).unwrap();
    assert_eq!(json, canonical, "plan must be canonical JCS bytes");
    let _ = Path::new(".");
}

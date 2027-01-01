mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{
    dep, local_source, make_lock, manifest_value, store_source, write_file, TempDir,
};
use themis_pkg::digest::{package_content_hash, Digest};
use themis_pkg::error::{
    PKG_ERR_HASH_MISMATCH, PKG_ERR_LOCK_STALE, PKG_ERR_MODULE_DUPLICATE, PKG_ERR_MODULE_MISSING,
    PKG_ERR_PACKAGE_MISSING, PKG_ERR_PATH_ABSOLUTE, PKG_ERR_SCHEMA, PKG_ERR_UNPINNED_DEP,
};
use themis_pkg::json_util::{canonical, obj};
use themis_pkg::lock::{BuildProfile, LockRecord};
use themis_pkg::manifest::Manifest;
use themis_pkg::module_table::{
    module_table_hash, resolve, resolve_from_files, validate_module_table_value,
    ModuleTableRequest, PACKAGE_MODULE_TABLE_SCHEMA,
};
use themis_pkg::resolver::{resolve as mvs_resolve, DirProvider, ResolveOptions};
use themis_pkg::yank::YankIndex;
use themis_pkg::store;
use themis_tir::{parse_json_strict, Value};

fn with_modules(mut value: Value, modules: Option<Vec<(&str, &str)>>) -> Value {
    if let Value::Object(map) = &mut value {
        map.insert(
            "schema_version".to_string(),
            Value::String("1.1".to_string()),
        );
        if let Some(entries) = modules {
            map.insert(
                "modules".to_string(),
                Value::Array(
                    entries
                        .into_iter()
                        .map(|(id, path)| {
                            obj(vec![
                                ("id", Value::String(id.to_string())),
                                ("path", Value::String(path.to_string())),
                            ])
                        })
                        .collect(),
                ),
            );
        }
    }
    value
}

fn module_entry(id: &str, path: &str) -> Value {
    obj(vec![
        ("id", Value::String(id.to_string())),
        ("path", Value::String(path.to_string())),
    ])
}

fn parse_with_modules(modules: Value) -> themis_pkg::error::Result<Manifest> {
    let mut value = manifest_value("pkg", "1.0.0", vec![], Digest::sha256(b"pkg"));
    if let Value::Object(map) = &mut value {
        map.insert(
            "schema_version".to_string(),
            Value::String("1.1".to_string()),
        );
        map.insert("modules".to_string(), modules);
    }
    Manifest::parse_value(value)
}

fn write_module_package(
    root: &Path,
    dir: &str,
    name: &str,
    version: &str,
    deps: Vec<Value>,
    files: &[(&str, &str)],
    modules: Option<Vec<(&str, &str)>>,
) -> Manifest {
    let package_dir = root.join(dir);
    fs::create_dir_all(&package_dir).unwrap();
    for (rel, content) in files {
        write_file(&package_dir, rel, content.as_bytes());
    }
    let content_hash = package_content_hash(&package_dir).unwrap();
    let value = with_modules(manifest_value(name, version, deps, content_hash), modules);
    let bytes = canonical(&value).unwrap();
    write_file(&package_dir, "themis.manifest.json", &bytes);
    Manifest::parse_value(value).unwrap()
}

fn put_package(store_root: &Path, package_dir: &Path, manifest: &Manifest) -> Digest {
    store::put(store_root, manifest, package_dir, None).unwrap();
    manifest.content_hash().unwrap()
}

fn release_lock(
    root_dir: &Path,
    root_manifest: &Manifest,
    store_root: &Path,
) -> LockRecord {
    let mut provider = DirProvider {
        root_dir,
        store_dir: Some(store_root),
    };
    let outcome = mvs_resolve(
        root_manifest,
        &mut provider,
        &YankIndex::empty(),
        &ResolveOptions {
            profile: BuildProfile::Release,
            existing: None,
        },
    )
    .unwrap();
    write_file(&root_dir.join("root"), "themis.lock.json", &outcome.lock);
    LockRecord::parse_bytes(&outcome.lock).unwrap()
}

fn development_lock(
    root_dir: &Path,
    root_manifest: &Manifest,
    store_root: &Path,
) -> LockRecord {
    let mut provider = DirProvider {
        root_dir,
        store_dir: Some(store_root),
    };
    let outcome = mvs_resolve(
        root_manifest,
        &mut provider,
        &YankIndex::empty(),
        &ResolveOptions {
            profile: BuildProfile::Development,
            existing: None,
        },
    )
    .unwrap();
    write_file(&root_dir.join("root"), "themis.lock.json", &outcome.lock);
    LockRecord::parse_bytes(&outcome.lock).unwrap()
}

fn manifest_path(root_dir: &Path) -> PathBuf {
    root_dir.join("root/themis.manifest.json")
}

fn lock_path(root_dir: &Path) -> PathBuf {
    root_dir.join("root/themis.lock.json")
}

const APP_SOURCE: &str = "module app id \"app.main\" generation 1 aliasing tree_borrows do\nend\n";
const LIB_SOURCE: &str = "module lib id \"pkg.lib\" generation 1 aliasing tree_borrows do\nend\n";

#[test]
fn manifest_1_1_modules_parse_and_1_0_remains_accepted() {
    let Ok(manifest) = parse_with_modules(Value::Array(vec![
        module_entry("pkg.alpha", "src/alpha.themis"),
        module_entry("pkg.beta", "src/beta.themis"),
    ])) else {
        panic!("valid modules listing rejected");
    };
    assert_eq!(manifest.schema_version(), "1.1");
    let modules = manifest.modules().unwrap().unwrap();
    assert_eq!(modules.len(), 2);
    assert_eq!(modules[0].id, "pkg.alpha");
    assert_eq!(modules[1].path, "src/beta.themis");
    assert_eq!(manifest.require_modules().unwrap().len(), 2);

    // 1.1 may omit modules; data-only packages may use an empty array.
    let empty = parse_with_modules(Value::Array(vec![])).unwrap();
    assert!(empty.modules().unwrap().unwrap().is_empty());
    assert!(empty.require_modules().unwrap().is_empty());
    let omitted = with_modules(
        manifest_value("pkg", "1.0.0", vec![], Digest::sha256(b"pkg")),
        None,
    );
    let omitted = Manifest::parse_value(omitted).unwrap();
    assert!(omitted.modules().unwrap().is_none());
    assert_eq!(
        omitted.require_modules().unwrap_err().code,
        PKG_ERR_MODULE_MISSING
    );

    // Schema 1.0 manifests still parse and expose no modules.
    let old = Manifest::parse_value(manifest_value(
        "pkg",
        "1.0.0",
        vec![],
        Digest::sha256(b"pkg"),
    ))
    .unwrap();
    assert_eq!(old.schema_version(), "1.0");
    assert!(old.modules().unwrap().is_none());
    assert_eq!(
        old.require_modules().unwrap_err().code,
        PKG_ERR_MODULE_MISSING
    );

    // Schema 1.0 cannot carry modules; unknown schema versions stay rejected.
    let mut old_with_modules = manifest_value("pkg", "1.0.0", vec![], Digest::sha256(b"pkg"));
    if let Value::Object(map) = &mut old_with_modules {
        map.insert(
            "modules".to_string(),
            Value::Array(vec![module_entry("pkg.alpha", "src/alpha.themis")]),
        );
    }
    assert_eq!(
        Manifest::parse_value(old_with_modules).unwrap_err().code,
        PKG_ERR_SCHEMA
    );
    let mut unsupported = manifest_value("pkg", "1.0.0", vec![], Digest::sha256(b"pkg"));
    if let Value::Object(map) = &mut unsupported {
        map.insert(
            "schema_version".to_string(),
            Value::String("1.2".to_string()),
        );
    }
    assert_eq!(
        Manifest::parse_value(unsupported).unwrap_err().code,
        PKG_ERR_SCHEMA
    );
}

#[test]
fn manifest_modules_reject_unsorted_duplicate_malformed_and_bad_paths() {
    let unsorted = parse_with_modules(Value::Array(vec![
        module_entry("pkg.beta", "src/beta.themis"),
        module_entry("pkg.alpha", "src/alpha.themis"),
    ]))
    .unwrap_err();
    assert_eq!(unsorted.code, PKG_ERR_SCHEMA);

    let duplicate = parse_with_modules(Value::Array(vec![
        module_entry("pkg.alpha", "src/a.themis"),
        module_entry("pkg.alpha", "src/b.themis"),
    ]))
    .unwrap_err();
    assert_eq!(duplicate.code, PKG_ERR_MODULE_DUPLICATE);

    let closed = parse_with_modules(Value::Array(vec![obj(vec![
        ("id", Value::String("pkg.alpha".to_string())),
        ("path", Value::String("src/a.themis".to_string())),
        ("kind", Value::String("source".to_string())),
    ])]))
    .unwrap_err();
    assert_eq!(closed.code, PKG_ERR_SCHEMA);

    let not_array = parse_with_modules(Value::Object(
        vec![(
            "pkg.alpha".to_string(),
            Value::String("src/a.themis".to_string()),
        )]
        .into_iter()
        .collect(),
    ))
    .unwrap_err();
    assert_eq!(not_array.code, PKG_ERR_SCHEMA);

    for bad_id in [
        "",
        "Pkg.alpha",
        "1pkg.alpha",
        "pkg..alpha",
        "pkg.alpha-beta",
        "pkg/alpha",
        "pkg.alpha.",
        "pkg.é",
    ] {
        let error = parse_with_modules(Value::Array(vec![module_entry(
            bad_id,
            "src/a.themis",
        )]))
        .unwrap_err();
        assert_eq!(error.code, PKG_ERR_SCHEMA, "module id {:?}", bad_id);
    }

    for bad_path in [
        "",
        "/abs/a.themis",
        "../a.themis",
        "src/../a.themis",
        "src/./a.themis",
        "a//b.themis",
        "a\\b.themis",
        "src/",
        "src/é.themis",
    ] {
        let error = parse_with_modules(Value::Array(vec![module_entry(
            "pkg.alpha",
            bad_path,
        )]))
        .unwrap_err();
        assert_eq!(
            error.code, PKG_ERR_PATH_ABSOLUTE,
            "module path {:?}",
            bad_path
        );
    }
}

#[test]
fn single_package_module_table_is_sorted_and_ignores_unlisted_files() {
    let temp = TempDir::new();
    let store = temp.join("store");
    fs::create_dir_all(&store).unwrap();
    let root_manifest = write_module_package(
        temp.path(),
        "root",
        "mod_app",
        "0.1.0",
        vec![],
        &[
            ("src/main.themis", APP_SOURCE),
            ("src/alpha.themis", "module alpha id \"app.alpha\" generation 1 aliasing tree_borrows do\nend\n"),
            ("src/unlisted.themis", "module unlisted id \"app.unlisted\" generation 1 aliasing tree_borrows do\nend\n"),
        ],
        Some(vec![
            ("app.alpha", "src/alpha.themis"),
            ("app.main", "src/main.themis"),
        ]),
    );
    let lock = release_lock(temp.path(), &root_manifest, &store);
    let table = resolve_from_files(
        &manifest_path(temp.path()),
        &lock_path(temp.path()),
        &store,
        temp.path(),
        None,
    )
    .unwrap();
    let ids: Vec<&str> = table.modules().iter().map(|m| m.module_id.as_str()).collect();
    assert_eq!(ids, vec!["app.alpha", "app.main"]);
    assert!(table.module("app.unlisted").is_none());
    assert_eq!(table.schema_version(), PACKAGE_MODULE_TABLE_SCHEMA);
    assert_eq!(table.root().0, "mod_app");
    assert_eq!(table.build_profile, BuildProfile::Release);
    let main = table.module("app.main").unwrap();
    assert_eq!(main.package, "mod_app");
    assert_eq!(main.version.to_text(), "0.1.0");
    assert_eq!(main.content_hash, root_manifest.content_hash().unwrap());
    assert_eq!(main.package_path, "src/main.themis");
    assert_eq!(main.source_kind.as_str(), "local_path");
    assert_eq!(main.source_locator, ".");
    assert_eq!(
        main.resolved_path,
        temp.path().join("root/src/main.themis")
    );
    assert_eq!(table.lock_hash, lock.hash().unwrap());
    assert_eq!(table.root_manifest_hash, root_manifest.body_hash().unwrap());

    let value = table.to_value();
    validate_module_table_value(&value).unwrap();
    assert_eq!(module_table_hash(&value).unwrap(), table.table_hash);
    assert_eq!(
        table.canonical_json().unwrap(),
        String::from_utf8(table.canonical_bytes().unwrap()).unwrap()
    );
    let parsed = parse_json_strict(&table.canonical_bytes().unwrap()).unwrap();
    validate_module_table_value(&parsed).unwrap();
    assert_eq!(parsed.get("schema_version").and_then(Value::as_str), Some(PACKAGE_MODULE_TABLE_SCHEMA));
    assert_eq!(
        parsed.get("root").and_then(|r| r.get("name")).and_then(Value::as_str),
        Some("mod_app")
    );
}

#[test]
fn mvs_selects_one_package_version_and_module_table_uses_it() {
    let temp = TempDir::new();
    let store = temp.join("store");
    fs::create_dir_all(&store).unwrap();
    let root_dir = temp.path();

    let core = write_module_package(
        root_dir,
        "pkgs/mod_core_100",
        "mod_core",
        "1.0.0",
        vec![],
        &[("src/core.themis", "module core id \"pkg.mod.core\" generation 1 aliasing tree_borrows do\nend\n")],
        Some(vec![("pkg.mod.core", "src/core.themis")]),
    );
    let core_digest = put_package(&store, &root_dir.join("pkgs/mod_core_100"), &core);

    let lib100 = write_module_package(
        root_dir,
        "pkgs/mod_lib_100",
        "mod_lib",
        "1.0.0",
        vec![dep("mod_core", "^1.0.0", store_source(&core_digest))],
        &[("src/lib.themis", LIB_SOURCE)],
        Some(vec![("pkg.mod.lib", "src/lib.themis")]),
    );
    let _lib100_digest = put_package(&store, &root_dir.join("pkgs/mod_lib_100"), &lib100);
    let lib120 = write_module_package(
        root_dir,
        "pkgs/mod_lib_120",
        "mod_lib",
        "1.2.0",
        vec![dep("mod_core", "^1.0.0", store_source(&core_digest))],
        &[("src/lib.themis", "module lib id \"pkg.mod.lib\" generation 1 aliasing tree_borrows do\n  // 1.2.0\nend\n")],
        Some(vec![("pkg.mod.lib", "src/lib.themis")]),
    );
    let lib120_digest = put_package(&store, &root_dir.join("pkgs/mod_lib_120"), &lib120);
    let lib140 = write_module_package(
        root_dir,
        "pkgs/mod_lib_140",
        "mod_lib",
        "1.4.0",
        vec![dep("mod_core", "^1.0.0", store_source(&core_digest))],
        &[("src/lib.themis", "module lib id \"pkg.mod.lib\" generation 1 aliasing tree_borrows do\n  // 1.4.0\nend\n")],
        Some(vec![("pkg.mod.lib", "src/lib.themis")]),
    );
    let lib140_digest = put_package(&store, &root_dir.join("pkgs/mod_lib_140"), &lib140);

    let alpha = write_module_package(
        root_dir,
        "pkgs/mod_alpha_100",
        "mod_alpha",
        "1.0.0",
        vec![dep("mod_lib", "^1.2.0", store_source(&lib120_digest))],
        &[("src/alpha.themis", "module alpha id \"pkg.mod.alpha\" generation 1 aliasing tree_borrows do\nend\n")],
        Some(vec![("pkg.mod.alpha", "src/alpha.themis")]),
    );
    let alpha_digest = put_package(&store, &root_dir.join("pkgs/mod_alpha_100"), &alpha);

    let root_manifest = write_module_package(
        root_dir,
        "root",
        "mod_root",
        "0.1.0",
        vec![
            dep("mod_alpha", "=1.0.0", store_source(&alpha_digest)),
            dep("mod_lib", "^1.0.0", store_source(&lib140_digest)),
        ],
        &[
            ("src/app.themis", APP_SOURCE),
            ("src/util.themis", "module util id \"mvs.util\" generation 1 aliasing tree_borrows do\nend\n"),
        ],
        Some(vec![
            ("mvs.app", "src/app.themis"),
            ("mvs.util", "src/util.themis"),
        ]),
    );
    let lock = release_lock(root_dir, &root_manifest, &store);
    let pins: Vec<(&str, String)> = lock
        .pins()
        .iter()
        .map(|pin| (pin.name.as_str(), pin.version.to_text()))
        .collect();
    assert_eq!(
        pins,
        vec![
            ("mod_alpha", "1.0.0".to_string()),
            ("mod_core", "1.0.0".to_string()),
            ("mod_lib", "1.2.0".to_string())
        ]
    );

    let table = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &store,
        root_dir,
        None,
    )
    .unwrap();
    let ids: Vec<&str> = table.modules().iter().map(|m| m.module_id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "mvs.app",
            "mvs.util",
            "pkg.mod.alpha",
            "pkg.mod.core",
            "pkg.mod.lib"
        ]
    );
    let lib = table.module("pkg.mod.lib").unwrap();
    assert_eq!(lib.version.to_text(), "1.2.0");
    assert_eq!(lib.content_hash, lib120_digest);
    assert_eq!(lib.source_kind.as_str(), "store");
    assert_eq!(lib.source_locator, lib120_digest.locator());
    assert!(lib.resolved_path.ends_with(
        Path::new("store")
            .join("sha-256")
            .join(&lib120_digest.digest[..2])
            .join(&lib120_digest.digest)
            .join("content")
            .join("src/lib.themis")
    ));
    // Neither the unselected 1.0.0/1.4.0 module nor their package appears.
    assert!(table
        .modules()
        .iter()
        .all(|m| m.content_hash != lib140_digest && m.content_hash != _lib100_digest));
    assert_eq!(table.modules().len(), 5);

    let value = table.to_value();
    validate_module_table_value(&value).unwrap();
    assert_eq!(module_table_hash(&value).unwrap(), table.table_hash);
}

#[test]
fn duplicate_module_id_across_packages_is_rejected() {
    let temp = TempDir::new();
    let store = temp.join("store");
    fs::create_dir_all(&store).unwrap();
    let root_dir = temp.path();
    let first = write_module_package(
        root_dir,
        "pkgs/dup_a",
        "dup_a",
        "1.0.0",
        vec![],
        &[("src/a.themis", "module a id \"pkg.dup\" generation 1 aliasing tree_borrows do\nend\n")],
        Some(vec![("pkg.dup", "src/a.themis")]),
    );
    let first_digest = put_package(&store, &root_dir.join("pkgs/dup_a"), &first);
    let second = write_module_package(
        root_dir,
        "pkgs/dup_b",
        "dup_b",
        "1.0.0",
        vec![],
        &[("src/b.themis", "module b id \"pkg.dup\" generation 1 aliasing tree_borrows do\nend\n")],
        Some(vec![("pkg.dup", "src/b.themis")]),
    );
    let second_digest = put_package(&store, &root_dir.join("pkgs/dup_b"), &second);
    let root_manifest = write_module_package(
        root_dir,
        "root",
        "dup_root",
        "0.1.0",
        vec![
            dep("dup_a", "=1.0.0", store_source(&first_digest)),
            dep("dup_b", "=1.0.0", store_source(&second_digest)),
        ],
        &[("src/main.themis", APP_SOURCE)],
        Some(vec![("dup.app", "src/main.themis")]),
    );
    let _lock = release_lock(root_dir, &root_manifest, &store);
    let error = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &store,
        root_dir,
        None,
    )
    .unwrap_err();
    assert_eq!(error.code, PKG_ERR_MODULE_DUPLICATE);
    assert!(error.message.contains("pkg.dup"), "{}", error.message);
    assert!(error.message.contains("dup_a"), "{}", error.message);
    assert!(error.message.contains("dup_b"), "{}", error.message);
}

#[test]
fn missing_module_listing_and_missing_module_file_fail_closed() {
    let temp = TempDir::new();
    let store = temp.join("store");
    fs::create_dir_all(&store).unwrap();
    let root_dir = temp.path();

    // Root manifest omits `modules`.
    let root_no_modules = write_module_package(
        root_dir,
        "root",
        "no_modules",
        "0.1.0",
        vec![],
        &[("src/main.themis", APP_SOURCE)],
        None,
    );
    release_lock(root_dir, &root_no_modules, &store);
    let error = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &store,
        root_dir,
        None,
    )
    .unwrap_err();
    assert_eq!(error.code, PKG_ERR_MODULE_MISSING);
    assert!(error.message.contains("modules"), "{}", error.message);

    // Dependency package omits `modules`.
    let dep_no_modules = write_module_package(
        root_dir,
        "pkgs/data_only",
        "data_only",
        "1.0.0",
        vec![],
        &[("src/data.txt", "data")],
        None,
    );
    let dep_digest = put_package(&store, &root_dir.join("pkgs/data_only"), &dep_no_modules);
    let root_with_data = write_module_package(
        root_dir,
        "root",
        "root_with_data",
        "0.1.0",
        vec![dep("data_only", "=1.0.0", store_source(&dep_digest))],
        &[("src/main.themis", APP_SOURCE)],
        Some(vec![("app.main", "src/main.themis")]),
    );
    release_lock(root_dir, &root_with_data, &store);
    let error = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &store,
        root_dir,
        None,
    )
    .unwrap_err();
    assert_eq!(error.code, PKG_ERR_MODULE_MISSING);
    assert!(error.message.contains("data_only"), "{}", error.message);

    // A listed module file is absent from the local package.
    let missing_file = write_module_package(
        root_dir,
        "root",
        "missing_file",
        "0.1.0",
        vec![],
        &[("src/main.themis", APP_SOURCE)],
        Some(vec![("app.main", "src/missing.themis")]),
    );
    release_lock(root_dir, &missing_file, &store);
    let error = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &store,
        root_dir,
        None,
    )
    .unwrap_err();
    assert_eq!(error.code, PKG_ERR_MODULE_MISSING);
    assert!(error.message.contains("src/missing.themis"), "{}", error.message);
    assert!(error.message.contains("app.main"), "{}", error.message);

    // A listed module file is absent from a store package whose content hash
    // still verifies because the manifest lists a path that never existed.
    let broken_store_package = write_module_package(
        root_dir,
        "pkgs/broken_store",
        "broken_store",
        "1.0.0",
        vec![],
        &[("src/lib.themis", LIB_SOURCE)],
        Some(vec![("pkg.lib", "src/missing.themis")]),
    );
    let broken_digest = put_package(
        &store,
        &root_dir.join("pkgs/broken_store"),
        &broken_store_package,
    );
    let root_for_broken = write_module_package(
        root_dir,
        "root",
        "root_for_broken",
        "0.1.0",
        vec![dep("broken_store", "=1.0.0", store_source(&broken_digest))],
        &[("src/main.themis", APP_SOURCE)],
        Some(vec![("app.main", "src/main.themis")]),
    );
    release_lock(root_dir, &root_for_broken, &store);
    let error = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &store,
        root_dir,
        None,
    )
    .unwrap_err();
    assert_eq!(error.code, PKG_ERR_MODULE_MISSING);
    assert!(error.message.contains("broken_store"), "{}", error.message);
}

#[test]
fn module_path_outside_content_tree_is_rejected() {
    for (tag, bad_module_path, files) in [
        (
            "manifest_record",
            "themis.manifest.json",
            vec![("src/main.themis", APP_SOURCE)],
        ),
        (
            "dot_themis_dir",
            ".themis/hidden.themis",
            vec![("src/main.themis", APP_SOURCE), (".themis/hidden.themis", APP_SOURCE)],
        ),
    ] {
        let temp = TempDir::new();
        let store = temp.join("store");
        fs::create_dir_all(&store).unwrap();
        let root_manifest = write_module_package(
            temp.path(),
            "root",
            "coverage",
            "0.1.0",
            vec![],
            &files,
            Some(vec![("app.main", bad_module_path)]),
        );
        release_lock(temp.path(), &root_manifest, &store);
        let error = resolve_from_files(
            &manifest_path(temp.path()),
            &lock_path(temp.path()),
            &store,
            temp.path(),
            None,
        )
        .unwrap_err();
        assert_eq!(error.code, PKG_ERR_SCHEMA, "case {}", tag);
        assert!(error.message.contains(bad_module_path), "case {}: {}", tag, error.message);
    }
}

#[cfg(unix)]
#[test]
fn module_path_traversing_a_symlink_is_rejected() {
    use std::os::unix::fs::symlink;

    let temp = TempDir::new();
    let store = temp.join("store");
    fs::create_dir_all(&store).unwrap();
    let root_dir = temp.path();
    let outside = root_dir.join("outside.themis");
    fs::write(&outside, APP_SOURCE).unwrap();
    let package_dir = root_dir.join("root");
    fs::create_dir_all(package_dir.join("src")).unwrap();
    symlink(&outside, package_dir.join("src/link.themis")).unwrap();
    let content_hash = package_content_hash(&package_dir).unwrap();
    let value = with_modules(
        manifest_value("link_root", "0.1.0", vec![], content_hash),
        Some(vec![("app.link", "src/link.themis")]),
    );
    write_file(&package_dir, "themis.manifest.json", &canonical(&value).unwrap());
    let root_manifest = Manifest::parse_value(value).unwrap();
    release_lock(root_dir, &root_manifest, &store);
    let error = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &store,
        root_dir,
        None,
    )
    .unwrap_err();
    assert_eq!(error.code, PKG_ERR_PATH_ABSOLUTE);
    assert!(
        error.message.contains("symbolic link"),
        "{}",
        error.message
    );
}

#[test]
fn store_content_verification_fails_on_tamper_missing_entry_and_missing_page() {
    let temp = TempDir::new();
    let store = temp.join("store");
    fs::create_dir_all(&store).unwrap();
    let root_dir = temp.path();
    let lib = write_module_package(
        root_dir,
        "pkgs/mod_lib",
        "mod_lib",
        "1.0.0",
        vec![],
        &[("src/lib.themis", LIB_SOURCE)],
        Some(vec![("pkg.lib", "src/lib.themis")]),
    );
    let lib_digest = put_package(&store, &root_dir.join("pkgs/mod_lib"), &lib);
    let root_manifest = write_module_package(
        root_dir,
        "root",
        "root_pkg",
        "0.1.0",
        vec![dep("mod_lib", "=1.0.0", store_source(&lib_digest))],
        &[("src/main.themis", APP_SOURCE)],
        Some(vec![("app.main", "src/main.themis")]),
    );
    release_lock(root_dir, &root_manifest, &store);

    let table = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &store,
        root_dir,
        None,
    )
    .unwrap();
    assert_eq!(table.modules().len(), 2);

    // Tampered store content.
    let entry = store::entry_dir(&store, &lib_digest);
    let content_file = entry.join("content/src/lib.themis");
    let original = fs::read(&content_file).unwrap();
    fs::write(
        &content_file,
        [original.as_slice(), &b"// tampered\n"[..]].concat(),
    )
    .unwrap();
    let error = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &store,
        root_dir,
        None,
    )
    .unwrap_err();
    assert_eq!(error.code, PKG_ERR_HASH_MISMATCH);
    assert!(error.message.contains(lib_digest.locator().as_str()), "{}", error.message);
    fs::write(&content_file, &original).unwrap();

    // Missing store entry.
    let missing_entry_store = temp.join("store_missing_entry");
    fs::create_dir_all(&missing_entry_store).unwrap();
    let error = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &missing_entry_store,
        root_dir,
        None,
    )
    .unwrap_err();
    assert_eq!(error.code, PKG_ERR_HASH_MISMATCH);
    assert!(error.message.contains("store entry missing"), "{}", error.message);
}

#[test]
fn development_local_path_modules_resolve_and_drift_fails() {
    let temp = TempDir::new();
    let store = temp.join("store");
    fs::create_dir_all(&store).unwrap();
    let root_dir = temp.path();
    write_module_package(
        root_dir,
        "local_lib",
        "local_lib",
        "1.0.0",
        vec![],
        &[("src/lib.themis", LIB_SOURCE)],
        Some(vec![("dev.lib", "src/lib.themis")]),
    );
    let root_manifest = write_module_package(
        root_dir,
        "root",
        "dev_root",
        "0.1.0",
        vec![dep("local_lib", "^1.0.0", local_source("local_lib"))],
        &[("src/app.themis", APP_SOURCE)],
        Some(vec![("dev.app", "src/app.themis")]),
    );
    let lock = development_lock(root_dir, &root_manifest, &store);
    assert_eq!(lock.build_profile(), BuildProfile::Development);

    // The lock profile is the default when no explicit profile is given.
    let table = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &store,
        root_dir,
        None,
    )
    .unwrap();
    assert_eq!(table.build_profile, BuildProfile::Development);
    let ids: Vec<&str> = table.modules().iter().map(|m| m.module_id.as_str()).collect();
    assert_eq!(ids, vec!["dev.app", "dev.lib"]);
    let lib = table.module("dev.lib").unwrap();
    assert_eq!(lib.source_kind.as_str(), "local_path");
    assert_eq!(lib.source_locator, "local_lib");
    assert_eq!(lib.resolved_path, root_dir.join("local_lib/src/lib.themis"));
    assert_eq!(table.root().0, "dev_root");
    validate_module_table_value(&table.to_value()).unwrap();

    // Release profile rejects the development lock.
    let error = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &store,
        root_dir,
        Some(BuildProfile::Release),
    )
    .unwrap_err();
    assert_eq!(error.code, PKG_ERR_UNPINNED_DEP);

    // Local module drift invalidates the pinned content hash.
    let lib_file = root_dir.join("local_lib/src/lib.themis");
    let original = fs::read(&lib_file).unwrap();
    fs::write(&lib_file, [original.as_slice(), &b"// drift\n"[..]].concat()).unwrap();
    let error = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &store,
        root_dir,
        None,
    )
    .unwrap_err();
    assert_eq!(error.code, PKG_ERR_HASH_MISMATCH);
    fs::write(&lib_file, &original).unwrap();

    // A missing local package directory gets a package-level error.
    fs::rename(root_dir.join("local_lib"), root_dir.join("local_lib_moved")).unwrap();
    let error = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &store,
        root_dir,
        None,
    )
    .unwrap_err();
    assert_eq!(error.code, PKG_ERR_PACKAGE_MISSING);
    assert!(error.message.contains("local_lib"), "{}", error.message);
}

#[test]
fn stale_lock_and_unpinned_dependency_fail_before_module_resolution() {
    let temp = TempDir::new();
    let store = temp.join("store");
    fs::create_dir_all(&store).unwrap();
    let root_dir = temp.path();
    let lib = write_module_package(
        root_dir,
        "pkgs/mod_lib",
        "mod_lib",
        "1.0.0",
        vec![],
        &[("src/lib.themis", LIB_SOURCE)],
        Some(vec![("pkg.lib", "src/lib.themis")]),
    );
    let lib_digest = put_package(&store, &root_dir.join("pkgs/mod_lib"), &lib);
    let root_manifest = write_module_package(
        root_dir,
        "root",
        "root_pkg",
        "0.1.0",
        vec![dep("mod_lib", "=1.0.0", store_source(&lib_digest))],
        &[("src/main.themis", APP_SOURCE)],
        Some(vec![("app.main", "src/main.themis")]),
    );
    release_lock(root_dir, &root_manifest, &store);

    // Change the manifest without regenerating the lock.
    let mut value = root_manifest.value.clone();
    if let Value::Object(map) = &mut value {
        map.insert(
            "source_revision".to_string(),
            Value::String("rev-changed".to_string()),
        );
    }
    write_file(
        &root_dir.join("root"),
        "themis.manifest.json",
        &canonical(&value).unwrap(),
    );
    let error = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &store,
        root_dir,
        None,
    )
    .unwrap_err();
    assert_eq!(error.code, PKG_ERR_LOCK_STALE);

    // A development lock that omits a declared dependency is not a complete
    // package set even though verify-lock does not traverse dependencies in
    // the development profile.
    write_file(
        &root_dir.join("root"),
        "themis.manifest.json",
        &canonical(&root_manifest.value).unwrap(),
    );
    let incomplete = make_lock(&root_manifest, BuildProfile::Development, &[]);
    write_file(
        &root_dir.join("root"),
        "themis.lock.json",
        &incomplete.to_canonical_bytes().unwrap(),
    );
    let error = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &store,
        root_dir,
        None,
    )
    .unwrap_err();
    assert_eq!(error.code, PKG_ERR_UNPINNED_DEP);
    assert!(error.message.contains("mod_lib"), "{}", error.message);
}

#[test]
fn table_digest_is_portable_and_record_validation_is_closed() {
    let temp = TempDir::new();
    let store = temp.join("store");
    fs::create_dir_all(&store).unwrap();
    let root_dir = temp.path();
    let root_manifest = write_module_package(
        root_dir,
        "root",
        "portable",
        "0.1.0",
        vec![],
        &[("src/main.themis", APP_SOURCE)],
        Some(vec![("app.main", "src/main.themis")]),
    );
    release_lock(root_dir, &root_manifest, &store);
    let first = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &store,
        root_dir,
        None,
    )
    .unwrap();
    let second = resolve_from_files(
        &manifest_path(root_dir),
        &lock_path(root_dir),
        &store,
        root_dir,
        None,
    )
    .unwrap();
    assert_eq!(first.canonical_bytes().unwrap(), second.canonical_bytes().unwrap());
    assert_eq!(first.table_hash, second.table_hash);

    // Same relative layout under a different absolute root: resolved paths
    // differ but the table digest does not.
    let other = TempDir::new();
    let other_store = other.join("store");
    fs::create_dir_all(&other_store).unwrap();
    let other_manifest = write_module_package(
        other.path(),
        "root",
        "portable",
        "0.1.0",
        vec![],
        &[("src/main.themis", APP_SOURCE)],
        Some(vec![("app.main", "src/main.themis")]),
    );
    release_lock(other.path(), &other_manifest, &other_store);
    let other_table = resolve_from_files(
        &manifest_path(other.path()),
        &lock_path(other.path()),
        &other_store,
        other.path(),
        None,
    )
    .unwrap();
    assert_eq!(first.table_hash, other_table.table_hash);
    assert_ne!(
        first.module("app.main").unwrap().resolved_path,
        other_table.module("app.main").unwrap().resolved_path
    );
    assert_ne!(
        first.canonical_bytes().unwrap(),
        other_table.canonical_bytes().unwrap()
    );

    // Closed record validation and digest mismatch detection.
    let value = first.to_value();
    let mut extra = value.clone();
    if let Value::Object(map) = &mut extra {
        map.insert("unexpected".to_string(), Value::Null);
    }
    assert_eq!(
        validate_module_table_value(&extra).unwrap_err().code,
        PKG_ERR_SCHEMA
    );
    let mut digest_tampered = value.clone();
    if let Value::Object(map) = &mut digest_tampered {
        map.insert(
            "table_hash".to_string(),
            Digest::sha256(b"wrong").to_value(),
        );
    }
    assert_eq!(
        validate_module_table_value(&digest_tampered).unwrap_err().code,
        PKG_ERR_HASH_MISMATCH
    );
    // A single-module table cannot be unsorted; add a second module from the
    // record itself to exercise ordering and duplicate checks.
    let mut two = value.clone();
    if let Value::Object(map) = &mut two {
        let module = map
            .get("modules")
            .and_then(Value::as_array)
            .unwrap()
            .first()
            .cloned()
            .unwrap();
        let mut second_module = module.clone();
        if let Value::Object(module_map) = &mut second_module {
            module_map.insert(
                "module_id".to_string(),
                Value::String("app.zeta".to_string()),
            );
        }
        map.insert(
            "modules".to_string(),
            Value::Array(vec![second_module, module]),
        );
    }
    assert_eq!(
        validate_module_table_value(&two).unwrap_err().code,
        PKG_ERR_SCHEMA
    );
    let mut duplicated = value.clone();
    if let Value::Object(map) = &mut duplicated {
        let module = map
            .get("modules")
            .and_then(Value::as_array)
            .unwrap()
            .first()
            .cloned()
            .unwrap();
        map.insert(
            "modules".to_string(),
            Value::Array(vec![module.clone(), module]),
        );
    }
    assert_eq!(
        validate_module_table_value(&duplicated).unwrap_err().code,
        PKG_ERR_MODULE_DUPLICATE
    );
}

#[test]
fn public_request_api_accepts_loaded_records() {
    let temp = TempDir::new();
    let store = temp.join("store");
    fs::create_dir_all(&store).unwrap();
    let root_manifest = write_module_package(
        temp.path(),
        "root",
        "api_root",
        "0.1.0",
        vec![],
        &[("src/main.themis", APP_SOURCE)],
        Some(vec![("app.main", "src/main.themis")]),
    );
    let lock = release_lock(temp.path(), &root_manifest, &store);
    let manifest = Manifest::from_file(&manifest_path(temp.path())).unwrap();
    let table = resolve(&ModuleTableRequest {
        manifest_path: &manifest_path(temp.path()),
        manifest: &manifest,
        lock: &lock,
        store_root: &store,
        root_dir: temp.path(),
        profile: BuildProfile::Release,
    })
    .unwrap();
    assert_eq!(table.modules().len(), 1);
    assert_eq!(table.module("app.main").unwrap().package, "api_root");
}

fn run_cli(cwd: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_themis-pkg"))
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn cli_module_table_json_is_canonical_deterministic_and_relative() {
    let temp = TempDir::new();
    let store = temp.join("store");
    fs::create_dir_all(&store).unwrap();
    let root_manifest = write_module_package(
        temp.path(),
        "root",
        "cli_root",
        "0.1.0",
        vec![],
        &[("src/main.themis", APP_SOURCE)],
        Some(vec![("app.main", "src/main.themis")]),
    );
    let resolve_out = run_cli(
        temp.path(),
        &[
            "resolve",
            "--manifest",
            "root/themis.manifest.json",
            "--lock-out",
            "root/themis.lock.json",
            "--store",
            "store",
            "--profile",
            "release",
        ],
    );
    assert!(
        resolve_out.status.success(),
        "resolve stderr: {}",
        String::from_utf8_lossy(&resolve_out.stderr)
    );
    let _ = root_manifest;

    // Positional manifest, lock profile inferred, JSON on stdout.
    let first = run_cli(
        temp.path(),
        &[
            "module-table",
            "root/themis.manifest.json",
            "--lock",
            "root/themis.lock.json",
            "--store",
            "store",
            "--json",
        ],
    );
    assert!(
        first.status.success(),
        "module-table stderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    let stdout = String::from_utf8(first.stdout.clone()).unwrap();
    let parsed = parse_json_strict(stdout.trim_end().as_bytes()).unwrap();
    validate_module_table_value(&parsed).unwrap();
    assert_eq!(
        stdout.trim_end().as_bytes(),
        canonical(&parsed).unwrap().as_slice()
    );
    assert_eq!(
        parsed
            .get("modules")
            .and_then(Value::as_array)
            .unwrap()
            .first()
            .and_then(|module| module.get("resolved_path"))
            .and_then(Value::as_str),
        Some("root/src/main.themis")
    );
    let second = run_cli(
        temp.path(),
        &[
            "module-table",
            "root/themis.manifest.json",
            "--lock",
            "root/themis.lock.json",
            "--store",
            "store",
            "--json",
        ],
    );
    assert!(second.status.success());
    assert_eq!(first.stdout, second.stdout);

    // --manifest flag and --out write the canonical record without a newline.
    let out_path = temp.join("table.json");
    let third = run_cli(
        temp.path(),
        &[
            "module-table",
            "--manifest",
            "root/themis.manifest.json",
            "--lock",
            "root/themis.lock.json",
            "--store",
            "store",
            "--json",
            "--out",
            "table.json",
        ],
    );
    assert!(
        third.status.success(),
        "module-table --out stderr: {}",
        String::from_utf8_lossy(&third.stderr)
    );
    let written = fs::read(&out_path).unwrap();
    assert_eq!(written, canonical(&parsed).unwrap());
    assert!(!written.ends_with(b"\n"));

    // Human-readable projection still exits 0 and reports the digest.
    let human = run_cli(
        temp.path(),
        &[
            "module-table",
            "root/themis.manifest.json",
            "--lock",
            "root/themis.lock.json",
            "--store",
            "store",
        ],
    );
    assert!(human.status.success());
    let human_text = String::from_utf8(human.stdout).unwrap();
    assert!(human_text.contains("table_hash"), "{}", human_text);
    assert!(human_text.contains("app.main"), "{}", human_text);
}

#[test]
fn cli_module_table_reports_errors_with_codes() {
    let temp = TempDir::new();
    let store = temp.join("store");
    fs::create_dir_all(&store).unwrap();
    let root_dir = temp.path();
    // Missing module file: resolve succeeds, module-table fails.
    let root_manifest = write_module_package(
        root_dir,
        "root",
        "cli_missing",
        "0.1.0",
        vec![],
        &[("src/main.themis", APP_SOURCE)],
        Some(vec![("app.main", "src/missing.themis")]),
    );
    let _ = root_manifest;
    let resolve_out = run_cli(
        temp.path(),
        &[
            "resolve",
            "--manifest",
            "root/themis.manifest.json",
            "--lock-out",
            "root/themis.lock.json",
            "--store",
            "store",
            "--profile",
            "release",
        ],
    );
    assert!(resolve_out.status.success());
    let out = run_cli(
        temp.path(),
        &[
            "module-table",
            "root/themis.manifest.json",
            "--lock",
            "root/themis.lock.json",
            "--store",
            "store",
            "--json",
        ],
    );
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains(PKG_ERR_MODULE_MISSING), "{}", stderr);
    assert!(stderr.contains("src/missing.themis"), "{}", stderr);
    assert!(out.stdout.is_empty(), "stdout: {}", String::from_utf8_lossy(&out.stdout));

    // A 1.0 root manifest without modules is not module-aware.
    let old_root = temp.join("old_root");
    fs::create_dir_all(old_root.join("src")).unwrap();
    write_file(&old_root, "src/main.themis", APP_SOURCE.as_bytes());
    let content_hash = package_content_hash(&old_root).unwrap();
    let old_value = manifest_value("old_root", "0.1.0", vec![], content_hash);
    write_file(&old_root, "themis.manifest.json", &canonical(&old_value).unwrap());
    let resolve_old = run_cli(
        temp.path(),
        &[
            "resolve",
            "--manifest",
            "old_root/themis.manifest.json",
            "--lock-out",
            "old_root/themis.lock.json",
            "--store",
            "store",
            "--profile",
            "release",
        ],
    );
    assert!(resolve_old.status.success());
    let out = run_cli(
        temp.path(),
        &[
            "module-table",
            "old_root/themis.manifest.json",
            "--lock",
            "old_root/themis.lock.json",
            "--store",
            "store",
            "--json",
        ],
    );
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains(PKG_ERR_MODULE_MISSING),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

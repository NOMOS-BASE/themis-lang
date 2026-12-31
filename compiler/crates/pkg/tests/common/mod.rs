#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use themis_pkg::digest::{package_content_hash, Digest};
use themis_pkg::json_util::{canonical, obj};
use themis_pkg::lock::{build_lock_value, BuildProfile, LockRecord, Pin, YankStatus};
use themis_pkg::manifest::{Manifest, Source, SourceKind};
use themis_pkg::resolver::{DirProvider, MemoryProvider, ResolveOptions};
use themis_pkg::yank::YankIndex;
use themis_pkg::{resolver, store};
use themis_tir::Value;

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub struct TempDir {
    pub path: PathBuf,
}

impl TempDir {
    pub fn new() -> TempDir {
        let counter = COUNTER.fetch_add(1, Ordering::SeqCst);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "themis-pkg-test-{}-{}-{}",
            std::process::id(),
            counter,
            nanos
        ));
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }

    pub fn join(&self, rel: &str) -> PathBuf {
        self.path.join(rel)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub fn write_file(root: &Path, rel: &str, bytes: &[u8]) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, bytes).unwrap();
}

pub fn default_targets() -> Value {
    Value::Array(vec![obj(vec![
        (
            "triple",
            Value::String("arm64-apple-macosx14.0.0".to_string()),
        ),
        ("abi_profile_version", Value::String("0.0.1".to_string())),
        ("cpu", Value::String("generic".to_string())),
        ("features", Value::Array(vec![])),
    ])])
}

pub fn manifest_value(name: &str, version: &str, deps: Vec<Value>, content_hash: Digest) -> Value {
    obj(vec![
        ("schema_version", Value::String("1.0".to_string())),
        ("record_kind", Value::String("package_manifest".to_string())),
        ("name", Value::String(name.to_string())),
        ("version", Value::String(version.to_string())),
        (
            "source_revision",
            Value::String("rev-test-0001".to_string()),
        ),
        ("content_hash", content_hash.to_value()),
        ("dependencies", Value::Array(deps)),
        ("targets", default_targets()),
        ("capability_requirements", Value::Array(vec![])),
        ("license", Value::String("Apache-2.0".to_string())),
        ("policy_metadata", Value::Null),
        ("provenance", Value::Null),
    ])
}

pub fn write_package(
    root: &Path,
    dir: &str,
    name: &str,
    version: &str,
    deps: Vec<Value>,
    files: &[(&str, &str)],
) -> Manifest {
    let package_dir = root.join(dir);
    fs::create_dir_all(&package_dir).unwrap();
    for (rel, content) in files {
        write_file(&package_dir, rel, content.as_bytes());
    }
    let content_hash = package_content_hash(&package_dir).unwrap();
    let value = manifest_value(name, version, deps, content_hash);
    let bytes = canonical(&value).unwrap();
    write_file(&package_dir, "themis.manifest.json", &bytes);
    Manifest::parse_value(value).unwrap()
}

pub fn store_source(digest: &Digest) -> Value {
    obj(vec![
        ("kind", Value::String("store".to_string())),
        ("locator", Value::String(digest.locator())),
    ])
}

pub fn local_source(locator: &str) -> Value {
    obj(vec![
        ("kind", Value::String("local_path".to_string())),
        ("locator", Value::String(locator.to_string())),
    ])
}

pub fn source_local(locator: &str) -> Source {
    Source {
        kind: SourceKind::LocalPath,
        locator: locator.to_string(),
    }
}

pub fn source_store(digest: &Digest) -> Source {
    Source {
        kind: SourceKind::Store,
        locator: digest.locator(),
    }
}

pub fn dep(name: &str, requirement: &str, source: Value) -> Value {
    obj(vec![
        ("name", Value::String(name.to_string())),
        ("requirement", Value::String(requirement.to_string())),
        ("source", source),
    ])
}

pub fn fake_manifest(name: &str, version: &str, deps: Vec<Value>, tag: &str) -> Manifest {
    let content_hash = Digest::sha256(tag.as_bytes());
    Manifest::parse_value(manifest_value(name, version, deps, content_hash)).unwrap()
}

pub fn put_package(store_root: &Path, manifest: &Manifest, package_dir: &Path) -> Digest {
    store::put(store_root, manifest, package_dir, None).unwrap();
    manifest.content_hash().unwrap()
}

pub fn memory_provider(entries: Vec<(Source, Vec<Manifest>)>) -> MemoryProvider {
    let mut map = BTreeMap::new();
    for (source, manifests) in entries {
        map.insert(source.key(), manifests);
    }
    MemoryProvider { map }
}

pub fn yank_index(entries: &[(&str, &str)]) -> YankIndex {
    let entry_values: Vec<Value> = entries
        .iter()
        .map(|(name, version)| {
            obj(vec![
                ("schema_version", Value::String("1.0".to_string())),
                ("record_kind", Value::String("package_yank".to_string())),
                ("name", Value::String(name.to_string())),
                ("version", Value::String(version.to_string())),
                (
                    "content_hash",
                    Digest::sha256(format!("yank-{}-{}", name, version).as_bytes()).to_value(),
                ),
                ("yanked", Value::Bool(true)),
                ("reason", Value::String("test yank".to_string())),
                (
                    "source_revision",
                    Value::String("rev-test-0001".to_string()),
                ),
            ])
        })
        .collect();
    let value = obj(vec![
        ("schema_version", Value::String("1.0".to_string())),
        (
            "record_kind",
            Value::String("package_yank_index".to_string()),
        ),
        ("entries", Value::Array(entry_values)),
    ]);
    YankIndex::parse(&value).unwrap()
}

pub fn set_nested(value: &Value, path: &[&str], new_value: Value) -> Value {
    if path.is_empty() {
        return new_value;
    }
    let mut map = value.as_object().unwrap().clone();
    let key = path[0];
    if path.len() == 1 {
        map.insert(key.to_string(), new_value);
    } else {
        let child = map.get(key).unwrap().clone();
        map.insert(key.to_string(), set_nested(&child, &path[1..], new_value));
    }
    Value::Object(map)
}

pub fn remove_nested(value: &Value, path: &[&str]) -> Value {
    let mut map = value.as_object().unwrap().clone();
    let key = path[0];
    if path.len() == 1 {
        map.remove(key);
    } else {
        let child = map.get(key).unwrap().clone();
        map.insert(key.to_string(), remove_nested(&child, &path[1..]));
    }
    Value::Object(map)
}

pub struct ReleaseSetup {
    pub root_dir: PathBuf,
    pub manifest: Manifest,
    pub lock: LockRecord,
    pub lock_bytes: Vec<u8>,
    pub store: PathBuf,
    pub dep_digest: Digest,
    pub dep_dir: PathBuf,
}

pub fn release_setup(root: &TempDir) -> ReleaseSetup {
    let store = root.join("store");
    fs::create_dir_all(&store).unwrap();
    let dep_manifest = write_package(
        root.path(),
        "m",
        "m",
        "1.0.0",
        vec![],
        &[("src/lib.ans", "m source\n")],
    );
    let dep_dir = root.join("m");
    let dep_digest = put_package(&store, &dep_manifest, &dep_dir);
    let root_manifest = write_package(
        root.path(),
        "root",
        "root_pkg",
        "0.1.0",
        vec![dep("m", "=1.0.0", store_source(&dep_digest))],
        &[("src/main.ans", "root source\n")],
    );
    let root_dir = root.join("root");
    let mut provider = DirProvider {
        root_dir: root.path(),
        store_dir: Some(&store),
    };
    let options = ResolveOptions {
        profile: BuildProfile::Release,
        existing: None,
    };
    let yanks = YankIndex::empty();
    let outcome = resolver::resolve(&root_manifest, &mut provider, &yanks, &options).unwrap();
    write_file(&root_dir, "themis.lock.json", &outcome.lock);
    let lock = LockRecord::parse_bytes(&outcome.lock).unwrap();
    ReleaseSetup {
        root_dir,
        manifest: root_manifest,
        lock,
        lock_bytes: outcome.lock,
        store,
        dep_digest,
        dep_dir,
    }
}

pub fn make_pin(
    name: &str,
    version: &str,
    content_hash: Digest,
    source: Source,
    yank_status: YankStatus,
) -> Pin {
    Pin {
        name: name.to_string(),
        version: themis_pkg::semver::Version::parse(version).unwrap(),
        content_hash,
        source,
        yank_status,
    }
}

pub fn make_lock(manifest: &Manifest, profile: BuildProfile, pins: &[Pin]) -> LockRecord {
    let value = build_lock_value(manifest, profile, pins).unwrap();
    LockRecord::parse_value(value).unwrap()
}

//! Deterministic package module table (`themis.package_module_table.v1`).
//!
//! The table binds the root package and the MVS-selected lock pins to the
//! module IDs each package owns. Package selection stays package-level in the
//! lock; this module only derives the module view from the verified package
//! set. It verifies the lock and every package content hash before reading a
//! module source, and it fails closed on duplicate module IDs, invalid or
//! escaping paths, missing listings and missing module files.
//!
//! `resolved_path` is the path the resolver opened (absolute when the
//! invocation roots are absolute). It is excluded from `table_hash`, so the
//! table digest binds module identity, package identity, content hashes,
//! source kinds and package-relative paths but not the checkout location.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use themis_tir::Value;

use crate::digest::{package_content_hash, validate_rel_path, Digest};
use crate::error::{
    hash_mismatch, module_duplicate, module_missing, package_missing, path_absolute, schema,
    unpinned_dep, Result,
};
use crate::json_util::{
    canonical, canonical_string, check_closed, is_ascii_non_empty, need_str, need_value, obj,
};
use crate::lock::{BuildProfile, LockRecord, Pin};
use crate::manifest::{
    validate_module_id, validate_package_name, Manifest, ModuleEntry, SourceKind,
};
use crate::semver::Version;
use crate::store;
use crate::verify;
use crate::yank::YankIndex;

pub const PACKAGE_MODULE_TABLE_SCHEMA: &str = "themis.package_module_table.v1";
pub const PACKAGE_MODULE_TABLE_RECORD_KIND: &str = "package_module_table";

/// Top-level files the package content tree excludes; a module source cannot
/// be one of them because then the content hash would not cover it.
const EXCLUDED_TOP_FILES: [&str; 5] = [
    "themis.manifest.json",
    "themis.lock.json",
    "themis.provenance.json",
    "reproducibility-report.json",
    "resolver-determinism-report.json",
];

#[derive(Debug, Clone)]
pub struct ModuleRecord {
    pub module_id: String,
    pub package: String,
    pub version: Version,
    pub content_hash: Digest,
    pub package_path: String,
    pub resolved_path: PathBuf,
    pub source_kind: SourceKind,
    pub source_locator: String,
}

impl ModuleRecord {
    pub fn resolved_path_text(&self) -> String {
        path_text(&self.resolved_path)
    }

    pub fn to_value(&self) -> Value {
        obj(vec![
            ("module_id", Value::String(self.module_id.clone())),
            ("package", Value::String(self.package.clone())),
            ("version", Value::String(self.version.to_text())),
            ("content_hash", self.content_hash.to_value()),
            (
                "source_kind",
                Value::String(self.source_kind.as_str().to_string()),
            ),
            (
                "source_locator",
                Value::String(self.source_locator.clone()),
            ),
            ("path", Value::String(self.package_path.clone())),
            (
                "resolved_path",
                Value::String(self.resolved_path_text()),
            ),
        ])
    }
}

/// Deterministic module table derived from a verified manifest, lock and
/// package set.
#[derive(Debug, Clone)]
pub struct ModuleTable {
    pub root_name: String,
    pub root_version: Version,
    pub root_manifest_hash: Digest,
    pub lock_hash: Digest,
    pub build_profile: BuildProfile,
    pub modules: Vec<ModuleRecord>,
    pub table_hash: Digest,
    pub value: Value,
}

impl ModuleTable {
    pub fn schema_version(&self) -> &'static str {
        PACKAGE_MODULE_TABLE_SCHEMA
    }

    pub fn modules(&self) -> &[ModuleRecord] {
        &self.modules
    }

    pub fn module(&self, module_id: &str) -> Option<&ModuleRecord> {
        self.modules
            .iter()
            .find(|module| module.module_id == module_id)
    }

    pub fn root(&self) -> (&str, Version) {
        (&self.root_name, self.root_version)
    }

    pub fn hash(&self) -> &Digest {
        &self.table_hash
    }

    pub fn to_value(&self) -> Value {
        self.value.clone()
    }

    pub fn canonical_bytes(&self) -> Result<Vec<u8>> {
        canonical(&self.value)
    }

    pub fn canonical_json(&self) -> Result<String> {
        canonical_string(&self.value)
    }
}

/// Inputs for module table resolution.
///
/// `manifest` and `lock` must be the records the caller verified or intends to
/// verify. The resolver re-runs lock verification over this pair, so a stale,
/// unverified or locally drifted package set fails before any module is read.
#[derive(Debug, Clone, Copy)]
pub struct ModuleTableRequest<'a> {
    pub manifest_path: &'a Path,
    pub manifest: &'a Manifest,
    pub lock: &'a LockRecord,
    pub store_root: &'a Path,
    pub root_dir: &'a Path,
    pub profile: BuildProfile,
}

fn path_text(path: &Path) -> String {
    let mut text = path.to_string_lossy().replace('\\', "/");
    while let Some(rest) = text.strip_prefix("./") {
        text = rest.to_string();
    }
    if text.is_empty() {
        ".".to_string()
    } else {
        text
    }
}

fn manifest_dir(manifest_path: &Path) -> &Path {
    manifest_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

/// Resolve a `local_path` package directory consistently with the resolver:
/// the locator is relative to `root_dir`. The fallback candidates match
/// `verify-lock` so a development lock verified by either command resolves the
/// same directory.
fn local_package_dir(root_dir: &Path, manifest_parent: &Path, locator: &str) -> Option<PathBuf> {
    let primary = root_dir.join(locator);
    if primary.is_dir() {
        return Some(primary);
    }
    if let Ok(cwd) = std::env::current_dir() {
        let candidate = cwd.join(locator);
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    let candidate = manifest_parent.join(locator);
    if candidate.is_dir() {
        return Some(candidate);
    }
    if let Some(parent) = manifest_parent.parent() {
        let candidate = parent.join(locator);
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    None
}

fn check_module_path_coverage(path: &str, module_id: &str, package: &str) -> Result<()> {
    let segments: Vec<&str> = path.split('/').collect();
    if segments.iter().any(|segment| *segment == ".themis") {
        return Err(schema(format!(
            "module '{}' in package '{}' path '{}' is under a `.themis` directory that the package content tree excludes",
            module_id, package, path
        )));
    }
    let first = segments.first().copied().unwrap_or("");
    if first.starts_with('.') {
        return Err(schema(format!(
            "module '{}' in package '{}' path '{}' is a hidden top-level path that the package content tree excludes",
            module_id, package, path
        )));
    }
    if segments.len() == 1 && EXCLUDED_TOP_FILES.contains(&first) {
        return Err(schema(format!(
            "module '{}' in package '{}' path '{}' is an excluded package record, not source covered by the content hash",
            module_id, package, path
        )));
    }
    Ok(())
}

struct PackageInfo {
    name: String,
    version: Version,
    content_hash: Digest,
    manifest: Manifest,
    package_dir: PathBuf,
    source_kind: SourceKind,
    source_locator: String,
    is_root: bool,
}

fn pin_package(
    pin: &Pin,
    manifest_parent: &Path,
    root_dir: &Path,
    store_root: &Path,
) -> Result<PackageInfo> {
    let (manifest, package_dir) = match pin.source.kind {
        SourceKind::Store => {
            if pin.source.locator != pin.content_hash.locator() {
                return Err(hash_mismatch(format!(
                    "pin '{}' store locator '{}' does not equal its content_hash locator '{}'",
                    pin.name,
                    pin.source.locator,
                    pin.content_hash.locator()
                )));
            }
            let manifest = store::load_entry_manifest(store_root, &pin.content_hash.locator())?;
            let package_dir = store::entry_dir(store_root, &pin.content_hash).join("content");
            (manifest, package_dir)
        }
        SourceKind::LocalPath => {
            let package_dir = local_package_dir(root_dir, manifest_parent, &pin.source.locator)
                .ok_or_else(|| {
                    package_missing(format!(
                        "local_path package '{}' {} at '{}' has no directory under root '{}'",
                        pin.name,
                        pin.version.to_text(),
                        pin.source.locator,
                        path_text(root_dir)
                    ))
                })?;
            let manifest = Manifest::from_file(&package_dir.join("themis.manifest.json"))?;
            // Re-verify the exact directory this table reads. `verify-lock`
            // resolves a local locator with its own fallback order; checking
            // here keeps the module source bound to the pin even when a
            // different directory with the same locator name exists.
            let recomputed = package_content_hash(&package_dir)?;
            if recomputed != pin.content_hash {
                return Err(hash_mismatch(format!(
                    "local_path pin '{}' content_hash {} != recomputed {} for '{}'",
                    pin.name,
                    pin.content_hash.locator(),
                    recomputed.locator(),
                    path_text(&package_dir)
                )));
            }
            if manifest.content_hash()? != recomputed {
                return Err(hash_mismatch(format!(
                    "local_path package '{}' manifest content_hash {} != recomputed {} for '{}'",
                    pin.name,
                    manifest.content_hash()?.locator(),
                    recomputed.locator(),
                    path_text(&package_dir)
                )));
            }
            (manifest, package_dir)
        }
    };
    if manifest.name() != pin.name || manifest.version()? != pin.version {
        return Err(hash_mismatch(format!(
            "package for pin '{}' {} names '{}' {}",
            pin.name,
            pin.version.to_text(),
            manifest.name(),
            manifest.version()?.to_text()
        )));
    }
    Ok(PackageInfo {
        name: pin.name.clone(),
        version: pin.version,
        content_hash: pin.content_hash.clone(),
        manifest,
        package_dir,
        source_kind: pin.source.kind,
        source_locator: pin.source.locator.clone(),
        is_root: false,
    })
}

fn build_module_record(pkg: &PackageInfo, entry: &ModuleEntry) -> Result<ModuleRecord> {
    check_module_path_coverage(&entry.path, &entry.id, &pkg.name)?;
    let resolved = pkg.package_dir.join(&entry.path);
    let canonical_package = fs::canonicalize(&pkg.package_dir).map_err(|error| {
        package_missing(format!(
            "package '{}' {} directory '{}' cannot be resolved: {}",
            pkg.name,
            pkg.version.to_text(),
            pkg.package_dir.display(),
            error
        ))
    })?;
    let expected = canonical_package.join(&entry.path);
    let canonical_file = fs::canonicalize(&resolved).map_err(|_| {
        module_missing(format!(
            "module '{}' in package '{}' {} path '{}' does not exist at '{}'",
            entry.id,
            pkg.name,
            pkg.version.to_text(),
            entry.path,
            path_text(&resolved)
        ))
    })?;
    if canonical_file != expected {
        return Err(path_absolute(format!(
            "module '{}' in package '{}' path '{}' escapes the package root or traverses a symbolic link",
            entry.id, pkg.name, entry.path
        )));
    }
    let metadata = fs::metadata(&canonical_file).map_err(|error| {
        module_missing(format!(
            "module '{}' in package '{}' path '{}' cannot be read: {}",
            entry.id, pkg.name, entry.path, error
        ))
    })?;
    if !metadata.is_file() {
        return Err(module_missing(format!(
            "module '{}' in package '{}' path '{}' is not a regular file",
            entry.id, pkg.name, entry.path
        )));
    }
    Ok(ModuleRecord {
        module_id: entry.id.clone(),
        package: pkg.name.clone(),
        version: pkg.version,
        content_hash: pkg.content_hash.clone(),
        package_path: entry.path.clone(),
        resolved_path: resolved,
        source_kind: pkg.source_kind,
        source_locator: pkg.source_locator.clone(),
    })
}

fn table_hash_projection(value: &Value) -> Result<Value> {
    let mut map = match value {
        Value::Object(map) => map.clone(),
        _ => return Err(schema("module table: expected object")),
    };
    map.remove("table_hash");
    if let Some(modules) = map.get("modules").cloned() {
        let stripped: Vec<Value> = match modules {
            Value::Array(items) => items
                .into_iter()
                .map(|item| match item {
                    Value::Object(mut object) => {
                        object.remove("resolved_path");
                        Value::Object(object)
                    }
                    other => other,
                })
                .collect(),
            other => return Err(schema(format!("module table: modules must be an array, got {:?}", other))),
        };
        map.insert("modules".to_string(), Value::Array(stripped));
    }
    Ok(Value::Object(map))
}

/// Compute the `table_hash` of a `themis.package_module_table.v1` record.
///
/// The projection excludes `table_hash` itself and each module's derived
/// `resolved_path`, so the digest is independent of the checkout and store
/// directory locations.
pub fn module_table_hash(value: &Value) -> Result<Digest> {
    Digest::sha256_of_record(&table_hash_projection(value)?)
}

/// Validate a `themis.package_module_table.v1` record and its `table_hash`.
pub fn validate_module_table_value(value: &Value) -> Result<()> {
    let ctx = "package_module_table";
    check_closed(
        value,
        &[
            "schema_version",
            "record_kind",
            "build_profile",
            "root",
            "lock_hash",
            "modules",
            "table_hash",
        ],
        ctx,
    )?;
    let schema_version = need_str(value, "schema_version", ctx)?;
    if schema_version != PACKAGE_MODULE_TABLE_SCHEMA {
        return Err(schema(format!(
            "{}: schema_version must be '{}'",
            ctx, PACKAGE_MODULE_TABLE_SCHEMA
        )));
    }
    let record_kind = need_str(value, "record_kind", ctx)?;
    if record_kind != PACKAGE_MODULE_TABLE_RECORD_KIND {
        return Err(schema(format!(
            "{}: record_kind must be '{}'",
            ctx, PACKAGE_MODULE_TABLE_RECORD_KIND
        )));
    }
    BuildProfile::parse(need_str(value, "build_profile", ctx)?)?;
    let root = need_value(value, "root", ctx)?;
    check_closed(
        root,
        &["name", "version", "manifest_hash", "content_hash"],
        "package_module_table.root",
    )?;
    validate_package_name(need_str(root, "name", "package_module_table.root")?)?;
    Version::parse(need_str(root, "version", "package_module_table.root")?)?;
    Digest::parse(
        need_value(root, "manifest_hash", "package_module_table.root")?,
        "package_module_table.root.manifest_hash",
    )?;
    Digest::parse(
        need_value(root, "content_hash", "package_module_table.root")?,
        "package_module_table.root.content_hash",
    )?;
    Digest::parse(
        need_value(value, "lock_hash", ctx)?,
        "package_module_table.lock_hash",
    )?;
    let modules = need_value(value, "modules", ctx)?
        .as_array()
        .ok_or_else(|| schema("package_module_table: modules must be an array"))?;
    let mut previous: Option<String> = None;
    for (index, module) in modules.iter().enumerate() {
        let module_ctx = format!("package_module_table.modules[{}]", index);
        check_closed(
            module,
            &[
                "module_id",
                "package",
                "version",
                "content_hash",
                "source_kind",
                "source_locator",
                "path",
                "resolved_path",
            ],
            &module_ctx,
        )?;
        let module_id = need_str(module, "module_id", &module_ctx)?.to_string();
        validate_module_id(&module_id)?;
        validate_package_name(need_str(module, "package", &module_ctx)?)?;
        Version::parse(need_str(module, "version", &module_ctx)?)?;
        Digest::parse(
            need_value(module, "content_hash", &module_ctx)?,
            &format!("{}.content_hash", module_ctx),
        )?;
        match need_str(module, "source_kind", &module_ctx)? {
            "store" | "local_path" => {}
            other => {
                return Err(schema(format!(
                    "{}: unknown source_kind '{}'",
                    module_ctx, other
                )))
            }
        }
        if !is_ascii_non_empty(need_str(module, "source_locator", &module_ctx)?) {
            return Err(schema(format!(
                "{}: source_locator must be non-empty ASCII",
                module_ctx
            )));
        }
        validate_rel_path(
            need_str(module, "path", &module_ctx)?,
            &format!("{}.path", module_ctx),
        )?;
        if !is_ascii_non_empty(need_str(module, "resolved_path", &module_ctx)?) {
            return Err(schema(format!(
                "{}: resolved_path must be non-empty ASCII",
                module_ctx
            )));
        }
        if let Some(prev) = &previous {
            if prev == &module_id {
                return Err(module_duplicate(format!(
                    "package_module_table: duplicate module ID '{}'",
                    module_id
                )));
            }
            if prev.as_bytes() >= module_id.as_bytes() {
                return Err(schema(
                    "package_module_table: modules must be sorted strictly ascending by module_id",
                ));
            }
        }
        previous = Some(module_id);
    }
    let recorded = Digest::parse(
        need_value(value, "table_hash", ctx)?,
        "package_module_table.table_hash",
    )?;
    let recomputed = module_table_hash(value)?;
    if recorded != recomputed {
        return Err(hash_mismatch(format!(
            "package_module_table: table_hash {} != recomputed {}",
            recorded.locator(),
            recomputed.locator()
        )));
    }
    Ok(())
}

/// Resolve the deterministic module table for a verified package set.
pub fn resolve(request: &ModuleTableRequest<'_>) -> Result<ModuleTable> {
    let manifest = request.manifest;
    let lock = request.lock;
    let store_root = request.store_root;
    let root_dir = request.root_dir;
    let profile = request.profile;
    let manifest_parent = manifest_dir(request.manifest_path);

    // Give a missing local_path package a clear error before the verifier's
    // manifest read would report only a missing file.
    for pin in lock.pins() {
        if pin.source.kind == SourceKind::LocalPath
            && local_package_dir(root_dir, manifest_parent, &pin.source.locator).is_none()
        {
            return Err(package_missing(format!(
                "local_path package '{}' {} at '{}' has no directory under root '{}'",
                pin.name,
                pin.version.to_text(),
                pin.source.locator,
                path_text(root_dir)
            )));
        }
    }

    let yanks = YankIndex::empty();
    let _warnings = verify::verify_lock_with_manifest(
        request.manifest_path,
        manifest,
        lock,
        store_root,
        &yanks,
        profile,
    )?;

    let root_entries = manifest.require_modules()?;

    let mut packages: Vec<PackageInfo> = Vec::with_capacity(lock.pins().len() + 1);
    packages.push(PackageInfo {
        name: manifest.name().to_string(),
        version: manifest.version()?,
        content_hash: manifest.content_hash()?,
        manifest: manifest.clone(),
        package_dir: manifest_parent.to_path_buf(),
        source_kind: SourceKind::LocalPath,
        source_locator: ".".to_string(),
        is_root: true,
    });

    let mut pinned_names: BTreeMap<String, bool> = BTreeMap::new();
    for pin in lock.pins() {
        pinned_names.insert(pin.name.clone(), true);
        let package = pin_package(pin, manifest_parent, root_dir, store_root)?;
        packages.push(package);
    }

    // The dependency closure must stay inside the resolved package set. The
    // release profile already checks this inside verify-lock; repeating it
    // here keeps development module tables from silently dropping packages.
    for package in &packages {
        for dependency in package.manifest.dependencies()? {
            if !pinned_names.contains_key(&dependency.name) {
                return Err(unpinned_dep(format!(
                    "dependency '{}' of package '{}' {} is not pinned in the lock",
                    dependency.name,
                    package.name,
                    package.version.to_text()
                )));
            }
        }
    }

    let mut records: Vec<ModuleRecord> = Vec::new();
    let mut by_module_id: BTreeMap<String, (String, Version, String)> = BTreeMap::new();
    for package in &packages {
        let entries: Vec<ModuleEntry> = if package.is_root {
            root_entries.clone()
        } else {
            package.manifest.require_modules()?
        };
        for entry in &entries {
            if let Some((owner, owner_version, owner_path)) = by_module_id.get(&entry.id) {
                return Err(module_duplicate(format!(
                    "module ID '{}' is declared by both '{}' {} ('{}') and '{}' {} ('{}'); module IDs must be globally unique in one module table",
                    entry.id,
                    owner,
                    owner_version.to_text(),
                    owner_path,
                    package.name,
                    package.version.to_text(),
                    entry.path
                )));
            }
            let record = build_module_record(package, entry)?;
            by_module_id.insert(
                entry.id.clone(),
                (
                    package.name.clone(),
                    package.version,
                    entry.path.clone(),
                ),
            );
            records.push(record);
        }
    }
    records.sort_by(|left, right| left.module_id.as_bytes().cmp(right.module_id.as_bytes()));

    let module_values: Vec<Value> = records.iter().map(ModuleRecord::to_value).collect();
    let root_value = obj(vec![
        ("name", Value::String(manifest.name().to_string())),
        ("version", Value::String(manifest.version()?.to_text())),
        ("manifest_hash", manifest.body_hash()?.to_value()),
        ("content_hash", manifest.content_hash()?.to_value()),
    ]);
    let mut record = obj(vec![
        (
            "schema_version",
            Value::String(PACKAGE_MODULE_TABLE_SCHEMA.to_string()),
        ),
        (
            "record_kind",
            Value::String(PACKAGE_MODULE_TABLE_RECORD_KIND.to_string()),
        ),
        (
            "build_profile",
            Value::String(profile.as_str().to_string()),
        ),
        ("root", root_value),
        ("lock_hash", lock.hash()?.to_value()),
        ("modules", Value::Array(module_values)),
    ]);
    let table_hash = module_table_hash(&record)?;
    let mut map = match &record {
        Value::Object(map) => map.clone(),
        _ => return Err(schema("module table: expected object")),
    };
    map.insert("table_hash".to_string(), table_hash.to_value());
    record = Value::Object(map);
    validate_module_table_value(&record)?;

    Ok(ModuleTable {
        root_name: manifest.name().to_string(),
        root_version: manifest.version()?,
        root_manifest_hash: manifest.body_hash()?,
        lock_hash: lock.hash()?,
        build_profile: profile,
        modules: records,
        table_hash,
        value: record,
    })
}

/// Load a manifest and lock from files and resolve the module table.
///
/// When `profile` is `None`, the lock's recorded build profile is used.
pub fn resolve_from_files(
    manifest_path: &Path,
    lock_path: &Path,
    store_root: &Path,
    root_dir: &Path,
    profile: Option<BuildProfile>,
) -> Result<ModuleTable> {
    let manifest = Manifest::from_file(manifest_path)?;
    let lock_bytes = fs::read(lock_path)
        .map_err(|error| schema(format!("cannot read lock {}: {}", lock_path.display(), error)))?;
    let lock = LockRecord::parse_bytes(&lock_bytes)?;
    let profile = profile.unwrap_or_else(|| lock.build_profile());
    resolve(&ModuleTableRequest {
        manifest_path,
        manifest: &manifest,
        lock: &lock,
        store_root,
        root_dir,
        profile,
    })
}

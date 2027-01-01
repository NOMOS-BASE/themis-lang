use std::path::Path;

use themis_tir::{parse_json_strict, Value};

use crate::digest::{validate_rel_path, Digest, CANONICALIZATION_VERSION};
use crate::error::{module_duplicate, module_missing, path_absolute, schema, Result};
use crate::json_util::{
    canonical, canonical_string, check_closed, is_ascii_non_empty, is_lower_hex_64, need_str,
    need_value, obj,
};
use crate::semver::{Requirement, Version};

pub const MANIFEST_SCHEMA_1_0: &str = "1.0";
pub const MANIFEST_SCHEMA_1_1: &str = "1.1";

pub fn validate_package_name(name: &str) -> Result<()> {
    if name.is_empty() || !name.is_ascii() {
        return Err(schema(format!("invalid package name '{}'", name)));
    }
    for segment in name.split('.') {
        let bytes = segment.as_bytes();
        if bytes.is_empty() {
            return Err(schema(format!("invalid package name '{}'", name)));
        }
        if !bytes[0].is_ascii_lowercase() {
            return Err(schema(format!("invalid package name '{}'", name)));
        }
        if !bytes[1..]
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
        {
            return Err(schema(format!("invalid package name '{}'", name)));
        }
    }
    Ok(())
}

/// Validate a stable module ID: dot-separated lower_snake_case segments, for
/// example `std.core.types` or `demo_app.main`.
pub fn validate_module_id(id: &str) -> Result<()> {
    if id.is_empty() || !id.is_ascii() {
        return Err(schema(format!("invalid module ID '{}'", id)));
    }
    for segment in id.split('.') {
        let bytes = segment.as_bytes();
        if bytes.is_empty() || !bytes[0].is_ascii_lowercase() {
            return Err(schema(format!("invalid module ID '{}'", id)));
        }
        if !bytes[1..]
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
        {
            return Err(schema(format!("invalid module ID '{}'", id)));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleEntry {
    pub id: String,
    pub path: String,
}

impl ModuleEntry {
    pub fn to_value(&self) -> Value {
        obj(vec![
            ("id", Value::String(self.id.clone())),
            ("path", Value::String(self.path.clone())),
        ])
    }
}

fn parse_module_entry(value: &Value, ctx: &str) -> Result<ModuleEntry> {
    check_closed(value, &["id", "path"], ctx)?;
    let id = need_str(value, "id", ctx)?.to_string();
    validate_module_id(&id)?;
    let path = need_str(value, "path", ctx)?.to_string();
    validate_rel_path(&path, ctx)?;
    Ok(ModuleEntry { id, path })
}

fn parse_modules(value: &Value, ctx: &str) -> Result<Vec<ModuleEntry>> {
    let items = value
        .as_array()
        .ok_or_else(|| schema(format!("{}: modules must be an array", ctx)))?;
    let mut out = Vec::with_capacity(items.len());
    let mut previous: Option<String> = None;
    for (index, item) in items.iter().enumerate() {
        let entry = parse_module_entry(item, &format!("{}.modules[{}]", ctx, index))?;
        if let Some(prev) = &previous {
            if prev == &entry.id {
                return Err(module_duplicate(format!(
                    "{}: duplicate module ID '{}' in modules",
                    ctx, entry.id
                )));
            }
            if prev.as_bytes() >= entry.id.as_bytes() {
                return Err(schema(format!(
                    "{}: modules must be sorted strictly ascending by id",
                    ctx
                )));
            }
        }
        previous = Some(entry.id.clone());
        out.push(entry);
    }
    Ok(out)
}

pub fn validate_capability(text: &str) -> Result<()> {
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_lowercase() {
        return Err(schema(format!("invalid capability '{}'", text)));
    }
    if !bytes[1..]
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_' || *b == b'.')
    {
        return Err(schema(format!("invalid capability '{}'", text)));
    }
    Ok(())
}

pub fn validate_feature(text: &str) -> Result<()> {
    if text.is_empty()
        || !text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    {
        return Err(schema(format!("invalid target feature '{}'", text)));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceKind {
    Store,
    LocalPath,
}

impl SourceKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            SourceKind::Store => "store",
            SourceKind::LocalPath => "local_path",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub kind: SourceKind,
    pub locator: String,
}

impl Source {
    pub fn parse(value: &Value, ctx: &str) -> Result<Source> {
        check_closed(value, &["kind", "locator"], ctx)?;
        let kind_text = need_str(value, "kind", ctx)?;
        let locator = need_str(value, "locator", ctx)?;
        if locator.is_empty() {
            return Err(schema(format!("{}: locator must be non-empty", ctx)));
        }
        let kind = match kind_text {
            "store" => {
                let (algo, digest) = locator.split_once(':').ok_or_else(|| {
                    schema(format!(
                        "{}: store locator must be <algorithm>:<digest>",
                        ctx
                    ))
                })?;
                if (algo != "sha-256" && algo != "blake3") || !is_lower_hex_64(digest) {
                    return Err(schema(format!(
                        "{}: invalid store locator '{}'",
                        ctx, locator
                    )));
                }
                SourceKind::Store
            }
            "local_path" => {
                validate_rel_path(locator, ctx).map_err(|e| {
                    if e.code == crate::error::PKG_ERR_PATH_ABSOLUTE {
                        path_absolute(format!(
                            "{}: local_path locator '{}' is not a relative path",
                            ctx, locator
                        ))
                    } else {
                        e
                    }
                })?;
                SourceKind::LocalPath
            }
            _ => {
                return Err(schema(format!(
                    "{}: unknown source kind '{}'",
                    ctx, kind_text
                )))
            }
        };
        Ok(Source {
            kind,
            locator: locator.to_string(),
        })
    }

    pub fn to_value(&self) -> Value {
        obj(vec![
            ("kind", Value::String(self.kind.as_str().to_string())),
            ("locator", Value::String(self.locator.clone())),
        ])
    }

    pub fn canonical_text(&self) -> String {
        canonical_string(&self.to_value()).unwrap_or_default()
    }

    pub fn key(&self) -> String {
        format!("{}:{}", self.kind.as_str(), self.locator)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    pub name: String,
    pub requirement: Requirement,
    pub source: Source,
}

fn parse_dependency(value: &Value, ctx: &str) -> Result<Dependency> {
    check_closed(value, &["name", "requirement", "source"], ctx)?;
    let name = need_str(value, "name", ctx)?.to_string();
    validate_package_name(&name)?;
    let req_text = need_str(value, "requirement", ctx)?;
    let requirement = Requirement::parse(req_text)?;
    let source_value = need_value(value, "source", ctx)?;
    let source = Source::parse(source_value, &format!("{}.source", ctx))?;
    Ok(Dependency {
        name,
        requirement,
        source,
    })
}

fn validate_dependencies(value: &Value, ctx: &str) -> Result<()> {
    let items = value
        .as_array()
        .ok_or_else(|| schema(format!("{}: expected array", ctx)))?;
    let mut previous: Option<String> = None;
    for (index, item) in items.iter().enumerate() {
        let dep = parse_dependency(item, &format!("{}.dependencies[{}]", ctx, index))?;
        if let Some(prev) = &previous {
            if prev.as_bytes() >= dep.name.as_bytes() {
                return Err(schema(format!(
                    "{}: dependencies must be sorted ascending by name with no duplicates",
                    ctx
                )));
            }
        }
        previous = Some(dep.name);
    }
    Ok(())
}

fn validate_targets(value: &Value, ctx: &str) -> Result<()> {
    let items = value
        .as_array()
        .ok_or_else(|| schema(format!("{}: targets must be an array", ctx)))?;
    if items.is_empty() {
        return Err(schema(format!("{}: targets must be non-empty", ctx)));
    }
    let mut previous: Option<String> = None;
    for (index, item) in items.iter().enumerate() {
        let target_ctx = format!("{}.targets[{}]", ctx, index);
        check_closed(
            item,
            &["triple", "abi_profile_version", "cpu", "features"],
            &target_ctx,
        )?;
        let triple = need_str(item, "triple", &target_ctx)?;
        if !is_ascii_non_empty(triple) {
            return Err(schema(format!(
                "{}: triple must be non-empty ASCII",
                target_ctx
            )));
        }
        let abi = need_str(item, "abi_profile_version", &target_ctx)?;
        if abi.is_empty() {
            return Err(schema(format!(
                "{}: abi_profile_version must be non-empty",
                target_ctx
            )));
        }
        let cpu = need_str(item, "cpu", &target_ctx)?;
        if cpu.is_empty() {
            return Err(schema(format!("{}: cpu must be non-empty", target_ctx)));
        }
        let features = need_value(item, "features", &target_ctx)?
            .as_array()
            .ok_or_else(|| schema(format!("{}: features must be an array", target_ctx)))?;
        let mut previous_feature: Option<String> = None;
        for feature in features {
            let text = feature
                .as_str()
                .ok_or_else(|| schema(format!("{}: feature must be a string", target_ctx)))?;
            validate_feature(text)?;
            if let Some(prev) = &previous_feature {
                if prev.as_bytes() >= text.as_bytes() {
                    return Err(schema(format!(
                        "{}: features must be sorted strictly ascending",
                        target_ctx
                    )));
                }
            }
            previous_feature = Some(text.to_string());
        }
        if let Some(prev) = &previous {
            if prev.as_bytes() >= triple.as_bytes() {
                return Err(schema(format!(
                    "{}: targets must be sorted strictly ascending by triple",
                    ctx
                )));
            }
        }
        previous = Some(triple.to_string());
    }
    Ok(())
}

fn validate_capabilities(value: &Value, ctx: &str) -> Result<()> {
    let items = value
        .as_array()
        .ok_or_else(|| schema(format!("{}: capability_requirements must be an array", ctx)))?;
    let mut previous: Option<String> = None;
    for item in items {
        let text = item.as_str().ok_or_else(|| {
            schema(format!(
                "{}: capability_requirements entries must be strings",
                ctx
            ))
        })?;
        validate_capability(text)?;
        if let Some(prev) = &previous {
            if prev.as_bytes() >= text.as_bytes() {
                return Err(schema(format!(
                    "{}: capability_requirements must be sorted strictly ascending",
                    ctx
                )));
            }
        }
        previous = Some(text.to_string());
    }
    Ok(())
}

fn validate_policy_metadata(value: &Value, ctx: &str) -> Result<()> {
    if matches!(value, Value::Null) {
        return Ok(());
    }
    check_closed(value, &["publish_allowed", "policy_ref"], ctx)?;
    let allowed = need_value(value, "publish_allowed", ctx)?
        .as_bool()
        .ok_or_else(|| schema(format!("{}: publish_allowed must be a boolean", ctx)))?;
    let _ = allowed;
    let policy_ref = need_value(value, "policy_ref", ctx)?;
    match policy_ref {
        Value::Null => {}
        Value::String(text) if !text.is_empty() => {}
        _ => {
            return Err(schema(format!(
                "{}: policy_ref must be a non-empty string or null",
                ctx
            )))
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct Manifest {
    pub value: Value,
}

impl Manifest {
    pub fn parse_bytes(bytes: &[u8]) -> Result<Manifest> {
        let value =
            parse_json_strict(bytes).map_err(|e| schema(format!("manifest JSON error: {}", e)))?;
        Manifest::parse_value(value)
    }

    pub fn parse_value(value: Value) -> Result<Manifest> {
        let ctx = "manifest";
        check_closed(
            &value,
            &[
                "schema_version",
                "record_kind",
                "name",
                "version",
                "source_revision",
                "content_hash",
                "dependencies",
                "targets",
                "capability_requirements",
                "license",
                "policy_metadata",
                "provenance",
                "modules",
            ],
            ctx,
        )?;
        let schema_version = need_str(&value, "schema_version", ctx)?;
        if schema_version != MANIFEST_SCHEMA_1_0 && schema_version != MANIFEST_SCHEMA_1_1 {
            return Err(schema(format!(
                "manifest: unsupported schema_version '{}'",
                schema_version
            )));
        }
        let record_kind = need_str(&value, "record_kind", ctx)?;
        if record_kind != "package_manifest" {
            return Err(schema(format!(
                "manifest: record_kind must be 'package_manifest'"
            )));
        }
        let name = need_str(&value, "name", ctx)?;
        validate_package_name(name)?;
        let version_text = need_str(&value, "version", ctx)?;
        Version::parse(version_text)?;
        let source_revision = need_str(&value, "source_revision", ctx)?;
        if !is_ascii_non_empty(source_revision) {
            return Err(schema("manifest: source_revision must be non-empty ASCII"));
        }
        let content_hash = need_value(&value, "content_hash", ctx)?;
        Digest::parse(content_hash, "manifest.content_hash")?;
        validate_dependencies(need_value(&value, "dependencies", ctx)?, ctx)?;
        validate_targets(need_value(&value, "targets", ctx)?, ctx)?;
        validate_capabilities(need_value(&value, "capability_requirements", ctx)?, ctx)?;
        let license = need_str(&value, "license", ctx)?;
        if license.is_empty() {
            return Err(schema("manifest: license must be non-empty"));
        }
        validate_policy_metadata(
            need_value(&value, "policy_metadata", ctx)?,
            "manifest.policy_metadata",
        )?;
        let provenance = need_value(&value, "provenance", ctx)?;
        if !matches!(provenance, Value::Null) {
            Digest::parse(provenance, "manifest.provenance")?;
        }
        if let Some(modules) = value.get("modules") {
            if schema_version == MANIFEST_SCHEMA_1_0 {
                return Err(schema(
                    "manifest: `modules` requires schema_version '1.1'; schema 1.0 does not define module entries",
                ));
            }
            let _ = parse_modules(modules, ctx)?;
        }
        Ok(Manifest { value })
    }

    pub fn from_file(path: &Path) -> Result<Manifest> {
        let basename = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if basename != "themis.manifest.json" {
            return Err(schema(format!(
                "manifest file must be named themis.manifest.json, got '{}'",
                basename
            )));
        }
        let bytes = std::fs::read(path)
            .map_err(|e| schema(format!("cannot read manifest {}: {}", path.display(), e)))?;
        Manifest::parse_bytes(&bytes)
    }

    pub fn name(&self) -> &str {
        self.value.get("name").and_then(Value::as_str).unwrap_or("")
    }

    pub fn schema_version(&self) -> &str {
        self.value
            .get("schema_version")
            .and_then(Value::as_str)
            .unwrap_or("")
    }

    /// The optional schema 1.1 `modules` listing.
    ///
    /// Returns `Ok(None)` when `modules` is absent (always the case for a
    /// schema 1.0 manifest). An explicitly empty array returns `Ok(Some([]))`
    /// and marks a data-only package.
    pub fn modules(&self) -> Result<Option<Vec<ModuleEntry>>> {
        match self.value.get("modules") {
            None => Ok(None),
            Some(value) => Ok(Some(parse_modules(value, "manifest")?)),
        }
    }

    /// The `modules` listing required by a module-aware build.
    ///
    /// A package that participates in a module table must declare the listing;
    /// use `modules: []` for a package that owns no modules.
    pub fn require_modules(&self) -> Result<Vec<ModuleEntry>> {
        match self.modules()? {
            Some(entries) => Ok(entries),
            None => Err(module_missing(format!(
                "package '{}' {} manifest has no `modules` listing; declare sorted `modules` entries under schema 1.1 (use `modules: []` for a data-only package)",
                self.name(),
                self.value.get("version").and_then(Value::as_str).unwrap_or("?")
            ))),
        }
    }

    pub fn version(&self) -> Result<Version> {
        Version::parse(need_str(&self.value, "version", "manifest")?)
    }

    pub fn source_revision(&self) -> &str {
        self.value
            .get("source_revision")
            .and_then(Value::as_str)
            .unwrap_or("")
    }

    pub fn content_hash(&self) -> Result<Digest> {
        Digest::parse(
            need_value(&self.value, "content_hash", "manifest")?,
            "manifest.content_hash",
        )
    }

    pub fn dependencies(&self) -> Result<Vec<Dependency>> {
        let items = need_value(&self.value, "dependencies", "manifest")?
            .as_array()
            .ok_or_else(|| schema("manifest: dependencies must be an array"))?;
        let mut out = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            out.push(parse_dependency(
                item,
                &format!("manifest.dependencies[{}]", index),
            )?);
        }
        Ok(out)
    }

    pub fn body_hash(&self) -> Result<Digest> {
        let mut map = match &self.value {
            Value::Object(map) => map.clone(),
            _ => return Err(schema("manifest: expected object")),
        };
        map.remove("provenance");
        Digest::sha256_of_record(&Value::Object(map))
    }

    pub fn targets(&self) -> Result<Vec<Value>> {
        let items = need_value(&self.value, "targets", "manifest")?
            .as_array()
            .ok_or_else(|| schema("manifest: targets must be an array"))?;
        Ok(items.clone())
    }

    pub fn target_profile(&self) -> Result<(String, String)> {
        let targets = self.targets()?;
        let first = targets
            .first()
            .ok_or_else(|| schema("manifest: targets must be non-empty"))?;
        let triple = need_str(first, "triple", "manifest.targets[0]")?.to_string();
        let abi = need_str(first, "abi_profile_version", "manifest.targets[0]")?.to_string();
        Ok((triple, abi))
    }

    pub fn canonical_bytes(&self) -> Result<Vec<u8>> {
        canonical(&self.value)
    }
}

pub fn canonicalization_version() -> &'static str {
    CANONICALIZATION_VERSION
}

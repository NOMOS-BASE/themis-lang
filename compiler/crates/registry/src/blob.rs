// SPDX-License-Identifier: Apache-2.0
//! Canonical content-addressed package blob (`themis.registry_package_blob.v1`).
//!
//! A blob is the transport and storage form of one published package version.
//! It embeds the canonical package manifest of THEMIS-PKG-001, the content
//! tree files as lowercase hex, the manifest `content_hash` echo and the
//! optional package provenance record bound by the manifest `provenance`
//! digest. The blob digest is the SHA-256 digest record of the canonical blob
//! bytes; the package content hash is the content hash of THEMIS-PKG-001
//! section 2.3.

use std::path::Path;

use themis_pkg::digest::{
    content_tree_files, package_content_hash_from_files, validate_rel_path, Digest,
};
use themis_pkg::error::hash_mismatch;
use themis_pkg::manifest::{validate_package_name, Manifest};
use themis_pkg::semver::Version;
use themis_tir::Value;

use crate::digest::{hex_decode, hex_encode, require_sha256, sha256_digest};
use crate::error::{RegistryError, Result, REG_ERR_HASH_MISMATCH};
use crate::json::{canonical, check_closed, is_ascii_non_empty, need_str, need_value, obj, schema};

pub const BLOB_SCHEMA_VERSION: &str = "1.0";
pub const BLOB_RECORD_KIND: &str = "registry_package_blob";
pub const MANIFEST_FILE: &str = "themis.manifest.json";
pub const PROVENANCE_FILE: &str = "themis.provenance.json";

const RESERVED_TOP_LEVEL: [&str; 5] = [
    "themis.manifest.json",
    "themis.lock.json",
    "themis.provenance.json",
    "reproducibility-report.json",
    "resolver-determinism-report.json",
];

const BLOB_FIELDS: [&str; 8] = [
    "schema_version",
    "record_kind",
    "name",
    "version",
    "content_hash",
    "manifest",
    "files",
    "provenance",
];

/// A parsed and verified package blob. Constructing one through
/// [`PackageBlob::parse_value`] or [`PackageBlob::from_package_dir`] verifies
/// the content hash and the provenance binding.
#[derive(Debug, Clone)]
pub struct PackageBlob {
    pub name: String,
    pub version: String,
    pub content_hash: Digest,
    pub manifest: Value,
    pub files: Vec<(String, Vec<u8>)>,
    pub provenance: Option<Value>,
}

fn is_reserved_content_path(path: &str) -> bool {
    let mut segments = path.split('/');
    let first = segments.next().unwrap_or("");
    if RESERVED_TOP_LEVEL.contains(&first) || first.starts_with('.') {
        return true;
    }
    segments.any(|segment| segment == ".themis")
}

impl PackageBlob {
    /// Read a package directory, verify its manifest and content hash, and
    /// build the canonical blob bytes and blob digest.
    pub fn from_package_dir(dir: &Path) -> Result<(PackageBlob, Vec<u8>, Digest)> {
        let manifest_path = dir.join(MANIFEST_FILE);
        let manifest = Manifest::from_file(&manifest_path).map_err(RegistryError::from_pkg)?;
        let content_hash = manifest.content_hash().map_err(RegistryError::from_pkg)?;
        require_sha256(&content_hash, "manifest.content_hash")?;
        let name = manifest.name().to_string();
        let version = manifest
            .version()
            .map_err(RegistryError::from_pkg)?
            .to_text();
        let files = content_tree_files(dir).map_err(RegistryError::from_pkg)?;
        let recomputed =
            package_content_hash_from_files(&files).map_err(RegistryError::from_pkg)?;
        if recomputed != content_hash {
            return Err(RegistryError::from_pkg(hash_mismatch(format!(
                "manifest content_hash {} != recomputed content hash {} of {}",
                content_hash.locator(),
                recomputed.locator(),
                dir.display()
            ))));
        }
        let provenance = match manifest.value.get("provenance") {
            Some(Value::Null) | None => None,
            Some(value) => {
                let recorded =
                    Digest::parse(value, "manifest.provenance").map_err(RegistryError::from_pkg)?;
                require_sha256(&recorded, "manifest.provenance")?;
                let provenance_path = dir.join(PROVENANCE_FILE);
                let bytes = std::fs::read(&provenance_path).map_err(|_| {
                    RegistryError::from_pkg(hash_mismatch(format!(
                        "manifest records provenance {} but {} is missing",
                        recorded.locator(),
                        PROVENANCE_FILE
                    )))
                })?;
                let value = crate::json::parse_json(&bytes).map_err(|e| {
                    RegistryError::from_pkg(themis_pkg::error::schema(format!(
                        "provenance JSON error: {}",
                        e.message
                    )))
                })?;
                let canonical_bytes = canonical(&value)?;
                let computed = sha256_digest(&canonical_bytes);
                if computed != recorded {
                    return Err(RegistryError::from_pkg(hash_mismatch(format!(
                        "manifest provenance {} != recomputed provenance hash {}",
                        recorded.locator(),
                        computed.locator()
                    ))));
                }
                themis_pkg::provenance::validate(&value).map_err(RegistryError::from_pkg)?;
                Some(value)
            }
        };
        let blob = PackageBlob {
            name,
            version,
            content_hash,
            manifest: manifest.value.clone(),
            files,
            provenance,
        };
        let bytes = blob.canonical_bytes()?;
        let blob_hash = sha256_digest(&bytes);
        Ok((blob, bytes, blob_hash))
    }

    /// Parse and fully verify a blob record received from a registry or read
    /// from the store. Errors are in the closed `REG-ERR-*` table.
    pub fn parse_value(value: Value) -> Result<PackageBlob> {
        let ctx = "registry_package_blob";
        check_closed(&value, &BLOB_FIELDS, ctx)?;
        let schema_version = need_str(&value, "schema_version", ctx)?;
        if schema_version != BLOB_SCHEMA_VERSION {
            return Err(schema(format!(
                "{}: unsupported schema_version '{}'",
                ctx, schema_version
            )));
        }
        let record_kind = need_str(&value, "record_kind", ctx)?;
        if record_kind != BLOB_RECORD_KIND {
            return Err(schema(format!(
                "{}: record_kind must be '{}'",
                ctx, BLOB_RECORD_KIND
            )));
        }
        let name = need_str(&value, "name", ctx)?.to_string();
        validate_package_name(&name).map_err(RegistryError::server_from_pkg)?;
        let version_text = need_str(&value, "version", ctx)?;
        let version = Version::parse(version_text).map_err(RegistryError::server_from_pkg)?;
        let version = version.to_text();
        let content_hash = Digest::parse(
            need_value(&value, "content_hash", ctx)?,
            "registry_package_blob.content_hash",
        )
        .map_err(RegistryError::server_from_pkg)?;
        require_sha256(&content_hash, "registry_package_blob.content_hash")?;

        let manifest_value = need_value(&value, "manifest", ctx)?.clone();
        let manifest = Manifest::parse_value(manifest_value.clone())
            .map_err(RegistryError::server_from_pkg)?;
        if manifest.name() != name {
            return Err(schema(format!(
                "{}: blob name '{}' != manifest name '{}'",
                ctx,
                name,
                manifest.name()
            )));
        }
        let manifest_version = manifest
            .version()
            .map_err(RegistryError::server_from_pkg)?
            .to_text();
        if manifest_version != version {
            return Err(schema(format!(
                "{}: blob version '{}' != manifest version '{}'",
                ctx, version, manifest_version
            )));
        }
        let manifest_hash = manifest
            .content_hash()
            .map_err(RegistryError::server_from_pkg)?;
        if manifest_hash != content_hash {
            return Err(RegistryError::new(
                REG_ERR_HASH_MISMATCH,
                format!(
                    "{}: blob content_hash {} != manifest content_hash {}",
                    ctx,
                    content_hash.locator(),
                    manifest_hash.locator()
                ),
            ));
        }

        let file_values = need_value(&value, "files", ctx)?
            .as_array()
            .ok_or_else(|| schema(format!("{}: files must be an array", ctx)))?;
        let mut files: Vec<(String, Vec<u8>)> = Vec::with_capacity(file_values.len());
        let mut previous: Option<String> = None;
        for (index, item) in file_values.iter().enumerate() {
            let file_ctx = format!("{}.files[{}]", ctx, index);
            check_closed(item, &["path", "content_hex"], &file_ctx)?;
            let path = need_str(item, "path", &file_ctx)?.to_string();
            validate_rel_path(&path, &file_ctx).map_err(RegistryError::server_from_pkg)?;
            if is_reserved_content_path(&path) {
                return Err(schema(format!(
                    "{}: path '{}' is reserved in the package content tree",
                    file_ctx, path
                )));
            }
            if let Some(previous) = &previous {
                if previous.as_bytes() >= path.as_bytes() {
                    return Err(schema(format!(
                        "{}: files must be sorted strictly ascending by path",
                        ctx
                    )));
                }
            }
            previous = Some(path.clone());
            let hex = need_str(item, "content_hex", &file_ctx)?;
            let bytes = hex_decode(hex, &format!("{}.content_hex", file_ctx))?;
            files.push((path, bytes));
        }
        let recomputed =
            package_content_hash_from_files(&files).map_err(RegistryError::server_from_pkg)?;
        if recomputed != content_hash {
            return Err(RegistryError::new(
                REG_ERR_HASH_MISMATCH,
                format!(
                    "{}: recomputed content hash {} != declared content_hash {}",
                    ctx,
                    recomputed.locator(),
                    content_hash.locator()
                ),
            ));
        }

        let provenance_value = need_value(&value, "provenance", ctx)?;
        let provenance = match manifest.value.get("provenance") {
            Some(Value::Null) | None => {
                if !matches!(provenance_value, Value::Null) {
                    return Err(schema(format!(
                        "{}: provenance must be null when manifest.provenance is null",
                        ctx
                    )));
                }
                None
            }
            Some(recorded_value) => {
                let recorded = Digest::parse(recorded_value, "manifest.provenance")
                    .map_err(RegistryError::server_from_pkg)?;
                require_sha256(&recorded, "manifest.provenance")?;
                if matches!(provenance_value, Value::Null) {
                    return Err(schema(format!(
                        "{}: provenance record is required because manifest.provenance is not null",
                        ctx
                    )));
                }
                let bytes = canonical(provenance_value)?;
                let computed = sha256_digest(&bytes);
                if computed != recorded {
                    return Err(RegistryError::new(
                        REG_ERR_HASH_MISMATCH,
                        format!(
                            "{}: provenance hash {} != manifest.provenance {}",
                            ctx,
                            computed.locator(),
                            recorded.locator()
                        ),
                    ));
                }
                themis_pkg::provenance::validate(provenance_value)
                    .map_err(RegistryError::server_from_pkg)?;
                Some(provenance_value.clone())
            }
        };

        Ok(PackageBlob {
            name,
            version,
            content_hash,
            manifest: manifest_value,
            files,
            provenance,
        })
    }

    pub fn to_value(&self) -> Value {
        let files = self
            .files
            .iter()
            .map(|(path, bytes)| {
                obj(vec![
                    ("path", Value::String(path.clone())),
                    ("content_hex", Value::String(hex_encode(bytes))),
                ])
            })
            .collect();
        obj(vec![
            (
                "schema_version",
                Value::String(BLOB_SCHEMA_VERSION.to_string()),
            ),
            ("record_kind", Value::String(BLOB_RECORD_KIND.to_string())),
            ("name", Value::String(self.name.clone())),
            ("version", Value::String(self.version.clone())),
            ("content_hash", self.content_hash.to_value()),
            ("manifest", self.manifest.clone()),
            ("files", Value::Array(files)),
            ("provenance", self.provenance.clone().unwrap_or(Value::Null)),
        ])
    }

    pub fn canonical_bytes(&self) -> Result<Vec<u8>> {
        canonical(&self.to_value())
    }

    /// The canonical manifest bytes of the embedded package manifest.
    pub fn manifest_bytes(&self) -> Result<Vec<u8>> {
        canonical(&self.manifest)
    }

    pub fn provenance_bytes(&self) -> Result<Option<Vec<u8>>> {
        match &self.provenance {
            Some(value) => Ok(Some(canonical(value)?)),
            None => Ok(None),
        }
    }

    pub fn source_revision(&self) -> Result<String> {
        let text = self
            .manifest
            .get("source_revision")
            .and_then(Value::as_str)
            .ok_or_else(|| schema("manifest: missing source_revision"))?;
        if !is_ascii_non_empty(text) {
            return Err(schema("manifest: source_revision must be non-empty ASCII"));
        }
        Ok(text.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::REG_ERR_SCHEMA;

    fn base_manifest(content_hash: Value) -> Value {
        obj(vec![
            ("schema_version", Value::String("1.0".to_string())),
            ("record_kind", Value::String("package_manifest".to_string())),
            ("name", Value::String("demo_lib".to_string())),
            ("version", Value::String("1.0.0".to_string())),
            ("source_revision", Value::String("rev-test-1".to_string())),
            ("content_hash", content_hash),
            ("dependencies", Value::Array(Vec::new())),
            (
                "targets",
                Value::Array(vec![obj(vec![
                    (
                        "triple",
                        Value::String("arm64-apple-macosx14.0.0".to_string()),
                    ),
                    ("abi_profile_version", Value::String("0.0.1".to_string())),
                    ("cpu", Value::String("generic".to_string())),
                    ("features", Value::Array(Vec::new())),
                ])]),
            ),
            ("capability_requirements", Value::Array(Vec::new())),
            ("license", Value::String("Apache-2.0".to_string())),
            ("policy_metadata", Value::Null),
            ("provenance", Value::Null),
        ])
    }

    fn blob_value(files: Vec<(&str, &[u8])>) -> Value {
        let files: Vec<(String, Vec<u8>)> = files
            .into_iter()
            .map(|(path, bytes)| (path.to_string(), bytes.to_vec()))
            .collect();
        let content_hash = package_content_hash_from_files(&files).unwrap();
        let file_values = files
            .iter()
            .map(|(path, bytes)| {
                obj(vec![
                    ("path", Value::String(path.clone())),
                    ("content_hex", Value::String(hex_encode(bytes))),
                ])
            })
            .collect();
        obj(vec![
            ("schema_version", Value::String("1.0".to_string())),
            (
                "record_kind",
                Value::String("registry_package_blob".to_string()),
            ),
            ("name", Value::String("demo_lib".to_string())),
            ("version", Value::String("1.0.0".to_string())),
            ("content_hash", content_hash.to_value()),
            ("manifest", base_manifest(content_hash.to_value())),
            ("files", Value::Array(file_values)),
            ("provenance", Value::Null),
        ])
    }

    #[test]
    fn valid_blob_parses_and_roundtrips() {
        let value = blob_value(vec![("src/lib.ans", b"fn answer() -> Int { 42 }")]);
        let blob = PackageBlob::parse_value(value.clone()).unwrap();
        assert_eq!(blob.name, "demo_lib");
        assert_eq!(blob.files.len(), 1);
        assert_eq!(
            PackageBlob::parse_value(blob.to_value()).unwrap().name,
            "demo_lib"
        );
    }

    #[test]
    fn tampered_content_is_hash_mismatch() {
        let mut value = blob_value(vec![("src/lib.ans", b"original")]);
        let mut object = value.as_object().unwrap().clone();
        let mut files = object.get("files").unwrap().as_array().unwrap().clone();
        files[0] = obj(vec![
            ("path", Value::String("src/lib.ans".to_string())),
            ("content_hex", Value::String(hex_encode(b"tampered"))),
        ]);
        object.insert("files".to_string(), Value::Array(files));
        value = Value::Object(object);
        let error = PackageBlob::parse_value(value).unwrap_err();
        assert_eq!(error.code, REG_ERR_HASH_MISMATCH);
    }

    #[test]
    fn unsorted_files_are_schema_error() {
        let value = blob_value(vec![("z.txt", b"z"), ("a.txt", b"a")]);
        let error = PackageBlob::parse_value(value).unwrap_err();
        assert_eq!(error.code, REG_ERR_SCHEMA);
    }

    #[test]
    fn reserved_paths_are_rejected() {
        for path in [
            "themis.manifest.json",
            "themis.lock.json",
            ".hidden",
            ".themis/store/x",
            "src/.themis/x",
        ] {
            let value = blob_value(vec![(path, b"x")]);
            let error = PackageBlob::parse_value(value).unwrap_err();
            assert_eq!(error.code, REG_ERR_SCHEMA, "path {}", path);
        }
    }

    #[test]
    fn bare_digest_is_schema_error() {
        let mut value = blob_value(vec![("src/lib.ans", b"x")]);
        let digest = value
            .get("content_hash")
            .unwrap()
            .get("digest")
            .unwrap()
            .as_str()
            .unwrap()
            .to_string();
        let mut object = value.as_object().unwrap().clone();
        object.insert("content_hash".to_string(), Value::String(digest));
        value = Value::Object(object);
        let error = PackageBlob::parse_value(value).unwrap_err();
        assert_eq!(error.code, REG_ERR_SCHEMA);
    }
}

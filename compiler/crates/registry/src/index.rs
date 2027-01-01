// SPDX-License-Identifier: Apache-2.0
//! Registry index (`themis.registry_index.v1`) and yank state
//! (`themis.package_yank_index.v1`).
//!
//! The registry index is machine-maintained and stored canonically; the yank
//! index reuses the record of THEMIS-PKG-001 section 6.2 unchanged.

use std::collections::BTreeMap;

use themis_pkg::digest::Digest;
use themis_pkg::manifest::validate_package_name;
use themis_pkg::semver::Version;
use themis_pkg::yank::YankIndex;
use themis_tir::Value;

use crate::digest::require_sha256;
use crate::error::{RegistryError, Result, REG_ERR_SCHEMA};
use crate::json::{canonical, check_closed, need_str, need_value, obj, schema};

pub const INDEX_SCHEMA_VERSION: &str = "1.0";
pub const INDEX_RECORD_KIND: &str = "registry_index";
pub const YANK_INDEX_RECORD_KIND: &str = "package_yank_index";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageEntry {
    pub content_hash: Digest,
    pub blob_hash: Digest,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RegistryIndex {
    pub packages: BTreeMap<String, BTreeMap<Version, PackageEntry>>,
}

impl RegistryIndex {
    pub fn empty() -> RegistryIndex {
        RegistryIndex::default()
    }

    pub fn get(&self, name: &str, version: Version) -> Option<&PackageEntry> {
        self.packages
            .get(name)
            .and_then(|versions| versions.get(&version))
    }

    pub fn insert(&mut self, name: &str, version: Version, entry: PackageEntry) {
        self.packages
            .entry(name.to_string())
            .or_default()
            .insert(version, entry);
    }

    pub fn parse(value: &Value) -> Result<RegistryIndex> {
        let ctx = "registry_index";
        check_closed(value, &["schema_version", "record_kind", "packages"], ctx)?;
        let schema_version = need_str(value, "schema_version", ctx)?;
        if schema_version != INDEX_SCHEMA_VERSION {
            return Err(schema(format!(
                "{}: unsupported schema_version '{}'",
                ctx, schema_version
            )));
        }
        let record_kind = need_str(value, "record_kind", ctx)?;
        if record_kind != INDEX_RECORD_KIND {
            return Err(schema(format!(
                "{}: record_kind must be '{}'",
                ctx, INDEX_RECORD_KIND
            )));
        }
        let items = need_value(value, "packages", ctx)?
            .as_array()
            .ok_or_else(|| schema(format!("{}: packages must be an array", ctx)))?;
        let mut packages = BTreeMap::new();
        let mut previous_name: Option<String> = None;
        for (index, item) in items.iter().enumerate() {
            let item_ctx = format!("{}.packages[{}]", ctx, index);
            check_closed(item, &["name", "versions"], &item_ctx)?;
            let name = need_str(item, "name", &item_ctx)?.to_string();
            validate_package_name(&name).map_err(RegistryError::server_from_pkg)?;
            if let Some(previous) = &previous_name {
                if previous.as_bytes() >= name.as_bytes() {
                    return Err(schema(format!(
                        "{}: packages must be sorted strictly ascending by name",
                        ctx
                    )));
                }
            }
            previous_name = Some(name.clone());
            let versions = need_value(item, "versions", &item_ctx)?
                .as_array()
                .ok_or_else(|| schema(format!("{}: versions must be an array", item_ctx)))?;
            if versions.is_empty() {
                return Err(schema(format!("{}: versions must not be empty", item_ctx)));
            }
            let mut map: BTreeMap<Version, PackageEntry> = BTreeMap::new();
            let mut previous_version: Option<Version> = None;
            for (version_index, version_value) in versions.iter().enumerate() {
                let version_ctx = format!("{}.versions[{}]", item_ctx, version_index);
                check_closed(
                    version_value,
                    &["version", "content_hash", "blob_hash"],
                    &version_ctx,
                )?;
                let version = Version::parse(need_str(version_value, "version", &version_ctx)?)
                    .map_err(RegistryError::server_from_pkg)?;
                if let Some(previous) = previous_version {
                    if previous >= version {
                        return Err(schema(format!(
                            "{}: versions must be sorted strictly ascending by version",
                            item_ctx
                        )));
                    }
                }
                previous_version = Some(version);
                let content_hash = Digest::parse(
                    need_value(version_value, "content_hash", &version_ctx)?,
                    &format!("{}.content_hash", version_ctx),
                )
                .map_err(RegistryError::server_from_pkg)?;
                require_sha256(&content_hash, &format!("{}.content_hash", version_ctx))?;
                let blob_hash = Digest::parse(
                    need_value(version_value, "blob_hash", &version_ctx)?,
                    &format!("{}.blob_hash", version_ctx),
                )
                .map_err(RegistryError::server_from_pkg)?;
                require_sha256(&blob_hash, &format!("{}.blob_hash", version_ctx))?;
                map.insert(
                    version,
                    PackageEntry {
                        content_hash,
                        blob_hash,
                    },
                );
            }
            packages.insert(name, map);
        }
        Ok(RegistryIndex { packages })
    }

    pub fn to_value(&self) -> Value {
        let mut package_values = Vec::new();
        for (name, versions) in &self.packages {
            let mut version_values = Vec::new();
            for (version, entry) in versions {
                version_values.push(obj(vec![
                    ("version", Value::String(version.to_text())),
                    ("content_hash", entry.content_hash.to_value()),
                    ("blob_hash", entry.blob_hash.to_value()),
                ]));
            }
            package_values.push(obj(vec![
                ("name", Value::String(name.clone())),
                ("versions", Value::Array(version_values)),
            ]));
        }
        obj(vec![
            (
                "schema_version",
                Value::String(INDEX_SCHEMA_VERSION.to_string()),
            ),
            ("record_kind", Value::String(INDEX_RECORD_KIND.to_string())),
            ("packages", Value::Array(package_values)),
        ])
    }

    pub fn canonical_bytes(&self) -> Result<Vec<u8>> {
        canonical(&self.to_value())
    }
}

/// One entry of the yank index, carrying the content hash binding and the
/// reason/source revision of `themis.package_yank.v1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YankInfo {
    pub content_hash: Digest,
    pub reason: String,
    pub source_revision: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct YankState {
    pub entries: BTreeMap<(String, Version), YankInfo>,
}

impl YankState {
    pub fn empty() -> YankState {
        YankState::default()
    }

    pub fn get(&self, name: &str, version: Version) -> Option<&YankInfo> {
        self.entries.get(&(name.to_string(), version))
    }

    pub fn insert(&mut self, name: &str, version: Version, info: YankInfo) {
        self.entries.insert((name.to_string(), version), info);
    }

    pub fn parse(value: &Value) -> Result<YankState> {
        // Reuse the authoritative record validation of THEMIS-PKG-001.
        YankIndex::parse(value).map_err(|e| {
            RegistryError::new(
                REG_ERR_SCHEMA,
                format!(
                    "yank index does not match themis.package_yank_index.v1: {}",
                    e.message
                ),
            )
        })?;
        let ctx = "yank_index";
        let items = need_value(value, "entries", ctx)?
            .as_array()
            .ok_or_else(|| schema(format!("{}: entries must be an array", ctx)))?;
        let mut entries = BTreeMap::new();
        for (index, item) in items.iter().enumerate() {
            let entry_ctx = format!("{}.entries[{}]", ctx, index);
            let name = need_str(item, "name", &entry_ctx)?.to_string();
            let version = Version::parse(need_str(item, "version", &entry_ctx)?)
                .map_err(RegistryError::server_from_pkg)?;
            let content_hash = Digest::parse(
                need_value(item, "content_hash", &entry_ctx)?,
                &format!("{}.content_hash", entry_ctx),
            )
            .map_err(RegistryError::server_from_pkg)?;
            require_sha256(&content_hash, &format!("{}.content_hash", entry_ctx))?;
            let reason = need_str(item, "reason", &entry_ctx)?.to_string();
            let source_revision = need_str(item, "source_revision", &entry_ctx)?.to_string();
            entries.insert(
                (name, version),
                YankInfo {
                    content_hash,
                    reason,
                    source_revision,
                },
            );
        }
        Ok(YankState { entries })
    }

    pub fn to_value(&self) -> Value {
        let mut entries = Vec::new();
        for ((name, version), info) in &self.entries {
            entries.push(obj(vec![
                ("schema_version", Value::String("1.0".to_string())),
                ("record_kind", Value::String("package_yank".to_string())),
                ("name", Value::String(name.clone())),
                ("version", Value::String(version.to_text())),
                ("content_hash", info.content_hash.to_value()),
                ("yanked", Value::Bool(true)),
                ("reason", Value::String(info.reason.clone())),
                (
                    "source_revision",
                    Value::String(info.source_revision.clone()),
                ),
            ]));
        }
        obj(vec![
            (
                "schema_version",
                Value::String(INDEX_SCHEMA_VERSION.to_string()),
            ),
            (
                "record_kind",
                Value::String(YANK_INDEX_RECORD_KIND.to_string()),
            ),
            ("entries", Value::Array(entries)),
        ])
    }

    pub fn canonical_bytes(&self) -> Result<Vec<u8>> {
        canonical(&self.to_value())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::digest::sha256_digest;

    fn digest(byte: &[u8]) -> Digest {
        sha256_digest(byte)
    }

    #[test]
    fn index_roundtrip_is_canonical_and_sorted() {
        let mut index = RegistryIndex::empty();
        index.insert(
            "demo_lib",
            Version::parse("1.2.0").unwrap(),
            PackageEntry {
                content_hash: digest(b"content-b"),
                blob_hash: digest(b"blob-b"),
            },
        );
        index.insert(
            "demo_lib",
            Version::parse("1.0.0").unwrap(),
            PackageEntry {
                content_hash: digest(b"content-a"),
                blob_hash: digest(b"blob-a"),
            },
        );
        index.insert(
            "alpha",
            Version::parse("0.1.0").unwrap(),
            PackageEntry {
                content_hash: digest(b"content-c"),
                blob_hash: digest(b"blob-c"),
            },
        );
        let bytes = index.canonical_bytes().unwrap();
        let value = crate::json::parse_json(&bytes).unwrap();
        assert_eq!(RegistryIndex::parse(&value).unwrap(), index);
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert!(text.find("alpha").unwrap() < text.find("demo_lib").unwrap());
        assert!(text.find("1.0.0").unwrap() < text.find("1.2.0").unwrap());
    }

    #[test]
    fn unsorted_versions_are_rejected() {
        let value = obj(vec![
            ("schema_version", Value::String("1.0".to_string())),
            ("record_kind", Value::String("registry_index".to_string())),
            (
                "packages",
                Value::Array(vec![obj(vec![
                    ("name", Value::String("demo_lib".to_string())),
                    (
                        "versions",
                        Value::Array(vec![
                            obj(vec![
                                ("version", Value::String("1.2.0".to_string())),
                                ("content_hash", digest(b"a").to_value()),
                                ("blob_hash", digest(b"b").to_value()),
                            ]),
                            obj(vec![
                                ("version", Value::String("1.0.0".to_string())),
                                ("content_hash", digest(b"a").to_value()),
                                ("blob_hash", digest(b"b").to_value()),
                            ]),
                        ]),
                    ),
                ])]),
            ),
        ]);
        assert_eq!(
            RegistryIndex::parse(&value).unwrap_err().code,
            REG_ERR_SCHEMA
        );
    }

    #[test]
    fn yank_state_roundtrip_matches_pkg_record() {
        let mut yanks = YankState::empty();
        yanks.insert(
            "demo_lib",
            Version::parse("1.0.0").unwrap(),
            YankInfo {
                content_hash: digest(b"content-a"),
                reason: "broken build".to_string(),
                source_revision: "rev-2".to_string(),
            },
        );
        let bytes = yanks.canonical_bytes().unwrap();
        let value = crate::json::parse_json(&bytes).unwrap();
        assert_eq!(YankState::parse(&value).unwrap(), yanks);
        assert_eq!(
            value.get("entries").unwrap().as_array().unwrap()[0]
                .get("yanked")
                .unwrap()
                .as_bool(),
            Some(true)
        );
    }
}

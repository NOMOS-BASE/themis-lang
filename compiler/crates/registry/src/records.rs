// SPDX-License-Identifier: Apache-2.0
//! Closed response and request record builders of THEMIS-REG-001.
//!
//! Every wire record is canonical JSON: ASCII text with lexicographically
//! sorted object members. The record kinds of this module are:
//! `themis.registry_health.v1`, `themis.registry_error.v1`,
//! `themis.registry_package.v1`, `themis.registry_listing.v1`,
//! `themis.registry_package_list.v1`, `themis.registry_publish_result.v1`,
//! `themis.registry_yank_request.v1`, `themis.registry_yank_result.v1` and
//! `themis.registry_shutdown.v1`.

use std::collections::BTreeMap;

use themis_pkg::digest::Digest;
use themis_pkg::semver::Version;
use themis_tir::Value;

use crate::error::{RegistryError, Result};
use crate::index::{RegistryIndex, YankState};
use crate::json::{obj, schema};

pub const SCHEMA_VERSION: &str = "1.0";
pub const PROTOCOL_VERSION: &str = "themis-registry/1.0";
pub const HEALTH_RECORD_KIND: &str = "registry_health";
pub const ERROR_RECORD_KIND: &str = "registry_error";
pub const PACKAGE_RECORD_KIND: &str = "registry_package";
pub const LISTING_RECORD_KIND: &str = "registry_listing";
pub const PACKAGE_LIST_RECORD_KIND: &str = "registry_package_list";
pub const PUBLISH_RESULT_RECORD_KIND: &str = "registry_publish_result";
pub const YANK_REQUEST_RECORD_KIND: &str = "registry_yank_request";
pub const YANK_RESULT_RECORD_KIND: &str = "registry_yank_result";
pub const SHUTDOWN_RECORD_KIND: &str = "registry_shutdown";

/// One package version as seen by a client: the index entry, yank state and
/// the canonical manifest record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageView {
    pub name: String,
    pub version: String,
    pub content_hash: Digest,
    pub blob_hash: Digest,
    pub yanked: bool,
    pub yank_reason: Option<String>,
    pub manifest: Value,
}

impl PackageView {
    pub fn to_value(&self) -> Value {
        obj(vec![
            ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
            (
                "record_kind",
                Value::String(PACKAGE_RECORD_KIND.to_string()),
            ),
            ("name", Value::String(self.name.clone())),
            ("version", Value::String(self.version.clone())),
            ("content_hash", self.content_hash.to_value()),
            ("blob_hash", self.blob_hash.to_value()),
            ("yanked", Value::Bool(self.yanked)),
            (
                "yank_reason",
                match &self.yank_reason {
                    Some(reason) => Value::String(reason.clone()),
                    None => Value::Null,
                },
            ),
            ("manifest", self.manifest.clone()),
        ])
    }
}

pub fn error_record(error: &RegistryError) -> Value {
    obj(vec![
        ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
        ("record_kind", Value::String(ERROR_RECORD_KIND.to_string())),
        ("code", Value::String(error.code.clone())),
        ("message", Value::String(error.message.clone())),
    ])
}

pub fn health_record(read_only: bool) -> Value {
    obj(vec![
        ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
        ("record_kind", Value::String(HEALTH_RECORD_KIND.to_string())),
        ("status", Value::String("ok".to_string())),
        ("protocol", Value::String(PROTOCOL_VERSION.to_string())),
        ("read_only", Value::Bool(read_only)),
    ])
}

fn version_summary_value(
    version: &Version,
    content_hash: &Digest,
    blob_hash: &Digest,
    yanks: &YankState,
    name: &str,
) -> Value {
    let yank = yanks.get(name, *version);
    obj(vec![
        ("version", Value::String(version.to_text())),
        ("content_hash", content_hash.to_value()),
        ("blob_hash", blob_hash.to_value()),
        ("yanked", Value::Bool(yank.is_some())),
        (
            "yank_reason",
            match yank {
                Some(info) => Value::String(info.reason.clone()),
                None => Value::Null,
            },
        ),
    ])
}

pub fn listing_record(index: &RegistryIndex, yanks: &YankState) -> Value {
    let mut packages = Vec::new();
    for (name, versions) in &index.packages {
        let mut items = Vec::new();
        for (version, entry) in versions {
            items.push(version_summary_value(
                version,
                &entry.content_hash,
                &entry.blob_hash,
                yanks,
                name,
            ));
        }
        packages.push(obj(vec![
            ("name", Value::String(name.clone())),
            ("versions", Value::Array(items)),
        ]));
    }
    obj(vec![
        ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
        (
            "record_kind",
            Value::String(LISTING_RECORD_KIND.to_string()),
        ),
        ("packages", Value::Array(packages)),
    ])
}

pub fn package_list_record(
    name: &str,
    versions: &BTreeMap<Version, crate::index::PackageEntry>,
    yanks: &YankState,
) -> Result<Value> {
    if versions.is_empty() {
        return Err(schema(format!("package '{}' has no versions", name)));
    }
    let mut items = Vec::new();
    for (version, entry) in versions {
        items.push(version_summary_value(
            version,
            &entry.content_hash,
            &entry.blob_hash,
            yanks,
            name,
        ));
    }
    Ok(obj(vec![
        ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
        (
            "record_kind",
            Value::String(PACKAGE_LIST_RECORD_KIND.to_string()),
        ),
        ("name", Value::String(name.to_string())),
        ("versions", Value::Array(items)),
    ]))
}

pub fn publish_result_record(created: bool, package: &PackageView) -> Value {
    obj(vec![
        ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
        (
            "record_kind",
            Value::String(PUBLISH_RESULT_RECORD_KIND.to_string()),
        ),
        ("created", Value::Bool(created)),
        ("package", package.to_value()),
    ])
}

pub fn yank_result_record(already_yanked: bool, package: &PackageView) -> Value {
    obj(vec![
        ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
        (
            "record_kind",
            Value::String(YANK_RESULT_RECORD_KIND.to_string()),
        ),
        ("already_yanked", Value::Bool(already_yanked)),
        ("package", package.to_value()),
    ])
}

pub fn shutdown_record(drain_timeout_ms: u64) -> Value {
    obj(vec![
        ("schema_version", Value::String(SCHEMA_VERSION.to_string())),
        (
            "record_kind",
            Value::String(SHUTDOWN_RECORD_KIND.to_string()),
        ),
        ("status", Value::String("draining".to_string())),
        (
            "drain_timeout_ms",
            Value::Int(drain_timeout_ms.min(i64::MAX as u64) as i64),
        ),
    ])
}

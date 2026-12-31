use std::path::Path;

use themis_tir::{parse_json_strict, Value};

use crate::digest::Digest;
use crate::error::{schema, Result};
use crate::json_util::{check_closed, is_ascii_non_empty, need_str, need_value};
use crate::manifest::validate_package_name;
use crate::semver::Version;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YankEntry {
    pub name: String,
    pub version: Version,
}

#[derive(Debug, Clone, Default)]
pub struct YankIndex {
    pub value: Option<Value>,
    pub entries: Vec<YankEntry>,
}

impl YankIndex {
    pub fn empty() -> YankIndex {
        YankIndex {
            value: None,
            entries: Vec::new(),
        }
    }

    pub fn parse(value: &Value) -> Result<YankIndex> {
        let ctx = "yank_index";
        check_closed(value, &["schema_version", "record_kind", "entries"], ctx)?;
        let schema_version = need_str(value, "schema_version", ctx)?;
        if schema_version != "1.0" {
            return Err(schema(format!(
                "yank_index: unsupported schema_version '{}'",
                schema_version
            )));
        }
        let record_kind = need_str(value, "record_kind", ctx)?;
        if record_kind != "package_yank_index" {
            return Err(schema(
                "yank_index: record_kind must be 'package_yank_index'",
            ));
        }
        let items = need_value(value, "entries", ctx)?
            .as_array()
            .ok_or_else(|| schema("yank_index: entries must be an array"))?;
        let mut entries = Vec::with_capacity(items.len());
        let mut previous: Option<(String, Version)> = None;
        for (index, item) in items.iter().enumerate() {
            let entry_ctx = format!("yank_index.entries[{}]", index);
            check_closed(
                item,
                &[
                    "schema_version",
                    "record_kind",
                    "name",
                    "version",
                    "content_hash",
                    "yanked",
                    "reason",
                    "source_revision",
                ],
                &entry_ctx,
            )?;
            let entry_schema = need_str(item, "schema_version", &entry_ctx)?;
            if entry_schema != "1.0" {
                return Err(schema(format!(
                    "{}: unsupported schema_version '{}'",
                    entry_ctx, entry_schema
                )));
            }
            let entry_kind = need_str(item, "record_kind", &entry_ctx)?;
            if entry_kind != "package_yank" {
                return Err(schema(format!(
                    "{}: record_kind must be 'package_yank'",
                    entry_ctx
                )));
            }
            let name = need_str(item, "name", &entry_ctx)?.to_string();
            validate_package_name(&name)?;
            let version = Version::parse(need_str(item, "version", &entry_ctx)?)?;
            Digest::parse(
                need_value(item, "content_hash", &entry_ctx)?,
                &format!("{}.content_hash", entry_ctx),
            )?;
            let yanked = need_value(item, "yanked", &entry_ctx)?
                .as_bool()
                .ok_or_else(|| schema(format!("{}: yanked must be a boolean", entry_ctx)))?;
            if !yanked {
                return Err(schema(format!(
                    "{}: yanked must be true; un-yank removes the entry",
                    entry_ctx
                )));
            }
            let reason = need_str(item, "reason", &entry_ctx)?;
            if !is_ascii_non_empty(reason) {
                return Err(schema(format!(
                    "{}: reason must be non-empty ASCII",
                    entry_ctx
                )));
            }
            let source_revision = need_str(item, "source_revision", &entry_ctx)?;
            if !is_ascii_non_empty(source_revision) {
                return Err(schema(format!(
                    "{}: source_revision must be non-empty ASCII",
                    entry_ctx
                )));
            }
            if let Some((prev_name, prev_version)) = &previous {
                let prev_key = (prev_name.as_str(), *prev_version);
                let cur_key = (name.as_str(), version);
                if prev_key >= cur_key {
                    return Err(schema(
                        "yank_index: entries must be sorted strictly ascending by (name, version)",
                    ));
                }
            }
            previous = Some((name.clone(), version));
            entries.push(YankEntry { name, version });
        }
        Ok(YankIndex {
            value: Some(value.clone()),
            entries,
        })
    }

    pub fn load_file(path: &Path) -> Result<YankIndex> {
        let bytes = std::fs::read(path)
            .map_err(|e| schema(format!("cannot read yanks {}: {}", path.display(), e)))?;
        let value = parse_json_strict(&bytes)
            .map_err(|e| schema(format!("yank index JSON error: {}", e)))?;
        YankIndex::parse(&value)
    }

    pub fn contains(&self, name: &str, version: Version) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.name == name && entry.version == version)
    }

    pub fn hash(&self) -> Result<Option<Digest>> {
        match &self.value {
            Some(value) => Ok(Some(Digest::sha256_of_record(value)?)),
            None => Ok(None),
        }
    }
}

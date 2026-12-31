use std::path::Path;

use themis_tir::Value;

use crate::digest::{content_tree_files, package_content_hash_from_files, Digest};
use crate::error::{hash_mismatch, schema, Result};
use crate::json_util::{check_closed, is_ascii_non_empty, need_str, need_value, obj};
use crate::lock::{BuildProfile, LockRecord};
use crate::manifest::Manifest;
use crate::provenance::{self, GenerateRequest, BUILDER_NAME, BUILDER_VERSION};

pub const REPRO_RULE: &str = "identical-inputs-equal-content-hash";

pub fn build_content_hash(package_dir: &Path) -> Result<Digest> {
    let files = content_tree_files(package_dir)?;
    package_content_hash_from_files(&files)
}

pub struct ReproOutcome {
    pub report: Value,
    pub content_hash: Digest,
    pub identical: bool,
}

fn is_report_id(text: &str) -> bool {
    if let Some(rest) = text.strip_prefix("PKG-REPRO-") {
        let mut bytes = rest.bytes();
        match bytes.next() {
            Some(first) if first.is_ascii_uppercase() || first.is_ascii_digit() => {}
            _ => return false,
        }
        rest.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
    } else {
        false
    }
}

fn is_build_id(text: &str) -> bool {
    if let Some(rest) = text.strip_prefix("PKG-BUILD-") {
        let mut bytes = rest.bytes();
        match bytes.next() {
            Some(first) if first.is_ascii_uppercase() || first.is_ascii_digit() => {}
            _ => return false,
        }
        rest.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
    } else {
        false
    }
}

pub fn reproducibility_check(
    package_dir: &Path,
    manifest: &Manifest,
    lock: &LockRecord,
    profile: BuildProfile,
    source_date_epoch: u64,
    report_id: &str,
) -> Result<ReproOutcome> {
    if !is_report_id(report_id) {
        return Err(schema(format!("invalid report_id '{}'", report_id)));
    }
    let manifest_hash = manifest.body_hash()?;
    let lock_hash = lock.hash()?;
    let files = content_tree_files(package_dir)?;
    let build_a = package_content_hash_from_files(&files)?;
    let mut reverse_files = content_tree_files(package_dir)?;
    reverse_files.reverse();
    reverse_files.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    let build_b = package_content_hash_from_files(&reverse_files)?;
    let identical = build_a == build_b;
    let artifact_paths: Vec<String> = files.iter().map(|(path, _)| path.clone()).collect();
    let suffix = report_id.strip_prefix("PKG-REPRO-").unwrap_or(report_id);

    let mut builds = Vec::with_capacity(2);
    for (label, content_hash) in [("A", &build_a), ("B", &build_b)] {
        let build_id = format!("PKG-BUILD-{}-{}", suffix, label);
        let request = GenerateRequest {
            package_dir,
            manifest,
            lock_hash: lock_hash.clone(),
            build_id: &build_id,
            profile,
            source_date_epoch,
            artifacts: &artifact_paths,
            recorded_at: None,
        };
        let prov = provenance::generate(&request)?;
        let provenance_hash = Digest::sha256_of_record(&prov)?;
        builds.push(obj(vec![
            ("build_id", Value::String(build_id)),
            ("builder_identity", Value::String(BUILDER_NAME.to_string())),
            (
                "builder_version",
                Value::String(BUILDER_VERSION.to_string()),
            ),
            ("content_hash", content_hash.to_value()),
            ("provenance_hash", provenance_hash.to_value()),
        ]));
    }

    let report = obj(vec![
        ("schema_version", Value::String("1.0".to_string())),
        (
            "record_kind",
            Value::String("reproducibility_report".to_string()),
        ),
        ("report_id", Value::String(report_id.to_string())),
        ("manifest_hash", manifest_hash.to_value()),
        ("lock_hash", lock_hash.to_value()),
        (
            "source_date_epoch",
            Value::Int(
                i64::try_from(source_date_epoch)
                    .map_err(|_| schema("source_date_epoch too large"))?,
            ),
        ),
        ("build_profile", Value::String(profile.as_str().to_string())),
        ("builds", Value::Array(builds)),
        ("rule", Value::String(REPRO_RULE.to_string())),
        (
            "result",
            Value::String(if identical { "identical" } else { "mismatch" }.to_string()),
        ),
    ]);
    validate_report(&report)?;
    Ok(ReproOutcome {
        report,
        content_hash: build_a,
        identical,
    })
}

pub fn validate_report(report: &Value) -> Result<()> {
    let ctx = "reproducibility_report";
    check_closed(
        report,
        &[
            "schema_version",
            "record_kind",
            "report_id",
            "manifest_hash",
            "lock_hash",
            "source_date_epoch",
            "build_profile",
            "builds",
            "rule",
            "result",
        ],
        ctx,
    )?;
    let schema_version = need_str(report, "schema_version", ctx)?;
    if schema_version != "1.0" {
        return Err(schema(format!(
            "reproducibility_report: unsupported schema_version '{}'",
            schema_version
        )));
    }
    let record_kind = need_str(report, "record_kind", ctx)?;
    if record_kind != "reproducibility_report" {
        return Err(schema(
            "reproducibility_report: record_kind must be 'reproducibility_report'",
        ));
    }
    let report_id = need_str(report, "report_id", ctx)?;
    if !is_report_id(report_id) {
        return Err(schema(format!(
            "reproducibility_report: invalid report_id '{}'",
            report_id
        )));
    }
    Digest::parse(
        need_value(report, "manifest_hash", ctx)?,
        "reproducibility_report.manifest_hash",
    )?;
    Digest::parse(
        need_value(report, "lock_hash", ctx)?,
        "reproducibility_report.lock_hash",
    )?;
    let epoch = need_value(report, "source_date_epoch", ctx)?
        .as_i64()
        .ok_or_else(|| schema("reproducibility_report.source_date_epoch must be an integer"))?;
    if epoch < 0 {
        return Err(schema(
            "reproducibility_report.source_date_epoch must be non-negative",
        ));
    }
    BuildProfile::parse(need_str(report, "build_profile", ctx)?)?;
    let builds = need_value(report, "builds", ctx)?
        .as_array()
        .ok_or_else(|| schema("reproducibility_report.builds must be an array"))?;
    if builds.len() != 2 {
        return Err(schema(
            "reproducibility_report.builds must contain exactly two entries",
        ));
    }
    let mut content_hashes = Vec::with_capacity(2);
    for (index, build) in builds.iter().enumerate() {
        let build_ctx = format!("reproducibility_report.builds[{}]", index);
        check_closed(
            build,
            &[
                "build_id",
                "builder_identity",
                "builder_version",
                "content_hash",
                "provenance_hash",
            ],
            &build_ctx,
        )?;
        let build_id = need_str(build, "build_id", &build_ctx)?;
        if !is_build_id(build_id) {
            return Err(schema(format!(
                "{}: invalid build_id '{}'",
                build_ctx, build_id
            )));
        }
        if !is_ascii_non_empty(need_str(build, "builder_identity", &build_ctx)?) {
            return Err(schema(format!(
                "{}: builder_identity must be non-empty ASCII",
                build_ctx
            )));
        }
        if !is_ascii_non_empty(need_str(build, "builder_version", &build_ctx)?) {
            return Err(schema(format!(
                "{}: builder_version must be non-empty ASCII",
                build_ctx
            )));
        }
        let content_hash = Digest::parse(
            need_value(build, "content_hash", &build_ctx)?,
            &format!("{}.content_hash", build_ctx),
        )?;
        Digest::parse(
            need_value(build, "provenance_hash", &build_ctx)?,
            &format!("{}.provenance_hash", build_ctx),
        )?;
        content_hashes.push(content_hash);
    }
    let rule = need_str(report, "rule", ctx)?;
    if rule != REPRO_RULE {
        return Err(schema(format!(
            "reproducibility_report: rule must be '{}'",
            REPRO_RULE
        )));
    }
    let result = need_str(report, "result", ctx)?;
    if result != "identical" && result != "mismatch" {
        return Err(schema(format!(
            "reproducibility_report: invalid result '{}'",
            result
        )));
    }
    if result == "identical" && content_hashes[0] != content_hashes[1] {
        return Err(hash_mismatch(
            "reproducibility_report: result is identical but content_hash differs between builds",
        ));
    }
    Ok(())
}

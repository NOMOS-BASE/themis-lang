//! Consumer-side verification of `themis.package_build_record.v1` sidecars.
//!
//! The verifier is deliberately independent of the build driver: it reads the
//! record, the manifest and lock, resolves the module table from the store or
//! local package directories, recomputes the module graph, interfaces, build
//! plan and TIR hashes from the package sources, and hashes the existing
//! executable/object and per-module object files. It never rebuilds native
//! artifacts; the artifact hashes bind the bytes the consumer holds.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use themis_modules::{
    build_per_module_tir, build_plan_v2_value, link_workspace_from_sources,
    lower_workspace_from_sources, SourceModule,
};
use themis_tir::{canonical_json, parse_json_strict, tir_hash_record, Value};

use crate::digest::{validate_rel_path, Digest};
use crate::error::{build_record, hash_mismatch, module_duplicate, schema, Result};
use crate::json_util::{
    canonical, check_closed, is_ascii_non_empty, is_lower_hex_64, need_str, need_value,
};
use crate::lock::{BuildProfile, LockRecord};
use crate::manifest::{validate_module_id, validate_package_name, Manifest};
use crate::module_table;
use crate::semver::Version;

pub const PACKAGE_BUILD_RECORD_SCHEMA: &str = "themis.package_build_record.v1";
pub const PACKAGE_BUILD_RECORD_KIND: &str = "package_build_record";
pub const TIR_HASH_CANONICAL_VERSIONS: [&str; 2] = ["0.0.9", "0.0.10"];

fn check_digest_member(value: &Value, key: &str, ctx: &str) -> Result<()> {
    Digest::parse(need_value(value, key, ctx)?, &format!("{}.{}", ctx, key))?;
    Ok(())
}

fn check_digest_or_null(value: &Value, key: &str, ctx: &str) -> Result<()> {
    let member = need_value(value, key, ctx)?;
    if !matches!(member, Value::Null) {
        Digest::parse(member, &format!("{}.{}", ctx, key))?;
    }
    Ok(())
}

fn check_tir_hash(value: &Value, ctx: &str) -> Result<()> {
    check_closed(
        value,
        &["canonicalization_version", "hash_algorithm", "digest"],
        ctx,
    )?;
    let canonicalization = need_str(value, "canonicalization_version", ctx)?;
    if !TIR_HASH_CANONICAL_VERSIONS.contains(&canonicalization) {
        return Err(schema(format!(
            "{}: TIR hash canonicalization_version '{}' is not a supported TIR canonical form version",
            ctx, canonicalization
        )));
    }
    let algorithm = need_str(value, "hash_algorithm", ctx)?;
    if algorithm != "sha-256" {
        return Err(schema(format!(
            "{}: TIR hash hash_algorithm must be 'sha-256'",
            ctx
        )));
    }
    if !is_lower_hex_64(need_str(value, "digest", ctx)?) {
        return Err(schema(format!(
            "{}: TIR hash digest must be 64 lowercase hex characters",
            ctx
        )));
    }
    Ok(())
}

fn check_tir_hash_or_null(value: &Value, key: &str, ctx: &str) -> Result<()> {
    let member = need_value(value, key, ctx)?;
    if !matches!(member, Value::Null) {
        check_tir_hash(member, &format!("{}.{}", ctx, key))?;
    }
    Ok(())
}

/// Validate the closed `themis.package_build_record.v1` shape.
///
/// This mirrors the record definition and conditional shape rules of the JSON
/// Schema: unknown members, wrong types, bare digest records, unsorted or
/// duplicate module IDs, invalid source display paths and inconsistent
/// merged/separate or executable/object combinations are rejected.
pub fn validate_package_build_record_schema(value: &Value) -> Result<()> {
    let ctx = "build_record";
    check_closed(
        value,
        &[
            "schema_version",
            "record_kind",
            "build_profile",
            "build_mode",
            "artifact_kind",
            "entry_module",
            "link_order",
            "root",
            "lock_hash",
            "module_table_hash",
            "plan_hash",
            "compiler",
            "modules",
            "outputs",
            "record_hash",
        ],
        ctx,
    )?;
    let schema_version = need_str(value, "schema_version", ctx)?;
    if schema_version != PACKAGE_BUILD_RECORD_SCHEMA {
        return Err(schema(format!(
            "{}: schema_version must be '{}'",
            ctx, PACKAGE_BUILD_RECORD_SCHEMA
        )));
    }
    let record_kind = need_str(value, "record_kind", ctx)?;
    if record_kind != PACKAGE_BUILD_RECORD_KIND {
        return Err(schema(format!(
            "{}: record_kind must be '{}'",
            ctx, PACKAGE_BUILD_RECORD_KIND
        )));
    }
    let build_mode = need_str(value, "build_mode", ctx)?;
    if build_mode != "merged" && build_mode != "separate" {
        return Err(schema(format!(
            "{}: build_mode must be 'merged' or 'separate'",
            ctx
        )));
    }
    let artifact_kind = need_str(value, "artifact_kind", ctx)?;
    if artifact_kind != "executable" && artifact_kind != "object" {
        return Err(schema(format!(
            "{}: artifact_kind must be 'executable' or 'object'",
            ctx
        )));
    }
    validate_module_id(need_str(value, "entry_module", ctx)?)?;
    let link_order = need_value(value, "link_order", ctx)?
        .as_array()
        .ok_or_else(|| schema("build_record: link_order must be an array"))?;
    let mut link_seen = std::collections::BTreeSet::new();
    for item in link_order {
        let id = item
            .as_str()
            .ok_or_else(|| schema("build_record: link_order entries must be module ID strings"))?;
        validate_module_id(id)?;
        if !link_seen.insert(id.to_string()) {
            return Err(module_duplicate(format!(
                "build_record: duplicate module ID '{}' in link_order",
                id
            )));
        }
    }

    let root = need_value(value, "root", ctx)?;
    check_closed(
        root,
        &["name", "version", "manifest_hash", "content_hash"],
        "build_record.root",
    )?;
    validate_package_name(need_str(root, "name", "build_record.root")?)?;
    Version::parse(need_str(root, "version", "build_record.root")?)?;
    check_digest_member(root, "manifest_hash", "build_record.root")?;
    check_digest_member(root, "content_hash", "build_record.root")?;
    check_digest_member(value, "lock_hash", ctx)?;
    check_digest_member(value, "module_table_hash", ctx)?;
    check_digest_member(value, "plan_hash", ctx)?;

    let compiler = need_value(value, "compiler", ctx)?;
    check_closed(
        compiler,
        &[
            "identity",
            "version",
            "opt_level",
            "abi_profile_version",
            "target_triple",
            "tir_schema_version",
        ],
        "build_record.compiler",
    )?;
    for key in ["identity", "version", "abi_profile_version", "target_triple"] {
        if !is_ascii_non_empty(need_str(compiler, key, "build_record.compiler")?) {
            return Err(schema(format!(
                "build_record.compiler.{} must be non-empty ASCII",
                key
            )));
        }
    }
    match need_str(compiler, "opt_level", "build_record.compiler")? {
        "O0" | "O1" | "O2" => {}
        other => {
            return Err(schema(format!(
                "build_record.compiler.opt_level must be O0, O1 or O2, got '{}'",
                other
            )))
        }
    }
    Version::parse(need_str(compiler, "tir_schema_version", "build_record.compiler")?)?;

    let modules = need_value(value, "modules", ctx)?
        .as_array()
        .ok_or_else(|| schema("build_record: modules must be an array"))?;
    let mut previous: Option<String> = None;
    for (index, module) in modules.iter().enumerate() {
        let module_ctx = format!("build_record.modules[{}]", index);
        check_closed(
            module,
            &[
                "module_id",
                "source",
                "package",
                "package_version",
                "content_hash",
                "source_kind",
                "source_locator",
                "package_path",
                "interface_hash",
                "tir_hash",
                "object_hash",
            ],
            &module_ctx,
        )?;
        let module_id = need_str(module, "module_id", &module_ctx)?.to_string();
        validate_module_id(&module_id)?;
        let source = need_str(module, "source", &module_ctx)?;
        if !is_ascii_non_empty(source) {
            return Err(schema(format!(
                "{}: source must be non-empty ASCII",
                module_ctx
            )));
        }
        let package = need_str(module, "package", &module_ctx)?;
        validate_package_name(package)?;
        Version::parse(need_str(module, "package_version", &module_ctx)?)?;
        check_digest_member(module, "content_hash", &module_ctx)?;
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
        let package_path = need_str(module, "package_path", &module_ctx)?;
        validate_rel_path(package_path, &format!("{}.package_path", module_ctx))?;
        if source != format!("{}:{}", package, package_path) {
            return Err(schema(format!(
                "{}: source '{}' is not the portable '<package>:<path>' display '{}:{}'",
                module_ctx, source, package, package_path
            )));
        }
        check_digest_member(module, "interface_hash", &module_ctx)?;
        check_tir_hash_or_null(module, "tir_hash", &module_ctx)?;
        check_digest_or_null(module, "object_hash", &module_ctx)?;
        if let Some(prev) = &previous {
            if prev == &module_id {
                return Err(module_duplicate(format!(
                    "build_record: duplicate module ID '{}'",
                    module_id
                )));
            }
            if prev.as_bytes() >= module_id.as_bytes() {
                return Err(schema(
                    "build_record: modules must be sorted strictly ascending by module_id",
                ));
            }
        }
        previous = Some(module_id);
    }

    let outputs = need_value(value, "outputs", ctx)?;
    check_closed(
        outputs,
        &["executable_hash", "object_hash", "merged_tir_hash"],
        "build_record.outputs",
    )?;
    check_digest_or_null(outputs, "executable_hash", "build_record.outputs")?;
    check_digest_or_null(outputs, "object_hash", "build_record.outputs")?;
    check_tir_hash_or_null(outputs, "merged_tir_hash", "build_record.outputs")?;

    let executable = need_value(outputs, "executable_hash", "build_record.outputs")?;
    let object = need_value(outputs, "object_hash", "build_record.outputs")?;
    match artifact_kind {
        "executable" => {
            if matches!(executable, Value::Null) {
                return Err(schema(
                    "build_record: executable artifact requires outputs.executable_hash",
                ));
            }
            if !matches!(object, Value::Null) {
                return Err(schema(
                    "build_record: executable artifact requires outputs.object_hash null",
                ));
            }
        }
        "object" => {
            if matches!(object, Value::Null) {
                return Err(schema(
                    "build_record: object artifact requires outputs.object_hash",
                ));
            }
            if !matches!(executable, Value::Null) {
                return Err(schema(
                    "build_record: object artifact requires outputs.executable_hash null",
                ));
            }
        }
        _ => unreachable!(),
    }
    let merged_tir = need_value(outputs, "merged_tir_hash", "build_record.outputs")?;
    match build_mode {
        "merged" => {
            if matches!(merged_tir, Value::Null) {
                return Err(schema(
                    "build_record: merged mode requires outputs.merged_tir_hash",
                ));
            }
            for module in modules {
                let module_id = need_str(module, "module_id", "build_record.modules")?;
                if !matches!(need_value(module, "tir_hash", "build_record.modules")?, Value::Null)
                    || !matches!(
                        need_value(module, "object_hash", "build_record.modules")?,
                        Value::Null
                    )
                {
                    return Err(schema(format!(
                        "build_record: merged mode requires module `{}` tir_hash and object_hash null",
                        module_id
                    )));
                }
            }
        }
        "separate" => {
            if !matches!(merged_tir, Value::Null) {
                return Err(schema(
                    "build_record: separate mode requires outputs.merged_tir_hash null",
                ));
            }
            for module in modules {
                let module_id = need_str(module, "module_id", "build_record.modules")?;
                if matches!(need_value(module, "tir_hash", "build_record.modules")?, Value::Null)
                    || matches!(
                        need_value(module, "object_hash", "build_record.modules")?,
                        Value::Null
                    )
                {
                    return Err(schema(format!(
                        "build_record: separate mode requires module `{}` tir_hash and object_hash",
                        module_id
                    )));
                }
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

/// Digest record over the canonical JCS bytes of the build record with
/// `record_hash` removed before canonicalization.
pub fn package_build_record_hash(value: &Value) -> Result<Digest> {
    let mut map = match value {
        Value::Object(map) => map.clone(),
        _ => return Err(schema("build_record: expected JSON object")),
    };
    map.remove("record_hash");
    let bytes = canonical(&Value::Object(map))?;
    Ok(Digest::sha256(&bytes))
}

/// Validate the closed record shape and its `record_hash`.
pub fn validate_package_build_record_value(value: &Value) -> Result<()> {
    validate_package_build_record_schema(value)?;
    let recorded = Digest::parse(
        need_value(value, "record_hash", "build_record")?,
        "build_record.record_hash",
    )?;
    let recomputed = package_build_record_hash(value)?;
    if recorded != recomputed {
        return Err(hash_mismatch(format!(
            "build record record_hash {} != recomputed {}",
            recorded.locator(),
            recomputed.locator()
        )));
    }
    Ok(())
}

/// Inputs for the consumer-side verifier.
pub struct BuildRecordVerifyRequest<'a> {
    pub record_path: &'a Path,
    pub manifest_path: &'a Path,
    pub lock_path: &'a Path,
    pub store_root: &'a Path,
    pub root_dir: &'a Path,
    pub artifact_path: &'a Path,
    pub module_objects_dir: Option<&'a Path>,
    pub plan_path: Option<&'a Path>,
    pub tir_path: Option<&'a Path>,
    pub module_tir_dir: Option<&'a Path>,
}

/// Successful verification summary.
#[derive(Debug, Clone)]
pub struct BuildRecordVerification {
    pub record_hash: Digest,
    pub plan_hash: Digest,
    pub artifact_hash: Digest,
    pub build_mode: String,
    pub artifact_kind: String,
    pub modules: Vec<String>,
}

fn check_recorded_digest(recorded: &Value, actual: &Digest, context: &str) -> Result<()> {
    let recorded = Digest::parse(recorded, context)?;
    if recorded != *actual {
        return Err(hash_mismatch(format!(
            "{}: recorded {} != recomputed {}",
            context,
            recorded.locator(),
            actual.locator()
        )));
    }
    Ok(())
}

fn digest_hex(value: &Value) -> String {
    value
        .get("digest")
        .and_then(Value::as_str)
        .unwrap_or("?")
        .to_string()
}

fn read_required(path: &Path, what: &str) -> Result<Vec<u8>> {
    fs::read(path).map_err(|error| {
        build_record(format!(
            "{} '{}' is missing or unreadable: {}",
            what,
            path.display(),
            error
        ))
    })
}

/// Verify one build record against the package inputs and artifact files.
///
/// The record must be canonical JCS bytes and pass the closed shape check.
/// Verification recomputes, in order: `record_hash`; the root manifest body
/// hash and lock hash; the verified module table from the manifest, lock,
/// store/`local_path` inputs; the module graph and interface hashes; the
/// `themis.build_plan.v2` bytes and hash; the per-module TIR hashes and merged
/// TIR hash from the current frontend; the per-module object hashes; and the
/// executable/object artifact hash. Optional plan/TIR evidence files are
/// checked against the recomputed values when supplied. No native artifact is
/// rebuilt and no network access is performed.
pub fn verify_build_record(
    request: &BuildRecordVerifyRequest<'_>,
) -> Result<BuildRecordVerification> {
    let record_bytes = fs::read(request.record_path).map_err(|error| {
        schema(format!(
            "cannot read build record {}: {}",
            request.record_path.display(),
            error
        ))
    })?;
    let record = parse_json_strict(&record_bytes)
        .map_err(|error| schema(format!("build record JSON error: {}", error)))?;
    let canonical_bytes = canonical(&record)?;
    if canonical_bytes.as_slice() != record_bytes.as_slice() {
        return Err(schema(
            "build record bytes are not the canonical form of the record",
        ));
    }
    validate_package_build_record_value(&record)?;
    let record_hash = package_build_record_hash(&record)?;
    let ctx = "build_record";

    let build_profile = BuildProfile::parse(need_str(&record, "build_profile", ctx)?)?;
    let build_mode = need_str(&record, "build_mode", ctx)?.to_string();
    let artifact_kind = need_str(&record, "artifact_kind", ctx)?.to_string();
    let entry_module = need_str(&record, "entry_module", ctx)?.to_string();
    let record_root = need_value(&record, "root", ctx)?;

    let manifest = Manifest::from_file(request.manifest_path)?;
    let manifest_hash = manifest.body_hash()?;
    check_recorded_digest(
        need_value(record_root, "manifest_hash", "build_record.root")?,
        &manifest_hash,
        "build record root.manifest_hash",
    )?;
    let lock_bytes = fs::read(request.lock_path).map_err(|error| {
        schema(format!(
            "cannot read lock {}: {}",
            request.lock_path.display(),
            error
        ))
    })?;
    let _lock = LockRecord::parse_bytes(&lock_bytes)?;
    let lock_hash = Digest::sha256(&lock_bytes);
    check_recorded_digest(
        need_value(&record, "lock_hash", ctx)?,
        &lock_hash,
        "build record lock_hash",
    )?;

    let table = module_table::resolve_from_files(
        request.manifest_path,
        request.lock_path,
        request.store_root,
        request.root_dir,
        Some(build_profile),
    )?;
    let table_value = table.to_value();
    let table_root = need_value(&table_value, "root", "module_table")?;
    if need_str(record_root, "name", "build_record.root")?
        != need_str(table_root, "name", "module_table.root")?
        || need_str(record_root, "version", "build_record.root")?
            != need_str(table_root, "version", "module_table.root")?
    {
        return Err(build_record(
            "build record root name/version does not match the verified module table root",
        ));
    }
    if need_value(record_root, "content_hash", "build_record.root")?
        != need_value(table_root, "content_hash", "module_table.root")?
    {
        return Err(hash_mismatch(
            "build record root.content_hash does not match the verified module table content hash",
        ));
    }
    if *record_root != *table_root {
        return Err(build_record(
            "build record root does not match the verified module table root",
        ));
    }
    check_recorded_digest(
        need_value(&record, "lock_hash", ctx)?,
        &table.lock_hash,
        "build record lock_hash vs module table",
    )?;
    check_recorded_digest(
        need_value(&record, "module_table_hash", ctx)?,
        &table.table_hash,
        "build record module_table_hash",
    )?;
    if build_profile != table.build_profile {
        return Err(build_record(format!(
            "build record build_profile '{}' does not match the verified module table profile '{}'",
            build_profile.as_str(),
            table.build_profile.as_str()
        )));
    }

    let record_modules = need_value(&record, "modules", ctx)?
        .as_array()
        .ok_or_else(|| schema("build_record: modules must be an array"))?;
    let mut record_by_id: BTreeMap<String, &Value> = BTreeMap::new();
    for module in record_modules {
        let module_id = need_str(module, "module_id", "build_record.modules")?.to_string();
        record_by_id.insert(module_id, module);
    }
    let table_modules: BTreeMap<&str, &crate::module_table::ModuleRecord> = table
        .modules()
        .iter()
        .map(|module| (module.module_id.as_str(), module))
        .collect();
    for (module_id, module) in &record_by_id {
        let Some(binding) = table_modules.get(module_id.as_str()) else {
            return Err(build_record(format!(
                "build record module `{}` is not in the verified module table",
                module_id
            )));
        };
        let expected_source = format!("{}:{}", binding.package, binding.package_path);
        let mismatches = [
            (
                "source",
                need_str(module, "source", "build_record.modules")?.to_string(),
                expected_source,
            ),
            (
                "package",
                need_str(module, "package", "build_record.modules")?.to_string(),
                binding.package.clone(),
            ),
            (
                "package_version",
                need_str(module, "package_version", "build_record.modules")?.to_string(),
                binding.version.to_text(),
            ),
            (
                "source_kind",
                need_str(module, "source_kind", "build_record.modules")?.to_string(),
                binding.source_kind.as_str().to_string(),
            ),
            (
                "source_locator",
                need_str(module, "source_locator", "build_record.modules")?.to_string(),
                binding.source_locator.clone(),
            ),
            (
                "package_path",
                need_str(module, "package_path", "build_record.modules")?.to_string(),
                binding.package_path.clone(),
            ),
            (
                "content_hash",
                digest_hex(need_value(module, "content_hash", "build_record.modules")?),
                binding.content_hash.digest.clone(),
            ),
        ];
        for (field, actual, expected) in mismatches {
            if actual != expected {
                return Err(build_record(format!(
                    "build record module `{}` {} '{}' does not match the verified module table '{}'",
                    module_id, field, actual, expected
                )));
            }
        }
    }

    let sources: Vec<SourceModule> = table
        .modules()
        .iter()
        .map(|module| SourceModule {
            id: module.module_id.clone(),
            path: module.resolved_path.clone(),
            display: format!("{}:{}", module.package, module.package_path),
            interface_hash: None,
        })
        .collect();
    let linked = match link_workspace_from_sources(request.root_dir, Some(&entry_module), &sources) {
        Ok(linked) => linked,
        Err(diagnostics) => {
            let text = diagnostics
                .iter()
                .map(|diagnostic| format!("{}: {}", diagnostic.code, diagnostic.rendered))
                .collect::<Vec<_>>()
                .join("; ");
            return Err(build_record(format!(
                "cannot recompute the module graph and interface hashes: {}",
                text
            )));
        }
    };
    if linked.entry_id != entry_module {
        return Err(build_record(format!(
            "build record entry_module `{}` does not match the recomputed entry `{}`",
            entry_module, linked.entry_id
        )));
    }
    let recorded_order: Vec<String> = need_value(&record, "link_order", ctx)?
        .as_array()
        .ok_or_else(|| schema("build_record: link_order must be an array"))?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or_else(|| schema("build_record: link_order entries must be strings"))
        })
        .collect::<Result<Vec<_>>>()?;
    if recorded_order != linked.order {
        return Err(build_record(format!(
            "build record link_order {:?} does not match the recomputed link order {:?}",
            recorded_order, linked.order
        )));
    }
    let mut sorted_compiled: Vec<String> = linked.order.clone();
    sorted_compiled.sort();
    let record_ids: Vec<String> = record_by_id.keys().cloned().collect();
    if record_ids != sorted_compiled {
        return Err(build_record(format!(
            "build record modules {:?} do not equal the recomputed compiled modules {:?}",
            record_ids, sorted_compiled
        )));
    }
    for (module_id, module) in &record_by_id {
        let interface = linked.interfaces.get(module_id).ok_or_else(|| {
            build_record(format!(
                "recomputed graph has no interface for module `{}`",
                module_id
            ))
        })?;
        let recorded_interface = need_value(module, "interface_hash", "build_record.modules")?;
        let actual_interface = interface.hash.to_value();
        if *recorded_interface != actual_interface {
            return Err(hash_mismatch(format!(
                "build record module `{}` interface_hash {} != recomputed {}",
                module_id,
                digest_hex(recorded_interface),
                digest_hex(&actual_interface)
            )));
        }
    }

    let plan_value = build_plan_v2_value(&linked, &table_value)
        .map_err(|error| build_record(format!("cannot recompute build plan v2: {}", error)))?;
    let plan_bytes = canonical_json(&plan_value)
        .map_err(|error| build_record(format!("cannot canonicalize build plan v2: {}", error)))?;
    let plan_hash = Digest::sha256(&plan_bytes);
    check_recorded_digest(
        need_value(&record, "plan_hash", ctx)?,
        &plan_hash,
        "build record plan_hash",
    )?;
    if let Some(plan_path) = request.plan_path {
        let bytes = read_required(plan_path, "build plan file")?;
        let trimmed = bytes.strip_suffix(b"\n").unwrap_or(&bytes);
        if trimmed != plan_bytes.as_slice() {
            return Err(hash_mismatch(format!(
                "build plan file '{}' does not equal the recomputed themis.build_plan.v2 bytes",
                plan_path.display()
            )));
        }
    }

    let modules_array = record_modules;
    match build_mode.as_str() {
        "separate" => {
            if request.tir_path.is_some() {
                return Err(build_record(
                    "--tir is only valid for a merged build record; use --module-tir for separate records",
                ));
            }
            let set = match build_per_module_tir(&linked) {
                Ok(set) => set,
                Err(diagnostics) => {
                    let text = diagnostics
                        .iter()
                        .map(|diagnostic| format!("{}: {}", diagnostic.code, diagnostic.rendered))
                        .collect::<Vec<_>>()
                        .join("; ");
                    return Err(build_record(format!(
                        "cannot recompute per-module TIR hashes: {}",
                        text
                    )));
                }
            };
            for module in modules_array {
                let module_id = need_str(module, "module_id", "build_record.modules")?;
                let document = set.documents.get(module_id).ok_or_else(|| {
                    build_record(format!(
                        "recomputed per-module TIR set has no document for `{}`",
                        module_id
                    ))
                })?;
                let actual = tir_hash_record(document)
                    .map_err(|error| {
                        build_record(format!(
                            "cannot hash recomputed TIR for `{}`: {}",
                            module_id, error
                        ))
                    })?
                    .to_value();
                let recorded = need_value(module, "tir_hash", "build_record.modules")?;
                if *recorded != actual {
                    return Err(hash_mismatch(format!(
                        "build record module `{}` tir_hash {} != recomputed {}",
                        module_id,
                        digest_hex(recorded),
                        digest_hex(&actual)
                    )));
                }
            }
            if let Some(dir) = request.module_tir_dir {
                for module in modules_array {
                    let module_id = need_str(module, "module_id", "build_record.modules")?;
                    let path = dir.join(format!("{}.tir.json", module_id));
                    let bytes = read_required(&path, "per-module TIR file")?;
                    let document = parse_json_strict(&bytes).map_err(|error| {
                        schema(format!(
                            "per-module TIR file '{}' JSON error: {}",
                            path.display(),
                            error
                        ))
                    })?;
                    let actual = tir_hash_record(&document)
                        .map_err(|error| {
                            build_record(format!(
                                "cannot hash per-module TIR file '{}': {}",
                                path.display(),
                                error
                            ))
                        })?
                        .to_value();
                    let recorded = need_value(module, "tir_hash", "build_record.modules")?;
                    if *recorded != actual {
                        return Err(hash_mismatch(format!(
                            "per-module TIR file '{}' tir_hash {} != build record tir_hash {}",
                            path.display(),
                            digest_hex(&actual),
                            digest_hex(recorded)
                        )));
                    }
                }
            }
        }
        "merged" => {
            if request.module_tir_dir.is_some() {
                return Err(build_record(
                    "--module-tir is only valid for a separate build record; use --tir for merged records",
                ));
            }
            let lowered = lower_workspace_from_sources(request.root_dir, Some(&entry_module), &sources);
            if !lowered.ok {
                let text = lowered
                    .diagnostics
                    .iter()
                    .map(|diagnostic| format!("{}: {}", diagnostic.code, diagnostic.rendered))
                    .collect::<Vec<_>>()
                    .join("; ");
                return Err(build_record(format!(
                    "cannot recompute the merged TIR hash: {}",
                    text
                )));
            }
            let merged_tir = lowered
                .tir
                .ok_or_else(|| build_record("merged lowering produced no TIR document"))?;
            let actual = tir_hash_record(&merged_tir)
                .map_err(|error| build_record(format!("cannot hash recomputed merged TIR: {}", error)))?
                .to_value();
            let recorded = need_value(
                need_value(&record, "outputs", ctx)?,
                "merged_tir_hash",
                "build_record.outputs",
            )?;
            if *recorded != actual {
                return Err(hash_mismatch(format!(
                    "build record outputs.merged_tir_hash {} != recomputed {}",
                    digest_hex(recorded),
                    digest_hex(&actual)
                )));
            }
            if let Some(tir_path) = request.tir_path {
                let bytes = read_required(tir_path, "merged TIR file")?;
                let document = parse_json_strict(&bytes).map_err(|error| {
                    schema(format!(
                        "merged TIR file '{}' JSON error: {}",
                        tir_path.display(),
                        error
                    ))
                })?;
                let file_hash = tir_hash_record(&document)
                    .map_err(|error| {
                        build_record(format!(
                            "cannot hash merged TIR file '{}': {}",
                            tir_path.display(),
                            error
                        ))
                    })?
                    .to_value();
                if file_hash != *recorded {
                    return Err(hash_mismatch(format!(
                        "merged TIR file '{}' tir_hash {} != build record merged_tir_hash {}",
                        tir_path.display(),
                        digest_hex(&file_hash),
                        digest_hex(recorded)
                    )));
                }
            }
        }
        _ => unreachable!(),
    }

    let artifact_bytes = read_required(request.artifact_path, "artifact")?;
    let artifact_hash = Digest::sha256(&artifact_bytes);
    let outputs = need_value(&record, "outputs", ctx)?;
    match artifact_kind.as_str() {
        "executable" => check_recorded_digest(
            need_value(outputs, "executable_hash", "build_record.outputs")?,
            &artifact_hash,
            "build record outputs.executable_hash",
        )?,
        "object" => check_recorded_digest(
            need_value(outputs, "object_hash", "build_record.outputs")?,
            &artifact_hash,
            "build record outputs.object_hash",
        )?,
        _ => unreachable!(),
    }
    if build_mode == "separate" {
        let objects_dir = request.module_objects_dir.ok_or_else(|| {
            build_record(
                "--module-objects DIR is required to verify a separate build record",
            )
        })?;
        for module in modules_array {
            let module_id = need_str(module, "module_id", "build_record.modules")?;
            let path = objects_dir.join(format!("{}.o", module_id));
            let bytes = read_required(&path, "module object file")?;
            let object_hash = Digest::sha256(&bytes);
            check_recorded_digest(
                need_value(module, "object_hash", "build_record.modules")?,
                &object_hash,
                &format!("build record module `{}` object_hash", module_id),
            )?;
        }
    }

    Ok(BuildRecordVerification {
        record_hash,
        plan_hash,
        artifact_hash,
        build_mode,
        artifact_kind,
        modules: record_ids,
    })
}

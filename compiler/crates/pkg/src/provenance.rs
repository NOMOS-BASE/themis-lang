use std::path::Path;

use themis_tir::Value;

use crate::digest::{content_tree_files, package_content_hash, validate_rel_path, Digest};
use crate::error::{hash_mismatch, schema, unpinned_toolchain, Result};
use crate::json_util::{check_closed, is_ascii_non_empty, need_str, need_value, obj};
use crate::lock::BuildProfile;
use crate::manifest::Manifest;
use crate::semver::Version;

pub const LLVM_PIN: &str = "21.0.0";
pub const LLVM_BUILD: &str = "clang-2100.5.3.3";
pub const SEED_IDENTITY: &str = "rustc";
pub const SEED_VERSION: &str = "1.101.0 (4fe83d837 2026-12-22)";
pub const SEED_MINIMUM_VERSION: &str = "1.101.0";
pub const HOST_OS: &str = "macOS";
pub const HOST_OS_VERSION: &str = "27.3.1 (26C91)";
pub const HOST_ARCH: &str = "arm64";
pub const HOST_TOOLCHAIN: &str = "Apple clang 21.0.0 (clang-2100.5.3.3)";
pub const DEFAULT_TARGET_TRIPLE: &str = "arm64-apple-macosx14.0.0";
pub const DEFAULT_ABI_PROFILE_VERSION: &str = "0.0.1";
pub const BUILDER_NAME: &str = "themis-pkg";
pub const BUILDER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RECIPE_ID: &str = "themis.package_build";
pub const RECIPE_VERSION: &str = "1";

pub fn is_exact_version(text: &str) -> bool {
    Version::parse(text).is_ok()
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

fn validate_artifact_entries(value: &Value, ctx: &str) -> Result<()> {
    let items = value
        .as_array()
        .ok_or_else(|| schema(format!("{}: expected array", ctx)))?;
    if items.is_empty() {
        return Err(schema(format!("{}: must be non-empty", ctx)));
    }
    let mut previous: Option<String> = None;
    for (index, item) in items.iter().enumerate() {
        let item_ctx = format!("{}[{}]", ctx, index);
        check_closed(item, &["path", "digest"], &item_ctx)?;
        let path = need_str(item, "path", &item_ctx)?;
        validate_rel_path(path, &item_ctx)?;
        Digest::parse(
            need_value(item, "digest", &item_ctx)?,
            &format!("{}.digest", item_ctx),
        )?;
        if let Some(prev) = &previous {
            if prev.as_bytes() >= path.as_bytes() {
                return Err(schema(format!(
                    "{}: artifacts must be sorted strictly ascending by path",
                    ctx
                )));
            }
        }
        previous = Some(path.to_string());
    }
    Ok(())
}

pub fn validate(record: &Value) -> Result<()> {
    let ctx = "provenance";
    check_closed(
        record,
        &[
            "schema_version",
            "record_kind",
            "build_id",
            "build_profile",
            "builder",
            "recipe",
            "toolchain",
            "inputs",
            "outputs",
            "target",
            "source_date_epoch",
            "recorded_at",
            "reproducible",
            "attestation",
        ],
        ctx,
    )?;
    let schema_version = need_str(record, "schema_version", ctx)?;
    if schema_version != "1.0" {
        return Err(schema(format!(
            "provenance: unsupported schema_version '{}'",
            schema_version
        )));
    }
    let record_kind = need_str(record, "record_kind", ctx)?;
    if record_kind != "package_build_provenance" {
        return Err(schema(
            "provenance: record_kind must be 'package_build_provenance'",
        ));
    }
    let build_id = need_str(record, "build_id", ctx)?;
    if !is_build_id(build_id) {
        return Err(schema(format!(
            "provenance: invalid build_id '{}'",
            build_id
        )));
    }
    BuildProfile::parse(need_str(record, "build_profile", ctx)?)?;

    let builder = need_value(record, "builder", ctx)?;
    check_closed(builder, &["name", "version"], "provenance.builder")?;
    if !is_ascii_non_empty(need_str(builder, "name", "provenance.builder")?) {
        return Err(schema("provenance.builder.name must be non-empty ASCII"));
    }
    if !is_ascii_non_empty(need_str(builder, "version", "provenance.builder")?) {
        return Err(schema("provenance.builder.version must be non-empty ASCII"));
    }

    let recipe = need_value(record, "recipe", ctx)?;
    check_closed(
        recipe,
        &["recipe_id", "recipe_version", "commands"],
        "provenance.recipe",
    )?;
    if !is_ascii_non_empty(need_str(recipe, "recipe_id", "provenance.recipe")?) {
        return Err(schema(
            "provenance.recipe.recipe_id must be non-empty ASCII",
        ));
    }
    if !is_ascii_non_empty(need_str(recipe, "recipe_version", "provenance.recipe")?) {
        return Err(schema(
            "provenance.recipe.recipe_version must be non-empty ASCII",
        ));
    }
    let commands = need_value(recipe, "commands", "provenance.recipe")?
        .as_array()
        .ok_or_else(|| schema("provenance.recipe.commands must be an array"))?;
    if commands.is_empty() {
        return Err(schema("provenance.recipe.commands must be non-empty"));
    }
    for command in commands {
        let text = command
            .as_str()
            .ok_or_else(|| schema("provenance.recipe.commands entries must be strings"))?;
        if !is_ascii_non_empty(text) || text.starts_with('/') {
            return Err(schema(
                "provenance.recipe.commands entries must be non-empty relative ASCII lines",
            ));
        }
    }

    let toolchain = need_value(record, "toolchain", ctx)?;
    check_closed(
        toolchain,
        &[
            "llvm_pin",
            "llvm_build",
            "seed_compiler",
            "host",
            "target_profile",
        ],
        "provenance.toolchain",
    )?;
    match toolchain.get("llvm_pin") {
        Some(Value::String(text)) if is_exact_version(text) => {}
        Some(Value::String(text)) => {
            return Err(unpinned_toolchain(format!(
                "provenance.toolchain.llvm_pin '{}' is not an exact major.minor.patch release",
                text
            )))
        }
        _ => {
            return Err(unpinned_toolchain(
                "provenance.toolchain.llvm_pin is missing",
            ))
        }
    }
    if !is_ascii_non_empty(need_str(toolchain, "llvm_build", "provenance.toolchain")?) {
        return Err(schema(
            "provenance.toolchain.llvm_build must be non-empty ASCII",
        ));
    }
    let seed = need_value(toolchain, "seed_compiler", "provenance.toolchain")?;
    check_closed(
        seed,
        &["identity", "version", "minimum_version"],
        "provenance.toolchain.seed_compiler",
    )?;
    for key in ["identity", "version", "minimum_version"] {
        match seed.get(key) {
            Some(Value::String(text)) if is_ascii_non_empty(text) => {}
            _ => {
                return Err(unpinned_toolchain(format!(
                    "provenance.toolchain.seed_compiler.{} is missing or empty",
                    key
                )))
            }
        }
    }
    let host = need_value(toolchain, "host", "provenance.toolchain")?;
    check_closed(
        host,
        &["os", "os_version", "architecture", "host_toolchain"],
        "provenance.toolchain.host",
    )?;
    for key in ["os", "os_version", "architecture", "host_toolchain"] {
        if !is_ascii_non_empty(need_str(host, key, "provenance.toolchain.host")?) {
            return Err(schema(format!(
                "provenance.toolchain.host.{} must be non-empty ASCII",
                key
            )));
        }
    }
    let target_profile = need_value(toolchain, "target_profile", "provenance.toolchain")?;
    check_closed(
        target_profile,
        &["triple", "abi_profile_version"],
        "provenance.toolchain.target_profile",
    )?;
    if !is_ascii_non_empty(need_str(
        target_profile,
        "triple",
        "provenance.toolchain.target_profile",
    )?) {
        return Err(schema(
            "provenance.toolchain.target_profile.triple must be non-empty ASCII",
        ));
    }
    if !is_ascii_non_empty(need_str(
        target_profile,
        "abi_profile_version",
        "provenance.toolchain.target_profile",
    )?) {
        return Err(schema(
            "provenance.toolchain.target_profile.abi_profile_version must be non-empty ASCII",
        ));
    }

    let inputs = need_value(record, "inputs", ctx)?;
    check_closed(
        inputs,
        &[
            "manifest_hash",
            "lock_hash",
            "source_revision",
            "input_artifacts",
        ],
        "provenance.inputs",
    )?;
    Digest::parse(
        need_value(inputs, "manifest_hash", "provenance.inputs")?,
        "provenance.inputs.manifest_hash",
    )?;
    Digest::parse(
        need_value(inputs, "lock_hash", "provenance.inputs")?,
        "provenance.inputs.lock_hash",
    )?;
    if !is_ascii_non_empty(need_str(inputs, "source_revision", "provenance.inputs")?) {
        return Err(schema(
            "provenance.inputs.source_revision must be non-empty ASCII",
        ));
    }
    validate_artifact_entries(
        need_value(inputs, "input_artifacts", "provenance.inputs")?,
        "provenance.inputs.input_artifacts",
    )?;

    let outputs = need_value(record, "outputs", ctx)?;
    check_closed(
        outputs,
        &["content_hash", "artifacts"],
        "provenance.outputs",
    )?;
    Digest::parse(
        need_value(outputs, "content_hash", "provenance.outputs")?,
        "provenance.outputs.content_hash",
    )?;
    validate_artifact_entries(
        need_value(outputs, "artifacts", "provenance.outputs")?,
        "provenance.outputs.artifacts",
    )?;

    let target = need_value(record, "target", ctx)?;
    check_closed(
        target,
        &["triple", "abi_profile_version"],
        "provenance.target",
    )?;
    if !is_ascii_non_empty(need_str(target, "triple", "provenance.target")?) {
        return Err(schema("provenance.target.triple must be non-empty ASCII"));
    }
    if !is_ascii_non_empty(need_str(
        target,
        "abi_profile_version",
        "provenance.target",
    )?) {
        return Err(schema(
            "provenance.target.abi_profile_version must be non-empty ASCII",
        ));
    }

    let epoch = need_value(record, "source_date_epoch", ctx)?
        .as_i64()
        .ok_or_else(|| schema("provenance.source_date_epoch must be an integer"))?;
    if epoch < 0 {
        return Err(schema("provenance.source_date_epoch must be non-negative"));
    }
    let recorded_at = need_value(record, "recorded_at", ctx)?;
    match recorded_at {
        Value::Null => {}
        Value::String(_) => {}
        _ => return Err(schema("provenance.recorded_at must be a string or null")),
    }
    need_value(record, "reproducible", ctx)?
        .as_bool()
        .ok_or_else(|| schema("provenance.reproducible must be a boolean"))?;
    let attestation = need_value(record, "attestation", ctx)?;
    if !matches!(attestation, Value::Null) {
        return Err(schema("provenance.attestation must be null in schema 1.0"));
    }
    Ok(())
}

pub struct GenerateRequest<'a> {
    pub package_dir: &'a Path,
    pub manifest: &'a Manifest,
    pub lock_hash: Digest,
    pub build_id: &'a str,
    pub profile: BuildProfile,
    pub source_date_epoch: u64,
    pub artifacts: &'a [String],
    pub recorded_at: Option<&'a str>,
}

pub fn generate(req: &GenerateRequest) -> Result<Value> {
    if !is_build_id(req.build_id) {
        return Err(schema(format!("invalid build_id '{}'", req.build_id)));
    }
    let manifest_hash = req.manifest.body_hash()?;
    let content_hash = req.manifest.content_hash()?;
    let recomputed = package_content_hash(req.package_dir)?;
    if recomputed != content_hash {
        return Err(hash_mismatch(format!(
            "manifest content_hash {} != recomputed {}",
            content_hash.locator(),
            recomputed.locator()
        )));
    }
    let content_files = content_tree_files(req.package_dir)?;
    let (triple, abi) = req.manifest.target_profile()?;

    let mut input_entries: Vec<(String, Digest)> = content_files
        .iter()
        .map(|(path, bytes)| (path.clone(), Digest::sha256(bytes)))
        .collect();
    input_entries.push(("themis.lock.json".to_string(), req.lock_hash.clone()));
    input_entries.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    for pair in input_entries.windows(2) {
        if pair[0].0 == pair[1].0 {
            return Err(schema("provenance: duplicate input artifact path"));
        }
    }
    let input_artifact_values: Vec<Value> = input_entries
        .iter()
        .map(|(path, digest)| {
            obj(vec![
                ("path", Value::String(path.clone())),
                ("digest", digest.to_value()),
            ])
        })
        .collect();

    let mut output_entries: Vec<(String, Digest)> = Vec::with_capacity(req.artifacts.len());
    for artifact in req.artifacts {
        validate_rel_path(artifact, "provenance outputs.artifacts")?;
        let bytes = std::fs::read(req.package_dir.join(artifact)).map_err(|e| {
            schema(format!(
                "cannot read artifact {}: {}",
                req.package_dir.join(artifact).display(),
                e
            ))
        })?;
        output_entries.push((artifact.clone(), Digest::sha256(&bytes)));
    }
    output_entries.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    for pair in output_entries.windows(2) {
        if pair[0].0 == pair[1].0 {
            return Err(schema("provenance: duplicate output artifact path"));
        }
    }
    let output_artifact_values: Vec<Value> = output_entries
        .iter()
        .map(|(path, digest)| {
            obj(vec![
                ("path", Value::String(path.clone())),
                ("digest", digest.to_value()),
            ])
        })
        .collect();

    let epoch = i64::try_from(req.source_date_epoch)
        .map_err(|_| schema("provenance.source_date_epoch too large"))?;
    let recorded_at = match req.recorded_at {
        Some(text) => Value::String(text.to_string()),
        None => Value::Null,
    };

    let value = obj(vec![
        ("schema_version", Value::String("1.0".to_string())),
        (
            "record_kind",
            Value::String("package_build_provenance".to_string()),
        ),
        ("build_id", Value::String(req.build_id.to_string())),
        (
            "build_profile",
            Value::String(req.profile.as_str().to_string()),
        ),
        (
            "builder",
            obj(vec![
                ("name", Value::String(BUILDER_NAME.to_string())),
                ("version", Value::String(BUILDER_VERSION.to_string())),
            ]),
        ),
        (
            "recipe",
            obj(vec![
                ("recipe_id", Value::String(RECIPE_ID.to_string())),
                ("recipe_version", Value::String(RECIPE_VERSION.to_string())),
                (
                    "commands",
                    Value::Array(vec![
                        Value::String("themis-pkg check --profile release --locked".to_string()),
                        Value::String("themis-pkg build --profile release --locked".to_string()),
                        Value::String("themis-pkg provenance --profile release".to_string()),
                    ]),
                ),
            ]),
        ),
        (
            "toolchain",
            obj(vec![
                ("llvm_pin", Value::String(LLVM_PIN.to_string())),
                ("llvm_build", Value::String(LLVM_BUILD.to_string())),
                (
                    "seed_compiler",
                    obj(vec![
                        ("identity", Value::String(SEED_IDENTITY.to_string())),
                        ("version", Value::String(SEED_VERSION.to_string())),
                        (
                            "minimum_version",
                            Value::String(SEED_MINIMUM_VERSION.to_string()),
                        ),
                    ]),
                ),
                (
                    "host",
                    obj(vec![
                        ("os", Value::String(HOST_OS.to_string())),
                        ("os_version", Value::String(HOST_OS_VERSION.to_string())),
                        ("architecture", Value::String(HOST_ARCH.to_string())),
                        ("host_toolchain", Value::String(HOST_TOOLCHAIN.to_string())),
                    ]),
                ),
                (
                    "target_profile",
                    obj(vec![
                        ("triple", Value::String(triple.clone())),
                        ("abi_profile_version", Value::String(abi.clone())),
                    ]),
                ),
            ]),
        ),
        (
            "inputs",
            obj(vec![
                ("manifest_hash", manifest_hash.to_value()),
                ("lock_hash", req.lock_hash.to_value()),
                (
                    "source_revision",
                    Value::String(req.manifest.source_revision().to_string()),
                ),
                ("input_artifacts", Value::Array(input_artifact_values)),
            ]),
        ),
        (
            "outputs",
            obj(vec![
                ("content_hash", content_hash.to_value()),
                ("artifacts", Value::Array(output_artifact_values)),
            ]),
        ),
        (
            "target",
            obj(vec![
                ("triple", Value::String(triple)),
                ("abi_profile_version", Value::String(abi)),
            ]),
        ),
        ("source_date_epoch", Value::Int(epoch)),
        ("recorded_at", recorded_at),
        ("reproducible", Value::Bool(true)),
        ("attestation", Value::Null),
    ]);
    validate(&value)?;
    Ok(value)
}

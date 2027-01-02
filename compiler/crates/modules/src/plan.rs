// SPDX-License-Identifier: Apache-2.0

//! Build plan record and link verifier for per-module builds (stage 3a).
//!
//! `themis.build_plan.v1` is a canonical JSON summary of the resolved graph:
//! entry module, ABI/target/TIR pins, link order and one entry per module with
//! its source path, interface hash and direct imports. It is deterministic and
//! independent of file order and import declaration order.
//!
//! The link verifier re-checks the per-module TIR set against the extracted
//! provider interfaces: each `module.imports` hash and contract must equal the
//! provider interface (functions, constants, capabilities and record/enum
//! types), each export table must equal the module's own exported values
//! (functions, constants, capabilities), the entry module must export
//! `themis_main` as a function and no other module may, and materialized
//! imported type declarations must have the same layout as the provider's.
//! Contract signatures are compared structurally after removing the provider's
//! deterministic link prefix, because per-module TIR materializes imported
//! names locally. It fails closed before any object is linked.

use std::collections::BTreeMap;

use themis_parser::Diagnostic;
use themis_tir::{canonical_json, sha256_hex, tir_hash_record, Value};

use crate::diag::{diagnostic, file_span, sort_diagnostics};
use crate::graph::LinkedWorkspace;
use crate::interface::{InterfaceHash, ModuleInterface, ABI_PROFILE_VERSION, TARGET_TRIPLE};
use crate::split::ModuleTirSet;

fn object(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in pairs {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

fn string(value: &str) -> Value {
    Value::String(value.to_string())
}

fn array(items: Vec<Value>) -> Value {
    Value::Array(items)
}

/// Deterministic `themis.build_plan.v1` record.
pub fn build_plan_value(linked: &LinkedWorkspace) -> Value {
    let mut modules: Vec<Value> = Vec::new();
    for (module_id, interface) in &linked.interfaces {
        let imports: Vec<Value> = interface
            .imports
            .iter()
            .map(|(provider, hash)| {
                object(vec![
                    ("module_id", string(provider)),
                    ("interface_hash", hash.to_value()),
                ])
            })
            .collect();
        let direct_imports: Vec<Value> = interface
            .imports
            .iter()
            .map(|(provider, _)| string(provider))
            .collect();
        modules.push(object(vec![
            ("module_id", string(module_id)),
            (
                "source",
                string(
                    linked
                        .displays
                        .get(module_id)
                        .map(String::as_str)
                        .unwrap_or(module_id.as_str()),
                ),
            ),
            ("interface_hash", interface.hash.to_value()),
            ("imports", array(imports)),
            ("direct_imports", array(direct_imports)),
        ]));
    }
    object(vec![
        ("schema_version", string("themis.build_plan.v1")),
        ("entry_module", string(&linked.entry_id)),
        ("abi_profile_version", string(ABI_PROFILE_VERSION)),
        ("target_triple", string(TARGET_TRIPLE)),
        ("tir_schema_version", string("0.0.10")),
        (
            "link_order",
            array(linked.order.iter().map(|id| string(id)).collect()),
        ),
        ("modules", array(modules)),
    ])
}

/// Canonical JCS JSON of the build plan (single line, no trailing newline).
pub fn build_plan_json(linked: &LinkedWorkspace) -> String {
    let value = build_plan_value(linked);
    String::from_utf8(themis_tir::canonical_json(&value).unwrap_or_default()).unwrap_or_default()
}

fn binding_digest(value: &Value) -> String {
    value
        .get("digest")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// Deterministic `themis.build_plan.v2` record for a package-aware build.
///
/// It carries the complete `v1` graph summary plus package provenance:
/// the root package record (manifest hash and content hash), the lock hash,
/// the module-table hash, every package owning a compiled module (name,
/// version, content hash, source kind and source locator), and per-module
/// package/table bindings. `source` is the deterministic `<package>:<path>`
/// display name used by the loader; the absolute resolved source path from
/// the module table is deliberately not copied into the plan so equal package
/// content in different checkouts or stores produces identical bytes.
pub fn build_plan_v2_value(
    linked: &LinkedWorkspace,
    module_table: &Value,
) -> Result<Value, String> {
    if module_table.as_object().is_none() {
        return Err("module table is not an object".to_string());
    }
    let root = module_table
        .get("root")
        .ok_or_else(|| "module table has no `root`".to_string())?;
    let root_name = root
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| "module table root has no name".to_string())?;
    let root_version = root
        .get("version")
        .and_then(Value::as_str)
        .ok_or_else(|| "module table root has no version".to_string())?;
    let root_content_hash = root
        .get("content_hash")
        .cloned()
        .ok_or_else(|| "module table root has no content_hash".to_string())?;
    let lock_hash = module_table
        .get("lock_hash")
        .cloned()
        .ok_or_else(|| "module table has no `lock_hash`".to_string())?;
    let table_hash = module_table
        .get("table_hash")
        .cloned()
        .ok_or_else(|| "module table has no `table_hash`".to_string())?;
    let build_profile = module_table
        .get("build_profile")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let table_modules = module_table
        .get("modules")
        .and_then(Value::as_array)
        .ok_or_else(|| "module table has no `modules` array".to_string())?;
    let mut bindings: BTreeMap<String, &Value> = BTreeMap::new();
    for entry in table_modules {
        let id = entry
            .get("module_id")
            .and_then(Value::as_str)
            .ok_or_else(|| "module table entry has no module_id".to_string())?;
        bindings.insert(id.to_string(), entry);
    }

    // Packages are the root package plus every package owning a module in the
    // table, deduplicated by (name, version, content-hash digest).
    let mut packages: BTreeMap<(String, String, String), Value> = BTreeMap::new();
    packages.insert(
        (
            root_name.to_string(),
            root_version.to_string(),
            binding_digest(&root_content_hash),
        ),
        object(vec![
            ("name", string(root_name)),
            ("version", string(root_version)),
            ("content_hash", root_content_hash.clone()),
            ("source_kind", string("local_path")),
            ("source_locator", string(".")),
        ]),
    );
    for binding in table_modules {
        let name = binding
            .get("package")
            .and_then(Value::as_str)
            .ok_or_else(|| "module table entry has no package".to_string())?;
        let version = binding
            .get("version")
            .and_then(Value::as_str)
            .ok_or_else(|| "module table entry has no version".to_string())?;
        let content_hash = binding
            .get("content_hash")
            .cloned()
            .ok_or_else(|| "module table entry has no content_hash".to_string())?;
        let source_kind = binding
            .get("source_kind")
            .and_then(Value::as_str)
            .ok_or_else(|| "module table entry has no source_kind".to_string())?;
        let source_locator = binding
            .get("source_locator")
            .and_then(Value::as_str)
            .ok_or_else(|| "module table entry has no source_locator".to_string())?;
        let key = (
            name.to_string(),
            version.to_string(),
            binding_digest(&content_hash),
        );
        packages.entry(key).or_insert_with(|| {
            object(vec![
                ("name", string(name)),
                ("version", string(version)),
                ("content_hash", content_hash.clone()),
                ("source_kind", string(source_kind)),
                ("source_locator", string(source_locator)),
            ])
        });
    }

    let mut modules: Vec<Value> = Vec::new();
    for (module_id, interface) in &linked.interfaces {
        let binding = bindings.get(module_id).ok_or_else(|| {
            format!(
                "module table has no package binding for compiled module `{}`",
                module_id
            )
        })?;
        let package = binding
            .get("package")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("module table binding for `{}` has no package", module_id))?;
        let package_version = binding
            .get("version")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("module table binding for `{}` has no version", module_id))?;
        let content_hash = binding.get("content_hash").cloned().ok_or_else(|| {
            format!(
                "module table binding for `{}` has no content_hash",
                module_id
            )
        })?;
        let source_kind = binding
            .get("source_kind")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                format!(
                    "module table binding for `{}` has no source_kind",
                    module_id
                )
            })?;
        let source_locator = binding
            .get("source_locator")
            .and_then(Value::as_str)
            .ok_or_else(|| {
                format!(
                    "module table binding for `{}` has no source_locator",
                    module_id
                )
            })?;
        let package_path = binding
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("module table binding for `{}` has no path", module_id))?;
        let imports: Vec<Value> = interface
            .imports
            .iter()
            .map(|(provider, hash)| {
                object(vec![
                    ("module_id", string(provider)),
                    ("interface_hash", hash.to_value()),
                ])
            })
            .collect();
        let direct_imports: Vec<Value> = interface
            .imports
            .iter()
            .map(|(provider, _)| string(provider))
            .collect();
        modules.push(object(vec![
            ("module_id", string(module_id)),
            (
                "source",
                string(
                    linked
                        .displays
                        .get(module_id)
                        .map(String::as_str)
                        .unwrap_or(package_path),
                ),
            ),
            ("package", string(package)),
            ("package_version", string(package_version)),
            ("content_hash", content_hash),
            ("source_kind", string(source_kind)),
            ("source_locator", string(source_locator)),
            ("package_path", string(package_path)),
            ("interface_hash", interface.hash.to_value()),
            ("imports", array(imports)),
            ("direct_imports", array(direct_imports)),
        ]));
    }

    Ok(object(vec![
        ("schema_version", string("themis.build_plan.v2")),
        ("entry_module", string(&linked.entry_id)),
        ("abi_profile_version", string(ABI_PROFILE_VERSION)),
        ("target_triple", string(TARGET_TRIPLE)),
        ("tir_schema_version", string("0.0.10")),
        ("build_profile", string(&build_profile)),
        ("root", root.clone()),
        ("lock_hash", lock_hash),
        ("module_table_hash", table_hash),
        (
            "link_order",
            array(linked.order.iter().map(|id| string(id)).collect()),
        ),
        ("packages", array(packages.into_values().collect())),
        ("modules", array(modules)),
    ]))
}

/// Canonical JCS JSON of the `themis.build_plan.v2` package-aware plan
/// (single line, no trailing newline).
pub fn build_plan_v2_json(
    linked: &LinkedWorkspace,
    module_table: &Value,
) -> Result<String, String> {
    let value = build_plan_v2_value(linked, module_table)?;
    String::from_utf8(themis_tir::canonical_json(&value).map_err(|error| format!("{}", error))?)
        .map_err(|error| format!("{}", error))
}

/// Inputs supplied by the build driver for a
/// `themis.package_build_record.v1` record.
///
/// `build_mode` is `merged` or `separate`; `artifact_kind` is `executable` or
/// `object`. The artifact hashes are lowercase hexadecimal SHA-256 digests of
/// the bytes the driver wrote (the package digest record is constructed here).
/// In `separate` mode `per_module_tir` and `per_module_object_hashes` must
/// cover every module in `linked.order`; in `merged` mode `merged_tir` is the
/// merged TIR document and per-module TIR/object hashes are absent.
pub struct PackageBuildRecordInputs<'a> {
    pub build_mode: &'a str,
    pub artifact_kind: &'a str,
    pub executable_hash: Option<&'a str>,
    pub object_hash: Option<&'a str>,
    pub merged_tir: Option<&'a Value>,
    pub per_module_tir: Option<&'a ModuleTirSet>,
    pub per_module_object_hashes: Option<&'a BTreeMap<String, String>>,
    pub compiler_identity: &'a str,
    pub compiler_version: &'a str,
    pub opt_level: &'a str,
}

fn jcs_digest_record(bytes: &[u8]) -> Value {
    object(vec![
        ("canonicalization_version", string("jcs-rfc8785-1")),
        ("hash_algorithm", string("sha-256")),
        ("digest", string(&sha256_hex(bytes))),
    ])
}

fn hex_digest_record(hex: &str, context: &str) -> Result<Value, String> {
    if hex.len() != 64 || !hex.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(format!(
            "{}: expected 64 lowercase hexadecimal characters",
            context
        ));
    }
    Ok(object(vec![
        ("canonicalization_version", string("jcs-rfc8785-1")),
        ("hash_algorithm", string("sha-256")),
        ("digest", string(hex)),
    ]))
}

/// Digest record for a `themis.package_build_record.v1` value: SHA-256 over
/// the canonical JCS bytes of the record with its top-level `record_hash`
/// member removed. The member is removed before canonicalization, never
/// zeroed; the same rule is used for the manifest body hash.
pub fn package_build_record_hash_value(record: &Value) -> Result<Value, String> {
    let mut map = match record {
        Value::Object(map) => map.clone(),
        _ => return Err("package build record is not an object".to_string()),
    };
    map.remove("record_hash");
    let bytes = canonical_json(&Value::Object(map))
        .map_err(|error| format!("package build record canonicalization: {}", error))?;
    Ok(jcs_digest_record(&bytes))
}

/// Deterministic `themis.package_build_record.v1` sidecar record for one
/// package-aware build.
///
/// The record binds the root package (manifest and content hashes), lock
/// hash, module-table hash, `themis.build_plan.v2` hash, build profile and
/// mode, entry and link order, compiler/ABI/TIR identity, the package/table
/// binding and interface hash of every compiled module, and the TIR, object
/// and executable hashes where the build mode produces them. No checkout,
/// store or output path is recorded, so equal inputs produce identical bytes
/// at any location.
pub fn package_build_record_value(
    linked: &LinkedWorkspace,
    module_table: &Value,
    inputs: &PackageBuildRecordInputs<'_>,
) -> Result<Value, String> {
    if module_table.as_object().is_none() {
        return Err("module table is not an object".to_string());
    }
    let mode = inputs.build_mode;
    if mode != "merged" && mode != "separate" {
        return Err(format!(
            "build_mode must be `merged` or `separate`, got `{}`",
            mode
        ));
    }
    let artifact_kind = inputs.artifact_kind;
    if artifact_kind != "executable" && artifact_kind != "object" {
        return Err(format!(
            "artifact_kind must be `executable` or `object`, got `{}`",
            artifact_kind
        ));
    }
    if inputs.compiler_identity.is_empty()
        || inputs.compiler_version.is_empty()
        || inputs.opt_level.is_empty()
    {
        return Err("compiler identity, version and opt_level must be non-empty".to_string());
    }
    let root = module_table
        .get("root")
        .cloned()
        .ok_or_else(|| "module table has no `root`".to_string())?;
    let lock_hash = module_table
        .get("lock_hash")
        .cloned()
        .ok_or_else(|| "module table has no `lock_hash`".to_string())?;
    let table_hash = module_table
        .get("table_hash")
        .cloned()
        .ok_or_else(|| "module table has no `table_hash`".to_string())?;
    let build_profile = module_table
        .get("build_profile")
        .and_then(Value::as_str)
        .ok_or_else(|| "module table has no `build_profile`".to_string())?
        .to_string();

    let plan = build_plan_v2_value(linked, module_table)?;
    let plan_bytes = canonical_json(&plan)
        .map_err(|error| format!("build plan canonicalization: {}", error))?;
    let plan_hash = jcs_digest_record(&plan_bytes);
    let abi_profile_version = plan
        .get("abi_profile_version")
        .cloned()
        .ok_or_else(|| "build plan has no `abi_profile_version`".to_string())?;
    let target_triple = plan
        .get("target_triple")
        .cloned()
        .ok_or_else(|| "build plan has no `target_triple`".to_string())?;
    let tir_schema_version = plan
        .get("tir_schema_version")
        .cloned()
        .ok_or_else(|| "build plan has no `tir_schema_version`".to_string())?;

    let (executable_hash, object_hash) = match artifact_kind {
        "executable" => {
            let executable = inputs
                .executable_hash
                .ok_or_else(|| "executable artifact requires an executable hash".to_string())?;
            if inputs.object_hash.is_some() {
                return Err("executable artifact must not carry an object hash".to_string());
            }
            (
                Some(hex_digest_record(executable, "outputs.executable_hash")?),
                None,
            )
        }
        "object" => {
            let object = inputs
                .object_hash
                .ok_or_else(|| "object artifact requires an object hash".to_string())?;
            if inputs.executable_hash.is_some() {
                return Err("object artifact must not carry an executable hash".to_string());
            }
            (
                None,
                Some(hex_digest_record(object, "outputs.object_hash")?),
            )
        }
        _ => unreachable!(),
    };

    let merged_tir_hash = match mode {
        "merged" => {
            let tir = inputs
                .merged_tir
                .ok_or_else(|| "merged build record requires the merged TIR document".to_string())?;
            Some(
                tir_hash_record(tir)
                    .map_err(|error| format!("merged TIR hash: {}", error))?
                    .to_value(),
            )
        }
        "separate" => None,
        _ => unreachable!(),
    };

    let (per_module_tir, object_hashes) = match mode {
        "separate" => {
            let set = inputs
                .per_module_tir
                .ok_or_else(|| "separate build record requires the per-module TIR set".to_string())?;
            if set.order != linked.order {
                return Err(format!(
                    "per-module TIR order {:?} differs from link order {:?}",
                    set.order, linked.order
                ));
            }
            let hashes = inputs.per_module_object_hashes.ok_or_else(|| {
                "separate build record requires per-module object hashes".to_string()
            })?;
            if hashes.len() != linked.order.len()
                || !linked.order.iter().all(|module_id| hashes.contains_key(module_id))
            {
                return Err(
                    "per-module object hashes must cover exactly the modules in link order"
                        .to_string(),
                );
            }
            (Some(set), Some(hashes))
        }
        "merged" => (None, None),
        _ => unreachable!(),
    };

    let table_modules = module_table
        .get("modules")
        .and_then(Value::as_array)
        .ok_or_else(|| "module table has no `modules` array".to_string())?;
    let mut bindings: BTreeMap<String, &Value> = BTreeMap::new();
    for entry in table_modules {
        let id = entry
            .get("module_id")
            .and_then(Value::as_str)
            .ok_or_else(|| "module table entry has no module_id".to_string())?;
        bindings.insert(id.to_string(), entry);
    }

    let mut modules: Vec<Value> = Vec::new();
    for module_id in &linked.order {
        let interface = linked.interfaces.get(module_id).ok_or_else(|| {
            format!(
                "linked workspace has no interface for module `{}`",
                module_id
            )
        })?;
        let binding = bindings.get(module_id).ok_or_else(|| {
            format!(
                "module table has no package binding for compiled module `{}`",
                module_id
            )
        })?;
        let field = |name: &str| -> Result<&str, String> {
            binding
                .get(name)
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    format!(
                        "module table binding for `{}` has no `{}`",
                        module_id, name
                    )
                })
        };
        let package = field("package")?;
        let package_version = field("version")?;
        let source_kind = field("source_kind")?;
        let source_locator = field("source_locator")?;
        let package_path = field("path")?;
        let content_hash = binding
            .get("content_hash")
            .cloned()
            .ok_or_else(|| {
                format!(
                    "module table binding for `{}` has no `content_hash`",
                    module_id
                )
            })?;
        let source = linked
            .displays
            .get(module_id)
            .map(String::as_str)
            .unwrap_or(package_path);
        let tir_hash = match per_module_tir {
            Some(set) => {
                let document = set.documents.get(module_id).ok_or_else(|| {
                    format!("per-module TIR for `{}` is missing from the TIR set", module_id)
                })?;
                Some(
                    tir_hash_record(document)
                        .map_err(|error| format!("TIR hash for `{}`: {}", module_id, error))?
                        .to_value(),
                )
            }
            None => None,
        };
        let object_hash = match object_hashes {
            Some(hashes) => {
                let hex = hashes.get(module_id).ok_or_else(|| {
                    format!("object hash for `{}` is missing", module_id)
                })?;
                Some(hex_digest_record(
                    hex,
                    &format!("modules[{}].object_hash", module_id),
                )?)
            }
            None => None,
        };
        modules.push(object(vec![
            ("module_id", string(module_id)),
            ("source", string(source)),
            ("package", string(package)),
            ("package_version", string(package_version)),
            ("content_hash", content_hash),
            ("source_kind", string(source_kind)),
            ("source_locator", string(source_locator)),
            ("package_path", string(package_path)),
            ("interface_hash", interface.hash.to_value()),
            ("tir_hash", tir_hash.unwrap_or(Value::Null)),
            ("object_hash", object_hash.unwrap_or(Value::Null)),
        ]));
    }
    modules.sort_by(|left, right| {
        left.get("module_id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .as_bytes()
            .cmp(
                right
                    .get("module_id")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .as_bytes(),
            )
    });

    let compiler = object(vec![
        ("identity", string(inputs.compiler_identity)),
        ("version", string(inputs.compiler_version)),
        ("opt_level", string(inputs.opt_level)),
        ("abi_profile_version", abi_profile_version),
        ("target_triple", target_triple),
        ("tir_schema_version", tir_schema_version),
    ]);
    let outputs = object(vec![
        (
            "executable_hash",
            executable_hash.unwrap_or(Value::Null),
        ),
        ("object_hash", object_hash.unwrap_or(Value::Null)),
        (
            "merged_tir_hash",
            merged_tir_hash.unwrap_or(Value::Null),
        ),
    ]);
    let mut record = object(vec![
        (
            "schema_version",
            string("themis.package_build_record.v1"),
        ),
        ("record_kind", string("package_build_record")),
        ("build_profile", string(&build_profile)),
        ("build_mode", string(mode)),
        ("artifact_kind", string(artifact_kind)),
        ("entry_module", string(&linked.entry_id)),
        (
            "link_order",
            array(linked.order.iter().map(|id| string(id)).collect()),
        ),
        ("root", root),
        ("lock_hash", lock_hash),
        ("module_table_hash", table_hash),
        ("plan_hash", plan_hash),
        ("compiler", compiler),
        ("modules", array(modules)),
        ("outputs", outputs),
    ]);
    let record_hash = package_build_record_hash_value(&record)?;
    if let Value::Object(map) = &mut record {
        map.insert("record_hash".to_string(), record_hash);
    }
    Ok(record)
}

/// Canonical JCS JSON of a `themis.package_build_record.v1` record (single
/// line, no trailing newline).
pub fn package_build_record_json(
    linked: &LinkedWorkspace,
    module_table: &Value,
    inputs: &PackageBuildRecordInputs<'_>,
) -> Result<String, String> {
    let value = package_build_record_value(linked, module_table, inputs)?;
    String::from_utf8(
        canonical_json(&value).map_err(|error| format!("package build record canonicalization: {}", error))?,
    )
    .map_err(|error| format!("package build record JSON is not UTF-8: {}", error))
}

fn mismatch(display: &str, actual: String, constraint: &str) -> Diagnostic {
    diagnostic(
        "MOD-ERR-INTERFACE-MISMATCH",
        &file_span(display),
        vec!["per-module TIR consistent with the extracted provider interfaces".to_string()],
        actual,
        vec![constraint.to_string()],
        Vec::new(),
    )
}

/// Remove any deterministic link prefix from a materialized name. Per-module
/// TIR materializes imported records/enums/consts/capabilities under
/// `<prefix><export_name>` while the provider's own TIR/interface uses the
/// unprefixed name. Every prefix in the linked workspace is a candidate; the
/// longest match wins.
fn strip_link_prefixes<'a>(name: &'a str, linked: &LinkedWorkspace) -> &'a str {
    let mut prefixes: Vec<&str> = linked
        .prefixes
        .values()
        .map(String::as_str)
        .filter(|prefix| !prefix.is_empty())
        .collect();
    prefixes.sort_by_key(|prefix| std::cmp::Reverse(prefix.len()));
    for prefix in prefixes {
        if let Some(rest) = name.strip_prefix(prefix) {
            return rest;
        }
    }
    name
}

fn find_declaration<'a>(module: &'a Value, kind: &str, name: &str) -> Option<&'a Value> {
    module
        .get("declarations")
        .and_then(Value::as_array)
        .and_then(|declarations| {
            declarations.iter().find(|declaration| {
                declaration.get("kind").and_then(Value::as_str) == Some(kind)
                    && declaration.get("name").and_then(Value::as_str) == Some(name)
            })
        })
}

/// True when the module TIR uses the external `module_id` enum type form for
/// `(provider, name)`. Such a use requires the local layout witness declaration
/// named `name` (the TIR schema carries no enum layout in `module.imports`).
fn uses_external_enum(value: &Value, provider: &str, name: &str) -> bool {
    match value {
        Value::Array(items) => items
            .iter()
            .any(|item| uses_external_enum(item, provider, name)),
        Value::Object(map) => {
            if map.get("kind").and_then(Value::as_str) == Some("enum")
                && map.get("module_id").and_then(Value::as_str) == Some(provider)
                && map.get("name").and_then(Value::as_str) == Some(name)
                && !map.contains_key("variants")
            {
                return true;
            }
            map.values()
                .any(|child| uses_external_enum(child, provider, name))
        }
        _ => false,
    }
}

fn function_signature(module: &Value, export_name: &str) -> Option<Value> {
    let declaration = find_declaration(module, "fn", export_name)?;
    let function_id = declaration.get("function_id").and_then(Value::as_str)?;
    let functions = module.get("functions").and_then(Value::as_array)?;
    functions.iter().find_map(|function| {
        if function.get("id").and_then(Value::as_str) == Some(function_id) {
            function.get("signature").cloned()
        } else {
            None
        }
    })
}

fn function_effects(module: &Value, export_name: &str) -> Option<Value> {
    let declaration = find_declaration(module, "fn", export_name)?;
    let function_id = declaration.get("function_id").and_then(Value::as_str)?;
    let functions = module.get("functions").and_then(Value::as_array)?;
    functions.iter().find_map(|function| {
        if function.get("id").and_then(Value::as_str) == Some(function_id) {
            function.get("effects").cloned()
        } else {
            None
        }
    })
}

fn provider_prefix(linked: &LinkedWorkspace, provider: &str) -> String {
    linked.prefixes.get(provider).cloned().unwrap_or_default()
}

fn interface_type_entry<'a>(interface: &'a ModuleInterface, name: &str) -> Option<&'a Value> {
    interface
        .record
        .get("types")
        .and_then(Value::as_array)?
        .iter()
        .find(|entry| {
            entry.get("name").and_then(Value::as_str) == Some(name)
                && matches!(
                    entry.get("kind").and_then(Value::as_str),
                    Some("record") | Some("enum")
                )
        })
}

fn interface_export<'a>(
    interface: &'a ModuleInterface,
    kind: &str,
    name: &str,
) -> Option<&'a Value> {
    interface
        .record
        .get("exports")
        .and_then(Value::as_array)?
        .iter()
        .find(|entry| {
            entry.get("kind").and_then(Value::as_str) == Some(kind)
                && entry.get("name").and_then(Value::as_str) == Some(name)
        })
}

fn canonical_interface_record_with(
    entry: &Value,
    interface: &ModuleInterface,
    linked: &LinkedWorkspace,
    depth: usize,
) -> Result<Value, String> {
    let fields = entry
        .get("fields")
        .and_then(Value::as_array)
        .ok_or_else(|| "interface record without fields".to_string())?;
    let mut out = Vec::new();
    for field in fields {
        let name = field
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| "interface record field without name".to_string())?;
        let ty = field
            .get("type")
            .ok_or_else(|| "interface record field without type".to_string())?;
        out.push(object(vec![
            ("name", string(name)),
            (
                "type",
                canonical_interface_type(ty, interface, linked, depth + 1)?,
            ),
        ]));
    }
    Ok(object(vec![
        ("kind", string("record")),
        ("fields", array(out)),
    ]))
}

fn canonical_interface_enum_with(
    entry: &Value,
    interface: &ModuleInterface,
    linked: &LinkedWorkspace,
    depth: usize,
) -> Result<Value, String> {
    let variants = entry
        .get("variants")
        .and_then(Value::as_array)
        .ok_or_else(|| "interface enum without variants".to_string())?;
    let mut out = Vec::new();
    for variant in variants {
        let name = variant
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| "interface enum variant without name".to_string())?;
        let payload = variant
            .get("payload")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut out_payload = Vec::new();
        for item in &payload {
            out_payload.push(canonical_interface_type(
                item,
                interface,
                linked,
                depth + 1,
            )?);
        }
        out.push(object(vec![
            ("name", string(name)),
            ("payload", array(out_payload)),
        ]));
    }
    Ok(object(vec![
        ("kind", string("enum")),
        ("variants", array(out)),
    ]))
}

/// Resolve an interface type value into a structural canonical form that can be
/// compared with the TIR type of the same declaration. Named local records and
/// enums are expanded from the interface's own `types` entries; primitives use
/// the TIR kind names.
fn canonical_interface_type(
    value: &Value,
    interface: &ModuleInterface,
    linked: &LinkedWorkspace,
    depth: usize,
) -> Result<Value, String> {
    if depth > 32 {
        return Err("type nesting exceeds 32 levels".to_string());
    }
    let kind = value
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| "interface type without `kind`".to_string())?;
    match kind {
        "prim" => {
            let name = value
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| "interface primitive type without name".to_string())?;
            let tir = match name {
                "Int" => "i64",
                "Float" => "f64",
                "Bool" => "bool",
                "Text" => "text",
                "Bytes" => "bytes",
                "Unit" => "unit",
                "Allocator" => "allocator",
                other => return Err(format!("unknown interface primitive `{}`", other)),
            };
            Ok(object(vec![("kind", string(tir))]))
        }
        "named" => {
            let name = value
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| "interface named type without name".to_string())?;
            let args = value
                .get("args")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let module_id = value.get("module_id").and_then(Value::as_str);
            if module_id.is_none() {
                match name {
                    "Region" if args.is_empty() => {
                        return Ok(object(vec![("kind", string("region"))]));
                    }
                    "Arena" if args.is_empty() => {
                        return Ok(object(vec![("kind", string("arena"))]));
                    }
                    "Result" if args.len() == 2 => {
                        return Ok(object(vec![
                            ("kind", string("result")),
                            (
                                "ok",
                                canonical_interface_type(&args[0], interface, linked, depth + 1)?,
                            ),
                            (
                                "error",
                                canonical_interface_type(&args[1], interface, linked, depth + 1)?,
                            ),
                        ]));
                    }
                    "Option" if args.len() == 1 => {
                        return Ok(object(vec![
                            ("kind", string("option")),
                            (
                                "element",
                                canonical_interface_type(&args[0], interface, linked, depth + 1)?,
                            ),
                        ]));
                    }
                    _ => {}
                }
                if let Some(entry) = interface_type_entry(interface, name) {
                    match entry.get("kind").and_then(Value::as_str) {
                        Some("record") => {
                            return canonical_interface_record_with(
                                entry, interface, linked, depth,
                            );
                        }
                        Some("enum") => {
                            return canonical_interface_enum_with(entry, interface, linked, depth);
                        }
                        _ => {}
                    }
                }
            }
            if let Some(module_id) = module_id {
                if let Some(target) = linked.interfaces.get(module_id) {
                    if let Some(entry) = interface_type_entry(target, name) {
                        match entry.get("kind").and_then(Value::as_str) {
                            Some("record") => {
                                return canonical_interface_record_with(
                                    entry, target, linked, depth,
                                );
                            }
                            Some("enum") => {
                                return canonical_interface_enum_with(entry, target, linked, depth);
                            }
                            _ => {}
                        }
                    }
                }
            }
            // External or otherwise unresolved named type: keep a canonical
            // name reference (the caller reports a mismatch if the TIR side is
            // structural).
            let mut out_args = Vec::new();
            for arg in &args {
                out_args.push(canonical_interface_type(arg, interface, linked, depth + 1)?);
            }
            let mut pairs = vec![("kind", string("named")), ("name", string(name))];
            if let Some(module_id) = module_id {
                pairs.push(("module_id", string(module_id)));
            }
            if !out_args.is_empty() {
                pairs.push(("args", array(out_args)));
            }
            Ok(object(pairs))
        }
        "record" => canonical_interface_record_with(value, interface, linked, depth),
        "enum" => canonical_interface_enum_with(value, interface, linked, depth),
        "tuple" => {
            let elements = value
                .get("elements")
                .and_then(Value::as_array)
                .ok_or_else(|| "interface tuple type without elements".to_string())?;
            let mut out = Vec::new();
            for element in elements {
                out.push(canonical_interface_type(
                    element,
                    interface,
                    linked,
                    depth + 1,
                )?);
            }
            Ok(object(vec![
                ("kind", string("tuple")),
                ("elements", array(out)),
            ]))
        }
        "array" => {
            let element = value
                .get("element")
                .ok_or_else(|| "interface array type without element".to_string())?;
            let size = value
                .get("size")
                .and_then(Value::as_str)
                .and_then(|text| text.parse::<i64>().ok())
                .ok_or_else(|| "interface array type without literal size".to_string())?;
            Ok(object(vec![
                ("kind", string("array")),
                (
                    "element",
                    canonical_interface_type(element, interface, linked, depth + 1)?,
                ),
                ("size", Value::Int(size)),
            ]))
        }
        "slice" => {
            let element = value
                .get("element")
                .ok_or_else(|| "interface slice type without element".to_string())?;
            Ok(object(vec![
                ("kind", string("slice")),
                (
                    "element",
                    canonical_interface_type(element, interface, linked, depth + 1)?,
                ),
            ]))
        }
        "linear" | "atomic" => {
            let inner = value
                .get("inner")
                .or_else(|| value.get("element"))
                .ok_or_else(|| format!("interface {} type without element", kind))?;
            Ok(object(vec![
                ("kind", string(kind)),
                (
                    "element",
                    canonical_interface_type(inner, interface, linked, depth + 1)?,
                ),
            ]))
        }
        "borrow" => {
            let region_value = value.get("region").cloned().unwrap_or(Value::Null);
            let region = match region_value.get("kind").and_then(Value::as_str) {
                Some("region") => region_value
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                Some("region_param") => format!(
                    "param:{}",
                    region_value
                        .get("index")
                        .and_then(Value::as_i64)
                        .unwrap_or(-1)
                ),
                _ => match region_value.as_str() {
                    Some(text) => text.to_string(),
                    None => String::new(),
                },
            };
            let mutable = value
                .get("mutable")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let target = value
                .get("target")
                .ok_or_else(|| "interface borrow type without target".to_string())?;
            Ok(object(vec![
                ("kind", string("borrow")),
                ("region", string(&region)),
                ("mutable", Value::Bool(mutable)),
                (
                    "target",
                    canonical_interface_type(target, interface, linked, depth + 1)?,
                ),
            ]))
        }
        "fn" => {
            let params = value
                .get("params")
                .and_then(Value::as_array)
                .ok_or_else(|| "interface fn type without params".to_string())?;
            let mut out = Vec::new();
            for param in params {
                out.push(canonical_interface_type(
                    param,
                    interface,
                    linked,
                    depth + 1,
                )?);
            }
            let result = value
                .get("result")
                .ok_or_else(|| "interface fn type without result".to_string())?;
            Ok(object(vec![
                ("kind", string("fn")),
                ("params", array(out)),
                (
                    "result",
                    canonical_interface_type(result, interface, linked, depth + 1)?,
                ),
            ]))
        }
        "capability" => {
            let name = value
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| "interface capability type without name".to_string())?;
            Ok(object(vec![
                ("kind", string("capability")),
                ("name", string(name)),
            ]))
        }
        "secret" => {
            let inner = value
                .get("inner")
                .ok_or_else(|| "interface secret type without inner".to_string())?;
            Ok(object(vec![
                ("kind", string("secret")),
                (
                    "inner",
                    canonical_interface_type(inner, interface, linked, depth + 1)?,
                ),
            ]))
        }
        "generic" => {
            let index = value.get("index").and_then(Value::as_i64).unwrap_or(0);
            Ok(object(vec![
                ("kind", string("param")),
                ("name", string(&format!("g{}", index))),
            ]))
        }
        other => Err(format!("unknown interface type kind `{}`", other)),
    }
}

fn canonical_interface_signature(
    interface: &ModuleInterface,
    linked: &LinkedWorkspace,
    export: &Value,
) -> Result<Value, String> {
    let signature = export
        .get("signature")
        .ok_or_else(|| "interface fn export without signature".to_string())?;
    let params = signature
        .get("params")
        .and_then(Value::as_array)
        .ok_or_else(|| "interface fn signature without params".to_string())?;
    let mut out = Vec::new();
    for param in params {
        let ty = param
            .get("type")
            .ok_or_else(|| "interface fn parameter without type".to_string())?;
        out.push(canonical_interface_type(ty, interface, linked, 0)?);
    }
    let result = signature
        .get("result")
        .ok_or_else(|| "interface fn signature without result".to_string())?;
    Ok(object(vec![
        ("params", array(out)),
        (
            "result",
            canonical_interface_type(result, interface, linked, 0)?,
        ),
    ]))
}

/// Resolve a TIR type value into the same structural canonical form as
/// `canonical_interface_type`. `link_prefix` is removed from materialized
/// enum variant and capability names so consumer contracts compare equal to the
/// provider's own TIR and interface.
fn canonical_tir_type(
    value: &Value,
    module: &Value,
    linked: &LinkedWorkspace,
    depth: usize,
) -> Result<Value, String> {
    if depth > 32 {
        return Err("type nesting exceeds 32 levels".to_string());
    }
    let kind = value
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| "TIR type without `kind`".to_string())?;
    match kind {
        "i64" | "f64" | "bool" | "text" | "bytes" | "unit" | "allocator" | "region" | "arena" => {
            Ok(object(vec![("kind", string(kind))]))
        }
        "record" => {
            let fields = match value.get("fields").and_then(Value::as_array) {
                Some(fields) => fields.clone(),
                None => {
                    let name = value
                        .get("name")
                        .and_then(Value::as_str)
                        .ok_or_else(|| "TIR record type has neither fields nor name".to_string())?;
                    find_declaration(module, "record", name)
                        .and_then(|declaration| declaration.get("fields"))
                        .and_then(Value::as_array)
                        .cloned()
                        .ok_or_else(|| format!("TIR record declaration `{}` is missing", name))?
                }
            };
            let mut out = Vec::new();
            for field in &fields {
                let name = field
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "TIR record field without name".to_string())?;
                let ty = field
                    .get("type")
                    .ok_or_else(|| "TIR record field without type".to_string())?;
                out.push(object(vec![
                    ("name", string(name)),
                    ("type", canonical_tir_type(ty, module, linked, depth + 1)?),
                ]));
            }
            Ok(object(vec![
                ("kind", string("record")),
                ("fields", array(out)),
            ]))
        }
        "enum" => {
            let name = value
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| "TIR enum type without name".to_string())?;
            let declaration = find_declaration(module, "enum", name)
                .ok_or_else(|| format!("TIR enum declaration `{}` is missing", name))?;
            let variants = declaration
                .get("variants")
                .and_then(Value::as_array)
                .ok_or_else(|| format!("TIR enum declaration `{}` has no variants", name))?;
            let mut out = Vec::new();
            for variant in variants {
                let variant_name = variant
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("TIR enum `{}` variant without name", name))?;
                let variant_name = strip_link_prefixes(variant_name, linked);
                let payload = variant
                    .get("payload")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let mut out_payload = Vec::new();
                for item in &payload {
                    out_payload.push(canonical_tir_type(item, module, linked, depth + 1)?);
                }
                out.push(object(vec![
                    ("name", string(variant_name)),
                    ("payload", array(out_payload)),
                ]));
            }
            Ok(object(vec![
                ("kind", string("enum")),
                ("variants", array(out)),
            ]))
        }
        "capability" => {
            let name = value
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| "TIR capability type without name".to_string())?;
            let name = strip_link_prefixes(name, linked);
            Ok(object(vec![
                ("kind", string("capability")),
                ("name", string(name)),
            ]))
        }
        "result" => {
            let ok = value
                .get("ok")
                .ok_or_else(|| "TIR result type without ok".to_string())?;
            let error = value
                .get("error")
                .ok_or_else(|| "TIR result type without error".to_string())?;
            Ok(object(vec![
                ("kind", string("result")),
                ("ok", canonical_tir_type(ok, module, linked, depth + 1)?),
                (
                    "error",
                    canonical_tir_type(error, module, linked, depth + 1)?,
                ),
            ]))
        }
        "option" => {
            let element = value
                .get("element")
                .ok_or_else(|| "TIR option type without element".to_string())?;
            Ok(object(vec![
                ("kind", string("option")),
                (
                    "element",
                    canonical_tir_type(element, module, linked, depth + 1)?,
                ),
            ]))
        }
        "tuple" => {
            let elements = value
                .get("elements")
                .and_then(Value::as_array)
                .ok_or_else(|| "TIR tuple type without elements".to_string())?;
            let mut out = Vec::new();
            for element in elements {
                out.push(canonical_tir_type(element, module, linked, depth + 1)?);
            }
            Ok(object(vec![
                ("kind", string("tuple")),
                ("elements", array(out)),
            ]))
        }
        "array" => {
            let element = value
                .get("element")
                .ok_or_else(|| "TIR array type without element".to_string())?;
            let size = value
                .get("size")
                .cloned()
                .ok_or_else(|| "TIR array type without size".to_string())?;
            Ok(object(vec![
                ("kind", string("array")),
                (
                    "element",
                    canonical_tir_type(element, module, linked, depth + 1)?,
                ),
                ("size", size),
            ]))
        }
        "slice" | "linear" | "atomic" => {
            let element = value
                .get("element")
                .or_else(|| value.get("inner"))
                .ok_or_else(|| format!("TIR {} type without element", kind))?;
            Ok(object(vec![
                ("kind", string(kind)),
                (
                    "element",
                    canonical_tir_type(element, module, linked, depth + 1)?,
                ),
            ]))
        }
        "borrow" => {
            let region = match value.get("region") {
                Some(Value::String(text)) => text.clone(),
                Some(other) => {
                    return Err(format!("TIR borrow region is not a string: {:?}", other))
                }
                None => String::new(),
            };
            let mutable = value
                .get("mutable")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let target = value
                .get("target")
                .ok_or_else(|| "TIR borrow type without target".to_string())?;
            Ok(object(vec![
                ("kind", string("borrow")),
                ("region", string(&region)),
                ("mutable", Value::Bool(mutable)),
                (
                    "target",
                    canonical_tir_type(target, module, linked, depth + 1)?,
                ),
            ]))
        }
        "fn" => {
            let params = value
                .get("params")
                .and_then(Value::as_array)
                .ok_or_else(|| "TIR fn type without params".to_string())?;
            let mut out = Vec::new();
            for param in params {
                out.push(canonical_tir_type(param, module, linked, depth + 1)?);
            }
            let result = value
                .get("result")
                .ok_or_else(|| "TIR fn type without result".to_string())?;
            Ok(object(vec![
                ("kind", string("fn")),
                ("params", array(out)),
                (
                    "result",
                    canonical_tir_type(result, module, linked, depth + 1)?,
                ),
            ]))
        }
        "param" => Ok(object(vec![
            ("kind", string("param")),
            ("name", value.get("name").cloned().unwrap_or(Value::Null)),
        ])),
        other => Err(format!("unknown TIR type kind `{}`", other)),
    }
}

fn canonical_tir_signature(
    module: &Value,
    signature: &Value,
    linked: &LinkedWorkspace,
) -> Result<Value, String> {
    let params = signature
        .get("params")
        .and_then(Value::as_array)
        .ok_or_else(|| "TIR fn signature without params".to_string())?;
    let mut out = Vec::new();
    for param in params {
        out.push(canonical_tir_type(param, module, linked, 0)?);
    }
    let result = signature
        .get("result")
        .ok_or_else(|| "TIR fn signature without result".to_string())?;
    Ok(object(vec![
        ("params", array(out)),
        ("result", canonical_tir_type(result, module, linked, 0)?),
    ]))
}

/// Effects are compared as sorted sets of names; the provider link prefix is
/// removed from materialized names in consumer contracts.
fn normalized_effects(value: Option<&Value>, link_prefix: &str) -> Result<Vec<String>, String> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let items = value
        .as_array()
        .ok_or_else(|| "effects is not an array".to_string())?;
    let mut out = Vec::new();
    for item in items {
        let text = item
            .as_str()
            .ok_or_else(|| "effect name is not a string".to_string())?;
        out.push(text.strip_prefix(link_prefix).unwrap_or(text).to_string());
    }
    out.sort();
    out.dedup();
    Ok(out)
}

/// Verify that the provider TIR's exported functions (signature + effects),
/// constants (type), capabilities (class) and records/enums (layout) match the
/// pinned provider interface record. Without this check a mutated provider TIR
/// could pass link verification while its interface hash is unchanged.
fn verify_provider_surface(
    diags: &mut Vec<Diagnostic>,
    display: &str,
    module_id: &str,
    module: &Value,
    linked: &LinkedWorkspace,
    interface: &ModuleInterface,
) {
    for export in interface.value_exports() {
        let Some(interface_entry) = interface_export(interface, export.kind.as_str(), &export.name)
        else {
            diags.push(mismatch(
                display,
                format!(
                    "interface of `{}` lacks exported {} `{}`",
                    module_id,
                    export.kind.as_str(),
                    export.name
                ),
                "interface value exports are complete",
            ));
            continue;
        };
        match export.kind {
            crate::interface::ExportKind::Fn => {
                let Some(tir_signature) = function_signature(module, &export.name) else {
                    diags.push(mismatch(
                        display,
                        format!(
                            "provider TIR for `{}` has no function signature for exported `{}`",
                            module_id, export.name
                        ),
                        "every exported function resolves to a TIR function",
                    ));
                    continue;
                };
                match (
                    canonical_interface_signature(interface, linked, interface_entry),
                    canonical_tir_signature(module, &tir_signature, linked),
                ) {
                    (Ok(interface_signature), Ok(tir_signature))
                        if interface_signature == tir_signature => {}
                    (Ok(_), Ok(_)) => diags.push(mismatch(
                        display,
                        format!(
                            "provider TIR signature for `{}` in `{}` differs from its interface record",
                            export.name, module_id
                        ),
                        "provider TIR function signatures must match the pinned interface signature",
                    )),
                    (Err(error), _) | (_, Err(error)) => diags.push(mismatch(
                        display,
                        format!(
                            "cannot compare provider TIR signature for `{}` in `{}`: {}",
                            export.name, module_id, error
                        ),
                        "provider TIR function signatures must match the pinned interface signature",
                    )),
                }
                let interface_effects = normalized_effects(
                    interface_entry
                        .get("signature")
                        .and_then(|signature| signature.get("effects")),
                    "",
                );
                let tir_effects =
                    normalized_effects(function_effects(module, &export.name).as_ref(), "");
                if interface_effects != tir_effects {
                    diags.push(mismatch(
                        display,
                        format!(
                            "provider TIR effects for `{}` in `{}` differ from its interface record",
                            export.name, module_id
                        ),
                        "provider TIR function effects must match the pinned interface effects",
                    ));
                }
            }
            crate::interface::ExportKind::Const => {
                let interface_type = interface_entry.get("type");
                let tir_type = find_declaration(module, "const", &export.name)
                    .and_then(|declaration| declaration.get("type"));
                match (
                    interface_type
                        .map(|ty| canonical_interface_type(ty, interface, linked, 0))
                        .transpose(),
                    tir_type
                        .map(|ty| canonical_tir_type(ty, module, linked, 0))
                        .transpose(),
                ) {
                    (Ok(Some(interface_type)), Ok(Some(tir_type)))
                        if interface_type == tir_type => {}
                    (Ok(_), Ok(_)) => diags.push(mismatch(
                        display,
                        format!(
                            "provider TIR const `{}` in `{}` has a different type than its interface record",
                            export.name, module_id
                        ),
                        "provider TIR constant types must match the pinned interface type",
                    )),
                    (Err(error), _) | (_, Err(error)) => diags.push(mismatch(
                        display,
                        format!(
                            "cannot compare provider TIR const `{}` in `{}`: {}",
                            export.name, module_id, error
                        ),
                        "provider TIR constant types must match the pinned interface type",
                    )),
                }
            }
            crate::interface::ExportKind::Capability => {
                let interface_class = interface_entry.get("class").and_then(Value::as_str);
                let tir_class = find_declaration(module, "capability", &export.name)
                    .and_then(|declaration| declaration.get("class"))
                    .and_then(Value::as_str);
                if interface_class != tir_class {
                    diags.push(mismatch(
                        display,
                        format!(
                            "provider TIR capability `{}` in `{}` has a different class than its interface record",
                            export.name, module_id
                        ),
                        "provider TIR capability classes must match the pinned interface record",
                    ));
                }
            }
        }
    }
    for export in interface.type_exports() {
        let Some(interface_entry) = interface_type_entry(interface, &export.name) else {
            diags.push(mismatch(
                display,
                format!(
                    "interface of `{}` lacks exported type `{}`",
                    module_id, export.name
                ),
                "interface type exports are complete",
            ));
            continue;
        };
        let Some(declaration) = find_declaration(module, export.kind, &export.name) else {
            diags.push(mismatch(
                display,
                format!(
                    "provider TIR for `{}` lacks exported {} `{}`",
                    module_id, export.kind, export.name
                ),
                "provider TIR declares every exported record/enum",
            ));
            continue;
        };
        let interface_layout = match export.kind {
            "record" => canonical_interface_record_with(interface_entry, interface, linked, 0),
            _ => canonical_interface_enum_with(interface_entry, interface, linked, 0),
        };
        let tir_layout = if export.kind == "record" {
            canonical_tir_type(
                &object(vec![
                    ("kind", string("record")),
                    (
                        "fields",
                        declaration.get("fields").cloned().unwrap_or(Value::Null),
                    ),
                ]),
                module,
                linked,
                0,
            )
        } else {
            canonical_tir_type(
                &object(vec![
                    ("kind", string("enum")),
                    ("name", string(&export.name)),
                    ("args", array(Vec::new())),
                ]),
                module,
                linked,
                0,
            )
        };
        match (interface_layout, tir_layout) {
            (Ok(interface_layout), Ok(tir_layout)) if interface_layout == tir_layout => {}
            (Ok(_), Ok(_)) => diags.push(mismatch(
                display,
                format!(
                    "provider TIR {} `{}` in `{}` has a different layout than its interface record",
                    export.kind, export.name, module_id
                ),
                "provider TIR record/enum layouts must match the pinned interface record",
            )),
            (Err(error), _) | (_, Err(error)) => diags.push(mismatch(
                display,
                format!(
                    "cannot compare provider TIR {} `{}` in `{}`: {}",
                    export.kind, export.name, module_id, error
                ),
                "provider TIR record/enum layouts must match the pinned interface record",
            )),
        }
    }
}

/// Verify one module's export table against its own interface's value exports.
fn verify_exports(
    diags: &mut Vec<Diagnostic>,
    display: &str,
    module_id: &str,
    module: &Value,
    linked: &LinkedWorkspace,
    interface: &ModuleInterface,
) {
    let exports = module
        .get("export_table")
        .and_then(|table| table.get("exports"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    // name -> (kind, version, symbol)
    let mut actual: BTreeMap<String, (String, i64, String)> = BTreeMap::new();
    for export in &exports {
        let name = export
            .get("export_name")
            .and_then(Value::as_str)
            .unwrap_or("");
        let kind = export.get("kind").and_then(Value::as_str).unwrap_or("");
        let version = export.get("version").and_then(Value::as_i64).unwrap_or(0);
        let symbol = export
            .get("symbol_id")
            .and_then(Value::as_str)
            .unwrap_or("");
        if !matches!(kind, "fn" | "const" | "capability") {
            diags.push(mismatch(
                display,
                format!(
                    "per-module TIR for `{}` has an unsupported export table kind `{}`",
                    module_id, kind
                ),
                "value exports are functions, constants and capabilities",
            ));
            continue;
        }
        let declared = module
            .get("declarations")
            .and_then(Value::as_array)
            .map(|declarations| {
                declarations.iter().any(|declaration| {
                    declaration.get("kind").and_then(Value::as_str) == Some(kind)
                        && declaration.get("name").and_then(Value::as_str) == Some(name)
                        && declaration.get("symbol_id").and_then(Value::as_str) == Some(symbol)
                })
            })
            .unwrap_or(false);
        if !declared {
            diags.push(mismatch(
                display,
                format!(
                    "export `{}` in `{}` does not resolve to a matching {} declaration",
                    name, module_id, kind
                ),
                "export_table symbol_id must resolve to the exported declaration",
            ));
        }
        if actual.contains_key(name) {
            diags.push(mismatch(
                display,
                format!("export `{}` in `{}` appears twice", name, module_id),
                "each exported value name appears once in the export table",
            ));
            continue;
        }
        actual.insert(
            name.to_string(),
            (kind.to_string(), version, symbol.to_string()),
        );
    }
    let mut expected: BTreeMap<String, (String, i64)> = BTreeMap::new();
    for export in interface.value_exports() {
        expected.insert(
            export.name.clone(),
            (export.kind.as_str().to_string(), export.version),
        );
    }
    if actual.len() != expected.len()
        || expected.iter().any(|(name, (kind, version))| {
            actual
                .get(name)
                .map(|(got_kind, got_version, _)| got_kind == kind && got_version == version)
                != Some(true)
        })
    {
        diags.push(mismatch(
            display,
            format!(
                "value export table of `{}` does not equal its extracted interface exports",
                module_id
            ),
            "the per-module export table is rebuilt from the module interface",
        ));
    }
    let is_entry = module_id == linked.entry_id;
    let has_main = actual.contains_key("themis_main");
    let main_is_fn = actual
        .get("themis_main")
        .map(|(kind, _, _)| kind == "fn")
        .unwrap_or(false);
    if is_entry != has_main || (has_main && !main_is_fn) {
        diags.push(mismatch(
            display,
            format!(
                "module `{}` {} export themis_main as a function",
                module_id,
                if has_main { "must not" } else { "must" }
            ),
            "exactly the entry module exports the program entry themis_main as a function",
        ));
    }
}

/// Verify one module's `module.imports` contracts against its direct providers'
/// interface records and TIR documents. Signatures and effects are compared
/// structurally after removing the provider's deterministic link prefix from
/// materialized names.
fn verify_import_contracts(
    diags: &mut Vec<Diagnostic>,
    display: &str,
    module_id: &str,
    module: &Value,
    linked: &LinkedWorkspace,
    set: &ModuleTirSet,
    interface: &ModuleInterface,
) {
    let doc_imports = module
        .get("imports")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut doc_import_hashes: BTreeMap<String, String> = BTreeMap::new();
    for import in &doc_imports {
        let Some(provider_id) = import.get("module_id").and_then(Value::as_str) else {
            continue;
        };
        let Some(provider_interface) = linked.interfaces.get(provider_id) else {
            diags.push(mismatch(
                display,
                format!(
                    "per-module TIR for `{}` imports undeclared module `{}`",
                    module_id, provider_id
                ),
                "every TIR import must be a direct import of the module interface",
            ));
            continue;
        };
        let recorded = import
            .get("interface_hash")
            .cloned()
            .and_then(|value| InterfaceHash::from_value(&value).ok());
        match &recorded {
            Some(hash) if hash == &provider_interface.hash => {}
            _ => {
                diags.push(mismatch(
                    display,
                    format!(
                        "TIR import contract for `{}` in `{}` does not carry the provider interface hash {}",
                        provider_id, module_id, provider_interface.hash.digest
                    ),
                    "module.imports binds every direct import to the provider interface hash",
                ));
            }
        }
        if let Some(hash) = &recorded {
            doc_import_hashes.insert(provider_id.to_string(), hash.digest.clone());
        }

        let prefix = provider_prefix(linked, provider_id);
        let provider_module = set
            .documents
            .get(provider_id)
            .and_then(|document| document.get("module"));

        // Expected contract entries: every value export and type export of the
        // provider interface, keyed by (kind, export name).
        let mut expected: BTreeMap<(String, String), i64> = BTreeMap::new();
        for export in provider_interface.value_exports() {
            expected.insert(
                (export.kind.as_str().to_string(), export.name.clone()),
                export.version,
            );
        }
        for export in provider_interface.type_exports() {
            expected.insert(
                (export.kind.to_string(), export.name.clone()),
                export.version,
            );
        }

        let mut contract: BTreeMap<(String, String), i64> = BTreeMap::new();
        for export in import
            .get("exports")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
        {
            let kind = export.get("kind").and_then(Value::as_str).unwrap_or("");
            let name = export
                .get("export_name")
                .and_then(Value::as_str)
                .unwrap_or("");
            let version = export
                .get("export_version")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let key = (kind.to_string(), name.to_string());
            if contract.insert(key.clone(), version).is_some() {
                diags.push(mismatch(
                    display,
                    format!(
                        "TIR import contract for `{}` in `{}` carries duplicate {} export `{}`",
                        provider_id, module_id, kind, name
                    ),
                    "each contract export appears once",
                ));
                continue;
            }
            match kind {
                "fn" => {
                    let provider_export = interface_export(provider_interface, "fn", name);
                    let provider_signature =
                        provider_module.and_then(|provider| function_signature(provider, name));
                    let contract_signature = export
                        .get("signature")
                        .map(|signature| canonical_tir_signature(module, signature, linked))
                        .transpose();
                    let interface_signature = provider_export
                        .map(|entry| {
                            canonical_interface_signature(provider_interface, linked, entry)
                        })
                        .transpose();
                    let tir_signature = provider_signature
                        .as_ref()
                        .map(|signature| {
                            canonical_tir_signature(
                                provider_module.unwrap_or(&Value::Null),
                                signature,
                                linked,
                            )
                        })
                        .transpose();
                    match (
                        contract_signature,
                        interface_signature,
                        tir_signature,
                    ) {
                        (Ok(Some(contract_signature)), Ok(Some(interface_signature)), Ok(Some(tir_signature)))
                            if contract_signature == interface_signature
                                && contract_signature == tir_signature => {}
                        (Ok(Some(_)), Ok(Some(_)), Ok(Some(_))) => diags.push(mismatch(
                            display,
                            format!(
                                "contract signature for `{}.{}` does not match the pinned provider interface and provider TIR",
                                provider_id, name
                            ),
                            "import contracts copy the provider function signature (modulo materialized link prefixes)",
                        )),
                        (Err(error), _, _) | (_, Err(error), _) | (_, _, Err(error)) => {
                            diags.push(mismatch(
                                display,
                                format!(
                                    "cannot compare contract signature for `{}.{}`: {}",
                                    provider_id, name, error
                                ),
                                "import contracts copy the provider function signature (modulo materialized link prefixes)",
                            ));
                        }
                        _ => diags.push(mismatch(
                            display,
                            format!(
                                "contract signature for `{}.{}` is missing from the consumer, provider TIR or provider interface",
                                provider_id, name
                            ),
                            "import contracts copy the provider function signature (modulo materialized link prefixes)",
                        )),
                    }

                    let contract_effects = normalized_effects(export.get("effects"), &prefix);
                    let interface_effects = normalized_effects(
                        provider_export
                            .and_then(|entry| entry.get("signature"))
                            .and_then(|signature| signature.get("effects")),
                        "",
                    );
                    let tir_effects = normalized_effects(
                        provider_module
                            .and_then(|provider| function_effects(provider, name))
                            .as_ref(),
                        "",
                    );
                    match (contract_effects, interface_effects, tir_effects) {
                        (Ok(contract_effects), Ok(interface_effects), Ok(tir_effects))
                            if contract_effects == interface_effects
                                && contract_effects == tir_effects => {}
                        (Ok(_), Ok(_), Ok(_)) => diags.push(mismatch(
                            display,
                            format!(
                                "contract effects for `{}.{}` do not match the pinned provider interface and provider TIR",
                                provider_id, name
                            ),
                            "import contracts copy the provider function effects",
                        )),
                        (Err(error), _, _) | (_, Err(error), _) | (_, _, Err(error)) => {
                            diags.push(mismatch(
                                display,
                                format!(
                                    "cannot compare contract effects for `{}.{}`: {}",
                                    provider_id, name, error
                                ),
                                "import contracts copy the provider function effects",
                            ));
                        }
                    }
                }
                "const" => {
                    let provider_export = interface_export(provider_interface, "const", name);
                    let interface_type = provider_export
                        .and_then(|entry| entry.get("type"))
                        .map(|ty| canonical_interface_type(ty, provider_interface, linked, 0))
                        .transpose();
                    let tir_type = provider_module
                        .and_then(|provider| find_declaration(provider, "const", name))
                        .and_then(|declaration| declaration.get("type"))
                        .map(|ty| {
                            canonical_tir_type(
                                ty,
                                provider_module.unwrap_or(&Value::Null),
                                linked,
                                0,
                            )
                        })
                        .transpose();
                    let contract_type = export
                        .get("type")
                        .map(|ty| canonical_tir_type(ty, module, linked, 0))
                        .transpose();
                    match (contract_type, interface_type, tir_type) {
                        (Ok(Some(contract_type)), Ok(Some(interface_type)), Ok(Some(tir_type)))
                            if contract_type == interface_type
                                && contract_type == tir_type => {}
                        (Ok(Some(_)), Ok(Some(_)), Ok(Some(_))) => diags.push(mismatch(
                            display,
                            format!(
                                "contract type for `{}.{}` does not match the pinned provider interface and provider TIR constant type",
                                provider_id, name
                            ),
                            "import contracts copy the provider constant type",
                        )),
                        (Err(error), _, _) | (_, Err(error), _) | (_, _, Err(error)) => {
                            diags.push(mismatch(
                                display,
                                format!(
                                    "cannot compare contract type for `{}.{}`: {}",
                                    provider_id, name, error
                                ),
                                "import contracts copy the provider constant type",
                            ));
                        }
                        _ => diags.push(mismatch(
                            display,
                            format!(
                                "contract type for `{}.{}` is missing from the consumer, provider TIR or provider interface",
                                provider_id, name
                            ),
                            "import contracts copy the provider constant type",
                        )),
                    }
                }
                "capability" => {
                    let provider_export = interface_export(provider_interface, "capability", name);
                    let interface_class = provider_export
                        .and_then(|entry| entry.get("class"))
                        .and_then(Value::as_str);
                    let provider_tir_class = provider_module
                        .and_then(|provider| find_declaration(provider, "capability", name))
                        .and_then(|declaration| declaration.get("class"))
                        .and_then(Value::as_str);
                    let contract_class = export.get("class").and_then(Value::as_str);
                    if contract_class != interface_class || contract_class != provider_tir_class {
                        diags.push(mismatch(
                            display,
                            format!(
                                "contract class for `{}.{}` does not match the pinned provider interface and provider TIR capability declaration",
                                provider_id, name
                            ),
                            "import contracts copy the provider capability class",
                        ));
                    }
                }
                "record" | "enum" => {
                    let interface_entry = interface_type_entry(provider_interface, name);
                    let interface_layout = match interface_entry {
                        Some(entry) if kind == "record" => {
                            canonical_interface_record_with(entry, provider_interface, linked, 0)
                        }
                        Some(entry) => {
                            canonical_interface_enum_with(entry, provider_interface, linked, 0)
                        }
                        None => Err(format!(
                            "provider interface `{}` has no {} export `{}`",
                            provider_id, kind, name
                        )),
                    };
                    let provider_decl =
                        provider_module.and_then(|provider| find_declaration(provider, kind, name));
                    let provider_layout = match provider_decl {
                        Some(declaration) if kind == "record" => canonical_tir_type(
                            &object(vec![
                                ("kind", string("record")),
                                (
                                    "fields",
                                    declaration.get("fields").cloned().unwrap_or(Value::Null),
                                ),
                            ]),
                            provider_module.unwrap_or(&Value::Null),
                            linked,
                            0,
                        ),
                        Some(_) => canonical_tir_type(
                            &object(vec![
                                ("kind", string("enum")),
                                ("name", string(name)),
                                ("args", array(Vec::new())),
                            ]),
                            provider_module.unwrap_or(&Value::Null),
                            linked,
                            0,
                        ),
                        None => Err(format!(
                            "provider TIR `{}` has no {} declaration `{}`",
                            provider_id, kind, name
                        )),
                    };
                    // Imported enums may use the real external module_id type
                    // form with the layout witness declaration under the
                    // provider's export name; other materialized types keep the
                    // prefixed declaration name.
                    let external_enum =
                        kind == "enum" && uses_external_enum(module, provider_id, name);
                    let materialized_name = if external_enum {
                        name.to_string()
                    } else {
                        format!("{}{}", prefix, name)
                    };
                    let consumer_decl = find_declaration(module, kind, &materialized_name);
                    let consumer_layout = match consumer_decl {
                        Some(declaration) if kind == "record" => canonical_tir_type(
                            &object(vec![
                                ("kind", string("record")),
                                (
                                    "fields",
                                    declaration.get("fields").cloned().unwrap_or(Value::Null),
                                ),
                            ]),
                            module,
                            linked,
                            0,
                        ),
                        Some(_) => canonical_tir_type(
                            &object(vec![
                                ("kind", string("enum")),
                                ("name", string(&materialized_name)),
                                ("args", array(Vec::new())),
                            ]),
                            module,
                            linked,
                            0,
                        ),
                        None => Err(format!(
                            "per-module TIR `{}` has no materialized {} layout declaration `{}` for provider `{}`",
                            module_id, kind, materialized_name, provider_id
                        )),
                    };
                    match (consumer_layout, interface_layout, provider_layout) {
                        (Ok(consumer_layout), Ok(interface_layout), Ok(provider_layout))
                            if consumer_layout == interface_layout
                                && consumer_layout == provider_layout => {}
                        (Ok(_), Ok(_), Ok(_)) => diags.push(mismatch(
                            display,
                            format!(
                                "materialized {} layout declaration `{}` in `{}` has a different layout than provider `{}` interface and TIR",
                                kind, materialized_name, module_id, provider_id
                            ),
                            "imported record/enum materializations match the provider interface and TIR layout",
                        )),
                        (Err(error), _, _) | (_, Err(error), _) | (_, _, Err(error)) => {
                            diags.push(mismatch(
                                display,
                                format!(
                                    "cannot compare materialized {} layout declaration `{}` in `{}`: {}",
                                    kind, materialized_name, module_id, error
                                ),
                                "imported record/enum materializations match the provider interface and TIR layout",
                            ));
                        }
                    }
                }
                other => diags.push(mismatch(
                    display,
                    format!(
                        "TIR import contract for `{}` in `{}` has unsupported export kind `{}`",
                        provider_id, module_id, other
                    ),
                    "contracts carry fn, const, capability, record and enum exports",
                )),
            }
        }
        if contract != expected {
            diags.push(mismatch(
                display,
                format!(
                    "TIR import contract for `{}` in `{}` does not equal the provider interface exports",
                    provider_id, module_id
                ),
                "module.imports exports are copied from the provider interface",
            ));
        }
    }
    let mut expected_imports: BTreeMap<String, String> = BTreeMap::new();
    for (provider, hash) in &interface.imports {
        expected_imports.insert(provider.clone(), hash.digest.clone());
    }
    if doc_import_hashes != expected_imports {
        diags.push(mismatch(
            display,
            format!(
                "TIR import table of `{}` differs from its interface imports",
                module_id
            ),
            "module.imports records exactly the direct imports of the module interface",
        ));
    }
}

/// Verify a per-module TIR set against the linked graph's interfaces. Returns
/// sorted diagnostics on the first inconsistencies (all modules are checked;
/// the caller reports them and must not link).
pub fn verify_module_tir_set(
    linked: &LinkedWorkspace,
    set: &ModuleTirSet,
) -> Result<(), Vec<Diagnostic>> {
    let mut diags: Vec<Diagnostic> = Vec::new();
    if set.entry_id != linked.entry_id {
        diags.push(mismatch(
            "themis.build_plan.v1",
            format!(
                "per-module TIR entry `{}` differs from linked entry `{}`",
                set.entry_id, linked.entry_id
            ),
            "the per-module TIR set must be built from the same linked graph",
        ));
    }
    if set.order != linked.order {
        diags.push(mismatch(
            "themis.build_plan.v1",
            format!(
                "per-module TIR order {:?} differs from link order {:?}",
                set.order, linked.order
            ),
            "per-module TIR modules are emitted in deterministic link order",
        ));
    }
    for module_id in &linked.order {
        let display = linked
            .displays
            .get(module_id)
            .map(String::as_str)
            .unwrap_or(module_id.as_str());
        let Some(document) = set.documents.get(module_id) else {
            diags.push(mismatch(
                display,
                format!("per-module TIR for `{}` is missing", module_id),
                "every reachable module must have a per-module TIR document",
            ));
            continue;
        };
        let Some(module) = document.get("module") else {
            diags.push(mismatch(
                display,
                format!("per-module TIR for `{}` has no module object", module_id),
                "a per-module TIR document carries one module object",
            ));
            continue;
        };
        if module.get("module_id").and_then(Value::as_str) != Some(module_id.as_str()) {
            diags.push(mismatch(
                display,
                format!(
                    "per-module TIR module_id {:?} differs from `{}`",
                    module.get("module_id"),
                    module_id
                ),
                "the module object identity must match the module table",
            ));
        }
        let interface = &linked.interfaces[module_id];
        verify_exports(&mut diags, display, module_id, module, linked, interface);
        verify_provider_surface(&mut diags, display, module_id, module, linked, interface);
        verify_import_contracts(
            &mut diags, display, module_id, module, linked, set, interface,
        );
    }
    if !diags.is_empty() {
        sort_diagnostics(&mut diags);
        return Err(diags);
    }
    Ok(())
}

#[cfg(test)]
mod package_build_record_tests {
    use super::*;
    use std::path::PathBuf;

    fn case_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../tests/imports/cases/positive/two_module_fn")
    }

    fn digest(hex: &str) -> Value {
        object(vec![
            ("canonicalization_version", string("jcs-rfc8785-1")),
            ("hash_algorithm", string("sha-256")),
            ("digest", string(hex)),
        ])
    }

    fn linked_fixture() -> (LinkedWorkspace, Value) {
        let lowered = crate::lower_workspace(&case_dir(), None);
        assert!(lowered.ok, "merged lowering failed: {:?}", lowered.diagnostics);
        let linked = lowered.linked.expect("linked workspace");
        let modules: Vec<Value> = linked
            .order
            .iter()
            .map(|module_id| {
                let display = linked
                    .displays
                    .get(module_id)
                    .cloned()
                    .unwrap_or_default();
                let (package, path) = match display.split_once(':') {
                    Some((package, path)) => (package.to_string(), path.to_string()),
                    None => ("pkg_app".to_string(), display.clone()),
                };
                object(vec![
                    ("module_id", string(module_id)),
                    ("package", string(&package)),
                    ("version", string("0.1.0")),
                    ("content_hash", digest(&"2".repeat(64))),
                    ("source_kind", string("local_path")),
                    ("source_locator", string(".")),
                    ("path", string(&path)),
                ])
            })
            .collect();
        let table = object(vec![
            ("schema_version", string("themis.package_module_table.v1")),
            ("record_kind", string("package_module_table")),
            ("build_profile", string("release")),
            (
                "root",
                object(vec![
                    ("name", string("pkg_app")),
                    ("version", string("0.1.0")),
                    ("manifest_hash", digest(&"1".repeat(64))),
                    ("content_hash", digest(&"2".repeat(64))),
                ]),
            ),
            ("lock_hash", digest(&"3".repeat(64))),
            ("modules", Value::Array(modules)),
            ("table_hash", digest(&"4".repeat(64))),
        ]);
        (linked, table)
    }

    fn expected_plan_hash(linked: &LinkedWorkspace, table: &Value) -> String {
        let plan = build_plan_v2_value(linked, table).unwrap();
        let bytes = canonical_json(&plan).unwrap();
        sha256_hex(&bytes)
    }

    #[test]
    fn merged_build_record_binds_plan_merged_tir_and_executable() {
        let lowered = crate::lower_workspace(&case_dir(), None);
        let linked = lowered.linked.expect("linked workspace");
        let merged_tir = lowered.tir.expect("merged TIR");
        let (linked2, table) = {
            let (linked2, table) = linked_fixture();
            (linked2, table)
        };
        assert_eq!(linked.order, linked2.order);
        let executable = "a".repeat(64);
        let inputs = PackageBuildRecordInputs {
            build_mode: "merged",
            artifact_kind: "executable",
            executable_hash: Some(&executable),
            object_hash: None,
            merged_tir: Some(&merged_tir),
            per_module_tir: None,
            per_module_object_hashes: None,
            compiler_identity: "themis-build",
            compiler_version: "0.0.1",
            opt_level: "O0",
        };
        let record = package_build_record_value(&linked, &table, &inputs).unwrap();
        assert_eq!(
            record.get("schema_version").and_then(Value::as_str),
            Some("themis.package_build_record.v1")
        );
        assert_eq!(
            record.get("build_mode").and_then(Value::as_str),
            Some("merged")
        );
        assert_eq!(
            record.get("artifact_kind").and_then(Value::as_str),
            Some("executable")
        );
        assert_eq!(
            record.get("entry_module").and_then(Value::as_str),
            Some(linked.entry_id.as_str())
        );
        assert_eq!(
            record.get("link_order").and_then(Value::as_array).map(Vec::len),
            Some(linked.order.len())
        );
        assert_eq!(
            record.get("root"),
            table.get("root"),
            "root binding"
        );
        assert_eq!(record.get("lock_hash"), table.get("lock_hash"));
        assert_eq!(record.get("module_table_hash"), table.get("table_hash"));
        let plan_hash = record
            .get("plan_hash")
            .and_then(|value| value.get("digest"))
            .and_then(Value::as_str)
            .unwrap();
        assert_eq!(plan_hash, expected_plan_hash(&linked, &table));
        let merged_hash = record
            .get("outputs")
            .and_then(|outputs| outputs.get("merged_tir_hash"))
            .cloned()
            .unwrap();
        assert_eq!(
            merged_hash,
            tir_hash_record(&merged_tir).unwrap().to_value()
        );
        assert_eq!(
            record
                .get("outputs")
                .and_then(|outputs| outputs.get("executable_hash"))
                .and_then(|value| value.get("digest"))
                .and_then(Value::as_str),
            Some(executable.as_str())
        );
        let modules = record.get("modules").and_then(Value::as_array).unwrap();
        let ids: Vec<&str> = modules
            .iter()
            .filter_map(|module| module.get("module_id").and_then(Value::as_str))
            .collect();
        let mut sorted = ids.clone();
        sorted.sort();
        assert_eq!(ids, sorted, "record modules must be sorted by module_id");
        assert_eq!(ids.len(), linked.order.len());
        for module in modules {
            let module_id = module.get("module_id").and_then(Value::as_str).unwrap();
            assert_eq!(module.get("tir_hash"), Some(&Value::Null));
            assert_eq!(module.get("object_hash"), Some(&Value::Null));
            assert_eq!(
                module.get("interface_hash"),
                Some(&linked.interfaces[module_id].hash.to_value())
            );
        }
        let record_hash = record.get("record_hash").cloned().unwrap();
        assert_eq!(record_hash, package_build_record_hash_value(&record).unwrap());
        let json = package_build_record_json(&linked, &table, &inputs).unwrap();
        assert!(!json.ends_with('\n'));
        assert_eq!(json, package_build_record_json(&linked, &table, &inputs).unwrap());
    }

    #[test]
    fn separate_build_record_binds_per_module_tir_object_and_executable() {
        let (linked, table) = linked_fixture();
        let set = crate::build_per_module_tir(&linked).expect("per-module TIR");
        let object_hashes: BTreeMap<String, String> = set
            .order
            .iter()
            .enumerate()
            .map(|(index, module_id)| {
                (
                    module_id.clone(),
                    format!("{:064x}", index + 1),
                )
            })
            .collect();
        let executable = "c".repeat(64);
        let inputs = PackageBuildRecordInputs {
            build_mode: "separate",
            artifact_kind: "executable",
            executable_hash: Some(&executable),
            object_hash: None,
            merged_tir: None,
            per_module_tir: Some(&set),
            per_module_object_hashes: Some(&object_hashes),
            compiler_identity: "themis-build",
            compiler_version: "0.0.1",
            opt_level: "O2",
        };
        let record = package_build_record_value(&linked, &table, &inputs).unwrap();
        assert_eq!(
            record.get("build_mode").and_then(Value::as_str),
            Some("separate")
        );
        assert_eq!(
            record
                .get("outputs")
                .and_then(|outputs| outputs.get("merged_tir_hash")),
            Some(&Value::Null)
        );
        assert_eq!(
            record
                .get("compiler")
                .and_then(|compiler| compiler.get("opt_level"))
                .and_then(Value::as_str),
            Some("O2")
        );
        let modules = record.get("modules").and_then(Value::as_array).unwrap();
        for module in modules {
            let module_id = module.get("module_id").and_then(Value::as_str).unwrap();
            assert_eq!(
                module.get("tir_hash").cloned().unwrap(),
                tir_hash_record(&set.documents[module_id]).unwrap().to_value()
            );
            assert_eq!(
                module
                    .get("object_hash")
                    .and_then(|value| value.get("digest"))
                    .and_then(Value::as_str),
                object_hashes.get(module_id).map(String::as_str)
            );
        }
        assert_eq!(
            record.get("record_hash").cloned().unwrap(),
            package_build_record_hash_value(&record).unwrap()
        );
    }

    #[test]
    fn build_record_rejects_missing_bindings_and_inconsistent_artifacts() {
        let (linked, table) = linked_fixture();
        let merged_tir = crate::lower_workspace(&case_dir(), None)
            .tir
            .expect("merged TIR");
        let executable = "d".repeat(64);
        let base = PackageBuildRecordInputs {
            build_mode: "merged",
            artifact_kind: "object",
            executable_hash: None,
            object_hash: Some(&executable),
            merged_tir: Some(&merged_tir),
            per_module_tir: None,
            per_module_object_hashes: None,
            compiler_identity: "themis-build",
            compiler_version: "0.0.1",
            opt_level: "O0",
        };
        let record = package_build_record_value(&linked, &table, &base).unwrap();
        assert_eq!(
            record.get("artifact_kind").and_then(Value::as_str),
            Some("object")
        );
        assert_eq!(
            record
                .get("outputs")
                .and_then(|outputs| outputs.get("executable_hash")),
            Some(&Value::Null)
        );
        assert_eq!(
            record
                .get("outputs")
                .and_then(|outputs| outputs.get("object_hash"))
                .and_then(|value| value.get("digest"))
                .and_then(Value::as_str),
            Some(executable.as_str())
        );

        // Missing per-module package binding is rejected rather than emitting
        // a partial record.
        let mut partial = table.clone();
        if let Value::Object(map) = &mut partial {
            map.insert("modules".to_string(), Value::Array(Vec::new()));
        }
        let error = package_build_record_value(&linked, &partial, &base).unwrap_err();
        assert!(error.contains("no package binding"), "{}", error);

        // A separate record without object hashes and an executable record
        // without an executable hash fail closed.
        let missing = PackageBuildRecordInputs {
            build_mode: "separate",
            artifact_kind: "executable",
            executable_hash: Some(&executable),
            object_hash: None,
            merged_tir: None,
            per_module_tir: None,
            per_module_object_hashes: None,
            compiler_identity: "themis-build",
            compiler_version: "0.0.1",
            opt_level: "O0",
        };
        assert!(package_build_record_value(&linked, &table, &missing)
            .unwrap_err()
            .contains("per-module TIR"));
        let no_executable = PackageBuildRecordInputs {
            build_mode: "merged",
            artifact_kind: "executable",
            executable_hash: None,
            object_hash: None,
            merged_tir: Some(&merged_tir),
            per_module_tir: None,
            per_module_object_hashes: None,
            compiler_identity: "themis-build",
            compiler_version: "0.0.1",
            opt_level: "O0",
        };
        assert!(package_build_record_value(&linked, &table, &no_executable)
            .unwrap_err()
            .contains("executable hash"));
    }
}

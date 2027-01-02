#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};

use themis_llvm::build::{
    build_library_with_opt, build_with_opt, load_source_document, load_tir_document,
    verify_opt_level, BuildRequest,
};
use themis_llvm::parallel_admission::{AdmissionPlan, AdmissionPolicy};
use themis_runner::compiler_resource;

const USAGE: &str = "usage: themis-build [--lib] <source.themis> -o <exe|object.o> [--tir <tir.json>] [--span-table <json>] [--source-root <dir>] [--opt O0|O1|O2] [--host-bindings <FILE>] [--jobs N|auto] [-j N|auto] [--memory-limit SIZE|auto] [--resource-report FILE]\n       themis-build --workspace <dir|themis.manifest.json> [--entry MODULE_ID] [--lock <file>] [--store <dir>] [--root-dir <dir>] [--check] [-o <exe|object.o>] [--lib] [--emit-tir <json>] [--emit-merged-source <file>] [--emit-module-tir <dir>] [--emit-build-plan <txt>] [--emit-build-plan-json <file>] [--emit-build-record <file>] [--separate] [--emit-module-objects <dir>] [--diagnostics-json] [--opt O0|O1|O2] [--host-bindings <FILE>] [--jobs N|auto] [-j N|auto] [--memory-limit SIZE|auto] [--resource-report FILE]";

fn usage() -> i32 {
    eprintln!("{}", USAGE);
    2
}

fn main() {
    std::process::exit(run());
}

fn report_diagnostics(diagnostics: &[themis_parser::Diagnostic]) {
    for diagnostic in diagnostics {
        eprintln!("{}: {}", diagnostic.span.file, diagnostic.rendered);
    }
}

fn write_output(path: &Path, contents: &str) -> Result<(), String> {
    std::fs::write(path, contents)
        .map_err(|error| format!("cannot write {}: {}", path.display(), error))
}

fn json_escape(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out
}

fn emit_json_result(
    ok: bool,
    entry: &str,
    modules: &[String],
    diagnostics: &[themis_parser::Diagnostic],
) {
    let module_list = modules
        .iter()
        .map(|id| format!("\"{}\"", json_escape(id)))
        .collect::<Vec<_>>()
        .join(",");
    let diagnostics_json = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.to_json())
        .collect::<Vec<_>>()
        .join(",");
    println!(
        "{{\"ok\":{},\"entry\":\"{}\",\"modules\":[{}],\"diagnostics\":[{}]}}",
        if ok { "true" } else { "false" },
        json_escape(entry),
        module_list,
        diagnostics_json
    );
}

/// Package-aware workspace context resolved from the root manifest and lock.
struct PackageBuild {
    sources: Vec<themis_modules::SourceModule>,
    table: themis_pkg::module_table::ModuleTable,
    root_dir: PathBuf,
}

fn manifest_diagnostic(actual: String, constraint: &str) -> themis_parser::Diagnostic {
    themis_parser::Diagnostic {
        schema_version: themis_parser::DIAGNOSTIC_SCHEMA_VERSION.to_string(),
        code: "MOD-ERR-MANIFEST".to_string(),
        severity: "error".to_string(),
        category: "module".to_string(),
        span: themis_modules::file_span("themis.manifest.json"),
        subject: None,
        expected: vec![
            "a verified package module table resolved from themis.manifest.json, themis.lock.json and the package store or local_path directories".to_string(),
        ],
        actual: actual.clone(),
        constraints: vec![constraint.to_string()],
        related: Vec::new(),
        remediation: None::<themis_parser::Remediation>,
        rendered: themis_parser::rendered_text("MOD-ERR-MANIFEST", &themis_modules::file_span("themis.manifest.json"), &[], &actual),
    }
}

/// Return `(manifest_path, workspace_dir)` when the workspace input is a
/// canonical package manifest (`schema_version` `1.0` or `1.1`). Prototype
/// import manifests (`themis.package_manifest.v1.1`) and directory scans
/// return `Ok(None)` and keep the legacy workspace loader.
fn package_workspace_info(
    workspace: &Path,
) -> Result<Option<(PathBuf, PathBuf)>, themis_parser::Diagnostic> {
    let (manifest, workspace_dir) = if workspace.is_file() {
        (
            workspace.to_path_buf(),
            workspace
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf(),
        )
    } else {
        let candidate = workspace.join("themis.manifest.json");
        if candidate.is_file() {
            (candidate, workspace.to_path_buf())
        } else {
            return Ok(None);
        }
    };
    let text = std::fs::read_to_string(&manifest).map_err(|error| {
        manifest_diagnostic(
            format!("cannot read `{}`: {}", manifest.display(), error),
            "the package workspace reads the root manifest before resolving its module table",
        )
    })?;
    let json = themis_parser::parse_json(&text).map_err(|message| {
        manifest_diagnostic(
            format!("invalid manifest JSON: {}", message),
            "the package workspace reads the root manifest before resolving its module table",
        )
    })?;
    let schema = json
        .get("schema_version")
        .and_then(themis_parser::Json::as_str);
    if matches!(schema, Some("1.0") | Some("1.1")) {
        Ok(Some((manifest, workspace_dir)))
    } else {
        Ok(None)
    }
}

/// Resolve `themis.package_module_table.v1` from the root manifest, lock, store
/// and local-path roots, then map each module record to a source module for the
/// workspace loader.
fn resolve_package_build(
    manifest: &Path,
    workspace_dir: &Path,
    lock: Option<&Path>,
    store: Option<&Path>,
    root_dir: Option<&Path>,
) -> Result<PackageBuild, Vec<themis_parser::Diagnostic>> {
    let manifest_dir = manifest
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let root_dir = root_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| workspace_dir.to_path_buf());
    let lock_path = lock
        .map(Path::to_path_buf)
        .unwrap_or_else(|| manifest_dir.join("themis.lock.json"));
    if !lock_path.is_file() {
        return Err(vec![manifest_diagnostic(
            format!(
                "missing package lock `{}` for package workspace `{}`; run `themis-pkg resolve` with the root manifest, store and profile to generate the lock before building",
                lock_path.display(),
                manifest_dir.display()
            ),
            "the driver consumes themis_pkg::module_table after lock/MVS resolution; a canonical package manifest schema 1.1 build requires themis.lock.json and a modules listing in every selected package; run `themis-pkg resolve` to generate the lock",
        )]);
    }
    let store_root = store
        .map(Path::to_path_buf)
        .unwrap_or_else(|| root_dir.join(".themis").join("store"));
    let table = themis_pkg::module_table::resolve_from_files(
        manifest,
        &lock_path,
        &store_root,
        &root_dir,
        None,
    )
    .map_err(|error| {
        vec![manifest_diagnostic(
            format!("{}: {}", error.code, error.message),
            "the package module table verifies the lock, MVS pins, package content hashes, modules listings and module paths before any source is read; run `themis-pkg resolve`, `themis-pkg verify-lock` or `themis-pkg module-table` to diagnose",
        )]
    })?;
    let sources: Vec<themis_modules::SourceModule> = table
        .modules()
        .iter()
        .map(|module| themis_modules::SourceModule {
            id: module.module_id.clone(),
            path: module.resolved_path.clone(),
            display: format!("{}:{}", module.package, module.package_path),
            interface_hash: None,
        })
        .collect();
    Ok(PackageBuild {
        sources,
        table,
        root_dir,
    })
}

/// Artifact digests collected by the separate build for the package build
/// record. Per-module object hashes are keyed by module ID and the
/// executable hash covers the linked output file.
struct SeparateArtifacts {
    object_hashes: BTreeMap<String, String>,
    executable_hash: String,
}

fn write_package_build_record(
    path: &Path,
    linked: &themis_modules::LinkedWorkspace,
    table: &themis_pkg::module_table::ModuleTable,
    inputs: themis_modules::PackageBuildRecordInputs<'_>,
) -> Result<(), String> {
    let record = themis_modules::package_build_record_json(linked, &table.to_value(), &inputs)?;
    // The build record is canonical JCS bytes with no trailing newline; the
    // record_hash projection is over exactly those bytes with record_hash
    // removed.
    write_output(path, &record)
}

#[allow(clippy::too_many_arguments)]
fn run_workspace(
    workspace: &Path,
    entry: Option<&str>,
    check: bool,
    output: Option<&Path>,
    lib: bool,
    level: &str,
    emit_tir: Option<&Path>,
    emit_merged_source: Option<&Path>,
    emit_module_tir: Option<&Path>,
    emit_build_plan_json: Option<&Path>,
    emit_build_record: Option<&Path>,
    emit_module_objects: Option<&Path>,
    separate: bool,
    emit_plan: Option<&Path>,
    host_bindings: Vec<themis_llvm::HostBinding>,
    diagnostics_json: bool,
    admission_policy: AdmissionPolicy,
    admission_failure_code: &mut Option<&'static str>,
    lock: Option<&Path>,
    store: Option<&Path>,
    root_dir: Option<&Path>,
) -> i32 {
    // Package-aware workspaces use the canonical package manifest schema 1.0/1.1
    // plus a lock and the package module table; prototype manifests and
    // directory scans keep the existing workspace loader path.
    let package_manifest = match package_workspace_info(workspace) {
        Ok(value) => value,
        Err(diagnostic) => {
            report_diagnostics(std::slice::from_ref(&diagnostic));
            if diagnostics_json {
                emit_json_result(
                    false,
                    entry.unwrap_or(""),
                    &[],
                    std::slice::from_ref(&diagnostic),
                );
            }
            eprintln!("error");
            return 1;
        }
    };
    let package_build = match &package_manifest {
        Some((manifest, workspace_dir)) => {
            match resolve_package_build(manifest, workspace_dir, lock, store, root_dir) {
                Ok(value) => Some(value),
                Err(diags) => {
                    report_diagnostics(&diags);
                    if diagnostics_json {
                        emit_json_result(false, entry.unwrap_or(""), &[], &diags);
                    }
                    eprintln!("error");
                    return 1;
                }
            }
        }
        None => None,
    };
    if emit_build_record.is_some() && package_build.is_none() {
        eprintln!(
            "themis-build: --emit-build-record requires a canonical package workspace (themis.manifest.json schema 1.0 or 1.1) with a verified module table"
        );
        return 2;
    }

    // `--check` without artifact emission uses the cheaper non-typed check.
    if check
        && package_build.is_none()
        && !separate
        && emit_tir.is_none()
        && emit_merged_source.is_none()
        && emit_module_tir.is_none()
        && emit_build_plan_json.is_none()
        && emit_module_objects.is_none()
        && emit_plan.is_none()
    {
        let result = themis_modules::check_workspace(workspace, entry);
        if !result.ok {
            report_diagnostics(&result.diagnostics);
            if diagnostics_json {
                emit_json_result(
                    false,
                    result.entry_id.as_deref().unwrap_or(""),
                    &result.module_ids,
                    &result.diagnostics,
                );
            }
            eprintln!("error");
            return 1;
        }
        if diagnostics_json {
            emit_json_result(
                true,
                result.entry_id.as_deref().unwrap_or(""),
                &result.module_ids,
                &[],
            );
        }
        eprintln!(
            "themis-build: ok workspace entry={} modules={}",
            result.entry_id.unwrap_or_default(),
            result.module_ids.join(",")
        );
        return 0;
    }
    // Stage 3a: `--separate` and per-module TIR emission check and lower every
    // module independently against its direct providers' interface records.
    // Merged whole-program type checking is not used for these modes.
    if separate || emit_module_tir.is_some() || emit_module_objects.is_some() {
        if emit_tir.is_some() || emit_merged_source.is_some() {
            eprintln!(
                "themis-build: --separate/--emit-module-tir cannot be combined with --emit-tir or --emit-merged-source"
            );
            return 2;
        }
        if lib && (separate || !check) {
            eprintln!("themis-build: --separate does not support --lib yet");
            return 2;
        }
        let linked_result = if let Some(package) = &package_build {
            themis_modules::link_workspace_from_sources(&package.root_dir, entry, &package.sources)
        } else {
            themis_modules::link_workspace(workspace, entry)
        };
        let linked = match linked_result {
            Ok(linked) => linked,
            Err(diags) => {
                report_diagnostics(&diags);
                if diagnostics_json {
                    emit_json_result(false, "", &[], &diags);
                }
                eprintln!("error");
                return 1;
            }
        };
        let entry_id = linked.entry_id.clone();
        let module_ids = linked.order.clone();
        let module_list = module_ids.join(",");
        let set = match themis_modules::build_per_module_tir(&linked) {
            Ok(set) => set,
            Err(diags) => {
                report_diagnostics(&diags);
                if diagnostics_json {
                    emit_json_result(false, &entry_id, &module_ids, &diags);
                }
                eprintln!("error");
                return 1;
            }
        };
        if let Some(dir) = emit_module_tir {
            if let Err(error) = std::fs::create_dir_all(dir) {
                eprintln!("themis-build: cannot create {}: {}", dir.display(), error);
                return 1;
            }
            for module_id in &set.order {
                if let Some(json) = set.json.get(module_id) {
                    let path = dir.join(format!("{}.tir.json", module_id));
                    // Per-module TIR files are canonical JCS bytes without a
                    // trailing newline so `tir-check --document` accepts them.
                    if let Err(error) = write_output(&path, json) {
                        eprintln!("themis-build: {}", error);
                        return 1;
                    }
                }
            }
        }
        if let Some(path) = emit_build_plan_json {
            let mut text = match &package_build {
                Some(package) => {
                    match themis_modules::build_plan_v2_json(&linked, &package.table.to_value()) {
                        Ok(text) => text,
                        Err(error) => {
                            eprintln!("themis-build: {}", error);
                            return 1;
                        }
                    }
                }
                None => themis_modules::build_plan_json(&linked),
            };
            text.push('\n');
            if let Err(error) = write_output(path, &text) {
                eprintln!("themis-build: {}", error);
                return 1;
            }
        }
        if let Some(path) = emit_plan {
            let mut text = themis_modules::canonical_plan(&linked);
            text.push('\n');
            if let Err(error) = write_output(path, &text) {
                eprintln!("themis-build: {}", error);
                return 1;
            }
        }
        if let Err(diags) = themis_modules::verify_module_tir_set(&linked, &set) {
            report_diagnostics(&diags);
            if diagnostics_json {
                emit_json_result(false, &entry_id, &module_ids, &diags);
            }
            eprintln!("error");
            return 1;
        }
        if !separate && check {
            if diagnostics_json {
                emit_json_result(true, &entry_id, &module_ids, &[]);
            }
            eprintln!(
                "themis-build: ok workspace entry={} modules={} separate=check",
                entry_id, module_list
            );
            return 0;
        }
        let Some(output) = output else {
            eprintln!("themis-build: -o <exe> is required");
            return 2;
        };
        let mut built: Option<SeparateArtifacts> = None;
        let status = build_separate_link(
            &linked,
            &set,
            &entry_id,
            output,
            emit_module_objects,
            level,
            host_bindings,
            admission_policy,
            admission_failure_code,
            &mut built,
        );
        if status != 0 {
            return status;
        }
        if let Some(record_path) = emit_build_record {
            let Some(package) = &package_build else {
                eprintln!(
                    "themis-build: --emit-build-record requires a canonical package workspace"
                );
                return 2;
            };
            let Some(built) = built else {
                eprintln!("themis-build: separate build produced no artifact digests for the build record");
                return 1;
            };
            let record_inputs = themis_modules::PackageBuildRecordInputs {
                build_mode: "separate",
                artifact_kind: "executable",
                executable_hash: Some(&built.executable_hash),
                object_hash: None,
                merged_tir: None,
                per_module_tir: Some(&set),
                per_module_object_hashes: Some(&built.object_hashes),
                compiler_identity: themis_llvm::build::BUILD_DRIVER_NAME,
                compiler_version: themis_llvm::build::BUILD_DRIVER_VERSION,
                opt_level: level,
            };
            if let Err(error) =
                write_package_build_record(record_path, &linked, &package.table, record_inputs)
            {
                eprintln!("themis-build: {}", error);
                return 1;
            }
        }
        println!(
            "themis-build: ok workspace entry={} modules={} separate=yes exe={}",
            entry_id,
            module_list,
            output.display()
        );
        return 0;
    }
    let result = if let Some(package) = &package_build {
        themis_modules::lower_workspace_from_sources(&package.root_dir, entry, &package.sources)
    } else {
        themis_modules::lower_workspace(workspace, entry)
    };
    if !result.ok {
        report_diagnostics(&result.diagnostics);
        if let Some(error) = &result.internal_error {
            eprintln!("themis-build: {}", error);
        }
        if diagnostics_json && !result.diagnostics.is_empty() {
            emit_json_result(
                false,
                result.entry_id.as_deref().unwrap_or(""),
                &result.module_ids,
                &result.diagnostics,
            );
        }
        eprintln!("error");
        return 1;
    }
    if let Some(path) = emit_tir {
        let mut text = result.tir_json.clone().unwrap_or_default();
        text.push('\n');
        if let Err(error) = write_output(path, &text) {
            eprintln!("themis-build: {}", error);
            return 1;
        }
    }
    if let Some(path) = emit_merged_source {
        if let Some(linked) = &result.linked {
            let mut text = themis_modules::merged_source(linked);
            text.push('\n');
            if let Err(error) = write_output(path, &text) {
                eprintln!("themis-build: {}", error);
                return 1;
            }
        }
    }
    if let Some(path) = emit_plan {
        if let Some(linked) = &result.linked {
            let mut text = themis_modules::canonical_plan(linked);
            text.push('\n');
            if let Err(error) = write_output(path, &text) {
                eprintln!("themis-build: {}", error);
                return 1;
            }
        }
    }
    if let Some(path) = emit_build_plan_json {
        if let Some(linked) = &result.linked {
            let mut text = match &package_build {
                Some(package) => {
                    match themis_modules::build_plan_v2_json(linked, &package.table.to_value()) {
                        Ok(text) => text,
                        Err(error) => {
                            eprintln!("themis-build: {}", error);
                            return 1;
                        }
                    }
                }
                None => themis_modules::build_plan_json(linked),
            };
            text.push('\n');
            if let Err(error) = write_output(path, &text) {
                eprintln!("themis-build: {}", error);
                return 1;
            }
        }
    }
    let module_list = result.module_ids.join(",");
    let entry_id = result.entry_id.clone().unwrap_or_default();
    if check {
        if diagnostics_json {
            emit_json_result(true, &entry_id, &result.module_ids, &[]);
        }
        eprintln!(
            "themis-build: ok workspace entry={} modules={}",
            entry_id, module_list
        );
        return 0;
    }
    let Some(output) = output else {
        eprintln!("themis-build: -o <exe> is required");
        return 2;
    };
    let record_merged_tir = if emit_build_record.is_some() {
        result.tir.clone()
    } else {
        None
    };
    let Some(document) = result.tir else {
        eprintln!("themis-build: workspace lowering produced no TIR document");
        return 1;
    };
    let request = BuildRequest {
        document,
        span_table: None,
        output: output.to_path_buf(),
        driver_version: themis_llvm::PASS_VERSION.to_string(),
        host_bindings,
    };
    let built = if lib {
        build_library_with_opt(request, level)
    } else {
        build_with_opt(request, level)
    };
    match built {
        Ok(artifacts) => {
            if let Some(record_path) = emit_build_record {
                let Some(package) = &package_build else {
                    eprintln!(
                        "themis-build: --emit-build-record requires a canonical package workspace"
                    );
                    return 2;
                };
                let Some(linked) = &result.linked else {
                    eprintln!(
                        "themis-build: --emit-build-record requires a linked workspace graph"
                    );
                    return 1;
                };
                let Some(merged_tir) = record_merged_tir.as_ref() else {
                    eprintln!(
                        "themis-build: --emit-build-record requires the merged TIR document"
                    );
                    return 1;
                };
                let artifact_path = if lib {
                    &artifacts.object_path
                } else {
                    &artifacts.exe
                };
                let artifact_bytes = match std::fs::read(artifact_path) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        eprintln!(
                            "themis-build: cannot read built artifact {} for the build record: {}",
                            artifact_path.display(),
                            error
                        );
                        return 1;
                    }
                };
                let artifact_hash = themis_tir::sha256_hex(&artifact_bytes);
                let (artifact_kind, executable_hash, object_hash) = if lib {
                    ("object", None, Some(artifact_hash.as_str()))
                } else {
                    ("executable", Some(artifact_hash.as_str()), None)
                };
                let record_inputs = themis_modules::PackageBuildRecordInputs {
                    build_mode: "merged",
                    artifact_kind,
                    executable_hash,
                    object_hash,
                    merged_tir: Some(merged_tir),
                    per_module_tir: None,
                    per_module_object_hashes: None,
                    compiler_identity: themis_llvm::build::BUILD_DRIVER_NAME,
                    compiler_version: themis_llvm::build::BUILD_DRIVER_VERSION,
                    opt_level: level,
                };
                if let Err(error) =
                    write_package_build_record(record_path, linked, &package.table, record_inputs)
                {
                    eprintln!("themis-build: {}", error);
                    return 1;
                }
            }
            if lib {
                println!(
                    "themis-build: ok workspace entry={} modules={} object={} provenance={}",
                    entry_id,
                    module_list,
                    artifacts.object_path.display(),
                    artifacts.provenance_path.display()
                );
            } else {
                println!(
                    "themis-build: ok workspace entry={} modules={} exe={} provenance={}",
                    entry_id,
                    module_list,
                    artifacts.exe.display(),
                    artifacts.provenance_path.display()
                );
            }
            0
        }
        Err(error) => {
            eprintln!("themis-build: {}", error);
            1
        }
    }
}

/// Build per-module objects from an already verified per-module TIR set and
/// link them deterministically with the host startup/runtime archive.
#[allow(clippy::too_many_arguments)]
fn build_separate_link(
    linked: &themis_modules::LinkedWorkspace,
    set: &themis_modules::ModuleTirSet,
    entry_id: &str,
    output: &Path,
    emit_module_objects: Option<&Path>,
    level: &str,
    host_bindings: Vec<themis_llvm::HostBinding>,
    admission_policy: AdmissionPolicy,
    admission_failure_code: &mut Option<&'static str>,
    built: &mut Option<SeparateArtifacts>,
) -> i32 {
    let module_total = set.order.len();
    // Estimate each module from its per-module TIR JSON and source span before
    // creating any output directory or starting any clang child. Admission
    // uses the effective compiler memory budget (`--memory-limit` or the
    // default 85 percent policy) minus the driver reserve.
    let estimates: Vec<_> = set
        .order
        .iter()
        .map(|module_id| {
            let tir_bytes = set
                .json
                .get(module_id)
                .map(|json| json.len() as u64)
                .unwrap_or(0);
            let source_bytes = linked
                .modules
                .get(module_id)
                .map(|module| module.span.end_byte.saturating_sub(module.span.start_byte))
                .unwrap_or(0);
            themis_llvm::parallel_admission::estimate_unit(module_id, tir_bytes, source_bytes)
        })
        .collect();
    let plan = match AdmissionPlan::new(estimates, admission_policy) {
        Ok(plan) => plan,
        Err(refusal) => {
            *admission_failure_code = Some(refusal.code());
            eprintln!("themis-build: {}", refusal.rendered());
            return 1;
        }
    };
    if let Some(warning) = plan.warning_line() {
        eprintln!("themis-build: {}", warning);
    }
    let workers = plan.requested_workers;
    let temp_owned = emit_module_objects.is_none();
    let object_dir = match emit_module_objects {
        Some(dir) => dir.to_path_buf(),
        None => std::env::temp_dir().join(format!(
            "themis-separate-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        )),
    };
    if let Err(error) = std::fs::create_dir_all(&object_dir) {
        eprintln!(
            "themis-build: cannot create {}: {}",
            object_dir.display(),
            error
        );
        return 1;
    }
    let mut objects: Vec<PathBuf> = Vec::new();
    let mut entry_meta: Option<String> = None;
    if workers <= 1 {
        for module_id in &set.order {
            let Some(document) = set.documents.get(module_id).cloned() else {
                eprintln!("themis-build: missing per-module TIR for {}", module_id);
                return 1;
            };
            let object_path = object_dir.join(format!("{}.o", module_id));
            let request = BuildRequest {
                document,
                span_table: None,
                output: object_path,
                driver_version: themis_llvm::PASS_VERSION.to_string(),
                host_bindings: host_bindings.clone(),
            };
            match themis_llvm::build::build_module_object_with_opt(request, level) {
                Ok(artifacts) => {
                    if module_id == entry_id {
                        entry_meta = Some(artifacts.lowered.module_meta.clone());
                    }
                    objects.push(artifacts.object_path);
                }
                Err(error) => {
                    eprintln!("themis-build: module {}: {}", module_id, error);
                    return 1;
                }
            }
        }
    } else {
        // Per-module objects are independent: each object is compiled from its
        // own TIR document into its own path with a unique temporary directory,
        // and the link order below is the deterministic `set.order`. A bounded
        // worker pool runs up to the planned worker count (never above `jobs`)
        // and admits each unit only after its memory reservation fits the
        // effective budget minus the driver reserve. Admission order follows
        // canonical module order (skipping a unit that does not currently
        // fit); the reservation is released when the unit completes.
        // Diagnostics are reported in module order after all workers finish,
        // so outputs and error ordering remain deterministic.
        let window = Mutex::new(plan.window());
        let ready = Condvar::new();
        let results: Mutex<Vec<Option<Result<(PathBuf, Option<String>), String>>>> =
            Mutex::new((0..module_total).map(|_| None).collect());
        std::thread::scope(|scope| {
            for _ in 0..workers {
                scope.spawn(|| loop {
                    let index = {
                        let mut guard = window
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        loop {
                            if guard.pending_count() == 0 {
                                break None;
                            }
                            if let Some(index) = guard.try_admit() {
                                break Some(index);
                            }
                            guard = ready
                                .wait(guard)
                                .unwrap_or_else(|poisoned| poisoned.into_inner());
                        }
                    };
                    let Some(index) = index else {
                        break;
                    };
                    let module_id = &set.order[index];
                    let outcome = match set.documents.get(module_id).cloned() {
                        None => Err(format!("missing per-module TIR for {}", module_id)),
                        Some(document) => {
                            let object_path = object_dir.join(format!("{}.o", module_id));
                            let request = BuildRequest {
                                document,
                                span_table: None,
                                output: object_path,
                                driver_version: themis_llvm::PASS_VERSION.to_string(),
                                host_bindings: host_bindings.clone(),
                            };
                            match themis_llvm::build::build_module_object_with_opt(request, level) {
                                Ok(artifacts) => Ok((
                                    artifacts.object_path,
                                    if module_id == entry_id {
                                        Some(artifacts.lowered.module_meta.clone())
                                    } else {
                                        None
                                    },
                                )),
                                Err(error) => Err(error.to_string()),
                            }
                        }
                    };
                    {
                        let mut guard = window
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        let released = guard.release(index);
                        debug_assert!(released, "admitted index must be in flight");
                    }
                    ready.notify_all();
                    let mut guard = results
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    guard[index] = Some(outcome);
                });
            }
        });
        let collected = results
            .into_inner()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        for (index, outcome) in collected.into_iter().enumerate() {
            let module_id = &set.order[index];
            match outcome {
                Some(Ok((object_path, meta))) => {
                    if module_id == entry_id {
                        entry_meta = meta;
                    }
                    objects.push(object_path);
                }
                Some(Err(error)) => {
                    eprintln!("themis-build: module {}: {}", module_id, error);
                    return 1;
                }
                None => {
                    eprintln!("themis-build: module {}: no build result", module_id);
                    return 1;
                }
            }
        }
    }
    let Some(entry_meta) = entry_meta else {
        eprintln!(
            "themis-build: entry module `{}` produced no object metadata",
            set.entry_id
        );
        return 1;
    };
    let mut object_hashes: BTreeMap<String, String> = BTreeMap::new();
    for (module_id, object_path) in set.order.iter().zip(objects.iter()) {
        let bytes = match std::fs::read(object_path) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!(
                    "themis-build: cannot read module object {}: {}",
                    object_path.display(),
                    error
                );
                return 1;
            }
        };
        object_hashes.insert(module_id.clone(), themis_tir::sha256_hex(&bytes));
    }
    match themis_llvm::build::link_module_objects(&entry_meta, &objects, output, level) {
        Ok(()) => {
            let executable_bytes = match std::fs::read(output) {
                Ok(bytes) => bytes,
                Err(error) => {
                    eprintln!(
                        "themis-build: cannot read linked executable {}: {}",
                        output.display(),
                        error
                    );
                    return 1;
                }
            };
            *built = Some(SeparateArtifacts {
                object_hashes,
                executable_hash: themis_tir::sha256_hex(&executable_bytes),
            });
            if temp_owned {
                let _ = std::fs::remove_dir_all(&object_dir);
            }
            0
        }
        Err(error) => {
            eprintln!("themis-build: {}", error);
            1
        }
    }
}

fn run() -> i32 {
    let raw_args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let cli = match compiler_resource::parse_args(&raw_args) {
        Ok(cli) => cli,
        Err(error) => {
            eprintln!("themis-build: {}", error.rendered());
            eprintln!("{}", USAGE);
            return error.exit_code;
        }
    };
    let computed = match compiler_resource::detect_and_resolve(&cli.requested) {
        Ok(computed) => computed,
        Err(error) => {
            eprintln!("themis-build: {}", error.rendered());
            if error.exit_code == 2 {
                eprintln!("{}", USAGE);
            }
            return error.exit_code;
        }
    };
    let effective = &computed.effective;
    if compiler_resource::reporting_requested(&cli.requested, cli.report.as_deref()) {
        for warning in &computed.warnings {
            eprintln!("themis-build: {}: {}", warning.code, warning.message);
        }
        eprintln!(
            "{}",
            compiler_resource::summary_line("themis-build", effective)
        );
    }
    if let Err(error) = compiler_resource::start_memory_watchdog("themis-build", effective) {
        eprintln!("themis-build: {}", error.rendered());
        return error.exit_code;
    }
    let mut source: Option<PathBuf> = None;
    let mut tir: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut span_table: Option<PathBuf> = None;
    let mut source_root: Option<PathBuf> = None;
    let mut host_bindings: Option<PathBuf> = None;
    let mut workspace: Option<PathBuf> = None;
    let mut entry: Option<String> = None;
    let mut lock: Option<PathBuf> = None;
    let mut store: Option<PathBuf> = None;
    let mut package_root: Option<PathBuf> = None;
    let mut emit_tir: Option<PathBuf> = None;
    let mut emit_merged_source: Option<PathBuf> = None;
    let mut emit_module_tir: Option<PathBuf> = None;
    let mut emit_build_plan_json: Option<PathBuf> = None;
    let mut emit_build_record: Option<PathBuf> = None;
    let mut emit_module_objects: Option<PathBuf> = None;
    let mut separate = false;
    let mut emit_plan: Option<PathBuf> = None;
    let mut check = false;
    let mut diagnostics_json = false;
    let mut lib = false;
    let mut opt = "O0".to_string();
    let mut args = cli
        .rest
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned());
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--lib" => lib = true,
            "--check" => check = true,
            "-o" => match args.next() {
                Some(value) => output = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--tir" => match args.next() {
                Some(value) => tir = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--span-table" => match args.next() {
                Some(value) => span_table = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--source-root" => match args.next() {
                Some(value) => source_root = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--workspace" => match args.next() {
                Some(value) => workspace = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--entry" => match args.next() {
                Some(value) => entry = Some(value),
                None => return usage(),
            },
            "--lock" => match args.next() {
                Some(value) => lock = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--store" => match args.next() {
                Some(value) => store = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--root-dir" => match args.next() {
                Some(value) => package_root = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--emit-tir" => match args.next() {
                Some(value) => emit_tir = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--emit-merged-source" => match args.next() {
                Some(value) => emit_merged_source = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--emit-module-tir" => match args.next() {
                Some(value) => emit_module_tir = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--emit-build-plan" => match args.next() {
                Some(value) => emit_plan = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--emit-build-plan-json" => match args.next() {
                Some(value) => emit_build_plan_json = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--emit-build-record" => match args.next() {
                Some(value) => emit_build_record = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--emit-module-objects" => match args.next() {
                Some(value) => emit_module_objects = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "--separate" => separate = true,
            "--diagnostics-json" => diagnostics_json = true,
            "--opt" => match args.next() {
                Some(value) => opt = value,
                None => return usage(),
            },
            "--host-bindings" => match args.next() {
                Some(value) => host_bindings = Some(PathBuf::from(value)),
                None => return usage(),
            },
            "-h" | "--help" => {
                println!("{}", USAGE);
                return 0;
            }
            other if other.starts_with('-') => {
                eprintln!("themis-build: unknown option {}", other);
                eprintln!("{}", USAGE);
                return 2;
            }
            other => {
                if source.is_some() {
                    eprintln!("themis-build: exactly one source path is allowed");
                    return 2;
                }
                source = Some(PathBuf::from(other));
            }
        }
    }
    if workspace.is_some() && (source.is_some() || tir.is_some()) {
        eprintln!("themis-build: --workspace is mutually exclusive with a source path and --tir");
        return 2;
    }
    if workspace.is_some() {
        if entry.is_some() && !workspace.is_some() {
            eprintln!("themis-build: --entry requires --workspace");
            return 2;
        }
    } else {
        if entry.is_some() {
            eprintln!("themis-build: --entry requires --workspace");
            return 2;
        }
        if check
            || emit_tir.is_some()
            || emit_merged_source.is_some()
            || emit_module_tir.is_some()
            || emit_build_plan_json.is_some()
            || emit_build_record.is_some()
            || emit_module_objects.is_some()
            || separate
            || emit_plan.is_some()
            || lock.is_some()
            || store.is_some()
            || package_root.is_some()
        {
            eprintln!("themis-build: --check, --separate, --emit-* and --emit-build-plan require --workspace");
            return 2;
        }
    }
    if emit_module_objects.is_some() && !separate {
        eprintln!("themis-build: --emit-module-objects requires --separate");
        return 2;
    }
    if emit_build_record.is_some() && check {
        eprintln!(
            "themis-build: --emit-build-record requires a build artifact and cannot be combined with --check"
        );
        return 2;
    }
    if source.is_some() && tir.is_some() {
        eprintln!("themis-build: source and --tir are mutually exclusive");
        return 2;
    }
    if workspace.is_none() {
        if source.is_none() && tir.is_none() {
            eprintln!("themis-build: a source file or --tir is required");
            eprintln!("{}", USAGE);
            return 2;
        }
        if output.is_none() {
            eprintln!("themis-build: -o <exe> is required");
            return 2;
        }
    } else if !check && output.is_none() {
        eprintln!("themis-build: -o <exe> is required unless --check is given");
        return 2;
    }
    let level = opt.trim_start_matches('-').to_string();
    if let Err(error) = verify_opt_level(&level) {
        eprintln!("themis-build: {}", error);
        return 1;
    }
    let host_bindings = match &host_bindings {
        Some(path) => match themis_llvm::host_bindings::load_host_bindings(path) {
            Ok(bindings) => bindings,
            Err(error) => {
                eprintln!("themis-build: {}", error);
                return 1;
            }
        },
        None => Vec::new(),
    };

    if let Some(workspace) = &workspace {
        let report_unit = entry
            .clone()
            .unwrap_or_else(|| workspace.to_string_lossy().into_owned());
        let admission_policy = AdmissionPolicy {
            memory_limit_bytes: effective.memory_limit_bytes,
            driver_reserve_bytes: effective.driver_reserve_bytes,
            jobs: effective.jobs,
        };
        let mut admission_failure_code: Option<&'static str> = None;
        let status = run_workspace(
            workspace,
            entry.as_deref(),
            check,
            output.as_deref(),
            lib,
            &level,
            emit_tir.as_deref(),
            emit_merged_source.as_deref(),
            emit_module_tir.as_deref(),
            emit_build_plan_json.as_deref(),
            emit_build_record.as_deref(),
            emit_module_objects.as_deref(),
            separate,
            emit_plan.as_deref(),
            host_bindings,
            diagnostics_json,
            admission_policy,
            &mut admission_failure_code,
            lock.as_deref(),
            store.as_deref(),
            package_root.as_deref(),
        );
        let primary_code = if status == 0 {
            None
        } else {
            Some(admission_failure_code.unwrap_or("BUILD-E-FAILED"))
        };
        if let Err(error) = compiler_resource::write_report_if_requested(
            cli.report.as_deref(),
            "themis-build",
            env!("CARGO_PKG_VERSION"),
            &cli.requested,
            effective,
            &computed.warnings,
            &report_unit,
            status,
            primary_code,
        ) {
            eprintln!("themis-build: {}", error.rendered());
            return error.exit_code;
        }
        return status;
    }

    let external_table = match &span_table {
        Some(path) => match std::fs::read(path)
            .ok()
            .and_then(|bytes| themis_tir::parse_json_strict(&bytes).ok())
        {
            Some(value) => Some(value),
            None => {
                eprintln!(
                    "themis-build: BUILD-E-INPUT: cannot read span table {}",
                    path.display()
                );
                return 1;
            }
        },
        None => None,
    };

    let (document, derived_table) = match (&source, &tir) {
        (Some(path), None) => {
            let root = source_root.unwrap_or_else(|| PathBuf::from("."));
            match load_source_document(path, &root, external_table.clone()) {
                Ok((document, table)) => (document, table),
                Err(error) => {
                    eprintln!("themis-build: {}", error);
                    return 1;
                }
            }
        }
        (None, Some(path)) => match load_tir_document(path) {
            Ok(document) => (document, external_table.clone()),
            Err(error) => {
                eprintln!("themis-build: {}", error);
                return 1;
            }
        },
        _ => return usage(),
    };

    let Some(output) = output else {
        eprintln!("themis-build: -o <exe> is required");
        return 2;
    };
    let report_unit = source
        .as_ref()
        .map(|path| path.to_string_lossy().into_owned())
        .or_else(|| tir.as_ref().map(|path| path.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "module".to_string());
    let request = BuildRequest {
        document,
        span_table: derived_table,
        output,
        driver_version: themis_llvm::PASS_VERSION.to_string(),
        host_bindings,
    };
    let result = if lib {
        build_library_with_opt(request, &level)
    } else {
        build_with_opt(request, &level)
    };
    match result {
        Ok(artifacts) => {
            if let Err(error) = compiler_resource::write_report_if_requested(
                cli.report.as_deref(),
                "themis-build",
                env!("CARGO_PKG_VERSION"),
                &cli.requested,
                effective,
                &computed.warnings,
                &report_unit,
                0,
                None,
            ) {
                eprintln!("themis-build: {}", error.rendered());
                return error.exit_code;
            }
            if lib {
                println!(
                    "themis-build: ok object={} provenance={} source_map={} span_table={}",
                    artifacts.object_path.display(),
                    artifacts.provenance_path.display(),
                    artifacts.source_map_path.display(),
                    artifacts.span_table_path.display()
                );
            } else {
                println!(
                    "themis-build: ok exe={} provenance={} source_map={} span_table={}",
                    artifacts.exe.display(),
                    artifacts.provenance_path.display(),
                    artifacts.source_map_path.display(),
                    artifacts.span_table_path.display()
                );
            }
            0
        }
        Err(error) => {
            eprintln!("themis-build: {}", error);
            let primary_code = Some(error.code.as_str());
            if let Err(report_error) = compiler_resource::write_report_if_requested(
                cli.report.as_deref(),
                "themis-build",
                env!("CARGO_PKG_VERSION"),
                &cli.requested,
                effective,
                &computed.warnings,
                &report_unit,
                1,
                primary_code,
            ) {
                eprintln!("themis-build: {}", report_error.rendered());
                return report_error.exit_code;
            }
            1
        }
    }
}

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

use themis_llvm::build::{
    build_library_with_opt, build_with_opt, load_source_document, load_tir_document,
    verify_opt_level, BuildRequest,
};

const USAGE: &str = "usage: themis-build [--lib] <source.themis> -o <exe|object.o> [--tir <tir.json>] [--span-table <json>] [--source-root <dir>] [--opt O0|O1|O2] [--host-bindings <FILE>]\n       themis-build --workspace <dir|themis.manifest.json> [--entry MODULE_ID] [--check] [-o <exe|object.o>] [--lib] [--emit-tir <json>] [--emit-merged-source <file>] [--emit-module-tir <dir>] [--emit-build-plan <txt>] [--emit-build-plan-json <file>] [--separate] [--emit-module-objects <dir>] [--diagnostics-json] [--opt O0|O1|O2] [--host-bindings <FILE>]";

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
    std::fs::write(path, contents).map_err(|error| format!("cannot write {}: {}", path.display(), error))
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
    emit_module_objects: Option<&Path>,
    separate: bool,
    emit_plan: Option<&Path>,
    host_bindings: Vec<themis_llvm::HostBinding>,
    diagnostics_json: bool,
) -> i32 {
    // `--check` without artifact emission uses the cheaper non-typed check.
    if check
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
    let result = themis_modules::lower_workspace(workspace, entry);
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
    if let Some(dir) = emit_module_tir {
        let Some(linked) = &result.linked else {
            eprintln!("themis-build: workspace lowering has no linked module graph");
            return 1;
        };
        let Some(merged) = &result.tir else {
            eprintln!("themis-build: workspace lowering has no merged TIR document");
            return 1;
        };
        match themis_modules::split_per_module_tir(linked, merged) {
            Ok(set) => {
                if let Err(error) = std::fs::create_dir_all(dir) {
                    eprintln!("themis-build: cannot create {}: {}", dir.display(), error);
                    return 1;
                }
                for module_id in &set.order {
                    if let Some(json) = set.json.get(module_id) {
                        let path = dir.join(format!("{}.tir.json", module_id));
                        // Per-module TIR files are canonical JCS bytes without
                        // a trailing newline so `tir-check --document` accepts
                        // them directly.
                        if let Err(error) = write_output(&path, json) {
                            eprintln!("themis-build: {}", error);
                            return 1;
                        }
                    }
                }
            }
            Err(diags) => {
                report_diagnostics(&diags);
                if diagnostics_json {
                    emit_json_result(
                        false,
                        result.entry_id.as_deref().unwrap_or(""),
                        &result.module_ids,
                        &diags,
                    );
                }
                eprintln!("error");
                return 1;
            }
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
            let mut text = themis_modules::build_plan_json(linked);
            text.push('\n');
            if let Err(error) = write_output(path, &text) {
                eprintln!("themis-build: {}", error);
                return 1;
            }
        }
    }
    let module_list = result.module_ids.join(",");
    let entry_id = result.entry_id.clone().unwrap_or_default();
    if separate {
        if lib {
            eprintln!("themis-build: --separate does not support --lib yet");
            return 2;
        }
        let Some(linked) = &result.linked else {
            eprintln!("themis-build: workspace lowering has no linked module graph");
            return 1;
        };
        let Some(merged) = &result.tir else {
            eprintln!("themis-build: workspace lowering has no merged TIR document");
            return 1;
        };
        let set = match themis_modules::split_per_module_tir(linked, merged) {
            Ok(set) => set,
            Err(diags) => {
                report_diagnostics(&diags);
                if diagnostics_json {
                    emit_json_result(false, &entry_id, &result.module_ids, &diags);
                }
                eprintln!("error");
                return 1;
            }
        };
        if let Err(diags) = themis_modules::verify_module_tir_set(linked, &set) {
            report_diagnostics(&diags);
            if diagnostics_json {
                emit_json_result(false, &entry_id, &result.module_ids, &diags);
            }
            eprintln!("error");
            return 1;
        }
        if check {
            if diagnostics_json {
                emit_json_result(true, &entry_id, &result.module_ids, &[]);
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
            match themis_llvm::build::build_module_object_with_opt(request, &level) {
                Ok(artifacts) => {
                    if module_id == &entry_id {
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
        let Some(entry_meta) = entry_meta else {
            eprintln!("themis-build: entry module `{}` produced no object metadata", entry_id);
            return 1;
        };
        return match themis_llvm::build::link_module_objects(&entry_meta, &objects, output, &level) {
            Ok(()) => {
                if temp_owned {
                    let _ = std::fs::remove_dir_all(&object_dir);
                }
                println!(
                    "themis-build: ok workspace entry={} modules={} separate=yes exe={}",
                    entry_id,
                    module_list,
                    output.display()
                );
                0
            }
            Err(error) => {
                eprintln!("themis-build: {}", error);
                1
            }
        };
    } else if check {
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

fn run() -> i32 {
    let mut source: Option<PathBuf> = None;
    let mut tir: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut span_table: Option<PathBuf> = None;
    let mut source_root: Option<PathBuf> = None;
    let mut host_bindings: Option<PathBuf> = None;
    let mut workspace: Option<PathBuf> = None;
    let mut entry: Option<String> = None;
    let mut emit_tir: Option<PathBuf> = None;
    let mut emit_merged_source: Option<PathBuf> = None;
    let mut emit_module_tir: Option<PathBuf> = None;
    let mut emit_build_plan_json: Option<PathBuf> = None;
    let mut emit_module_objects: Option<PathBuf> = None;
    let mut separate = false;
    let mut emit_plan: Option<PathBuf> = None;
    let mut check = false;
    let mut diagnostics_json = false;
    let mut lib = false;
    let mut opt = "O0".to_string();
    let mut args = std::env::args().skip(1);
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
            || emit_module_objects.is_some()
            || separate
            || emit_plan.is_some()
        {
            eprintln!("themis-build: --check, --separate, --emit-* and --emit-build-plan require --workspace");
            return 2;
        }
    }
    if emit_module_objects.is_some() && !separate {
        eprintln!("themis-build: --emit-module-objects requires --separate");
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
        return run_workspace(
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
            emit_module_objects.as_deref(),
            separate,
            emit_plan.as_deref(),
            host_bindings,
            diagnostics_json,
        );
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
            1
        }
    }
}

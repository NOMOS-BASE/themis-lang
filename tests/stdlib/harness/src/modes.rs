//! CLI modes and their JSON reports.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use themis_tir::{canonical_json, parse_json_strict, Value};

use crate::compose;
use crate::descriptor::{self, Descriptor};
use crate::escape;
use crate::launcher;
use crate::metadata::{self, ModuleMeta};
use crate::runtime_load;
use crate::specindex::{self, SpecIndex};
use crate::Check;

static WORK_COUNTER: AtomicU64 = AtomicU64::new(0);

struct Flags {
    values: BTreeMap<String, String>,
    bools: BTreeSet<String>,
}

impl Flags {
    fn get(&self, name: &str) -> Option<&String> {
        self.values.get(name)
    }

    fn has(&self, name: &str) -> bool {
        self.bools.contains(name)
    }
}

fn parse_flags(
    args: &[String],
    value_flags: &[&str],
    bool_flags: &[&str],
) -> Result<Flags, String> {
    let mut flags = Flags {
        values: BTreeMap::new(),
        bools: BTreeSet::new(),
    };
    let mut index = 0usize;
    while index < args.len() {
        let arg = &args[index];
        if value_flags.contains(&arg.as_str()) {
            let Some(value) = args.get(index + 1) else {
                return Err(format!("option {} requires a value", arg));
            };
            if value.starts_with("--") {
                return Err(format!("option {} requires a value", arg));
            }
            flags.values.insert(arg.clone(), value.clone());
            index += 2;
        } else if bool_flags.contains(&arg.as_str()) {
            flags.bools.insert(arg.clone());
            index += 1;
        } else {
            return Err(format!("unexpected argument `{}`", arg));
        }
    }
    Ok(flags)
}

pub fn usage_error(message: &str) -> i32 {
    eprintln!("stdlib-qa-harness: {}", message);
    eprintln!("{}", crate::USAGE);
    2
}

fn json_text(value: &Value) -> String {
    let bytes = canonical_json(value).expect("value is canonically serializable");
    String::from_utf8(bytes).expect("canonical JSON is UTF-8")
}

fn print_report(mode: &str, checks: &[Check], extra: BTreeMap<String, Value>) -> i32 {
    let ok = checks.iter().all(|check| check.ok);
    let mut map = BTreeMap::new();
    map.insert("mode".to_string(), Value::String(mode.to_string()));
    map.insert("ok".to_string(), Value::Bool(ok));
    map.insert(
        "checks".to_string(),
        Value::Array(checks.iter().map(Check::to_value).collect()),
    );
    for (key, value) in extra {
        map.insert(key, value);
    }
    println!("{}", json_text(&Value::Object(map)));
    if ok {
        0
    } else {
        1
    }
}

fn fail_report(mode: &str, name: &str, detail: impl Into<String>) -> i32 {
    let checks = vec![Check::new(name, false, detail)];
    print_report(mode, &checks, BTreeMap::new())
}

struct WorkDir {
    path: PathBuf,
    owned: bool,
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        if self.owned {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

fn prepare_work_dir(flag: Option<&String>) -> Result<WorkDir, String> {
    if let Some(path) = flag {
        let path = PathBuf::from(path);
        fs::create_dir_all(&path)
            .map_err(|error| format!("cannot create work dir {}: {}", path.display(), error))?;
        return Ok(WorkDir { path, owned: false });
    }
    let counter = WORK_COUNTER.fetch_add(1, Ordering::SeqCst);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "stdlib-qa-harness-{}-{}-{}",
        std::process::id(),
        nanos,
        counter
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path)
        .map_err(|error| format!("cannot create work dir {}: {}", path.display(), error))?;
    Ok(WorkDir { path, owned: true })
}

fn resolve_repo_root(flags: &Flags) -> Result<PathBuf, String> {
    let raw = match flags.get("--repo-root") {
        Some(value) => PathBuf::from(value),
        None => std::env::current_dir()
            .map_err(|error| format!("cannot determine current directory: {}", error))?,
    };
    fs::canonicalize(&raw)
        .map_err(|error| format!("cannot resolve repo root {}: {}", raw.display(), error))
}

fn resolve_host_bindings(flags: &Flags, repo_root: &Path) -> Option<PathBuf> {
    if let Some(path) = flags.get("--host-bindings") {
        return Some(PathBuf::from(path));
    }
    let default_path = repo_root.join("std/host-bindings.json");
    if default_path.is_file() {
        Some(default_path)
    } else {
        None
    }
}

fn read_repo_file(repo_root: &Path, relative: &str) -> Result<String, String> {
    let path = repo_root.join(relative);
    fs::read_to_string(&path).map_err(|error| format!("cannot read {}: {}", path.display(), error))
}

fn resolve_composed(
    descriptor: &Descriptor,
    repo_root: &Path,
    work_dir: &Path,
) -> Result<PathBuf, String> {
    let source = descriptor
        .source()
        .ok_or_else(|| "descriptor has no source".to_string())?;
    let text = if let Some(standalone) = source.get("standalone_source").and_then(Value::as_str) {
        read_repo_file(repo_root, standalone)?
    } else {
        let module_rel = source
            .get("module_source")
            .and_then(Value::as_str)
            .ok_or_else(|| "source.module_source missing".to_string())?;
        let driver_rel = source
            .get("driver")
            .and_then(Value::as_str)
            .ok_or_else(|| "source.driver missing".to_string())?;
        let module_text = read_repo_file(repo_root, module_rel)?;
        let driver_text = read_repo_file(repo_root, driver_rel)?;
        compose::compose_module(&module_text, &driver_text)?
    };
    let path = work_dir.join("composed.themis");
    fs::write(&path, text)
        .map_err(|error| format!("cannot write {}: {}", path.display(), error))?;
    Ok(path)
}

fn load_spec(flags: &Flags) -> Result<SpecIndex, String> {
    let path = flags
        .get("--spec-index")
        .ok_or_else(|| "missing required --spec-index".to_string())?;
    specindex::load_file(Path::new(path))
}

fn load_descriptor_argument(flags: &Flags, spec: &SpecIndex) -> Result<Descriptor, String> {
    let path = flags
        .get("--expected")
        .ok_or_else(|| "missing required --expected".to_string())?;
    descriptor::load_descriptor(Path::new(path), spec)
}

fn json_string_array(value: &Value, field: &str) -> Vec<String> {
    value
        .get(field)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(|text| text.to_string())
                .collect()
        })
        .unwrap_or_default()
}

pub fn run_self_check(args: &[String]) -> i32 {
    let flags = match parse_flags(args, &[], &[]) {
        Ok(flags) => flags,
        Err(error) => return usage_error(&error),
    };
    let _ = flags;
    let mut map = BTreeMap::new();
    map.insert("mode".to_string(), Value::String("self-check".to_string()));
    map.insert("ok".to_string(), Value::Bool(true));
    map.insert(
        "version".to_string(),
        Value::String(env!("CARGO_PKG_VERSION").to_string()),
    );
    map.insert(
        "crate".to_string(),
        Value::String("stdlib-qa-harness".to_string()),
    );
    println!("{}", json_text(&Value::Object(map)));
    0
}

pub fn run_meta(args: &[String]) -> i32 {
    let flags = match parse_flags(args, &["--object"], &["--json"]) {
        Ok(flags) => flags,
        Err(error) => return usage_error(&error),
    };
    let Some(object) = flags.get("--object") else {
        return usage_error("missing required --object");
    };
    let meta_check = metadata::verify_meta(Path::new(object));
    let mut extra = BTreeMap::new();
    if let Value::Object(map) = meta_check.data {
        for (key, value) in map {
            extra.insert(key, value);
        }
    }
    if flags.has("--json") {
        // Output is always JSON; the flag is accepted for compatibility.
    }
    print_report("meta", &meta_check.checks, extra)
}

fn load01_compare(meta: &ModuleMeta, expected: &Value, checks: &mut Vec<Check>) {
    let Some(module_meta) = expected.get("module_meta") else {
        checks.push(Check::new(
            "expected_module_meta",
            false,
            "expected.module_meta missing",
        ));
        return;
    };
    let expected_module_id = module_meta
        .get("module_id")
        .and_then(Value::as_str)
        .unwrap_or("");
    checks.push(Check::new(
        "module_id",
        meta.module_id == expected_module_id,
        format!(
            "metadata module_id `{}`, expected `{}`",
            meta.module_id, expected_module_id
        ),
    ));
    let expected_generation = module_meta
        .get("generation_id")
        .and_then(Value::as_str)
        .unwrap_or("");
    checks.push(Check::new(
        "generation_id",
        meta.generation_id == expected_generation,
        format!(
            "metadata generation_id `{}`, expected `{}`",
            meta.generation_id, expected_generation
        ),
    ));

    let expected_exports: Vec<Value> = module_meta
        .get("exports")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut export_errors = Vec::new();
    if expected_exports.len() != meta.exports.len() {
        export_errors.push(format!(
            "export count {} != expected {}",
            meta.exports.len(),
            expected_exports.len()
        ));
    }
    for (index, expected_export) in expected_exports.iter().enumerate() {
        let Some(actual) = meta.exports.get(index) else {
            continue;
        };
        let expected_name = expected_export
            .get("export_name")
            .and_then(Value::as_str)
            .unwrap_or("");
        let expected_symbol = expected_export
            .get("native_symbol")
            .and_then(Value::as_str)
            .unwrap_or("");
        let expected_visibility = expected_export
            .get("visibility")
            .and_then(Value::as_str)
            .unwrap_or("");
        if actual.export_name != expected_name {
            export_errors.push(format!(
                "export[{}].export_name `{}` != expected `{}`",
                index, actual.export_name, expected_name
            ));
        }
        if actual.kind == "fn" && actual.native_symbol != expected_symbol {
            export_errors.push(format!(
                "export[{}].native_symbol `{}` != expected `{}`",
                index, actual.native_symbol, expected_symbol
            ));
        }
        if actual.visibility != expected_visibility {
            export_errors.push(format!(
                "export[{}].visibility `{}` != expected `{}`",
                index, actual.visibility, expected_visibility
            ));
        }
    }
    checks.push(Check::new(
        "export_table",
        export_errors.is_empty(),
        if export_errors.is_empty() {
            format!("{} exports match descriptor order", meta.exports.len())
        } else {
            export_errors.join("; ")
        },
    ));

    themis_host_runtime::clear_module_registry_for_test();
    let init = themis_host_runtime::init_runtime(&meta.bytes);
    let looked_up = themis_host_runtime::module_meta_lookup(&meta.bytes);
    let round_trip_ok = init == 0
        && looked_up
            .as_ref()
            .map(|bytes| bytes.len() == meta.bytes.len() && bytes == &meta.bytes)
            .unwrap_or(false);
    checks.push(Check::new(
        "runtime_round_trip",
        round_trip_ok,
        format!(
            "init={} lookup_len={:?} meta_len={}",
            init,
            looked_up.as_ref().map(Vec::len),
            meta.bytes.len()
        ),
    ));
    let unknown = themis_host_runtime::module_meta_lookup(b"themis.unknown.key");
    checks.push(Check::new(
        "runtime_unknown_key",
        unknown.is_none(),
        format!(
            "unknown key lookup returned {:?}",
            unknown.as_ref().map(Vec::len)
        ),
    ));
}

fn descriptor_case_fail(mode: &str, checks: Vec<Check>, extra: BTreeMap<String, Value>) -> i32 {
    print_report(mode, &checks, extra)
}

pub fn run_load01(args: &[String]) -> i32 {
    let flags = match parse_flags(
        args,
        &["--expected", "--module-object", "--spec-index"],
        &[],
    ) {
        Ok(flags) => flags,
        Err(error) => return usage_error(&error),
    };
    if flags.get("--expected").is_none() {
        return usage_error("missing required --expected");
    }
    if flags.get("--module-object").is_none() {
        return usage_error("missing required --module-object");
    }
    if flags.get("--spec-index").is_none() {
        return usage_error("missing required --spec-index");
    }
    let spec = match load_spec(&flags) {
        Ok(spec) => spec,
        Err(error) => return fail_report("load01", "spec_index", error),
    };
    let descriptor = match load_descriptor_argument(&flags, &spec) {
        Ok(descriptor) => descriptor,
        Err(error) => return fail_report("load01", "descriptor", error),
    };
    if descriptor.kind() != "reloadable" || descriptor.case() != Some("load_01") {
        return fail_report(
            "load01",
            "descriptor_case",
            format!(
                "load01 requires kind reloadable and case load_01, got kind `{}` case {:?}",
                descriptor.kind(),
                descriptor.case()
            ),
        );
    }
    let object = flags.get("--module-object").expect("checked above");
    let meta_check = metadata::verify_meta(Path::new(object));
    let mut checks = meta_check.checks;
    if let Some(meta) = meta_check.meta.as_ref() {
        let before = checks.len();
        load01_compare(meta, descriptor.expected(), &mut checks);
        let _ = before;
    } else {
        checks.push(Check::new(
            "module_meta",
            false,
            "module metadata record unavailable",
        ));
    }
    let mut extra = BTreeMap::new();
    extra.insert(
        "fixture_id".to_string(),
        Value::String(descriptor.fixture_id().to_string()),
    );
    descriptor_case_fail("load01", checks, extra)
}

pub fn run_call(args: &[String]) -> i32 {
    let flags = match parse_flags(
        args,
        &[
            "--expected",
            "--repo-root",
            "--spec-index",
            "--themis-build",
            "--work-dir",
            "--host-bindings",
        ],
        &[],
    ) {
        Ok(flags) => flags,
        Err(error) => return usage_error(&error),
    };
    if flags.get("--expected").is_none() {
        return usage_error("missing required --expected");
    }
    if flags.get("--spec-index").is_none() {
        return usage_error("missing required --spec-index");
    }
    let spec = match load_spec(&flags) {
        Ok(spec) => spec,
        Err(error) => return fail_report("call", "spec_index", error),
    };
    let descriptor = match load_descriptor_argument(&flags, &spec) {
        Ok(descriptor) => descriptor,
        Err(error) => return fail_report("call", "descriptor", error),
    };
    if !matches!(descriptor.kind(), "positive" | "negative") || descriptor.phase() != "build" {
        return fail_report(
            "call",
            "descriptor_phase",
            format!(
                "call requires kind positive/negative and phase build, got kind `{}` phase `{}`",
                descriptor.kind(),
                descriptor.phase()
            ),
        );
    }
    let repo_root = match resolve_repo_root(&flags) {
        Ok(path) => path,
        Err(error) => return fail_report("call", "repo_root", error),
    };
    let host_bindings = resolve_host_bindings(&flags, &repo_root);
    let themis_build = match flags.get("--themis-build") {
        Some(path) => PathBuf::from(path),
        None => repo_root.join("compiler/target/release/themis-build"),
    };
    let work = match prepare_work_dir(flags.get("--work-dir")) {
        Ok(work) => work,
        Err(error) => return fail_report("call", "work_dir", error),
    };
    let composed = match resolve_composed(&descriptor, &repo_root, &work.path) {
        Ok(path) => path,
        Err(error) => return fail_report("call", "source", error),
    };
    let mut checks = Vec::new();
    let mut extra = BTreeMap::new();
    extra.insert(
        "fixture_id".to_string(),
        Value::String(descriptor.fixture_id().to_string()),
    );
    let _ = composed;

    let object_path = work.path.join("fixture.o");
    let mut build_command = Command::new(&themis_build);
    build_command
        .current_dir(&work.path)
        .arg("--lib")
        .arg("composed.themis")
        .arg("-o")
        .arg(&object_path)
        .arg("--source-root")
        .arg(&repo_root);
    if let Some(path) = host_bindings.as_ref() {
        build_command.arg("--host-bindings").arg(path);
    }
    let build_output = build_command.output();
    let build_ok = match build_output {
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let ok = output.status.success();
            checks.push(Check::new(
                "build",
                ok,
                if ok {
                    "themis-build --lib succeeded".to_string()
                } else {
                    format!("themis-build failed: {}", stderr)
                },
            ));
            ok
        }
        Err(error) => {
            checks.push(Check::new(
                "build",
                false,
                format!("cannot run {}: {}", themis_build.display(), error),
            ));
            false
        }
    };
    if !build_ok || !object_path.exists() {
        if build_ok {
            checks.push(Check::new(
                "object_exists",
                false,
                format!("{} missing", object_path.display()),
            ));
        }
        extra.insert(
            "object".to_string(),
            Value::String(object_path.to_string_lossy().to_string()),
        );
        return descriptor_case_fail("call", checks, extra);
    }
    checks.push(Check::new(
        "object_exists",
        true,
        object_path.to_string_lossy().to_string(),
    ));

    let meta_check = metadata::verify_meta(&object_path);
    checks.extend(meta_check.checks.iter().cloned());
    let Some(meta) = meta_check.meta else {
        extra.insert(
            "object".to_string(),
            Value::String(object_path.to_string_lossy().to_string()),
        );
        return descriptor_case_fail("call", checks, extra);
    };
    extra.insert(
        "module_id".to_string(),
        Value::String(meta.module_id.clone()),
    );
    checks.push(Check::new(
        "module_id_matches_descriptor",
        meta.module_id == descriptor.module_id(),
        format!(
            "metadata module_id `{}`, descriptor module_id `{}`",
            meta.module_id,
            descriptor.module_id()
        ),
    ));

    let entries: Vec<Value> = descriptor.entries().cloned().unwrap_or_default();
    let entry_allocator = descriptor.entry_allocator();
    for entry in &entries {
        let export_name = entry
            .get("export_name")
            .and_then(Value::as_str)
            .unwrap_or("");
        let found = meta
            .exports
            .iter()
            .find(|export| export.export_name == export_name);
        let ok = found
            .map(|export| {
                let signature_ok = if entry_allocator {
                    export.signature_params_len == Some(1)
                        && export.signature_param_kinds.len() == 1
                        && export.signature_param_kinds[0] == "allocator"
                        && export.signature_result_kind.as_deref() == Some("i64")
                } else {
                    export.signature_params_len == Some(0)
                        && export.signature_result_kind.as_deref() == Some("i64")
                };
                export.kind == "fn" && signature_ok
            })
            .unwrap_or(false);
        checks.push(Check::new(
            format!("entry_signature_{}", export_name),
            ok,
            match found {
                Some(export) => format!(
                    "kind={} params_len={:?} param_kinds={:?} result={:?} expected_shape={}",
                    export.kind,
                    export.signature_params_len,
                    export.signature_param_kinds,
                    export.signature_result_kind,
                    if entry_allocator {
                        "(allocator)->i64 (entry_allocator true)"
                    } else {
                        "()->i64 (entry_allocator false)"
                    }
                ),
                None => format!("export `{}` missing from metadata", export_name),
            },
        ));
    }

    let asm_path = work.path.join(format!("{}.s", meta.module_id));
    let asm_text = match fs::read_to_string(&asm_path) {
        Ok(text) => {
            checks.push(Check::new(
                "asm_sidecar",
                true,
                asm_path.to_string_lossy().to_string(),
            ));
            Some(text)
        }
        Err(error) => {
            checks.push(Check::new(
                "asm_sidecar",
                false,
                format!("cannot read {}: {}", asm_path.display(), error),
            ));
            None
        }
    };
    if let Some(asm_text) = asm_text.as_ref() {
        for entry in &entries {
            let export_name = entry
                .get("export_name")
                .and_then(Value::as_str)
                .unwrap_or("");
            let exercises = json_string_array(entry, "exercises");
            for exercise in &exercises {
                let check_name = format!("asm_call_{}_{}", export_name, exercise);
                match escape::export_symbol(&meta.module_id, exercise, "fn") {
                    Ok(derived) => {
                        let symbol = format!("_{}", derived);
                        let matched = asm_text.lines().find(|line| {
                            let mut tokens = line.split_whitespace();
                            let first = tokens.next();
                            let second = tokens.next();
                            matches!(first, Some("bl") | Some("b"))
                                && second == Some(symbol.as_str())
                        });
                        match matched {
                            Some(line) => checks.push(Check::new(
                                check_name,
                                true,
                                format!("matched asm line `{}`", line.trim()),
                            )),
                            None => checks.push(Check::new(
                                check_name,
                                false,
                                format!(
                                    "no `bl`/`b` call line to {} found in {}",
                                    symbol,
                                    asm_path.display()
                                ),
                            )),
                        }
                    }
                    Err(error) => checks.push(Check::new(
                        check_name,
                        false,
                        format!("cannot derive exercise symbol: {}", error),
                    )),
                }
            }
        }
    }

    let runtime_src = repo_root.join("compiler/crates/host-runtime/src/lib.rs");
    let archive_path = work.path.join("libthemis_host_runtime.a");
    let archive_ok = match launcher::build_host_runtime_archive(&archive_path, &runtime_src) {
        Ok(()) => {
            checks.push(Check::new(
                "host_runtime_archive",
                true,
                archive_path.to_string_lossy().to_string(),
            ));
            true
        }
        Err(error) => {
            checks.push(Check::new("host_runtime_archive", false, error));
            false
        }
    };

    let mut launcher_entries = Vec::new();
    let mut launcher_errors = Vec::new();
    for entry in &entries {
        let export_name = entry
            .get("export_name")
            .and_then(Value::as_str)
            .unwrap_or("");
        let native_symbol = meta
            .exports
            .iter()
            .find(|export| export.export_name == export_name)
            .map(|export| export.native_symbol.clone());
        let native_symbol = match native_symbol {
            Some(symbol) => symbol,
            None => match escape::export_symbol(&meta.module_id, export_name, "fn") {
                Ok(symbol) => symbol,
                Err(error) => {
                    launcher_errors.push(format!("{}: {}", export_name, error));
                    continue;
                }
            },
        };
        launcher_entries.push(launcher::Entry {
            native_symbol,
            export_name: export_name.to_string(),
            allocator_param: entry_allocator,
        });
    }
    checks.push(Check::new(
        "launcher_entries",
        launcher_errors.is_empty(),
        if launcher_errors.is_empty() {
            format!("{} entries", launcher_entries.len())
        } else {
            launcher_errors.join("; ")
        },
    ));
    let c_source = launcher::generate_launcher_c(&meta.bytes, &launcher_entries);
    let c_path = work.path.join("launcher.c");
    let launcher_bin = work.path.join("launcher");
    let write_ok = fs::write(&c_path, c_source).is_ok();
    let mut link_ok = false;
    if !write_ok {
        checks.push(Check::new(
            "launcher_source",
            false,
            format!("cannot write {}", c_path.display()),
        ));
    } else if archive_ok {
        match launcher::link_launcher(
            &work.path,
            &c_path,
            &object_path,
            &archive_path,
            &launcher_bin,
        ) {
            Ok(()) => {
                checks.push(Check::new(
                    "launcher_link",
                    true,
                    launcher_bin.to_string_lossy().to_string(),
                ));
                link_ok = true;
            }
            Err(error) => checks.push(Check::new("launcher_link", false, error)),
        }
    } else {
        checks.push(Check::new(
            "launcher_link",
            false,
            "skipped: host runtime archive missing",
        ));
    }
    if !link_ok {
        extra.insert(
            "object".to_string(),
            Value::String(object_path.to_string_lossy().to_string()),
        );
        extra.insert(
            "asm".to_string(),
            Value::String(asm_path.to_string_lossy().to_string()),
        );
        return descriptor_case_fail("call", checks, extra);
    }

    let observation = match launcher::run_with_timeout(&launcher_bin, &work.path, 10) {
        Ok(observation) => observation,
        Err(error) => {
            checks.push(Check::new("launch", false, error));
            extra.insert(
                "object".to_string(),
                Value::String(object_path.to_string_lossy().to_string()),
            );
            extra.insert(
                "asm".to_string(),
                Value::String(asm_path.to_string_lossy().to_string()),
            );
            return descriptor_case_fail("call", checks, extra);
        }
    };
    checks.push(Check::new(
        "launch",
        true,
        format!(
            "exited={} exit_code={:?} signal={:?} shell_status={}",
            observation.exited, observation.exit_code, observation.signal, observation.shell_status
        ),
    ));

    let trap = descriptor.trap();
    let expected_signal = descriptor.expected_signal();
    let mut returned_results: Vec<i64> = Vec::new();
    if let Some(trap) = trap {
        let signal_name = trap.get("signal").and_then(Value::as_str).unwrap_or("");
        let expected_signal = match signal_name {
            "SIGTRAP" => 5,
            "SIGABRT" => 6,
            _ => 0,
        };
        let record = trap.get("record").and_then(Value::as_str).unwrap_or("");
        checks.push(Check::new(
            "trap_signal",
            observation.signal == Some(expected_signal),
            format!(
                "observed signal {:?}, expected {} ({})",
                observation.signal, expected_signal, signal_name
            ),
        ));
        let shell_expected = 128 + expected_signal as i64;
        checks.push(Check::new(
            "trap_shell_status",
            observation.shell_status == shell_expected,
            format!(
                "shell_status {}, expected {}",
                observation.shell_status, shell_expected
            ),
        ));
        let mut exit_errors = Vec::new();
        for entry in &entries {
            let expected_exit = entry
                .get("expected_exit_status")
                .and_then(Value::as_i64)
                .unwrap_or(-1);
            if observation.shell_status != expected_exit {
                exit_errors.push(format!(
                    "shell_status {} != expected_exit_status {}",
                    observation.shell_status, expected_exit
                ));
            }
        }
        checks.push(Check::new(
            "trap_exit_status",
            exit_errors.is_empty(),
            if exit_errors.is_empty() {
                "shell status matches every entry expected_exit_status".to_string()
            } else {
                exit_errors.join("; ")
            },
        ));
        checks.push(Check::new(
            "trap_stdout_empty",
            observation.stdout.is_empty(),
            format!("stdout={:?}", observation.stdout),
        ));
        let expected_line = format!("themis-runtime-check: {}", record);
        let stderr_lines: Vec<&str> = observation.stderr.lines().collect();
        let found = stderr_lines.iter().any(|line| *line == expected_line);
        checks.push(Check::new(
            "trap_record_line",
            found,
            format!(
                "expected stderr line {:?}; observed stderr: {:?}",
                expected_line, observation.stderr
            ),
        ));
    } else if let Some(signal_name) = expected_signal {
        // Real process-terminating signal (WP-29 self-signal delivery): the
        // entry asks the host to deliver SIGTERM to its own process and the
        // process dies by that signal before the launcher prints a result.
        let expected_number = match signal_name {
            "SIGTERM" => 15,
            _ => 0,
        };
        let shell_expected = 128 + expected_number as i64;
        checks.push(Check::new(
            "expected_signal",
            observation.signal == Some(expected_number),
            format!(
                "observed signal {:?}, expected {} ({})",
                observation.signal, expected_number, signal_name
            ),
        ));
        checks.push(Check::new(
            "signal_shell_status",
            observation.shell_status == shell_expected,
            format!(
                "shell_status {}, expected {}",
                observation.shell_status, shell_expected
            ),
        ));
        let mut exit_errors = Vec::new();
        for entry in &entries {
            let expected_exit = entry
                .get("expected_exit_status")
                .and_then(Value::as_i64)
                .unwrap_or(-1);
            if observation.shell_status != expected_exit {
                exit_errors.push(format!(
                    "shell_status {} != expected_exit_status {}",
                    observation.shell_status, expected_exit
                ));
            }
        }
        checks.push(Check::new(
            "signal_exit_status",
            exit_errors.is_empty(),
            if exit_errors.is_empty() {
                "shell status matches every entry expected_exit_status".to_string()
            } else {
                exit_errors.join("; ")
            },
        ));
        checks.push(Check::new(
            "signal_stdout_empty",
            observation.stdout.is_empty(),
            format!("stdout={:?}", observation.stdout),
        ));
    } else {
        checks.push(Check::new(
            "not_signaled",
            observation.signal.is_none() && observation.exited,
            format!(
                "exited={} exit_code={:?} signal={:?}",
                observation.exited, observation.exit_code, observation.signal
            ),
        ));
        let mut exit_errors = Vec::new();
        for entry in &entries {
            let expected_exit = entry
                .get("expected_exit_status")
                .and_then(Value::as_i64)
                .unwrap_or(-1);
            if observation.exit_code.map(|code| code as i64) != Some(expected_exit) {
                exit_errors.push(format!(
                    "exit_code {:?} != expected_exit_status {}",
                    observation.exit_code, expected_exit
                ));
            }
        }
        checks.push(Check::new(
            "exit_status",
            exit_errors.is_empty(),
            if exit_errors.is_empty() {
                "exit code matches every entry expected_exit_status".to_string()
            } else {
                exit_errors.join("; ")
            },
        ));

        let mut stdout_lines: Vec<&str> = observation.stdout.split('\n').collect();
        if stdout_lines.last() == Some(&"") {
            stdout_lines.pop();
        }
        let expected_lines: Vec<String> = entries
            .iter()
            .map(|entry| {
                format!(
                    "themis-result: {}",
                    entry
                        .get("expected_result")
                        .and_then(Value::as_i64)
                        .unwrap_or(-1)
                )
            })
            .collect();
        let lines_match = stdout_lines.len() == expected_lines.len()
            && stdout_lines
                .iter()
                .zip(expected_lines.iter())
                .all(|(actual, expected)| *actual == expected.as_str());
        checks.push(Check::new(
            "stdout_results",
            lines_match,
            format!(
                "observed lines {:?}, expected {:?}",
                stdout_lines, expected_lines
            ),
        ));

        let mut value_errors = Vec::new();
        for (index, entry) in entries.iter().enumerate() {
            let expected_result = entry
                .get("expected_result")
                .and_then(Value::as_i64)
                .unwrap_or(-1);
            let Some(line) = stdout_lines.get(index) else {
                value_errors.push(format!("entry[{}]: missing result line", index));
                continue;
            };
            let parsed = line
                .strip_prefix("themis-result: ")
                .and_then(|text| text.trim().parse::<i64>().ok());
            match parsed {
                Some(value) => {
                    returned_results.push(value);
                    if value != expected_result {
                        value_errors.push(format!(
                            "entry[{}]: returned {} != expected {}",
                            index, value, expected_result
                        ));
                    }
                }
                None => value_errors.push(format!(
                    "entry[{}]: cannot parse result line `{}`",
                    index, line
                )),
            }
        }
        checks.push(Check::new(
            "returned_values",
            value_errors.is_empty(),
            if value_errors.is_empty() {
                "returned values match expected_result".to_string()
            } else {
                value_errors.join("; ")
            },
        ));
    }

    let stderr_lines: Vec<&str> = observation.stderr.lines().collect();
    let required_stderr = json_string_array(descriptor.expected(), "expected_stderr");
    let mut required_errors = Vec::new();
    for line in &required_stderr {
        if !stderr_lines.iter().any(|actual| *actual == line.as_str()) {
            required_errors.push(format!("missing required stderr line `{}`", line));
        }
    }
    checks.push(Check::new(
        "expected_stderr",
        required_errors.is_empty(),
        if required_errors.is_empty() {
            "all expected_stderr lines present".to_string()
        } else {
            format!(
                "{}; observed stderr: {:?}",
                required_errors.join("; "),
                observation.stderr
            )
        },
    ));

    let allowed_stderr = json_string_array(descriptor.expected(), "allowed_stderr");
    let trap_line = trap.map(|trap| {
        format!(
            "themis-runtime-check: {}",
            trap.get("record").and_then(Value::as_str).unwrap_or("")
        )
    });
    let mut stderr_errors = Vec::new();
    for line in &stderr_lines {
        if !line.starts_with("themis-runtime-check:") {
            continue;
        }
        let allowed = trap_line
            .as_ref()
            .map(|expected| expected == line)
            .unwrap_or(false)
            || allowed_stderr.iter().any(|entry| entry == line);
        if !allowed {
            stderr_errors.push(format!("unexpected runtime-check line `{}`", line));
        }
    }
    checks.push(Check::new(
        "runtime_check_stderr",
        stderr_errors.is_empty(),
        if stderr_errors.is_empty() {
            "no unexpected runtime-check stderr lines".to_string()
        } else {
            format!(
                "{}; observed stderr: {:?}",
                stderr_errors.join("; "),
                observation.stderr
            )
        },
    ));

    extra.insert(
        "object".to_string(),
        Value::String(object_path.to_string_lossy().to_string()),
    );
    extra.insert(
        "asm".to_string(),
        Value::String(asm_path.to_string_lossy().to_string()),
    );
    extra.insert(
        "stdout".to_string(),
        Value::String(observation.stdout.clone()),
    );
    extra.insert(
        "stderr".to_string(),
        Value::String(observation.stderr.clone()),
    );
    extra.insert(
        "shell_status".to_string(),
        Value::Int(observation.shell_status),
    );
    extra.insert(
        "result".to_string(),
        Value::Array(returned_results.into_iter().map(Value::Int).collect()),
    );
    descriptor_case_fail("call", checks, extra)
}

fn tokenize_codes(text: &str) -> Vec<String> {
    let mut codes = BTreeSet::new();
    for raw in
        text.split(|character: char| !(character.is_ascii_alphanumeric() || character == '-'))
    {
        if is_code_token(raw) {
            codes.insert(raw.to_string());
        }
    }
    codes.into_iter().collect()
}

fn is_code_token(token: &str) -> bool {
    let bytes = token.as_bytes();
    if bytes.len() < 3 || !bytes[0].is_ascii_uppercase() {
        return false;
    }
    let mut has_dash = false;
    for byte in bytes {
        if *byte == b'-' {
            has_dash = true;
        } else if !(byte.is_ascii_uppercase() || byte.is_ascii_digit()) {
            return false;
        }
    }
    has_dash
}

fn extract_typeck_codes(value: &Value) -> Vec<String> {
    let mut codes = BTreeSet::new();
    for code in json_string_array(value, "diagnostic_codes") {
        codes.insert(code);
    }
    if let Some(diagnostics) = value.get("diagnostics").and_then(Value::as_array) {
        for diagnostic in diagnostics {
            if let Some(code) = diagnostic.get("code").and_then(Value::as_str) {
                codes.insert(code.to_string());
            }
        }
    }
    codes.into_iter().collect()
}

fn extract_tir_verify_codes(value: &Value) -> Vec<String> {
    let mut codes = BTreeSet::new();
    if let Some(claims) = value.get("claims").and_then(Value::as_array) {
        for claim in claims {
            let verdict = claim.get("verdict").and_then(Value::as_str);
            if matches!(verdict, Some("failed") | Some("rejected")) {
                if let Some(rule_id) = claim.get("rule_id").and_then(Value::as_str) {
                    codes.insert(rule_id.to_string());
                }
            }
        }
    }
    codes.into_iter().collect()
}

pub fn run_check(args: &[String]) -> i32 {
    let flags = match parse_flags(
        args,
        &[
            "--expected",
            "--repo-root",
            "--spec-index",
            "--themis-check",
            "--tir-verify",
            "--themis-build",
            "--themis-lower",
            "--work-dir",
            "--host-bindings",
        ],
        &[],
    ) {
        Ok(flags) => flags,
        Err(error) => return usage_error(&error),
    };
    if flags.get("--expected").is_none() {
        return usage_error("missing required --expected");
    }
    if flags.get("--spec-index").is_none() {
        return usage_error("missing required --spec-index");
    }
    let spec = match load_spec(&flags) {
        Ok(spec) => spec,
        Err(error) => return fail_report("check", "spec_index", error),
    };
    let descriptor = match load_descriptor_argument(&flags, &spec) {
        Ok(descriptor) => descriptor,
        Err(error) => return fail_report("check", "descriptor", error),
    };
    if !matches!(descriptor.kind(), "capability" | "refusal") {
        return fail_report(
            "check",
            "descriptor_kind",
            format!(
                "check requires kind capability/refusal, got `{}`",
                descriptor.kind()
            ),
        );
    }
    let repo_root = match resolve_repo_root(&flags) {
        Ok(path) => path,
        Err(error) => return fail_report("check", "repo_root", error),
    };
    let host_bindings = resolve_host_bindings(&flags, &repo_root);
    let work = match prepare_work_dir(flags.get("--work-dir")) {
        Ok(work) => work,
        Err(error) => return fail_report("check", "work_dir", error),
    };
    if let Err(error) = resolve_composed(&descriptor, &repo_root, &work.path) {
        return fail_report("check", "source", error);
    }

    let expected = descriptor.expected();
    let tool = expected
        .get("tool")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let diagnostic_code = expected
        .get("diagnostic_code")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let forbidden_codes = json_string_array(expected, "forbidden_codes");
    let exit_status_nonzero = expected
        .get("exit_status_nonzero")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let mut checks = Vec::new();
    let mut codes: Vec<String> = Vec::new();
    let mut exit_nonzero = false;

    match tool.as_str() {
        "themis-check" => {
            let bin = match flags.get("--themis-check") {
                Some(path) => PathBuf::from(path),
                None => repo_root.join("compiler/target/release/themis-check"),
            };
            match Command::new(&bin)
                .arg("--json")
                .arg("--check")
                .arg(work.path.join("composed.themis"))
                .output()
            {
                Ok(output) => {
                    exit_nonzero = !output.status.success();
                    match parse_json_strict(&output.stdout) {
                        Ok(value) => {
                            codes = extract_typeck_codes(&value);
                            checks.push(Check::new(
                                "report_parse",
                                true,
                                format!("{} codes", codes.len()),
                            ));
                        }
                        Err(error) => checks.push(Check::new(
                            "report_parse",
                            false,
                            format!(
                                "cannot parse themis-check JSON: {}; stdout: {}",
                                error,
                                String::from_utf8_lossy(&output.stdout)
                            ),
                        )),
                    }
                }
                Err(error) => checks.push(Check::new(
                    "tool_spawn",
                    false,
                    format!("cannot run {}: {}", bin.display(), error),
                )),
            }
        }
        "tir-verify" => {
            let lower_bin = match flags.get("--themis-lower") {
                Some(path) => PathBuf::from(path),
                None => repo_root.join("compiler/target/release/themis-lower"),
            };
            let verify_bin = match flags.get("--tir-verify") {
                Some(path) => PathBuf::from(path),
                None => repo_root.join("compiler/target/release/tir-verify"),
            };
            match Command::new(&lower_bin)
                .arg("--json")
                .arg(work.path.join("composed.themis"))
                .output()
            {
                Ok(lower_output) => {
                    if !lower_output.status.success() {
                        exit_nonzero = true;
                        codes = tokenize_codes(&String::from_utf8_lossy(&lower_output.stderr));
                        checks.push(Check::new(
                            "lower_exit",
                            true,
                            format!("themis-lower rejected with codes {:?}", codes),
                        ));
                    } else {
                        let tir_path = work.path.join("composed.tir.json");
                        if let Err(error) = fs::write(&tir_path, &lower_output.stdout) {
                            checks.push(Check::new(
                                "lower_output",
                                false,
                                format!("cannot write {}: {}", tir_path.display(), error),
                            ));
                        } else {
                            checks.push(Check::new(
                                "lower_output",
                                true,
                                tir_path.to_string_lossy().to_string(),
                            ));
                            match Command::new(&verify_bin)
                                .arg("--json")
                                .arg(&tir_path)
                                .output()
                            {
                                Ok(output) => {
                                    exit_nonzero = !output.status.success();
                                    match parse_json_strict(&output.stdout) {
                                        Ok(value) => {
                                            codes = extract_tir_verify_codes(&value);
                                            checks.push(Check::new(
                                                "report_parse",
                                                true,
                                                format!("{} codes", codes.len()),
                                            ));
                                        }
                                        Err(error) => checks.push(Check::new(
                                            "report_parse",
                                            false,
                                            format!(
                                                "cannot parse tir-verify JSON: {}; stdout: {}",
                                                error,
                                                String::from_utf8_lossy(&output.stdout)
                                            ),
                                        )),
                                    }
                                }
                                Err(error) => checks.push(Check::new(
                                    "tool_spawn",
                                    false,
                                    format!("cannot run {}: {}", verify_bin.display(), error),
                                )),
                            }
                        }
                    }
                }
                Err(error) => checks.push(Check::new(
                    "tool_spawn",
                    false,
                    format!("cannot run {}: {}", lower_bin.display(), error),
                )),
            }
        }
        "themis-build" => {
            let bin = match flags.get("--themis-build") {
                Some(path) => PathBuf::from(path),
                None => repo_root.join("compiler/target/release/themis-build"),
            };
            let object_path = work.path.join("check.o");
            let mut build_command = Command::new(&bin);
            build_command
                .current_dir(&work.path)
                .arg("--lib")
                .arg("composed.themis")
                .arg("-o")
                .arg(&object_path)
                .arg("--source-root")
                .arg(&repo_root);
            if let Some(path) = host_bindings.as_ref() {
                build_command.arg("--host-bindings").arg(path);
            }
            match build_command.output() {
                Ok(output) => {
                    exit_nonzero = !output.status.success();
                    codes = tokenize_codes(&String::from_utf8_lossy(&output.stderr));
                    checks.push(Check::new(
                        "tool_output",
                        true,
                        format!("{} codes from stderr", codes.len()),
                    ));
                }
                Err(error) => checks.push(Check::new(
                    "tool_spawn",
                    false,
                    format!("cannot run {}: {}", bin.display(), error),
                )),
            }
        }
        other => checks.push(Check::new(
            "tool",
            false,
            format!("unsupported check tool `{}`", other),
        )),
    }

    checks.push(Check::new(
        "exit_status_nonzero",
        exit_nonzero && exit_status_nonzero,
        format!(
            "observed exit_nonzero={} expected exit_status_nonzero={}",
            exit_nonzero, exit_status_nonzero
        ),
    ));
    let has_code = codes.iter().any(|code| *code == diagnostic_code);
    checks.push(Check::new(
        "diagnostic_code",
        has_code,
        format!("expected `{}`, observed codes {:?}", diagnostic_code, codes),
    ));
    let mut forbidden_errors = Vec::new();
    for forbidden in &forbidden_codes {
        if codes.iter().any(|code| code == forbidden) {
            forbidden_errors.push(format!("forbidden code `{}` present", forbidden));
        }
    }
    checks.push(Check::new(
        "forbidden_codes",
        forbidden_errors.is_empty(),
        if forbidden_errors.is_empty() {
            "no forbidden codes present".to_string()
        } else {
            forbidden_errors.join("; ")
        },
    ));

    let mut extra = BTreeMap::new();
    extra.insert(
        "fixture_id".to_string(),
        Value::String(descriptor.fixture_id().to_string()),
    );
    extra.insert(
        "module_id".to_string(),
        Value::String(descriptor.module_id().to_string()),
    );
    extra.insert("tool".to_string(), Value::String(tool));
    extra.insert(
        "diagnostic_code".to_string(),
        Value::String(diagnostic_code),
    );
    extra.insert(
        "codes".to_string(),
        Value::Array(codes.into_iter().map(Value::String).collect()),
    );
    extra.insert("exit_nonzero".to_string(), Value::Bool(exit_nonzero));
    descriptor_case_fail("check", checks, extra)
}

pub fn run_load(args: &[String]) -> i32 {
    let flags = match parse_flags(
        args,
        &[
            "--expected",
            "--module-object",
            "--spec-index",
            "--tir",
            "--work-dir",
        ],
        &[],
    ) {
        Ok(flags) => flags,
        Err(error) => return usage_error(&error),
    };
    if flags.get("--expected").is_none() {
        return usage_error("missing required --expected");
    }
    if flags.get("--module-object").is_none() {
        return usage_error("missing required --module-object");
    }
    if flags.get("--spec-index").is_none() {
        return usage_error("missing required --spec-index");
    }
    let spec = match load_spec(&flags) {
        Ok(spec) => spec,
        Err(error) => return fail_report("load", "spec_index", error),
    };
    let real_tir: Option<Value> = match flags.get("--tir") {
        Some(path) => match fs::read(path) {
            Ok(bytes) => match parse_json_strict(&bytes) {
                Ok(document) => Some(document),
                Err(error) => {
                    return fail_report(
                        "load",
                        "tir_document",
                        format!("cannot parse compiled TIR {}: {}", path, error),
                    )
                }
            },
            Err(error) => {
                return fail_report(
                    "load",
                    "tir_document",
                    format!("cannot read compiled TIR {}: {}", path, error),
                )
            }
        },
        None => None,
    };
    let descriptor = match load_descriptor_argument(&flags, &spec) {
        Ok(descriptor) => descriptor,
        Err(error) => return fail_report("load", "descriptor", error),
    };
    if descriptor.kind() != "reloadable" {
        return fail_report(
            "load",
            "descriptor_kind",
            format!("load requires kind reloadable, got `{}`", descriptor.kind()),
        );
    }
    let Some(case) = descriptor.case() else {
        return fail_report("load", "descriptor_case", "descriptor missing case");
    };
    if case == "load_05" {
        return fail_report(
            "load",
            "descriptor_case",
            "load_05 is executed by the load05 mode, not the load mode",
        );
    }
    let object = flags.get("--module-object").expect("checked above");
    let meta_check = metadata::verify_meta(Path::new(object));
    let mut checks = meta_check.checks;
    let mut extra = BTreeMap::new();
    extra.insert(
        "fixture_id".to_string(),
        Value::String(descriptor.fixture_id().to_string()),
    );

    match case {
        "load_01" => {
            if let Some(meta) = meta_check.meta.as_ref() {
                load01_compare(meta, descriptor.expected(), &mut checks);
            } else {
                checks.push(Check::new(
                    "module_meta",
                    false,
                    "module metadata record unavailable",
                ));
            }
        }
        "load_02" | "load_03" | "load_04" => {
            if let Some(meta) = meta_check.meta.as_ref() {
                let scenario_checks = runtime_load::run_load_case(
                    meta,
                    descriptor.expected(),
                    case,
                    real_tir.as_ref(),
                );
                checks.extend(scenario_checks);
            } else {
                checks.push(Check::new(
                    "runtime_projection",
                    false,
                    "module metadata record unavailable",
                ));
            }
        }
        other => checks.push(Check::new(
            "descriptor_case",
            false,
            format!("unsupported reloadable case `{}`", other),
        )),
    }
    descriptor_case_fail("load", checks, extra)
}

fn resolve_document(case_dir: &Path, rel: &str) -> PathBuf {
    if Path::new(rel).is_absolute() {
        PathBuf::from(rel)
    } else {
        case_dir.join(rel)
    }
}

fn run_pair_report(verify_bin: &Path, doc_a: &Path, doc_b: &Path) -> Result<(i32, Value), String> {
    let output = Command::new(verify_bin)
        .arg("--pair")
        .arg(doc_a)
        .arg(doc_b)
        .output()
        .map_err(|error| format!("cannot run {}: {}", verify_bin.display(), error))?;
    let value = parse_json_strict(&output.stdout).map_err(|error| {
        format!(
            "cannot parse tir-verify JSON: {}; stdout: {}",
            error,
            String::from_utf8_lossy(&output.stdout)
        )
    })?;
    Ok((output.status.code().unwrap_or(-1), value))
}

fn pair_check_name(label: &str, base: &str) -> String {
    if label.is_empty() {
        base.to_string()
    } else {
        format!("{}_{}", label, base)
    }
}

fn check_document_pair(
    verify_bin: &Path,
    label: &str,
    doc_a: &Path,
    doc_b: &Path,
    checks: &mut Vec<Check>,
) -> Option<(i32, Value)> {
    for (base, doc) in [("document_a_exists", doc_a), ("document_b_exists", doc_b)] {
        checks.push(Check::new(
            pair_check_name(label, base),
            doc.exists(),
            doc.to_string_lossy().to_string(),
        ));
    }
    match run_pair_report(verify_bin, doc_a, doc_b) {
        Ok((code, report)) => {
            checks.push(Check::new(
                pair_check_name(label, "tool_run"),
                true,
                format!("exit code {}", code),
            ));
            checks.push(Check::new(
                pair_check_name(label, "report_parse"),
                true,
                "tir-verify JSON report parsed",
            ));
            Some((code, report))
        }
        Err(error) => {
            checks.push(Check::new(
                pair_check_name(label, "tool_run"),
                false,
                error.clone(),
            ));
            checks.push(Check::new(
                pair_check_name(label, "report_parse"),
                false,
                error,
            ));
            None
        }
    }
}

pub fn run_load05(args: &[String]) -> i32 {
    let flags = match parse_flags(
        args,
        &["--expected", "--repo-root", "--tir-verify", "--spec-index"],
        &[],
    ) {
        Ok(flags) => flags,
        Err(error) => return usage_error(&error),
    };
    let Some(expected_path) = flags.get("--expected") else {
        return usage_error("missing required --expected");
    };
    let Some(repo_root) = flags.get("--repo-root") else {
        return usage_error("missing required --repo-root");
    };
    let spec = match flags.get("--spec-index") {
        Some(path) => match specindex::load_file(Path::new(path)) {
            Ok(spec) => Some(spec),
            Err(error) => return fail_report("load05", "spec_index", error),
        },
        None => None,
    };
    let descriptor = match descriptor::load_descriptor_with_optional_spec(
        Path::new(expected_path),
        spec.as_ref(),
    ) {
        Ok(descriptor) => descriptor,
        Err(error) => return fail_report("load05", "descriptor", error),
    };
    if descriptor.kind() != "reloadable" {
        return fail_report(
            "load05",
            "descriptor_kind",
            format!(
                "load05 requires kind reloadable, got `{}`",
                descriptor.kind()
            ),
        );
    }
    if descriptor.case() != Some("load_05") {
        return fail_report(
            "load05",
            "descriptor_case",
            format!("load05 requires case load_05, got {:?}", descriptor.case()),
        );
    }
    let expected = descriptor.expected();
    let diagnostic_code = expected
        .get("diagnostic_code")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let change_class = expected
        .get("change_class")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let tool = expected
        .get("tool")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let verify_bin = match flags.get("--tir-verify") {
        Some(path) => PathBuf::from(path),
        None => PathBuf::from(repo_root).join("compiler/target/release/tir-verify"),
    };
    let expected_file = Path::new(expected_path);
    let case_dir = expected_file.parent().unwrap_or_else(|| Path::new("."));
    let documents = json_string_array(expected, "documents");

    let mut checks = Vec::new();
    let expected_pair = if documents.len() == 2 {
        let doc_a = resolve_document(case_dir, &documents[0]);
        let doc_b = resolve_document(case_dir, &documents[1]);
        check_document_pair(&verify_bin, "", &doc_a, &doc_b, &mut checks)
    } else {
        checks.push(Check::new(
            "documents",
            false,
            format!(
                "expected.documents must have 2 entries, got {}",
                documents.len()
            ),
        ));
        None
    };

    let mut verifier_exit_code = -1i64;
    let mut exit_nonzero = false;
    match expected_pair {
        Some((code, report)) => {
            verifier_exit_code = code as i64;
            exit_nonzero = code != 0;
            checks.push(Check::new(
                "exit_nonzero",
                exit_nonzero,
                format!("tir-verify exit code {}", code),
            ));
            let verdict = report.get("verdict").and_then(Value::as_str);
            checks.push(Check::new(
                "verdict_rejected",
                verdict == Some("rejected"),
                format!("report verdict {:?}", verdict),
            ));
            let code_value = report.get("code").and_then(Value::as_str);
            checks.push(Check::new(
                "code_matches",
                code_value == Some(diagnostic_code.as_str()),
                format!(
                    "report code {:?}, expected `{}`",
                    code_value, diagnostic_code
                ),
            ));
            let class_value = report.get("change_class").and_then(Value::as_str);
            checks.push(Check::new(
                "change_class_matches",
                class_value == Some(change_class.as_str()),
                format!(
                    "report change_class {:?}, expected `{}`",
                    class_value, change_class
                ),
            ));
            let classes = report
                .get("changed_classes")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .any(|item| item.as_str() == Some(change_class.as_str()))
                })
                .unwrap_or(false);
            checks.push(Check::new(
                "changed_classes_contains",
                classes,
                format!("report changed_classes {:?}", report.get("changed_classes")),
            ));
        }
        None => {
            for name in [
                "exit_nonzero",
                "verdict_rejected",
                "code_matches",
                "change_class_matches",
                "changed_classes_contains",
            ] {
                checks.push(Check::new(name, false, "expected pair was not evaluated"));
            }
        }
    }

    let control = expected.get("control");
    let control_documents = control.map(|c| json_string_array(c, "documents"));
    let mut control_exit_code = -1i64;
    let mut control_verdict = String::new();
    match control_documents.as_deref() {
        Some([doc_a, doc_b]) => {
            let doc_a = resolve_document(case_dir, doc_a);
            let doc_b = resolve_document(case_dir, doc_b);
            match check_document_pair(&verify_bin, "control", &doc_a, &doc_b, &mut checks) {
                Some((code, report)) => {
                    control_exit_code = code as i64;
                    control_verdict = report
                        .get("verdict")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    checks.push(Check::new(
                        "control_exit_zero",
                        code == 0,
                        format!("tir-verify exit code {}", code),
                    ));
                    checks.push(Check::new(
                        "control_verdict_allowed",
                        control_verdict == "allowed",
                        format!("report verdict {:?}", report.get("verdict")),
                    ));
                    checks.push(Check::new(
                        "control_code_null",
                        matches!(report.get("code"), Some(Value::Null)),
                        format!("report code {:?}", report.get("code")),
                    ));
                    checks.push(Check::new(
                        "control_change_class_null",
                        matches!(report.get("change_class"), Some(Value::Null)),
                        format!("report change_class {:?}", report.get("change_class")),
                    ));
                }
                None => {
                    for name in [
                        "control_exit_zero",
                        "control_verdict_allowed",
                        "control_code_null",
                        "control_change_class_null",
                    ] {
                        checks.push(Check::new(name, false, "control pair was not evaluated"));
                    }
                }
            }
        }
        _ => {
            checks.push(Check::new(
                "control_documents",
                false,
                "expected.control.documents must have 2 entries",
            ));
        }
    }

    let mut extra = BTreeMap::new();
    extra.insert(
        "fixture_id".to_string(),
        Value::String(descriptor.fixture_id().to_string()),
    );
    extra.insert(
        "module_id".to_string(),
        Value::String(descriptor.module_id().to_string()),
    );
    extra.insert("tool".to_string(), Value::String(tool));
    extra.insert(
        "diagnostic_code".to_string(),
        Value::String(diagnostic_code),
    );
    extra.insert("change_class".to_string(), Value::String(change_class));
    extra.insert("exit_nonzero".to_string(), Value::Bool(exit_nonzero));
    extra.insert(
        "control_verdict".to_string(),
        Value::String(control_verdict),
    );
    extra.insert(
        "verifier_exit_code".to_string(),
        Value::Int(verifier_exit_code),
    );
    extra.insert(
        "control_exit_code".to_string(),
        Value::Int(control_exit_code),
    );
    descriptor_case_fail("load05", checks, extra)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_uppercase_codes() {
        let text = "themis-build: BUILD-E-LOWER: line 3:9: TYP-RETURN-MISMATCH: expected";
        let codes = tokenize_codes(text);
        assert!(codes.contains(&"BUILD-E-LOWER".to_string()));
        assert!(codes.contains(&"TYP-RETURN-MISMATCH".to_string()));
        assert!(!codes.iter().any(|code| code.contains("line")));
    }

    #[test]
    fn flag_parser_rejects_missing_value() {
        let args = vec!["--object".to_string()];
        assert!(parse_flags(&args, &["--object"], &[]).is_err());
    }

    fn export_meta(export_name: &str, native_symbol: &str, visibility: &str) -> Value {
        let mut map = BTreeMap::new();
        map.insert(
            "export_name".to_string(),
            Value::String(export_name.to_string()),
        );
        map.insert(
            "native_symbol".to_string(),
            Value::String(native_symbol.to_string()),
        );
        map.insert(
            "visibility".to_string(),
            Value::String(visibility.to_string()),
        );
        Value::Object(map)
    }

    fn load01_meta() -> ModuleMeta {
        ModuleMeta {
            bytes: b"{}".to_vec(),
            value: Value::Object(BTreeMap::new()),
            module_id: "std.fs.file".to_string(),
            generation_id: "1".to_string(),
            exports: vec![
                crate::metadata::ExportInfo {
                    export_name: "filesystem_cap".to_string(),
                    kind: "capability".to_string(),
                    native_symbol: String::new(),
                    visibility: "none".to_string(),
                    signature_result_kind: None,
                    signature_params_len: None,
                    signature_param_kinds: Vec::new(),
                },
                crate::metadata::ExportInfo {
                    export_name: "fixture_check".to_string(),
                    kind: "fn".to_string(),
                    native_symbol: "themis_std_x2efs_x2efile__fixture_x5fcheck".to_string(),
                    visibility: "global".to_string(),
                    signature_result_kind: Some("i64".to_string()),
                    signature_params_len: Some(0),
                    signature_param_kinds: Vec::new(),
                },
            ],
        }
    }

    fn load01_expected(fn_symbol: &str) -> Value {
        let mut expected_meta = BTreeMap::new();
        expected_meta.insert(
            "module_id".to_string(),
            Value::String("std.fs.file".to_string()),
        );
        expected_meta.insert("generation_id".to_string(), Value::String("1".to_string()));
        expected_meta.insert(
            "exports".to_string(),
            Value::Array(vec![
                export_meta("filesystem_cap", "", "none"),
                export_meta("fixture_check", fn_symbol, "global"),
            ]),
        );
        let mut expected = BTreeMap::new();
        expected.insert("module_meta".to_string(), Value::Object(expected_meta));
        Value::Object(expected)
    }

    #[test]
    fn load01_compare_skips_native_symbol_for_capability_export() {
        let mut checks = Vec::new();
        load01_compare(
            &load01_meta(),
            &load01_expected("themis_std_x2efs_x2efile__fixture_x5fcheck"),
            &mut checks,
        );
        let export_table = checks
            .iter()
            .find(|check| check.name == "export_table")
            .expect("export_table check");
        assert!(export_table.ok, "detail={}", export_table.detail);

        let mut wrong_checks = Vec::new();
        load01_compare(
            &load01_meta(),
            &load01_expected("themis_std_x2efs_x2efile__wrong"),
            &mut wrong_checks,
        );
        let wrong_table = wrong_checks
            .iter()
            .find(|check| check.name == "export_table")
            .expect("export_table check");
        assert!(!wrong_table.ok);
        assert!(wrong_table.detail.contains("native_symbol"));
    }
}

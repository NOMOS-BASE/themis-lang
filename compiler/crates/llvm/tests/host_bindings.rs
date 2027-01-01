#![cfg(target_os = "macos")]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use themis_tir::Value;

use themis_llvm::host_bindings::{
    parse_host_bindings, stdlib_module_ids, HostType, BINDINGS_ABI_ARTIFACT_VERSION,
    BINDINGS_SCHEMA, BINDINGS_SCHEMA_VERSION,
};
use themis_llvm::HOST_SYMBOLS;

const BUILD_BIN: &str = env!("CARGO_BIN_EXE_themis-build");
const LLC_BIN: &str = env!("CARGO_BIN_EXE_themis-llc");

const FIXTURE: &str = "module m id \"std.time.clock\" generation 1 aliasing tree_borrows do\n  export version 1 fn themis_main () -> Int effects none do\n    ret monotonic_ns()\n  end\n  fn monotonic_ns () -> Int effects none do\n    ret 7\n  end\nend\n";

const LOCAL_SYMBOL: &str = "themis_fn_std_x2etime_x2eclock__std_x2etime_x2eclock_x2ffn_x231";

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TmpDir {
    path: PathBuf,
}

impl TmpDir {
    fn new(label: &str) -> TmpDir {
        let n = TMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "themis-host-bindings-{}-{}-{}",
            label,
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        TmpDir { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TmpDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn manifest(bindings: &str) -> String {
    format!(
        "{{\n  \"schema\": \"themis.host_bindings\",\n  \"schema_version\": \"0.0.2\",\n  \"abi_artifact_version\": \"0.5.0\",\n  \"bindings\": [{}]\n}}\n",
        bindings
    )
}

fn binding(
    module_id: &str,
    function: &str,
    host_symbol: &str,
    params: &str,
    result: &str,
) -> String {
    format!(
        "{{\"module_id\":\"{}\",\"function\":\"{}\",\"host_symbol\":\"{}\",\"signature\":{{\"params\":[{}],\"result\":\"{}\"}}}}",
        module_id, function, host_symbol, params, result
    )
}

fn write_file(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, text).unwrap();
    path
}

fn run_build(source: &Path, exe: &Path, root: &Path, manifest_path: Option<&Path>) -> Output {
    let mut command = Command::new(BUILD_BIN);
    command
        .arg(source)
        .arg("-o")
        .arg(exe)
        .arg("--source-root")
        .arg(root);
    if let Some(manifest_path) = manifest_path {
        command.arg("--host-bindings").arg(manifest_path);
    }
    command.output().expect("run themis-build")
}

fn fixture_dir(label: &str) -> (TmpDir, PathBuf, PathBuf) {
    let dir = TmpDir::new(label);
    let source = write_file(dir.path(), "main.themis", FIXTURE);
    let exe = dir.path().join("app");
    (dir, source, exe)
}

fn read_assembly(dir: &Path) -> String {
    fs::read_to_string(dir.join("std.time.clock.s")).expect("read module assembly")
}

#[test]
fn bound_call_lowers_to_host_symbol_and_runs() {
    let (dir, source, exe) = fixture_dir("bound");
    let manifest_path = write_file(
        dir.path(),
        "bindings.json",
        &manifest(&binding(
            "std.time.clock",
            "monotonic_ns",
            "themis_rt_clock_monotonic",
            "",
            "i64",
        )),
    );
    let output = run_build(&source, &exe, dir.path(), Some(&manifest_path));
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(exe.exists());
    let run = Command::new(&exe).output().expect("run executable");
    assert!(
        run.status.code().is_some(),
        "exited by signal: {:?}",
        run.status
    );
    let asm = read_assembly(dir.path());
    assert!(asm.contains("bl\t_themis_rt_clock_monotonic"), "{asm}");
    assert!(
        !asm.contains(&format!("bl\t_{LOCAL_SYMBOL}")),
        "bound call still targets local symbol:\n{asm}"
    );
    let ir = fs::read_to_string(format!("{}.ll", exe.display())).expect("read ll");
    assert!(
        ir.contains("declare i64 @themis_rt_clock_monotonic()"),
        "{ir}"
    );
    assert!(ir.contains("call i64 @themis_rt_clock_monotonic()"), "{ir}");
}

#[test]
fn library_module_binds_new_module_meta_symbols() {
    let dir = TmpDir::new("meta-lib");
    let source = write_file(
        dir.path(),
        "introspect.themis",
        "module m id \"std.test.introspect\" generation 1 aliasing tree_borrows do\n  export version 1 fn meta_self (out_ptr: Int, out_cap: Int) -> Int effects none do\n    ret self_meta(out_ptr, out_cap)\n  end\n  fn self_meta (out_ptr: Int, out_cap: Int) -> Int effects none do\n    ret 0\n  end\n  export version 1 fn meta_value (field: Int) -> Int effects none do\n    ret meta_field(field)\n  end\n  fn meta_field (field: Int) -> Int effects none do\n    ret 0\n  end\nend\n",
    );
    let out = dir.path().join("introspect.o");
    let manifest_path = write_file(
        dir.path(),
        "bindings.json",
        &manifest(&format!(
            "{},{}",
            binding(
                "std.test.introspect",
                "self_meta",
                "themis_rt_module_meta_self",
                "\"i64\",\"i64\"",
                "i64",
            ),
            binding(
                "std.test.introspect",
                "meta_field",
                "themis_rt_module_meta_value",
                "\"i64\"",
                "i64",
            ),
        )),
    );
    let output = Command::new(BUILD_BIN)
        .arg("--lib")
        .arg(&source)
        .arg("-o")
        .arg(&out)
        .arg("--source-root")
        .arg(dir.path())
        .arg("--host-bindings")
        .arg(&manifest_path)
        .output()
        .expect("run themis-build");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let asm =
        fs::read_to_string(dir.path().join("std.test.introspect.s")).expect("read module assembly");
    assert!(asm.contains("bl\t_themis_rt_module_meta_self"), "{asm}");
    assert!(asm.contains("bl\t_themis_rt_module_meta_value"), "{asm}");
    let ir = fs::read_to_string(format!("{}.ll", out.display())).expect("read ll");
    assert!(
        ir.contains("declare i64 @themis_rt_module_meta_self(i64, i64)"),
        "{ir}"
    );
    assert!(
        ir.contains("declare i64 @themis_rt_module_meta_value(i64)"),
        "{ir}"
    );
}

#[test]
fn without_flag_call_stays_local() {
    let (dir, source, exe) = fixture_dir("local");
    let output = run_build(&source, &exe, dir.path(), None);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let run = Command::new(&exe).output().expect("run executable");
    assert_eq!(run.status.code(), Some(7));
    let asm = read_assembly(dir.path());
    assert!(asm.contains(&format!("bl\t_{LOCAL_SYMBOL}")), "{asm}");
    assert!(!asm.contains("_themis_rt_clock_monotonic"), "{asm}");
    let ir = fs::read_to_string(format!("{}.ll", exe.display())).expect("read ll");
    assert!(!ir.contains("@themis_rt_clock_monotonic"), "{ir}");
}

#[test]
fn unknown_host_symbol_rejected() {
    let (dir, source, exe) = fixture_dir("unknown-symbol");
    let manifest_path = write_file(
        dir.path(),
        "bindings.json",
        &manifest(&binding(
            "std.time.clock",
            "monotonic_ns",
            "themis_rt_no_such_symbol",
            "",
            "i64",
        )),
    );
    let output = run_build(&source, &exe, dir.path(), Some(&manifest_path));
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("LLVM-E-BINDINGS-SYMBOL"), "{stderr}");
}

#[test]
fn duplicate_binding_rejected() {
    let (dir, source, exe) = fixture_dir("duplicate");
    let entry = binding(
        "std.time.clock",
        "monotonic_ns",
        "themis_rt_clock_monotonic",
        "",
        "i64",
    );
    let manifest_path = write_file(
        dir.path(),
        "bindings.json",
        &manifest(&format!("{},{}", entry, entry)),
    );
    let output = run_build(&source, &exe, dir.path(), Some(&manifest_path));
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("LLVM-E-BINDINGS-DUPLICATE"), "{stderr}");
}

#[test]
fn signature_mismatch_rejected() {
    let (dir, source, exe) = fixture_dir("signature");
    let manifest_path = write_file(
        dir.path(),
        "bindings.json",
        &manifest(&binding(
            "std.time.clock",
            "monotonic_ns",
            "themis_rt_clock_monotonic",
            "\"i64\"",
            "i64",
        )),
    );
    let output = run_build(&source, &exe, dir.path(), Some(&manifest_path));
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("LLVM-E-BINDINGS-SIGNATURE"), "{stderr}");
}

#[test]
fn malformed_json_and_missing_field_rejected() {
    let (dir, source, exe) = fixture_dir("schema");
    let malformed = write_file(dir.path(), "malformed.json", "{ not json");
    let output = run_build(&source, &exe, dir.path(), Some(&malformed));
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("LLVM-E-BINDINGS-INPUT"), "{stderr}");

    let missing = write_file(
        dir.path(),
        "missing.json",
        &manifest(
            "{\"module_id\":\"std.time.clock\",\"function\":\"monotonic_ns\",\"signature\":{\"params\":[],\"result\":\"i64\"}}",
        ),
    );
    let output = run_build(&source, &exe, dir.path(), Some(&missing));
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("LLVM-E-BINDINGS-SCHEMA"), "{stderr}");

    let bad_type = write_file(
        dir.path(),
        "bad-type.json",
        &manifest(&binding(
            "std.time.clock",
            "monotonic_ns",
            "themis_rt_clock_monotonic",
            "\"i128\"",
            "i64",
        )),
    );
    let output = run_build(&source, &exe, dir.path(), Some(&bad_type));
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("LLVM-E-BINDINGS-SCHEMA"), "{stderr}");
}

#[test]
fn module_outside_stdlib_rejected() {
    let (dir, source, exe) = fixture_dir("module");
    let manifest_path = write_file(
        dir.path(),
        "bindings.json",
        &manifest(&binding(
            "std.time.clockx",
            "monotonic_ns",
            "themis_rt_clock_monotonic",
            "",
            "i64",
        )),
    );
    let output = run_build(&source, &exe, dir.path(), Some(&manifest_path));
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("LLVM-E-BINDINGS-MODULE"), "{stderr}");
}

fn live_repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn valid_lower_snake(text: &str) -> bool {
    let mut bytes = text.bytes();
    match bytes.next() {
        Some(b) if b.is_ascii_lowercase() => {}
        _ => return false,
    }
    bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn scan_std_tokens(text: &str) -> BTreeSet<String> {
    let bytes = text.as_bytes();
    let mut out = BTreeSet::new();
    let mut i = 0usize;
    while i + 4 <= bytes.len() {
        if &bytes[i..i + 4] == b"std." {
            let mut j = i + 4;
            while j < bytes.len() {
                let b = bytes[j];
                if b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.' {
                    j += 1;
                } else {
                    break;
                }
            }
            if let Ok(token) = std::str::from_utf8(&bytes[i..j]) {
                let parts: Vec<&str> = token.split('.').collect();
                if parts.len() == 3
                    && parts[0] == "std"
                    && valid_lower_snake(parts[1])
                    && valid_lower_snake(parts[2])
                {
                    out.insert(token.to_string());
                }
            }
        }
        i += 1;
    }
    out
}

fn abi_section_3_4_symbols(text: &str) -> BTreeSet<String> {
    let start = text.find("### 3.4").expect("ABI section 3.4");
    let rest = &text[start..];
    let end = rest.find("\n### ").unwrap_or(rest.len());
    let section = &rest[..end];
    let prefix = b"_themis_rt_";
    let mut out = BTreeSet::new();
    for line in section.lines() {
        if !line.trim_start().starts_with('|') || !line.contains("_themis_rt_") {
            continue;
        }
        let bytes = line.as_bytes();
        let mut i = 0usize;
        while i + prefix.len() <= bytes.len() {
            if &bytes[i..i + prefix.len()] == prefix {
                let mut j = i + prefix.len();
                while j < bytes.len() && (bytes[j].is_ascii_lowercase() || bytes[j] == b'_') {
                    j += 1;
                }
                let token = std::str::from_utf8(&bytes[i..j]).unwrap();
                out.insert(token.strip_prefix('_').unwrap().to_string());
                i = j;
            } else {
                i += 1;
            }
        }
    }
    out
}

#[test]
fn host_symbol_table_matches_abi_spec_and_stdlib_count() {
    let root = live_repo_root();
    let abi_text =
        fs::read_to_string(root.join("spec/abi/themis-abi-arm64.md")).expect("read ABI spec");
    let live = abi_section_3_4_symbols(&abi_text);
    let live_list: Vec<&str> = live.iter().map(String::as_str).collect();
    let expected: BTreeSet<String> = HOST_SYMBOLS.iter().map(|s| s.to_string()).collect();
    assert_eq!(HOST_SYMBOLS.len(), 61);
    assert_eq!(
        live.len(),
        61,
        "live ABI section 3.4 symbols: {:?}",
        live_list
    );
    assert_eq!(
        live, expected,
        "live ABI section 3.4 symbols: {:?}",
        live_list
    );

    let stdlib_text =
        fs::read_to_string(root.join("spec/stdlib/themis-stdlib.md")).expect("read stdlib spec");
    let live_modules = scan_std_tokens(&stdlib_text);
    let live_module_list: Vec<&str> = live_modules.iter().map(String::as_str).collect();
    let parsed_modules = stdlib_module_ids();
    assert_eq!(
        live_modules.len(),
        27,
        "live stdlib modules: {:?}",
        live_module_list
    );
    assert_eq!(
        live_modules, parsed_modules,
        "live stdlib modules: {:?}",
        live_module_list
    );

    let bindings_bytes =
        fs::read(root.join("std/host-bindings.json")).expect("read std/host-bindings.json");
    let bindings = parse_host_bindings(&bindings_bytes).expect("parse initial manifest");
    assert!(
        !bindings.is_empty(),
        "std/host-bindings.json must declare the shipped bindings"
    );
    let raw = themis_tir::parse_json_strict(&bindings_bytes).expect("parse initial manifest JSON");
    assert_eq!(
        raw.get("schema").and_then(Value::as_str),
        Some(BINDINGS_SCHEMA)
    );
    assert_eq!(
        raw.get("schema_version").and_then(Value::as_str),
        Some(BINDINGS_SCHEMA_VERSION)
    );
    assert_eq!(
        raw.get("abi_artifact_version").and_then(Value::as_str),
        Some(BINDINGS_ABI_ARTIFACT_VERSION)
    );
}

fn is_host_rt_symbol(symbol: &str) -> bool {
    match symbol.strip_prefix("_themis_rt_") {
        Some(rest) => !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'),
        None => false,
    }
}

#[test]
fn host_runtime_archive_exports_exact_abi_names() {
    let dir = TmpDir::new("archive");
    let archive = dir.path().join("libthemis_host_runtime.a");
    let runtime_src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../host-runtime/src/lib.rs");
    let rustc = option_env!("RUSTC").unwrap_or("rustc");
    let compile = Command::new(rustc)
        .args([
            "--crate-name",
            "themis_host_runtime",
            "--edition",
            "2021",
            "--crate-type",
            "staticlib",
            "-C",
            "opt-level=0",
            "-o",
        ])
        .arg(&archive)
        .arg(&runtime_src)
        .output()
        .expect("run rustc");
    assert!(
        compile.status.success(),
        "rustc failed: {}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let nm = Command::new("/usr/bin/nm")
        .arg(&archive)
        .output()
        .expect("run nm");
    let stdout = String::from_utf8_lossy(&nm.stdout);
    let mut symbols = BTreeSet::new();
    let mut double_underscore = false;
    for line in stdout.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 2 {
            continue;
        }
        if tokens.iter().any(|token| token.contains("__themis_rt_")) {
            double_underscore = true;
        }
        let symbol = tokens[tokens.len() - 1];
        let kind = tokens[tokens.len() - 2];
        if kind == "T" && is_host_rt_symbol(symbol) {
            symbols.insert(symbol.to_string());
        }
    }
    assert!(
        !double_underscore,
        "double-underscored runtime symbols:\n{stdout}"
    );
    let live_list: Vec<&str> = symbols.iter().map(String::as_str).collect();
    let expected: BTreeSet<String> = HOST_SYMBOLS.iter().map(|s| format!("_{s}")).collect();
    assert_eq!(
        symbols.len(),
        61,
        "archive T symbols: {:?}\n{stdout}",
        live_list
    );
    assert_eq!(symbols, expected, "archive T symbols: {:?}", live_list);
}

fn s(text: &str) -> Value {
    Value::String(text.to_string())
}
fn i(n: i64) -> Value {
    Value::Int(n)
}
fn arr(items: Vec<Value>) -> Value {
    Value::Array(items)
}
fn obj(entries: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in entries {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}
fn t_i64() -> Value {
    obj(vec![("kind", s("i64"))])
}

fn fn_decl(symbol_id: &str, display_name: &str, function_id: &str) -> Value {
    obj(vec![
        ("kind", s("fn")),
        ("symbol_id", s(symbol_id)),
        ("name", s(display_name)),
        ("function_id", s(function_id)),
    ])
}

fn export_fn(export_name: &str, symbol_id: &str) -> Value {
    obj(vec![
        ("version", i(1)),
        ("kind", s("fn")),
        ("symbol_id", s(symbol_id)),
        ("export_name", s(export_name)),
        (
            "signature",
            obj(vec![("params", arr(vec![])), ("result", t_i64())]),
        ),
    ])
}

fn call_instr(id: &str, callee: &str) -> Value {
    obj(vec![
        ("kind", s("call")),
        ("id", s(id)),
        ("type", t_i64()),
        ("callee", s(callee)),
        ("arguments", arr(vec![])),
    ])
}

fn const_i64(id: &str, value: i64) -> Value {
    obj(vec![
        ("kind", s("const")),
        ("id", s(id)),
        ("type", t_i64()),
        ("value", i(value)),
    ])
}

fn ret(value: &str) -> Value {
    obj(vec![("kind", s("return")), ("value", s(value))])
}

fn region(instructions: Vec<Value>, result_value: &str) -> Value {
    obj(vec![
        ("id", s("r0")),
        ("kind", s("function_body")),
        (
            "blocks",
            arr(vec![obj(vec![
                ("id", s("b0")),
                ("params", arr(vec![])),
                ("instructions", arr(instructions)),
                ("terminator", ret(result_value)),
            ])]),
        ),
        (
            "coverage",
            obj(vec![
                ("effects", s("absent")),
                ("capabilities", s("absent")),
            ]),
        ),
    ])
}

fn function(
    id: &str,
    symbol_id: &str,
    display_name: &str,
    visibility: &str,
    regions: Vec<Value>,
) -> Value {
    obj(vec![
        ("id", s(id)),
        ("symbol_id", s(symbol_id)),
        ("display_name", s(display_name)),
        ("visibility", s(visibility)),
        (
            "signature",
            obj(vec![("params", arr(vec![])), ("result", t_i64())]),
        ),
        ("arguments", arr(vec![])),
        ("entry_block", s("b0")),
        ("regions", arr(regions)),
        (
            "coverage",
            obj(vec![
                ("effects", s("absent")),
                ("capabilities", s("absent")),
                ("regions", s("absent")),
            ]),
        ),
        ("effects", arr(vec![])),
        ("generic_params", arr(vec![])),
        ("lifetime_params", arr(vec![])),
    ])
}

fn metadata() -> Value {
    obj(vec![
        (
            "compile_time_budgets",
            obj(vec![
                (
                    "recursion_depth",
                    obj(vec![("limit", i(128)), ("source", s("default"))]),
                ),
                (
                    "type_length",
                    obj(vec![("limit", i(1048576)), ("source", s("default"))]),
                ),
                (
                    "const_eval_fuel",
                    obj(vec![("limit", i(1000000)), ("source", s("default"))]),
                ),
            ]),
        ),
        (
            "monomorphization_caps",
            obj(vec![
                (
                    "instantiation_depth",
                    obj(vec![("limit", i(128)), ("source", s("default"))]),
                ),
                (
                    "specializations_per_item",
                    obj(vec![("limit", i(1024)), ("source", s("default"))]),
                ),
                (
                    "code_size_bytes",
                    obj(vec![("limit", i(67108864)), ("source", s("default"))]),
                ),
                (
                    "build_time_seconds",
                    obj(vec![("limit", i(300)), ("source", s("default"))]),
                ),
            ]),
        ),
        ("specializations", arr(vec![])),
    ])
}

fn clock_tir_document() -> Value {
    let main_symbol = "std.time.clock/fn#0";
    let clock_symbol = "std.time.clock/fn#1";
    obj(vec![
        ("tir_schema_version", s("0.0.8")),
        ("canonical_form_version", s("0.0.8")),
        ("source_revision", s("sha256:test-revision")),
        (
            "module",
            obj(vec![
                ("module_id", s("std.time.clock")),
                ("generation_id", s("1")),
                ("module_name", s("m")),
                ("aliasing", s("tree_borrows")),
                (
                    "export_table",
                    obj(vec![
                        ("schema_version", s("0.0.8")),
                        ("exports", arr(vec![export_fn("themis_main", main_symbol)])),
                    ]),
                ),
                (
                    "declarations",
                    arr(vec![
                        fn_decl(main_symbol, "themis_main", "f0"),
                        fn_decl(clock_symbol, "monotonic_ns", "f1"),
                    ]),
                ),
                ("metadata", metadata()),
                (
                    "functions",
                    arr(vec![
                        function(
                            "f0",
                            main_symbol,
                            "themis_main",
                            "public",
                            vec![region(vec![call_instr("v1", "f1")], "v1")],
                        ),
                        function(
                            "f1",
                            clock_symbol,
                            "monotonic_ns",
                            "private",
                            vec![region(vec![const_i64("v0", 7)], "v0")],
                        ),
                    ]),
                ),
            ]),
        ),
    ])
}

fn run_llc_stdin(args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(LLC_BIN)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn themis-llc");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input)
        .expect("write tir");
    child.wait_with_output().expect("wait themis-llc")
}

#[test]
fn themis_llc_host_bindings_flag() {
    let dir = TmpDir::new("llc");
    let doc = clock_tir_document();
    let errors = themis_tir::validate_document(&doc);
    assert!(errors.is_empty(), "fixture TIR errors: {:?}", errors);
    let input = themis_tir::canonical_json(&doc).expect("canonical json");

    let manifest_path = write_file(
        dir.path(),
        "bindings.json",
        &manifest(&binding(
            "std.time.clock",
            "monotonic_ns",
            "themis_rt_clock_monotonic",
            "",
            "i64",
        )),
    );
    let output = run_llc_stdin(
        &["--host-bindings", manifest_path.to_str().unwrap(), "-"],
        &input,
    );
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let ir = String::from_utf8_lossy(&output.stdout);
    assert!(ir.contains("call i64 @themis_rt_clock_monotonic()"), "{ir}");

    let output = run_llc_stdin(&["-"], &input);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let ir = String::from_utf8_lossy(&output.stdout);
    assert!(ir.contains(&format!("call i64 @{LOCAL_SYMBOL}()")), "{ir}");
    assert!(!ir.contains("@themis_rt_clock_monotonic"), "{ir}");

    let bad_manifest = write_file(
        dir.path(),
        "bad.json",
        &manifest(&binding(
            "std.time.clock",
            "monotonic_ns",
            "themis_rt_no_such_symbol",
            "",
            "i64",
        )),
    );
    let output = run_llc_stdin(
        &["--host-bindings", bad_manifest.to_str().unwrap(), "-"],
        &input,
    );
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("LLVM-E-BINDINGS-SYMBOL"), "{stderr}");
}

#[test]
fn text_param_manifest_schema_and_register_arity() {
    let manifest_text = manifest(&binding(
        "std.log.trace",
        "rt_log_write_raw",
        "themis_rt_log_write",
        "\"i64\",\"i64\",\"text\"",
        "i32",
    ));
    let bindings = parse_host_bindings(manifest_text.as_bytes()).expect("text param accepted");
    assert_eq!(bindings.len(), 1);
    assert_eq!(
        bindings[0].params,
        vec![HostType::I64, HostType::I64, HostType::Text]
    );
    assert_eq!(bindings[0].abi_register_count(), 4);

    let bad = manifest(&binding(
        "std.log.trace",
        "rt_log_write_raw",
        "themis_rt_log_write",
        "\"i64\"",
        "text",
    ));
    let error = parse_host_bindings(bad.as_bytes()).unwrap_err();
    assert_eq!(error.code, "LLVM-E-BINDINGS-SCHEMA");
}

#[test]
fn library_capability_grant_probe_builds_with_lib_flag() {
    let dir = TmpDir::new("cap-lib");
    let source = write_file(
        dir.path(),
        "cap3.themis",
        "module m id \"std.fs.file\" generation 1 aliasing tree_borrows do\n  export version 1 capability filesystem_cap filesystem\n  grant filesystem_cap at boundary main\n  export version 1 fn rt_fs_stat_raw (grant cap: capability filesystem_cap, handle: Int, selector: Int) -> Int effects filesystem do\n    ret 0\n  end\n  export version 1 fn fixture_check (grant c: capability filesystem_cap) -> Int effects filesystem do\n    ret rt_fs_stat_raw(1, 1)\n  end\nend\n",
    );
    let manifest_path = live_repo_root().join("std/host-bindings.json");
    let object = dir.path().join("cap3.o");
    let output = Command::new(BUILD_BIN)
        .arg("--lib")
        .arg(&source)
        .arg("-o")
        .arg(&object)
        .arg("--source-root")
        .arg(dir.path())
        .arg("--host-bindings")
        .arg(&manifest_path)
        .output()
        .expect("run themis-build");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let object_bytes = fs::read(&object).expect("read object");
    let needle = b"\"entry_grants\":[";
    let pos = object_bytes
        .windows(needle.len())
        .position(|w| w == needle)
        .expect("entry_grants in object metadata");
    let window = &object_bytes[pos..(pos + 400).min(object_bytes.len())];
    let window_text = String::from_utf8_lossy(window);
    assert!(
        window_text.contains("\"capability_symbol_id\":\"std.fs.file/capability#0\""),
        "{window_text}"
    );
    assert!(
        window_text.contains("\"boundary\":\"main\""),
        "{window_text}"
    );
    assert!(
        window_text.contains("\"class\":\"filesystem\""),
        "{window_text}"
    );
    assert!(window_text.contains("\"audit\":false"), "{window_text}");
    assert!(
        !object_bytes
            .windows(b"handle_register".len())
            .any(|w| w == b"handle_register"),
        "object must not contain handle_register"
    );
    // The bound intrinsic is exported because typeck only admits grant
    // parameters at entry boundaries (ABI 3.2/W3 grant model).
    let asm = fs::read_to_string(dir.path().join("std.fs.file.s")).expect("read module assembly");
    assert!(asm.contains("bl\t_themis_rt_capability_grant"), "{asm}");
    assert!(asm.contains("bl\t_themis_rt_fs_stat"), "{asm}");
}

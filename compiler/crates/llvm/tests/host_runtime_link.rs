//! Integration tests for the host runtime link step and the ABI section 3.4
//! G1 call sites / section 3.3 escaping probe.
#![cfg(target_os = "macos")]

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use themis_tir::Value;

use themis_llvm::build::{build, BuildArtifacts, BuildRequest};
use themis_llvm::{lower_document, PASS_VERSION};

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
fn t_unit() -> Value {
    obj(vec![("kind", s("unit"))])
}
fn t_capability(name: &str) -> Value {
    obj(vec![("kind", s("capability")), ("name", s(name))])
}
fn region(id: &str, kind: &str, blocks: Vec<Value>, extra: Vec<(&str, Value)>) -> Value {
    let mut entries = vec![
        ("id", s(id)),
        ("kind", s(kind)),
        ("blocks", arr(blocks)),
        (
            "coverage",
            obj(vec![
                ("effects", s("absent")),
                ("capabilities", s("absent")),
            ]),
        ),
    ];
    entries.extend(extra);
    obj(entries)
}
fn block(id: &str, instructions: Vec<Value>, terminator: Value) -> Value {
    obj(vec![
        ("id", s(id)),
        ("params", arr(vec![])),
        ("instructions", arr(instructions)),
        ("terminator", terminator),
    ])
}
fn ret(value: &str) -> Value {
    obj(vec![("kind", s("return")), ("value", s(value))])
}
fn br(target: &str) -> Value {
    obj(vec![
        ("kind", s("br")),
        ("target", s(target)),
        ("args", arr(vec![])),
    ])
}
fn unreachable() -> Value {
    obj(vec![("kind", s("unreachable"))])
}
fn const_i64(id: &str, value: i64) -> Value {
    obj(vec![
        ("kind", s("const")),
        ("id", s(id)),
        ("type", t_i64()),
        ("value", i(value)),
    ])
}
fn coverage_function() -> Value {
    obj(vec![
        ("effects", s("absent")),
        ("capabilities", s("absent")),
        ("regions", s("absent")),
    ])
}
fn function(
    id: &str,
    symbol_id: &str,
    display_name: &str,
    visibility: &str,
    args: Vec<Value>,
    params: Vec<Value>,
    result: Value,
    regions: Vec<Value>,
    extra: Vec<(&str, Value)>,
) -> Value {
    let entry_block = regions
        .first()
        .and_then(|region| region.get("blocks"))
        .and_then(Value::as_array)
        .and_then(|blocks| blocks.first())
        .and_then(|block| block.get("id"))
        .and_then(Value::as_str)
        .unwrap_or("b0")
        .to_string();
    let mut entries = vec![
        ("id", s(id)),
        ("symbol_id", s(symbol_id)),
        ("display_name", s(display_name)),
        ("visibility", s(visibility)),
        (
            "signature",
            obj(vec![("params", arr(params)), ("result", result)]),
        ),
        ("arguments", arr(args)),
        ("entry_block", s(&entry_block)),
        ("regions", arr(regions)),
        ("coverage", coverage_function()),
        ("effects", arr(vec![])),
        ("generic_params", arr(vec![])),
        ("lifetime_params", arr(vec![])),
    ];
    entries.extend(extra);
    obj(entries)
}
fn argument(id: &str, name: &str, ty: Value) -> Value {
    obj(vec![("id", s(id)), ("name", s(name)), ("type", ty)])
}
fn export_fn(export_name: &str, symbol_id: &str, params: Vec<Value>, result: Value) -> Value {
    obj(vec![
        ("version", i(1)),
        ("kind", s("fn")),
        ("symbol_id", s(symbol_id)),
        ("export_name", s(export_name)),
        (
            "signature",
            obj(vec![("params", arr(params)), ("result", result)]),
        ),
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
fn document(
    module_id: &str,
    declarations: Vec<Value>,
    exports: Vec<Value>,
    functions: Vec<Value>,
    runtime_checks: Vec<Value>,
) -> Value {
    let mut module_entries = vec![
        ("module_id", s(module_id)),
        ("generation_id", s("1")),
        ("module_name", s("m")),
        ("aliasing", s("tree_borrows")),
        (
            "export_table",
            obj(vec![
                ("schema_version", s("0.0.8")),
                ("exports", arr(exports)),
            ]),
        ),
        ("declarations", arr(declarations)),
        ("metadata", metadata()),
        ("functions", arr(functions)),
    ];
    if !runtime_checks.is_empty() {
        module_entries.push(("runtime_checks", arr(runtime_checks)));
    }
    let doc = obj(vec![
        ("tir_schema_version", s("0.0.8")),
        ("canonical_form_version", s("0.0.8")),
        ("source_revision", s("sha256:test-revision")),
        ("module", obj(module_entries)),
    ]);
    let errors = themis_tir::validate_document(&doc);
    assert!(
        errors.is_empty(),
        "test fixture must be valid TIR: {:?}",
        errors
            .iter()
            .map(|e| (e.path.clone(), e.message.clone()))
            .collect::<Vec<_>>()
    );
    doc
}

fn fn_decl(symbol_id: &str, display_name: &str, function_id: &str) -> Value {
    obj(vec![
        ("kind", s("fn")),
        ("symbol_id", s(symbol_id)),
        ("name", s(display_name)),
        ("function_id", s(function_id)),
    ])
}

fn entry_doc(module_id: &str, value: i64) -> Value {
    let symbol_id = format!("{module_id}/fn#0");
    document(
        module_id,
        vec![fn_decl(&symbol_id, "themis_main", "f0")],
        vec![export_fn("themis_main", &symbol_id, vec![], t_i64())],
        vec![function(
            "f0",
            &symbol_id,
            "themis_main",
            "public",
            vec![],
            vec![],
            t_i64(),
            vec![region(
                "r0",
                "function_body",
                vec![block("b0", vec![const_i64("v0", value)], ret("v0"))],
                vec![],
            )],
            vec![],
        )],
        vec![],
    )
}

/// Probe document exercising allocator/region/runtime-check call sites:
/// `themis_main` allocates in a `region_alloc` region and an `arena` region;
/// `cap_probe` carries a `capability_rights` runtime check.
fn host_runtime_probe_doc() -> Value {
    let main_symbol = "std.core.types/fn#0";
    let cap_symbol = "std.core.types/fn#1";
    let f0 = function(
        "f0",
        main_symbol,
        "themis_main",
        "public",
        vec![],
        vec![],
        t_i64(),
        vec![
            region(
                "r0",
                "function_body",
                vec![block(
                    "b0",
                    vec![obj(vec![
                        ("kind", s("region_alloc")),
                        ("id", s("v0")),
                        ("region", s("rr")),
                        ("allocator", s("heap")),
                        ("type", t_unit()),
                    ])],
                    br("b1"),
                )],
                vec![],
            ),
            region(
                "r1",
                "region_alloc",
                vec![block(
                    "b1",
                    vec![obj(vec![
                        ("kind", s("alloc")),
                        ("id", s("v1")),
                        ("allocator", s("heap")),
                        ("region", s("rr")),
                        ("type", t_i64()),
                    ])],
                    ret("v1"),
                )],
                vec![("name", s("rr")), ("allocator", s("heap"))],
            ),
            region(
                "r2",
                "arena",
                vec![block(
                    "b2",
                    vec![obj(vec![
                        ("kind", s("alloc")),
                        ("id", s("v2")),
                        ("allocator", s("ar")),
                        ("region", s("ar")),
                        ("type", t_i64()),
                    ])],
                    unreachable(),
                )],
                vec![("name", s("ar")), ("allocator", s("aheap"))],
            ),
        ],
        vec![],
    );
    let cap_fn = function(
        "f1",
        cap_symbol,
        "cap_probe",
        "private",
        vec![argument("v0", "cap", t_capability("github"))],
        vec![t_capability("github")],
        t_i64(),
        vec![region(
            "r0",
            "function_body",
            vec![block(
                "b0",
                vec![
                    const_i64("v1", 1),
                    const_i64("v2", 0),
                    obj(vec![
                        ("kind", s("let")),
                        ("id", s("v3")),
                        ("name", s("cap_alias")),
                        ("value", s("v0")),
                        ("type", t_capability("github")),
                    ]),
                ],
                ret("v2"),
            )],
            vec![],
        )],
        vec![("runtime_check_ids", arr(vec![s("rc.f1.b0.0")]))],
    );
    let cap_decl = obj(vec![
        ("kind", s("capability")),
        ("class", s("network")),
        ("name", s("github")),
        ("symbol_id", s("std.core.types/cap#github")),
    ]);
    let check = obj(vec![
        ("check_id", s("rc.f1.b0.0")),
        ("check_kind", s("capability_rights")),
        ("condition", s("capability handle carries rights mask")),
        (
            "program_point",
            obj(vec![
                ("function", s("f1")),
                ("block", s("b0")),
                ("instruction", s("v3")),
            ]),
        ),
        (
            "inputs",
            arr(vec![
                obj(vec![("value", s("v0")), ("role", s("handle"))]),
                obj(vec![("value", s("v1")), ("role", s("operand"))]),
            ]),
        ),
        ("failure_behavior", s("abort")),
        ("mandatory", Value::Bool(true)),
        ("policy_selected", Value::Bool(false)),
        ("removable_under", Value::Null),
        (
            "evidence_ref",
            obj(vec![
                ("artifact", s("tests/llvm/host_runtime_link")),
                ("section", s("f1.b0")),
            ]),
        ),
    ]);
    document(
        "std.core.types",
        vec![
            cap_decl,
            fn_decl(main_symbol, "themis_main", "f0"),
            fn_decl(cap_symbol, "cap_probe", "f1"),
        ],
        vec![export_fn("themis_main", main_symbol, vec![], t_i64())],
        vec![f0, cap_fn],
        vec![check],
    )
}

fn escaping_doc() -> Value {
    let main_symbol = "std.core.types/fn#0";
    let run_symbol = "std.core.types/fn#1";
    let private_symbol = "std.core.types/fn#2";
    document(
        "std.core.types",
        vec![
            fn_decl(main_symbol, "themis_main", "f0"),
            fn_decl(run_symbol, "run_one", "f1"),
            fn_decl(private_symbol, "priv", "f2"),
        ],
        vec![
            export_fn("themis_main", main_symbol, vec![], t_i64()),
            export_fn("run_one", run_symbol, vec![], t_i64()),
        ],
        vec![
            function(
                "f0",
                main_symbol,
                "themis_main",
                "public",
                vec![],
                vec![],
                t_i64(),
                vec![region(
                    "r0",
                    "function_body",
                    vec![block("b0", vec![const_i64("v0", 0)], ret("v0"))],
                    vec![],
                )],
                vec![],
            ),
            function(
                "f1",
                run_symbol,
                "run_one",
                "public",
                vec![],
                vec![],
                t_i64(),
                vec![region(
                    "r0",
                    "function_body",
                    vec![block("b0", vec![const_i64("v1", 1)], ret("v1"))],
                    vec![],
                )],
                vec![],
            ),
            function(
                "f2",
                private_symbol,
                "priv",
                "private",
                vec![],
                vec![],
                t_i64(),
                vec![region(
                    "r0",
                    "function_body",
                    vec![block("b0", vec![const_i64("v2", 2)], ret("v2"))],
                    vec![],
                )],
                vec![],
            ),
        ],
        vec![],
    )
}

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TmpDir {
    path: PathBuf,
}

impl TmpDir {
    fn new(label: &str) -> TmpDir {
        let n = TMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "themis-host-link-{}-{}-{}",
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

fn build_doc(document: &Value, output: &Path) -> BuildArtifacts {
    build(BuildRequest {
        document: document.clone(),
        span_table: None,
        output: output.to_path_buf(),
        driver_version: PASS_VERSION.to_string(),
        host_bindings: Vec::new(),
    })
    .expect("build succeeds")
}

fn run_exe(path: &Path) -> std::process::Output {
    Command::new(path).output().expect("run executable")
}

fn panic_tir_path(case: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/native/negative")
        .join(case)
        .join("tir.json")
}

#[test]
fn probe_assembly_has_five_host_runtime_call_sites() {
    let dir = TmpDir::new("callsites");
    let exe = dir.path().join("probe");
    let artifacts = build_doc(&host_runtime_probe_doc(), &exe);
    let asm = &artifacts.assembly_text;
    for symbol in [
        "_themis_rt_alloc",
        "_themis_rt_free",
        "_themis_rt_arena_create",
        "_themis_rt_arena_destroy",
        "_themis_rt_capability_check",
    ] {
        assert!(
            asm.contains(&format!("bl\t{symbol}")),
            "assembly missing `bl {symbol}`:\n{asm}"
        );
    }
    assert!(artifacts
        .ir_text
        .contains("declare i64 @themis_rt_alloc(i64, i64, i64)"));
    assert!(artifacts
        .ir_text
        .contains("declare void @themis_rt_free(i64, i64, i64, i64)"));
    assert!(artifacts
        .ir_text
        .contains("declare i64 @themis_rt_arena_create(i64, i64)"));
    assert!(artifacts
        .ir_text
        .contains("declare void @themis_rt_arena_destroy(i64)"));
    assert!(artifacts
        .ir_text
        .contains("declare i32 @themis_rt_capability_check(i64, i64)"));
}

#[test]
fn escaping_rule_abi_3_3_module_id_with_dots() {
    let lowered = lower_document(&escaping_doc()).expect("lower");
    assert!(lowered.ir.contains("@themis_main"));
    assert!(lowered
        .ir
        .contains("@themis_std_x2ecore_x2etypes__run_x5fone"));
    assert!(lowered
        .ir
        .contains("@themis_fn_std_x2ecore_x2etypes__std_x2ecore_x2etypes_x2ffn_x232"));
    assert!(lowered
        .ir
        .contains("@themis_slot_std_x2ecore_x2etypes__run_x5fone"));
    assert!(lowered.ir.contains("@themis_meta_std_x2ecore_x2etypes"));
    // Every emitted Themis @symbol must contain only [A-Za-z0-9_].
    let mut rest = lowered.ir.as_str();
    while let Some(idx) = rest.find('@') {
        rest = &rest[idx + 1..];
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        let token = &rest[..end];
        if token.starts_with("themis") {
            assert!(
                token
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_'),
                "bad emitted symbol @{token}"
            );
        }
        rest = &rest[end..];
    }
}

#[test]
fn linked_binary_uses_host_runtime_staticlib_and_exit_status() {
    let dir = TmpDir::new("link");
    let exe = dir.path().join("app");
    let artifacts = build_doc(&entry_doc("std.core.types", 300), &exe);
    assert_eq!(artifacts.exe, exe);
    let out = run_exe(&exe);
    assert_eq!(out.status.code(), Some(44));
    assert!(out.stderr.is_empty(), "unexpected stderr: {:?}", out.stderr);
    let nm = Command::new("/usr/bin/nm")
        .arg(&exe)
        .output()
        .expect("run nm");
    assert!(nm.status.success());
    let symbols = String::from_utf8_lossy(&nm.stdout);
    for symbol in ["_themis_rt_init", "_themis_rt_fini", "_themis_main"] {
        assert!(
            symbols.lines().any(
                |line| line.ends_with(symbol) || line.split_whitespace().last() == Some(symbol)
            ),
            "nm missing {symbol}:\n{symbols}"
        );
    }
    let asm = &artifacts.assembly_text;
    assert!(asm.contains("@themis_main") || artifacts.ir_text.contains("@themis_main"));
    // The module assembly no longer embeds the C stub definitions.
    assert!(!artifacts.ir_text.contains("define void @themis_rt_panic"));
}

#[test]
fn panic_abort_and_trap_behavior_preserved() {
    for (case, signal, record) in [
        (
            "panic_abort",
            -6,
            "themis.runtime_check.v1;check_id=rc.f0.b0.0;check_kind=external_condition;failure_behavior=abort;program_point=f0.b0.v1;mandatory=1",
        ),
        (
            "panic_trap",
            -5,
            "themis.runtime_check.v1;check_id=rc.f0.b0.0;check_kind=external_condition;failure_behavior=trap;program_point=f0.b0.v1;mandatory=1",
        ),
    ] {
        let dir = TmpDir::new(case);
        let exe = dir.path().join("app");
        let doc = themis_tir::parse_json_strict(&fs::read(panic_tir_path(case)).unwrap())
            .expect("parse tir");
        let artifacts = build_doc(&doc, &exe);
        let out = run_exe(&exe);
        assert_eq!(
            out.status.signal(),
            Some(-signal),
            "{case}: expected signal {signal}, got {:?}",
            out.status
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(stderr, format!("themis-runtime-check: {record}\n"));
        assert!(artifacts.assembly_text.contains("bl\t_themis_rt_panic"));
    }
}

#[test]
fn init_and_fini_entry_sequence_preserved() {
    let dir = TmpDir::new("entry");
    let exe = dir.path().join("app");
    let artifacts = build_doc(&entry_doc("std.core.types", -1), &exe);
    let out = run_exe(&exe);
    // 0xFF low 8 bits of -1 (ABI 3.2 exit-status rule via _themis_rt_fini).
    assert_eq!(out.status.code(), Some(255));
    assert!(out.stderr.is_empty());
    assert!(artifacts.ir_text.contains("@themis_main"));
    let startup_symbols = Command::new("/usr/bin/nm")
        .arg("-m")
        .arg(&exe)
        .output()
        .expect("run nm -m");
    let text = String::from_utf8_lossy(&startup_symbols.stdout);
    assert!(text.contains("_main"), "missing _main");
    assert!(text.contains("_themis_rt_init"), "missing runtime init");
}

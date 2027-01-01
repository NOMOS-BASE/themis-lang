#![cfg_attr(not(target_os = "macos"), allow(dead_code, unused_imports))]

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use themis_tir::Value;

use crate::build::{
    build, build_library, build_library_with_opt, build_with_opt, ir_compile_flags,
    llvm_pass_flags, llvm_passes, load_source_document, recipe_version_for, startup_c_source,
    verify_clang_version, verify_opt_level, BuildRequest, CLANG_PIN_TEXT, DEFAULT_OPT_LEVEL,
    LINK_FLAGS, LINK_INTERMEDIATE_NAME, LLVM_PASSES_O0, LLVM_PASSES_O1, LLVM_PASSES_O2, OPT_LEVELS,
    RECIPE_VERSION,
};
use crate::host_bindings::{parse_host_bindings, HostBinding, HostType};
use crate::sourcemap::{decode_mappings, verify_trace};

fn s(text: &str) -> Value {
    Value::String(text.to_string())
}
fn i(n: i64) -> Value {
    Value::Int(n)
}
fn b(flag: bool) -> Value {
    Value::Bool(flag)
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
fn t_bool() -> Value {
    obj(vec![("kind", s("bool"))])
}
fn t_unit() -> Value {
    obj(vec![("kind", s("unit"))])
}

fn inst(kind: &str, id: &str, ty: Value, extra: Vec<(&str, Value)>) -> Value {
    let mut entries = vec![("kind", s(kind)), ("id", s(id)), ("type", ty)];
    entries.extend(extra);
    obj(entries)
}
fn const_i64(id: &str, n: i64) -> Value {
    inst("const", id, t_i64(), vec![("value", i(n))])
}
fn binop(id: &str, op: &str, ty: Value, left: &str, right: &str) -> Value {
    inst(
        "binop",
        id,
        ty,
        vec![("op", s(op)), ("operands", arr(vec![s(left), s(right)]))],
    )
}
fn call(id: &str, callee: &str, ty: Value, args: Vec<&str>) -> Value {
    inst(
        "call",
        id,
        ty,
        vec![
            ("callee", s(callee)),
            ("arguments", arr(args.into_iter().map(s).collect())),
        ],
    )
}
fn block(
    id: &str,
    params: Vec<(&str, Value)>,
    instructions: Vec<Value>,
    terminator: Value,
) -> Value {
    let params = params
        .into_iter()
        .map(|(pid, ty)| obj(vec![("id", s(pid)), ("type", ty)]))
        .collect();
    obj(vec![
        ("id", s(id)),
        ("params", arr(params)),
        ("instructions", arr(instructions)),
        ("terminator", terminator),
    ])
}
fn edge(target: &str, args: Vec<&str>) -> Value {
    obj(vec![
        ("target", s(target)),
        ("args", arr(args.into_iter().map(s).collect())),
    ])
}
fn ret(value: &str) -> Value {
    obj(vec![("kind", s("return")), ("value", s(value))])
}
fn cond_br(cond: &str, then_block: &str, else_block: &str) -> Value {
    obj(vec![
        ("kind", s("cond_br")),
        ("cond", s(cond)),
        ("then", edge(then_block, vec![])),
        ("else", edge(else_block, vec![])),
    ])
}
fn unreachable() -> Value {
    obj(vec![("kind", s("unreachable"))])
}
fn standard_region(blocks: Vec<Value>) -> Value {
    obj(vec![
        ("id", s("r0")),
        ("kind", s("function_body")),
        ("blocks", arr(blocks)),
        (
            "coverage",
            obj(vec![
                ("effects", s("incomplete")),
                ("capabilities", s("incomplete")),
            ]),
        ),
    ])
}
fn make_function(
    id: &str,
    symbol_id: &str,
    display_name: &str,
    visibility: &str,
    params: Vec<Value>,
    result: Value,
    blocks: Vec<Value>,
    extra: Vec<(&str, Value)>,
) -> Value {
    let arguments = params
        .iter()
        .enumerate()
        .map(|(index, ty)| {
            obj(vec![
                ("id", s(&format!("v{}", index))),
                ("name", s(&format!("a{}", index))),
                ("type", ty.clone()),
            ])
        })
        .collect();
    let entry_block = blocks[0]
        .get("id")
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
        ("arguments", arr(arguments)),
        ("entry_block", s(&entry_block)),
        ("regions", arr(vec![standard_region(blocks)])),
        (
            "coverage",
            obj(vec![
                ("effects", s("absent")),
                ("capabilities", s("absent")),
                ("regions", s("absent")),
                ("obligations", s("absent")),
            ]),
        ),
        ("effects", arr(vec![])),
        ("generic_params", arr(vec![])),
        ("lifetime_params", arr(vec![])),
    ];
    entries.extend(extra);
    obj(entries)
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

struct DocBuilder {
    module_id: String,
    source_revision: String,
    functions: Vec<Value>,
    fn_decls: Vec<Value>,
    exports: Vec<Value>,
    runtime_checks: Vec<Value>,
    termination: Option<String>,
}

impl DocBuilder {
    fn new(module_id: &str) -> Self {
        DocBuilder {
            module_id: module_id.to_string(),
            source_revision: "sha256:test-revision".to_string(),
            functions: Vec::new(),
            fn_decls: Vec::new(),
            exports: Vec::new(),
            runtime_checks: Vec::new(),
            termination: None,
        }
    }
    fn revision(mut self, value: &str) -> Self {
        self.source_revision = value.to_string();
        self
    }
    fn export(mut self, export: Value) -> Self {
        self.exports.push(export);
        self
    }
    fn check(mut self, check: Value) -> Self {
        self.runtime_checks.push(check);
        self
    }
    fn termination(mut self, value: &str) -> Self {
        self.termination = Some(value.to_string());
        self
    }
    fn add_fn(
        mut self,
        id: &str,
        symbol_id: &str,
        display_name: &str,
        visibility: &str,
        params: Vec<Value>,
        result: Value,
        blocks: Vec<Value>,
        extra: Vec<(&str, Value)>,
    ) -> Self {
        self.functions.push(make_function(
            id,
            symbol_id,
            display_name,
            visibility,
            params,
            result,
            blocks,
            extra,
        ));
        self.fn_decls.push(obj(vec![
            ("kind", s("fn")),
            ("symbol_id", s(symbol_id)),
            ("name", s(display_name)),
            ("function_id", s(id)),
        ]));
        self
    }
    fn build(self) -> Value {
        let mut declarations = self.fn_decls;
        declarations.extend(Vec::new());
        let metadata = obj(vec![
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
        ]);
        let mut module_entries = vec![
            ("module_id", s(&self.module_id)),
            ("generation_id", s("1")),
            ("module_name", s("m")),
            ("aliasing", s("tree_borrows")),
            (
                "export_table",
                obj(vec![
                    ("schema_version", s(crate::TIR_SCHEMA_VERSION)),
                    ("exports", arr(self.exports)),
                ]),
            ),
            ("declarations", arr(declarations)),
            ("metadata", metadata),
            ("functions", arr(self.functions)),
        ];
        if let Some(termination) = self.termination {
            module_entries.push(("termination", s(&termination)));
        }
        if !self.runtime_checks.is_empty() {
            module_entries.push(("runtime_checks", arr(self.runtime_checks)));
        }
        let document = obj(vec![
            ("tir_schema_version", s(crate::TIR_SCHEMA_VERSION)),
            ("canonical_form_version", s(crate::TIR_SCHEMA_VERSION)),
            ("source_revision", s(&self.source_revision)),
            ("module", obj(module_entries)),
        ]);
        let errors = themis_tir::validate_document(&document);
        assert!(
            errors.is_empty(),
            "test fixture must be valid TIR: {:?}",
            errors
                .iter()
                .map(|e| (e.path.clone(), e.message.clone()))
                .collect::<Vec<_>>()
        );
        document
    }
}

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TmpDir {
    path: PathBuf,
}

impl TmpDir {
    fn new(label: &str) -> TmpDir {
        let n = TMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "themis-build-test-{}-{}-{}",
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

fn entry_ret_doc(module_id: &str, value: i64) -> Value {
    DocBuilder::new(module_id)
        .export(export_fn(
            "themis_main",
            &format!("{}/fn#0", module_id),
            vec![],
            t_i64(),
        ))
        .add_fn(
            "f0",
            &format!("{}/fn#0", module_id),
            "themis_main",
            "public",
            vec![],
            t_i64(),
            vec![block("b0", vec![], vec![const_i64("v0", value)], ret("v0"))],
            vec![],
        )
        .build()
}

/// A library module: a non-`themis_main` export and no program entry.
fn library_doc(module_id: &str, value: i64) -> Value {
    DocBuilder::new(module_id)
        .export(export_fn(
            "helper",
            &format!("{}/fn#0", module_id),
            vec![],
            t_i64(),
        ))
        .add_fn(
            "f0",
            &format!("{}/fn#0", module_id),
            "helper",
            "public",
            vec![],
            t_i64(),
            vec![block("b0", vec![], vec![const_i64("v0", value)], ret("v0"))],
            vec![],
        )
        .build()
}

fn build_doc(
    document: &Value,
    output: &Path,
    span_table: Option<Value>,
) -> crate::build::BuildArtifacts {
    build(BuildRequest {
        document: document.clone(),
        span_table,
        output: output.to_path_buf(),
        driver_version: crate::PASS_VERSION.to_string(),
        host_bindings: Vec::new(),
    })
    .expect("build succeeds")
}

fn build_doc_with_opt(
    document: &Value,
    output: &Path,
    span_table: Option<Value>,
    opt_level: &str,
) -> crate::build::BuildArtifacts {
    build_with_opt(
        BuildRequest {
            document: document.clone(),
            span_table,
            output: output.to_path_buf(),
            driver_version: crate::PASS_VERSION.to_string(),
            host_bindings: Vec::new(),
        },
        opt_level,
    )
    .expect("build succeeds")
}

fn build_doc_with_opt_result(
    document: &Value,
    output: &Path,
    opt_level: &str,
) -> Result<crate::build::BuildArtifacts, crate::build::BuildError> {
    build_with_opt(
        BuildRequest {
            document: document.clone(),
            span_table: None,
            output: output.to_path_buf(),
            driver_version: crate::PASS_VERSION.to_string(),
            host_bindings: Vec::new(),
        },
        opt_level,
    )
}

fn run_exe(path: &Path) -> std::process::Output {
    Command::new(path).output().expect("run executable")
}

// ---------------------------------------------------------------------------
// Pin and option checks
// ---------------------------------------------------------------------------

#[test]
fn test_clang_pin_verify_accept_reject() {
    assert!(verify_clang_version(CLANG_PIN_TEXT).is_ok());
    assert!(
        verify_clang_version("Apple clang version 21.0.0 (clang-2100.5.3.3)\nTarget: arm64")
            .is_ok()
    );
    let error = verify_clang_version("Apple clang version 21.0.0 (clang-9999.0.0)").unwrap_err();
    assert_eq!(error.code, "BUILD-E-TOOLCHAIN-PIN");
    let floating = verify_clang_version("Apple clang version latest").unwrap_err();
    assert_eq!(floating.code, "BUILD-E-TOOLCHAIN-PIN");
}

#[test]
fn test_opt_level_accepts_o0_o1_o2_and_rejects_others() {
    for level in ["O0", "O1", "O2"] {
        assert!(
            verify_opt_level(level).is_ok(),
            "{} must be accepted",
            level
        );
        assert_eq!(
            ir_compile_flags(level).last().map(String::as_str),
            Some("-fno-omit-frame-pointer")
        );
        assert!(ir_compile_flags(level).contains(&format!("-{}", level)));
    }
    assert_eq!(DEFAULT_OPT_LEVEL, "O0");
    assert_eq!(OPT_LEVELS, &["O0", "O1", "O2"]);
    assert!(llvm_pass_flags("O0").is_empty());
    assert_eq!(llvm_pass_flags("O1"), vec!["-O1".to_string()]);
    assert_eq!(llvm_pass_flags("O2"), vec!["-O2".to_string()]);
    assert_eq!(llvm_passes("O0"), LLVM_PASSES_O0);
    assert_eq!(llvm_passes("O1"), LLVM_PASSES_O1);
    assert_eq!(llvm_passes("O2"), LLVM_PASSES_O2);
    assert_eq!(recipe_version_for("O0"), RECIPE_VERSION);
    assert_eq!(recipe_version_for("O1"), format!("{}+O1", RECIPE_VERSION));
    assert_eq!(recipe_version_for("O2"), format!("{}+O2", RECIPE_VERSION));
    for unsupported in ["O3", "Os", "Oz", "", "0", "O", "O01"] {
        let error = verify_opt_level(unsupported).unwrap_err();
        assert_eq!(
            error.code, "BUILD-E-UNSUPPORTED-OPT",
            "level {unsupported:?}"
        );
    }
    // The declared pass sets are the pinned clang 21.0.0 -O0/-O1/-O2 pipelines:
    // O0 is the minimal baseline set and O1/O2 are supersets that add the
    // scalar, loop, interprocedural and vector optimisation families.
    assert!(LLVM_PASSES_O0.contains(&"always-inline"));
    assert!(!LLVM_PASSES_O0.contains(&"instcombine"));
    assert!(LLVM_PASSES_O1.contains(&"mem2reg"));
    assert!(LLVM_PASSES_O1.contains(&"instcombine"));
    assert!(LLVM_PASSES_O1.contains(&"loop-vectorize"));
    assert!(!LLVM_PASSES_O1.contains(&"slp-vectorizer"));
    assert!(LLVM_PASSES_O2.contains(&"slp-vectorizer"));
    assert!(LLVM_PASSES_O2.contains(&"gvn"));
    assert!(LLVM_PASSES_O2.contains(&"dse"));
    assert!(LINK_FLAGS.contains(&"-Wl,-S"));
    assert!(LINK_FLAGS.contains(&"-Wl,-reproducible"));
    assert_eq!(LINK_INTERMEDIATE_NAME, "themis_out");
}

// ---------------------------------------------------------------------------
// Source-mode pipeline
// ---------------------------------------------------------------------------

const SOURCE_RET7: &str = "module m id \"themis.e2e.ret7\" generation 1 aliasing tree_borrows do\n  export version 1 fn themis_main () -> Int effects none do\n    ret 7\n  end\nend\n";

#[test]
fn test_span_table_from_source_has_real_coordinates() {
    let dir = TmpDir::new("span-src");
    let src = dir.path().join("main.themis");
    fs::write(&src, SOURCE_RET7).unwrap();
    let (document, table) = load_source_document(&src, dir.path(), None).unwrap();
    let table = table.expect("source mode derives a span table");
    let rows = table.get("rows").and_then(Value::as_array).unwrap();
    assert!(!rows.is_empty());
    let mut non_generated = 0;
    for row in rows {
        let kind = row.get("node_kind").and_then(Value::as_str).unwrap();
        let generated = row.get("generated").and_then(Value::as_bool).unwrap();
        if kind == "block" {
            assert!(generated, "compiler-introduced block row must be generated");
        }
        if !generated {
            non_generated += 1;
            assert_eq!(
                row.get("source_file").and_then(Value::as_str),
                Some("main.themis")
            );
            let byte_start = row.get("byte_start").and_then(Value::as_i64).unwrap();
            let byte_end = row.get("byte_end").and_then(Value::as_i64).unwrap();
            assert!(byte_start >= 0 && byte_end > byte_start);
            assert!(row.get("line_start").and_then(Value::as_i64).unwrap() >= 1);
        }
    }
    assert!(
        non_generated >= 3,
        "function, instruction and terminator rows"
    );
    // Coordinates resolve in the real source text.
    let bytes = SOURCE_RET7.as_bytes();
    for row in rows {
        if row.get("generated").and_then(Value::as_bool) == Some(false) {
            let start = row.get("byte_start").and_then(Value::as_i64).unwrap() as usize;
            let end = row.get("byte_end").and_then(Value::as_i64).unwrap() as usize;
            assert!(end <= bytes.len());
            let slice = std::str::from_utf8(&bytes[start..end]).unwrap();
            assert!(!slice.is_empty());
        }
    }
    let _ = document;
}

// These tests require the pinned Apple clang toolchain and Darwin tools (nm, dwarfdump).
#[cfg(target_os = "macos")]
#[test]
fn test_build_source_runs_and_emits_sidecars() {
    let dir = TmpDir::new("src-build");
    let src = dir.path().join("main.themis");
    fs::write(&src, SOURCE_RET7).unwrap();
    let (document, table) = load_source_document(&src, dir.path(), None).unwrap();
    let exe = dir.path().join("app");
    let artifacts = build_doc(&document, &exe, table);
    assert!(exe.exists());
    assert!(artifacts.provenance_path.exists());
    assert!(artifacts.build_record_path.exists());
    assert!(artifacts.span_table_path.exists());
    assert!(artifacts.source_map_path.exists());
    assert!(artifacts.object_path.exists());
    assert!(artifacts.assembly_path.exists());
    let out = run_exe(&exe);
    assert_eq!(out.status.code(), Some(7));
    let file_out = Command::new("/usr/bin/file").arg(&exe).output().unwrap();
    let file_text = String::from_utf8_lossy(&file_out.stdout);
    assert!(
        file_text.contains("Mach-O 64-bit executable arm64"),
        "file output: {}",
        file_text
    );
    // Provenance carries the pinned toolchain version.
    let provenance =
        themis_tir::parse_json_strict(&fs::read(&artifacts.provenance_path).unwrap()).unwrap();
    assert_eq!(
        provenance
            .get("toolchain")
            .and_then(|t| t.get("version"))
            .and_then(Value::as_str),
        Some("21.0.0")
    );
    assert_eq!(
        provenance
            .get("toolchain")
            .and_then(|t| t.get("build"))
            .and_then(Value::as_str),
        Some("clang-2100.5.3.3")
    );
    // All three projections hash the same span table.
    assert!(!artifacts.span_table_sha256.is_empty());
    assert!(artifacts.ir_text.contains("span_table_sha256="));
    assert!(artifacts.ir_text.contains(&artifacts.span_table_sha256));
}

// ---------------------------------------------------------------------------
// Provenance record
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
#[test]
fn test_provenance_record_abi_shape_and_pins() {
    let dir = TmpDir::new("prov");
    let exe = dir.path().join("app");
    let artifacts = build_doc(&entry_ret_doc("themis.prov.probe", 3), &exe, None);
    let value =
        themis_tir::parse_json_strict(&fs::read(&artifacts.provenance_path).unwrap()).unwrap();
    let keys: Vec<String> = value.as_object().unwrap().keys().cloned().collect();
    assert_eq!(
        keys,
        vec![
            "abi_profile_version",
            "attestation",
            "builder",
            "inputs",
            "lock",
            "recipe_version",
            "record_kind",
            "reproducible",
            "schema_version",
            "seed_compiler",
            "target",
            "toolchain"
        ]
    );
    assert_eq!(
        value.get("record_kind").and_then(Value::as_str),
        Some("build_provenance")
    );
    assert_eq!(
        value.get("schema_version").and_then(Value::as_str),
        Some("1.0")
    );
    // The default -O0 recipe keeps the baseline recipe identifier; the closed
    // ABI record claims reproducibility only because the linked executable is
    // byte-reproducible under the hermetic link rules.
    assert_eq!(
        value.get("recipe_version").and_then(Value::as_str),
        Some(RECIPE_VERSION)
    );
    assert_eq!(
        value.get("reproducible").and_then(Value::as_bool),
        Some(true)
    );
    let toolchain = value.get("toolchain").unwrap();
    assert_eq!(
        toolchain.get("bundle").and_then(Value::as_str),
        Some("Apple clang")
    );
    assert_eq!(
        toolchain.get("version").and_then(Value::as_str),
        Some("21.0.0")
    );
    assert_eq!(
        toolchain.get("build").and_then(Value::as_str),
        Some("clang-2100.5.3.3")
    );
    assert_eq!(
        toolchain.get("triple").and_then(Value::as_str),
        Some("arm64-apple-macosx14.0.0")
    );
    assert_eq!(
        toolchain.get("pin_form").and_then(Value::as_str),
        Some("major.minor.patch")
    );
    let tir_hash = value
        .get("inputs")
        .and_then(|inputs| inputs.get("tir_hash"))
        .unwrap();
    let digest = tir_hash.get("digest").and_then(Value::as_str).unwrap();
    assert_eq!(digest.len(), 64);
    assert!(digest.bytes().all(|byte| byte.is_ascii_hexdigit()));
    assert_eq!(
        tir_hash.get("hash_algorithm").and_then(Value::as_str),
        Some("sha-256")
    );
    // No host path or timestamp in the provenance record.
    let text = String::from_utf8_lossy(&fs::read(&artifacts.provenance_path).unwrap()).to_string();
    assert!(!text.contains("/Users/"));
    assert!(!text.contains("/var/"));
    assert!(!text.contains("recorded_at"));
}

#[cfg(target_os = "macos")]
#[test]
fn test_build_record_flags_and_output_digest() {
    let dir = TmpDir::new("record");
    let exe = dir.path().join("app");
    let artifacts = build_doc(&entry_ret_doc("themis.rec.probe", 1), &exe, None);
    let record =
        themis_tir::parse_json_strict(&fs::read(&artifacts.build_record_path).unwrap()).unwrap();
    let flags: Vec<String> = record
        .get("ir_compile_flags")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert!(flags.contains(&"-O0".to_string()));
    assert!(flags.contains(&"-g".to_string()));
    assert!(flags.contains(&"-gdwarf-5".to_string()));
    assert!(flags.contains(&"arm64-apple-macosx14.0.0".to_string()));
    assert_eq!(record.get("opt_level").and_then(Value::as_str), Some("O0"));
    // -O0 is the baseline: no optimisation flag and the minimal pinned clang
    // -O0 pass set is declared in the build record.
    assert!(record
        .get("llvm_pass_flags")
        .and_then(Value::as_array)
        .unwrap()
        .is_empty());
    let declared: Vec<String> = record
        .get("llvm_passes")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap().to_string())
        .collect();
    assert_eq!(
        declared,
        LLVM_PASSES_O0
            .iter()
            .map(|p| p.to_string())
            .collect::<Vec<_>>()
    );
    let link_flags: Vec<String> = record
        .get("link_flags")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap().to_string())
        .collect();
    assert!(link_flags.contains(&"-Wl,-S".to_string()));
    assert!(link_flags.contains(&"-Wl,-reproducible".to_string()));
    assert_eq!(
        record.get("reproducible_binary").and_then(Value::as_bool),
        Some(true)
    );
    // The link recipe records the fixed intermediate name and the copy step.
    let commands = record
        .get("commands")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap().to_string())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(commands.contains("/themis_out"));
    assert!(commands.contains("copy <tmp>/themis_out -> app"));
    assert!(commands.contains("--opt O0"));
    let output_digest = record
        .get("outputs")
        .and_then(|outputs| outputs.get("output_digest"))
        .and_then(|digest| digest.get("digest"))
        .and_then(Value::as_str)
        .unwrap();
    let exe_bytes = fs::read(&exe).unwrap();
    assert_eq!(output_digest, themis_tir::sha256_hex(&exe_bytes));
    assert_eq!(
        record
            .get("outputs")
            .and_then(|outputs| outputs.get("source_map_sha256"))
            .and_then(Value::as_str),
        Some(artifacts.source_map_sha256.as_str())
    );
    // Provenance sidecar bytes hash matches the recorded provenance_sha256.
    assert_eq!(
        record
            .get("outputs")
            .and_then(|outputs| outputs.get("provenance_sha256"))
            .and_then(Value::as_str),
        Some(artifacts.provenance_sha256.as_str())
    );
}

// ---------------------------------------------------------------------------
// Determinism
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
#[test]
fn test_determinism_two_builds_identical_ir_and_provenance() {
    let dir = TmpDir::new("determinism");
    let document = entry_ret_doc("themis.det.probe", 12);
    let first = build_doc(&document, &dir.path().join("a"), None);
    let second = build_doc(&document, &dir.path().join("b"), None);
    assert_eq!(first.ir_text, second.ir_text);
    assert_eq!(first.span_table_text, second.span_table_text);
    assert_eq!(first.provenance_text, second.provenance_text);
    assert_eq!(first.span_table_sha256, second.span_table_sha256);
    assert_eq!(first.module_meta_sha256, second.module_meta_sha256);
    assert_eq!(first.lowered.module_meta, second.lowered.module_meta);
    // Linked executables are byte-reproducible even though the output names
    // and directories differ: the link writes a fixed-basename intermediate
    // (`themis_out`) and strips the debug map before the content-derived UUID
    // and ad-hoc signature are computed.
    let first_bytes = fs::read(&first.exe).unwrap();
    let second_bytes = fs::read(&second.exe).unwrap();
    assert_eq!(
        first_bytes, second_bytes,
        "two builds from identical inputs must produce the same linked bytes"
    );
    assert!(
        first
            .build_record_text
            .contains(&themis_tir::sha256_hex(&first_bytes)),
        "build record output digest must hash the linked bytes"
    );
    // Both linked images execute and return the lowered value.
    for exe in [&first.exe, &second.exe] {
        let output = run_exe(exe);
        assert_eq!(output.status.code(), Some(12));
        assert!(output.stdout.is_empty());
        assert!(output.stderr.is_empty());
    }
}

#[cfg(target_os = "macos")]
#[test]
fn test_linked_executable_byte_reproducible_across_dirs_names_and_opt_levels() {
    // Different directory depths and output names: the linked bytes must not
    // depend on the `-o` path or name at any supported optimisation level.
    let dir = TmpDir::new("repro-paths");
    let document = entry_ret_doc("themis.repro.probe", 23);
    for level in ["O0", "O1", "O2"] {
        let first = build_doc_with_opt(
            &document,
            &dir.path().join(level).join("first").join("app"),
            None,
            level,
        );
        let second = build_doc_with_opt(
            &document,
            &dir.path().join(format!("{}-second", level)).join("renamed"),
            None,
            level,
        );
        let first_bytes = fs::read(&first.exe).unwrap();
        let second_bytes = fs::read(&second.exe).unwrap();
        assert_eq!(
            first_bytes, second_bytes,
            "{} builds from identical inputs must be byte-identical",
            level
        );
        assert_eq!(first.provenance_text, second.provenance_text);
        assert_eq!(first.lowered.ir, second.lowered.ir);
        // The linked image carries no temp build path or debug-map OSO paths.
        let haystack = &first_bytes;
        assert!(
            !haystack.windows(13).any(|w| w == b"themis-build-"),
            "{} executable must not embed the temp build directory",
            level
        );
        // Both copies run and return the lowered value.
        for exe in [&first.exe, &second.exe] {
            let output = run_exe(exe);
            assert_eq!(output.status.code(), Some(23), "{} executable runs", level);
            assert!(output.stdout.is_empty());
            assert!(output.stderr.is_empty());
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn test_opt_levels_o1_o2_build_run_and_record() {
    let dir = TmpDir::new("opt-levels");
    let document = entry_ret_doc("themis.opt.probe", 21);
    let baseline = build_doc(&document, &dir.path().join("app.O0"), None);
    let baseline_assembly = fs::read(&baseline.assembly_path).unwrap();
    for (level, declared) in [("O1", LLVM_PASSES_O1), ("O2", LLVM_PASSES_O2)] {
        let output = dir.path().join(format!("app.{}", level));
        let artifacts = build_doc_with_opt(&document, &output, None, level);
        assert_eq!(artifacts.opt_level, level);
        // The TIR lowering and span table are unchanged by the optimisation
        // level; only the provenance recipe binding (and therefore the
        // embedded module metadata) differs.
        assert_eq!(artifacts.span_table_text, baseline.span_table_text);
        assert_eq!(
            artifacts.lowered.span_table_sha256,
            baseline.lowered.span_table_sha256
        );
        assert_ne!(artifacts.module_meta_sha256, baseline.module_meta_sha256);
        let body = "define i64 @themis_main() #0 {\nb0:\n  ret i64 21\n}";
        assert!(
            artifacts.ir_text.contains(body),
            "lowered function body changed"
        );
        assert!(baseline.ir_text.contains(body));
        // The optimisation pipeline runs: the assembly listing changes.
        let assembly = fs::read(&artifacts.assembly_path).unwrap();
        assert_ne!(
            assembly, baseline_assembly,
            "{} must run the pinned clang optimisation pipeline",
            level
        );
        let record =
            themis_tir::parse_json_strict(&fs::read(&artifacts.build_record_path).unwrap())
                .unwrap();
        assert_eq!(record.get("opt_level").and_then(Value::as_str), Some(level));
        let pass_flags: Vec<String> = record
            .get("llvm_pass_flags")
            .and_then(Value::as_array)
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_string())
            .collect();
        assert_eq!(pass_flags, vec![format!("-{}", level)]);
        let declared_record: Vec<String> = record
            .get("llvm_passes")
            .and_then(Value::as_array)
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            declared_record,
            declared.iter().map(|p| p.to_string()).collect::<Vec<_>>()
        );
        let flags: Vec<String> = record
            .get("ir_compile_flags")
            .and_then(Value::as_array)
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_string())
            .collect();
        assert!(flags.contains(&format!("-{}", level)));
        assert!(!flags.contains(&"-O0".to_string()));
        assert_eq!(
            record.get("reproducible_binary").and_then(Value::as_bool),
            Some(true)
        );
        // The optimisation level is bound through the closed provenance record
        // via the recipe identifier, and the build record hashes the output.
        let provenance =
            themis_tir::parse_json_strict(artifacts.provenance_text.as_bytes()).unwrap();
        let expected_recipe = format!("{}+{}", RECIPE_VERSION, level);
        assert_eq!(
            provenance.get("recipe_version").and_then(Value::as_str),
            Some(expected_recipe.as_str())
        );
        assert_eq!(
            provenance.get("reproducible").and_then(Value::as_bool),
            Some(true)
        );
        let exe_bytes = fs::read(&output).unwrap();
        assert_eq!(
            record
                .get("outputs")
                .and_then(|outputs| outputs.get("output_digest"))
                .and_then(|digest| digest.get("digest"))
                .and_then(Value::as_str),
            Some(themis_tir::sha256_hex(&exe_bytes).as_str())
        );
        // The optimised executable runs and returns the lowered value.
        let output_result = run_exe(&output);
        assert_eq!(output_result.status.code(), Some(21));
        assert!(output_result.stdout.is_empty());
        assert!(output_result.stderr.is_empty());
    }
}

#[cfg(target_os = "macos")]
#[test]
fn test_invalid_opt_level_rejected_before_any_artifact() {
    let dir = TmpDir::new("opt-invalid");
    let document = entry_ret_doc("themis.opt.bad", 1);
    for level in ["O3", "Os", "Oz", "", "O"] {
        let safe = level.replace('/', "_").replace('.', "_");
        let output = dir.path().join(format!("bad-{}", safe));
        let error = build_doc_with_opt_result(&document, &output, level).unwrap_err();
        assert_eq!(error.code, "BUILD-E-UNSUPPORTED-OPT", "level {level:?}");
        assert!(
            !output.exists(),
            "no executable for rejected level {level:?}"
        );
        assert!(!dir.path().join(format!("bad-{}.ll", safe)).exists());
    }
    // Library mode accepts the same levels and rejects the rest.
    let library = dir.path().join("lib.O1.o");
    let library_document = library_doc("themis.opt.lib", 5);
    let artifacts = build_library_with_opt(
        BuildRequest {
            document: library_document.clone(),
            span_table: None,
            output: library.clone(),
            driver_version: crate::PASS_VERSION.to_string(),
            host_bindings: Vec::new(),
        },
        "O1",
    )
    .expect("library build at O1");
    assert_eq!(artifacts.opt_level, "O1");
    let record =
        themis_tir::parse_json_strict(&fs::read(&artifacts.build_record_path).unwrap()).unwrap();
    assert_eq!(record.get("opt_level").and_then(Value::as_str), Some("O1"));
    assert_eq!(
        record
            .get("llvm_pass_flags")
            .and_then(Value::as_array)
            .map(|flags| flags.len()),
        Some(1)
    );
    let library_error = build_library_with_opt(
        BuildRequest {
            document: library_document,
            span_table: None,
            output: dir.path().join("lib.bad.o"),
            driver_version: crate::PASS_VERSION.to_string(),
            host_bindings: Vec::new(),
        },
        "O3",
    )
    .unwrap_err();
    assert_eq!(library_error.code, "BUILD-E-UNSUPPORTED-OPT");
}

#[cfg(target_os = "macos")]
#[test]
fn escaped_symbols_clean_in_nm() {
    let dir = TmpDir::new("nm-escape");
    let document = DocBuilder::new("pkg.c1")
        .export(export_fn("themis_main", "pkg.c1/fn#0", vec![], t_i64()))
        .export(export_fn("main", "pkg.c1/fn#1", vec![], t_i64()))
        .add_fn(
            "f0",
            "pkg.c1/fn#0",
            "themis_main",
            "public",
            vec![],
            t_i64(),
            vec![block("b0", vec![], vec![const_i64("v0", 0)], ret("v0"))],
            vec![],
        )
        .add_fn(
            "f1",
            "pkg.c1/fn#1",
            "main",
            "public",
            vec![],
            t_i64(),
            vec![block("b0", vec![], vec![const_i64("v1", 0)], ret("v1"))],
            vec![],
        )
        .add_fn(
            "f2",
            "pkg.c1/fn#2",
            "priv",
            "private",
            vec![],
            t_i64(),
            vec![block("b0", vec![], vec![const_i64("v2", 0)], ret("v2"))],
            vec![],
        )
        .build();
    let exe = dir.path().join("app");
    let artifacts = build_doc(&document, &exe, None);
    let out = Command::new("/usr/bin/nm")
        .arg("-m")
        .arg(&artifacts.exe)
        .output()
        .expect("run nm");
    assert!(
        out.status.success(),
        "nm failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let mut saw_main = false;
    let mut saw_private = false;
    let mut checked = 0usize;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.ends_with(':') {
            continue;
        }
        let first = trimmed.chars().next().unwrap();
        if !(first.is_ascii_hexdigit() || first == '(') {
            continue;
        }
        let without_from = trimmed
            .split_once(" (from ")
            .map(|(left, _)| left)
            .unwrap_or(trimmed);
        let token = without_from.split_whitespace().last().unwrap();
        // ABI section 3.3 constrains Themis-emitted symbols; symbols pulled in
        // from the linked host runtime static library (Rust std internals) are
        // outside the emitted-name grammar.
        if token.starts_with("_themis") || token.starts_with("themis_") {
            assert!(
                token
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_'),
                "non-plain nm symbol {:?} in line {:?}",
                token,
                line
            );
        }
        if token == "_themis_pkg_x2ec1__main" {
            saw_main = true;
        }
        if token == "_themis_fn_pkg_x2ec1__pkg_x2ec1_x2ffn_x232"
            || token == "themis_fn_pkg_x2ec1__pkg_x2ec1_x2ffn_x232"
        {
            saw_private = true;
        }
        checked += 1;
    }
    assert!(checked > 0, "nm produced no symbols");
    assert!(saw_main, "missing _themis_pkg_x2ec1__main in nm output");
    assert!(saw_private, "missing escaped private symbol in nm output");
}

// ---------------------------------------------------------------------------
// Differential corpus: native vs reference evaluator (themis-vm)
// ---------------------------------------------------------------------------

fn scalar_entry(module_id: &str, fns: Vec<(String, Value)>, exports: Value) -> Value {
    let mut builder = DocBuilder::new(module_id).export(exports);
    for (id, function) in fns {
        let _ = id;
        let function_id = function
            .get("id")
            .and_then(Value::as_str)
            .unwrap()
            .to_string();
        let symbol_id = function
            .get("symbol_id")
            .and_then(Value::as_str)
            .unwrap()
            .to_string();
        let display_name = function
            .get("display_name")
            .and_then(Value::as_str)
            .unwrap()
            .to_string();
        let visibility = function
            .get("visibility")
            .and_then(Value::as_str)
            .unwrap()
            .to_string();
        let params = function
            .get("signature")
            .and_then(|sig| sig.get("params"))
            .and_then(Value::as_array)
            .unwrap()
            .clone();
        let result = function
            .get("signature")
            .and_then(|sig| sig.get("result"))
            .unwrap()
            .clone();
        let blocks = function.get("regions").and_then(Value::as_array).unwrap()[0]
            .get("blocks")
            .and_then(Value::as_array)
            .unwrap()
            .clone();
        builder = builder.add_fn(
            &function_id,
            &symbol_id,
            &display_name,
            &visibility,
            params,
            result,
            blocks,
            vec![],
        );
    }
    builder.build()
}

fn fn_value(
    id: &str,
    symbol_id: &str,
    display_name: &str,
    visibility: &str,
    params: Vec<Value>,
    result: Value,
    blocks: Vec<Value>,
) -> Value {
    make_function(
        id,
        symbol_id,
        display_name,
        visibility,
        params,
        result,
        blocks,
        vec![],
    )
}

fn differential_programs() -> Vec<(&'static str, Value)> {
    let mut programs = Vec::new();
    let mk = |module_id: &str, fns: Vec<Value>, export: Value| {
        scalar_entry(
            module_id,
            vec![("f0".to_string(), fns[0].clone())],
            export.clone(),
        )
    };

    // 1. const return.
    programs.push((
        "const_ret",
        mk(
            "diff.t01",
            vec![fn_value(
                "f0",
                "diff.t01/fn#0",
                "themis_main",
                "public",
                vec![],
                t_i64(),
                vec![block("b0", vec![], vec![const_i64("v0", 42)], ret("v0"))],
            )],
            export_fn("themis_main", "diff.t01/fn#0", vec![], t_i64()),
        ),
    ));

    // 2. arithmetic.
    programs.push((
        "arith",
        mk(
            "diff.t02",
            vec![fn_value(
                "f0",
                "diff.t02/fn#0",
                "themis_main",
                "public",
                vec![],
                t_i64(),
                vec![block(
                    "b0",
                    vec![],
                    vec![
                        const_i64("v0", 7),
                        const_i64("v1", 5),
                        binop("v2", "add", t_i64(), "v0", "v1"),
                        binop("v3", "sub", t_i64(), "v2", "v1"),
                        binop("v4", "mul", t_i64(), "v3", "v0"),
                    ],
                    ret("v4"),
                )],
            )],
            export_fn("themis_main", "diff.t02/fn#0", vec![], t_i64()),
        ),
    ));

    // 3. comparison + if/else.
    programs.push((
        "cond_br",
        mk(
            "diff.t03",
            vec![fn_value(
                "f0",
                "diff.t03/fn#0",
                "themis_main",
                "public",
                vec![],
                t_i64(),
                vec![
                    block(
                        "b0",
                        vec![],
                        vec![
                            const_i64("v0", 3),
                            const_i64("v1", 9),
                            binop("v2", "lt", t_bool(), "v0", "v1"),
                        ],
                        cond_br("v2", "b1", "b2"),
                    ),
                    block("b1", vec![], vec![const_i64("v3", 11)], ret("v3")),
                    block("b2", vec![], vec![const_i64("v4", 22)], ret("v4")),
                ],
            )],
            export_fn("themis_main", "diff.t03/fn#0", vec![], t_i64()),
        ),
    ));

    // 4. direct call to helper.
    programs.push(("call_helper", {
        let f1 = fn_value(
            "f1",
            "diff.t04/fn#1",
            "inc",
            "private",
            vec![t_i64()],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![const_i64("v1", 9), binop("v2", "add", t_i64(), "v0", "v1")],
                ret("v2"),
            )],
        );
        let f0 = fn_value(
            "f0",
            "diff.t04/fn#0",
            "themis_main",
            "public",
            vec![],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![const_i64("v0", 5), call("v1", "f1", t_i64(), vec!["v0"])],
                ret("v1"),
            )],
        );
        let mut builder = DocBuilder::new("diff.t04").export(export_fn(
            "themis_main",
            "diff.t04/fn#0",
            vec![],
            t_i64(),
        ));
        for (id, f) in [("f0", f0), ("f1", f1)] {
            let params = f
                .get("signature")
                .unwrap()
                .get("params")
                .unwrap()
                .as_array()
                .unwrap()
                .clone();
            let result = f.get("signature").unwrap().get("result").unwrap().clone();
            let blocks = f.get("regions").unwrap().as_array().unwrap()[0]
                .get("blocks")
                .unwrap()
                .as_array()
                .unwrap()
                .clone();
            builder = builder.add_fn(
                id,
                f.get("symbol_id").unwrap().as_str().unwrap(),
                f.get("display_name").unwrap().as_str().unwrap(),
                f.get("visibility").unwrap().as_str().unwrap(),
                params,
                result,
                blocks,
                vec![],
            );
        }
        builder.build()
    }));

    // 5. recursive factorial(5) = 120.
    programs.push(("recursive_factorial", {
        let f1_blocks = vec![
            block(
                "b0",
                vec![],
                vec![const_i64("v1", 1), binop("v2", "lt", t_bool(), "v0", "v1")],
                cond_br("v2", "b1", "b2"),
            ),
            block("b1", vec![], vec![const_i64("v3", 1)], ret("v3")),
            block(
                "b2",
                vec![],
                vec![
                    const_i64("v4", 1),
                    binop("v5", "sub", t_i64(), "v0", "v4"),
                    call("v6", "f1", t_i64(), vec!["v5"]),
                    binop("v7", "mul", t_i64(), "v0", "v6"),
                ],
                ret("v7"),
            ),
        ];
        let f1 = fn_value(
            "f1",
            "diff.t05/fn#1",
            "fact",
            "private",
            vec![t_i64()],
            t_i64(),
            f1_blocks,
        );
        let f0 = fn_value(
            "f0",
            "diff.t05/fn#0",
            "themis_main",
            "public",
            vec![],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![const_i64("v0", 5), call("v1", "f1", t_i64(), vec!["v0"])],
                ret("v1"),
            )],
        );
        let mut builder = DocBuilder::new("diff.t05").export(export_fn(
            "themis_main",
            "diff.t05/fn#0",
            vec![],
            t_i64(),
        ));
        for (id, f) in [("f0", f0), ("f1", f1)] {
            let params = f
                .get("signature")
                .unwrap()
                .get("params")
                .unwrap()
                .as_array()
                .unwrap()
                .clone();
            let result = f.get("signature").unwrap().get("result").unwrap().clone();
            let blocks = f.get("regions").unwrap().as_array().unwrap()[0]
                .get("blocks")
                .unwrap()
                .as_array()
                .unwrap()
                .clone();
            builder = builder.add_fn(
                id,
                f.get("symbol_id").unwrap().as_str().unwrap(),
                f.get("display_name").unwrap().as_str().unwrap(),
                f.get("visibility").unwrap().as_str().unwrap(),
                params,
                result,
                blocks,
                vec![],
            );
        }
        builder.build()
    }));

    // 6. equality path false.
    programs.push((
        "bool_eq_false",
        mk(
            "diff.t06",
            vec![fn_value(
                "f0",
                "diff.t06/fn#0",
                "themis_main",
                "public",
                vec![],
                t_i64(),
                vec![
                    block(
                        "b0",
                        vec![],
                        vec![
                            const_i64("v0", 4),
                            const_i64("v1", 4),
                            binop("v2", "eq", t_bool(), "v0", "v1"),
                        ],
                        cond_br("v2", "b1", "b2"),
                    ),
                    block("b1", vec![], vec![const_i64("v3", 1)], ret("v3")),
                    block("b2", vec![], vec![const_i64("v4", 0)], ret("v4")),
                ],
            )],
            export_fn("themis_main", "diff.t06/fn#0", vec![], t_i64()),
        ),
    ));

    // 7. three-level call chain.
    programs.push(("call_chain3", {
        let f1 = fn_value(
            "f1",
            "diff.t07/fn#1",
            "inc1",
            "private",
            vec![t_i64()],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![const_i64("v1", 1), binop("v2", "add", t_i64(), "v0", "v1")],
                ret("v2"),
            )],
        );
        let f2 = fn_value(
            "f2",
            "diff.t07/fn#2",
            "inc2",
            "private",
            vec![t_i64()],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![
                    const_i64("v1", 2),
                    call("v2", "f1", t_i64(), vec!["v0"]),
                    binop("v3", "add", t_i64(), "v2", "v1"),
                ],
                ret("v3"),
            )],
        );
        let f0 = fn_value(
            "f0",
            "diff.t07/fn#0",
            "themis_main",
            "public",
            vec![],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![const_i64("v0", 10), call("v1", "f2", t_i64(), vec!["v0"])],
                ret("v1"),
            )],
        );
        let mut builder = DocBuilder::new("diff.t07").export(export_fn(
            "themis_main",
            "diff.t07/fn#0",
            vec![],
            t_i64(),
        ));
        for (id, f) in [("f0", f0), ("f1", f1), ("f2", f2)] {
            let params = f
                .get("signature")
                .unwrap()
                .get("params")
                .unwrap()
                .as_array()
                .unwrap()
                .clone();
            let result = f.get("signature").unwrap().get("result").unwrap().clone();
            let blocks = f.get("regions").unwrap().as_array().unwrap()[0]
                .get("blocks")
                .unwrap()
                .as_array()
                .unwrap()
                .clone();
            builder = builder.add_fn(
                id,
                f.get("symbol_id").unwrap().as_str().unwrap(),
                f.get("display_name").unwrap().as_str().unwrap(),
                f.get("visibility").unwrap().as_str().unwrap(),
                params,
                result,
                blocks,
                vec![],
            );
        }
        builder.build()
    }));

    // 8. exit status masks to low 8 bits (300 -> 44).
    programs.push((
        "exit_mask_300",
        mk(
            "diff.t08",
            vec![fn_value(
                "f0",
                "diff.t08/fn#0",
                "themis_main",
                "public",
                vec![],
                t_i64(),
                vec![block("b0", vec![], vec![const_i64("v0", 300)], ret("v0"))],
            )],
            export_fn("themis_main", "diff.t08/fn#0", vec![], t_i64()),
        ),
    ));

    // 9. zero exit status.
    programs.push((
        "exit_zero",
        mk(
            "diff.t09",
            vec![fn_value(
                "f0",
                "diff.t09/fn#0",
                "themis_main",
                "public",
                vec![],
                t_i64(),
                vec![block("b0", vec![], vec![const_i64("v0", 0)], ret("v0"))],
            )],
            export_fn("themis_main", "diff.t09/fn#0", vec![], t_i64()),
        ),
    ));

    // 10. boolean comparison passes values through a call.
    programs.push(("bool_via_call", {
        let f1 = fn_value(
            "f1",
            "diff.t10/fn#1",
            "is_low",
            "private",
            vec![t_i64()],
            t_bool(),
            vec![block(
                "b0",
                vec![],
                vec![const_i64("v1", 6), binop("v2", "lt", t_bool(), "v0", "v1")],
                ret("v2"),
            )],
        );
        let f0 = fn_value(
            "f0",
            "diff.t10/fn#0",
            "themis_main",
            "public",
            vec![],
            t_i64(),
            vec![
                block(
                    "b0",
                    vec![],
                    vec![const_i64("v0", 2), call("v1", "f1", t_bool(), vec!["v0"])],
                    cond_br("v1", "b1", "b2"),
                ),
                block("b1", vec![], vec![const_i64("v2", 55)], ret("v2")),
                block("b2", vec![], vec![const_i64("v3", 66)], ret("v3")),
            ],
        );
        let mut builder = DocBuilder::new("diff.t10").export(export_fn(
            "themis_main",
            "diff.t10/fn#0",
            vec![],
            t_i64(),
        ));
        for (id, f) in [("f0", f0), ("f1", f1)] {
            let params = f
                .get("signature")
                .unwrap()
                .get("params")
                .unwrap()
                .as_array()
                .unwrap()
                .clone();
            let result = f.get("signature").unwrap().get("result").unwrap().clone();
            let blocks = f.get("regions").unwrap().as_array().unwrap()[0]
                .get("blocks")
                .unwrap()
                .as_array()
                .unwrap()
                .clone();
            builder = builder.add_fn(
                id,
                f.get("symbol_id").unwrap().as_str().unwrap(),
                f.get("display_name").unwrap().as_str().unwrap(),
                f.get("visibility").unwrap().as_str().unwrap(),
                params,
                result,
                blocks,
                vec![],
            );
        }
        builder.build()
    }));

    // 11. arithmetic with subtraction producing small positive result.
    programs.push((
        "arith_negative_operand",
        mk(
            "diff.t11",
            vec![fn_value(
                "f0",
                "diff.t11/fn#0",
                "themis_main",
                "public",
                vec![],
                t_i64(),
                vec![block(
                    "b0",
                    vec![],
                    vec![
                        const_i64("v0", 100),
                        const_i64("v1", 250),
                        binop("v2", "sub", t_i64(), "v0", "v1"),
                        binop("v3", "add", t_i64(), "v2", "v0"),
                    ],
                    ret("v3"),
                )],
            )],
            export_fn("themis_main", "diff.t11/fn#0", vec![], t_i64()),
        ),
    ));

    // 12. two helper calls summed.
    programs.push(("two_helpers", {
        let f1 = fn_value(
            "f1",
            "diff.t12/fn#1",
            "double",
            "private",
            vec![t_i64()],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![const_i64("v1", 2), binop("v2", "mul", t_i64(), "v0", "v1")],
                ret("v2"),
            )],
        );
        let f2 = fn_value(
            "f2",
            "diff.t12/fn#2",
            "triple",
            "private",
            vec![t_i64()],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![const_i64("v1", 3), binop("v2", "mul", t_i64(), "v0", "v1")],
                ret("v2"),
            )],
        );
        let f0 = fn_value(
            "f0",
            "diff.t12/fn#0",
            "themis_main",
            "public",
            vec![],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![
                    const_i64("v0", 4),
                    const_i64("v1", 5),
                    call("v2", "f1", t_i64(), vec!["v0"]),
                    call("v3", "f2", t_i64(), vec!["v1"]),
                    binop("v4", "add", t_i64(), "v2", "v3"),
                ],
                ret("v4"),
            )],
        );
        let mut builder = DocBuilder::new("diff.t12").export(export_fn(
            "themis_main",
            "diff.t12/fn#0",
            vec![],
            t_i64(),
        ));
        for (id, f) in [("f0", f0), ("f1", f1), ("f2", f2)] {
            let params = f
                .get("signature")
                .unwrap()
                .get("params")
                .unwrap()
                .as_array()
                .unwrap()
                .clone();
            let result = f.get("signature").unwrap().get("result").unwrap().clone();
            let blocks = f.get("regions").unwrap().as_array().unwrap()[0]
                .get("blocks")
                .unwrap()
                .as_array()
                .unwrap()
                .clone();
            builder = builder.add_fn(
                id,
                f.get("symbol_id").unwrap().as_str().unwrap(),
                f.get("display_name").unwrap().as_str().unwrap(),
                f.get("visibility").unwrap().as_str().unwrap(),
                params,
                result,
                blocks,
                vec![],
            );
        }
        builder.build()
    }));

    // 13. six-function module with calls and conditions.
    programs.push(("module_multi_fn", {
        let mut builder = DocBuilder::new("diff.t13").export(export_fn(
            "themis_main",
            "diff.t13/fn#0",
            vec![],
            t_i64(),
        ));
        let mut fns = Vec::new();
        fns.push(fn_value(
            "f0",
            "diff.t13/fn#0",
            "themis_main",
            "public",
            vec![],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![const_i64("v0", 7), call("v1", "f1", t_i64(), vec!["v0"])],
                ret("v1"),
            )],
        ));
        for index in 1..=5 {
            let id = format!("f{}", index);
            let symbol = format!("diff.t13/fn#{}", index);
            let display = format!("h{}", index);
            let blocks = vec![
                block(
                    "b0",
                    vec![],
                    vec![const_i64("v1", 3), binop("v2", "lt", t_bool(), "v0", "v1")],
                    cond_br("v2", "b1", "b2"),
                ),
                block(
                    "b1",
                    vec![],
                    vec![const_i64("v3", 0), binop("v4", "add", t_i64(), "v0", "v3")],
                    ret("v4"),
                ),
                block(
                    "b2",
                    vec![],
                    vec![const_i64("v5", 1), binop("v6", "add", t_i64(), "v0", "v5")],
                    ret("v6"),
                ),
            ];
            fns.push(fn_value(
                &id,
                &symbol,
                &display,
                "private",
                vec![t_i64()],
                t_i64(),
                blocks,
            ));
        }
        for f in &fns {
            let params = f
                .get("signature")
                .unwrap()
                .get("params")
                .unwrap()
                .as_array()
                .unwrap()
                .clone();
            let result = f.get("signature").unwrap().get("result").unwrap().clone();
            let blocks = f.get("regions").unwrap().as_array().unwrap()[0]
                .get("blocks")
                .unwrap()
                .as_array()
                .unwrap()
                .clone();
            builder = builder.add_fn(
                f.get("id").unwrap().as_str().unwrap(),
                f.get("symbol_id").unwrap().as_str().unwrap(),
                f.get("display_name").unwrap().as_str().unwrap(),
                f.get("visibility").unwrap().as_str().unwrap(),
                params,
                result,
                blocks,
                vec![],
            );
        }
        builder.build()
    }));

    programs
}

#[cfg(target_os = "macos")]
#[test]
fn test_differential_corpus_native_vs_vm() {
    let dir = TmpDir::new("diff");
    let programs = differential_programs();
    assert!(programs.len() >= 12);
    let mut cases = Vec::new();
    let mut passed = 0usize;
    println!("corpus                 | vm outcome          | native exit | status");
    for (name, document) in &programs {
        let exec = themis_tir_opt::eval::document_to_vm(document)
            .unwrap_or_else(|e| panic!("{} not in DB-0.1: {}", name, e));
        let outcomes = themis_tir_opt::eval::evaluate(&exec).unwrap();
        assert_eq!(outcomes.len(), 1, "{}: single zero-arg vector", name);
        let vm_outcome = outcomes[0].clone();
        let expected_i64: i64 = vm_outcome
            .strip_prefix("value:i64:")
            .unwrap_or_else(|| panic!("{}: unexpected vm outcome {}", name, vm_outcome))
            .parse()
            .unwrap();
        let exe = dir.path().join(format!("{}.exe", name));
        build_doc(document, &exe, None);
        let out = run_exe(&exe);
        let code = out.status.code().expect("native exit code");
        let expected_exit = (expected_i64 & 0xFF) as i32;
        let equal = code == expected_exit;
        if equal {
            passed += 1;
        }
        println!(
            "{:<22} | {:<19} | {:<11} | {}",
            name,
            vm_outcome,
            code,
            if equal { "equal" } else { "MISMATCH" }
        );
        cases.push(obj(vec![
            ("name", s(name)),
            ("vm_outcome", s(&vm_outcome)),
            ("native_exit", i(code as i64)),
            ("expected_exit", i(expected_exit as i64)),
            ("equal", b(equal)),
        ]));
    }
    assert_eq!(passed, programs.len(), "differential mismatch in corpus");
    let report = obj(vec![
        ("schema_version", s("1.0")),
        ("record_kind", s("differential_report")),
        ("evaluator_id", s("themis-vm.reference-tir-eval")),
        ("native_driver", s("themis-build")),
        ("tir_schema_version", s(crate::TIR_SCHEMA_VERSION)),
        ("defined_behaviour_subset", s("DB-0.1")),
        ("cases", arr(cases)),
        (
            "summary",
            obj(vec![
                ("total", i(programs.len() as i64)),
                ("passed", i(passed as i64)),
                ("failed", i(0)),
            ]),
        ),
    ]);
    let report_path = dir.path().join("differential_report.json");
    fs::write(&report_path, crate::build::canonical_text(&report).unwrap()).unwrap();
    let parsed = themis_tir::parse_json_strict(&fs::read(&report_path).unwrap()).unwrap();
    assert_eq!(
        parsed
            .get("summary")
            .and_then(|s| s.get("passed"))
            .and_then(Value::as_i64),
        Some(programs.len() as i64)
    );
}

// ---------------------------------------------------------------------------
// Panic / runtime-check trace and unsupported constructs
// ---------------------------------------------------------------------------

fn panic_check(check_id: &str, failure_behavior: &str, instruction: &str) -> Value {
    obj(vec![
        ("check_id", s(check_id)),
        ("check_kind", s("external_condition")),
        ("condition", s("panic condition")),
        (
            "program_point",
            obj(vec![
                ("function", s("f0")),
                ("block", s("b0")),
                ("instruction", s(instruction)),
            ]),
        ),
        (
            "inputs",
            arr(vec![obj(vec![("value", s("v0")), ("role", s("operand"))])]),
        ),
        ("failure_behavior", s(failure_behavior)),
        ("mandatory", b(true)),
        ("policy_selected", b(false)),
        ("removable_under", Value::Null),
        (
            "evidence_ref",
            obj(vec![("artifact", s("test")), ("section", s("s"))]),
        ),
    ])
}

fn panic_doc(failure_behavior: &str) -> Value {
    let check = panic_check("rc.f0.b0.0", failure_behavior, "v1");
    DocBuilder::new("themis.panic.probe")
        .check(check)
        .export(export_fn(
            "themis_main",
            "themis.panic.probe/fn#0",
            vec![],
            t_i64(),
        ))
        .add_fn(
            "f0",
            "themis.panic.probe/fn#0",
            "themis_main",
            "public",
            vec![],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![
                    const_i64("v0", 1),
                    inst(
                        "panic",
                        "v1",
                        t_unit(),
                        vec![
                            ("class", s("invariant_violation")),
                            ("operand", s("v0")),
                            ("path_id", s("p.panic.1")),
                            ("runtime_check_id", s("rc.f0.b0.0")),
                            ("termination", s("abort")),
                        ],
                    ),
                ],
                unreachable(),
            )],
            vec![("runtime_check_ids", arr(vec![s("rc.f0.b0.0")]))],
        )
        .build()
}

#[cfg(target_os = "macos")]
#[test]
fn test_panic_abort_runtime_check_traceable() {
    let dir = TmpDir::new("panic-abort");
    let exe = dir.path().join("panic");
    let artifacts = build_doc(&panic_doc("abort"), &exe, None);
    let out = run_exe(&exe);
    // abort() -> SIGABRT.
    assert_eq!(
        out.status.signal(),
        Some(6),
        "expected SIGABRT, got {:?}",
        out.status
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    let record_prefix = "themis.runtime_check.v1;check_id=rc.f0.b0.0;check_kind=external_condition;failure_behavior=abort;program_point=f0.b0.v1;mandatory=1";
    assert!(
        stderr.starts_with("themis-runtime-check: "),
        "stderr: {}",
        stderr
    );
    assert!(stderr.contains("check_id=rc.f0.b0.0"), "stderr: {}", stderr);
    assert!(
        stderr.contains(record_prefix),
        "stderr: {} (expected record {})",
        stderr,
        record_prefix
    );
    assert!(artifacts
        .ir_text
        .contains("themis.runtime_check.v1;check_id=rc.f0.b0.0"));
    let meta = themis_tir::parse_json_strict(&artifacts.lowered.module_meta.as_bytes()).unwrap();
    let checks = meta
        .get("runtime_checks")
        .and_then(Value::as_array)
        .unwrap();
    assert_eq!(checks.len(), 1);
    assert_eq!(
        checks[0].get("check_id").and_then(Value::as_str),
        Some("rc.f0.b0.0")
    );
}

#[cfg(target_os = "macos")]
#[test]
fn test_panic_trap_runtime_check_signals_trap() {
    let dir = TmpDir::new("panic-trap");
    let exe = dir.path().join("trap");
    build_doc(&panic_doc("trap"), &exe, None);
    let out = run_exe(&exe);
    assert_eq!(out.status.signal(), Some(5), "expected SIGTRAP (brk #0)");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("failure_behavior=trap;"));
    assert!(stderr.contains("check_id=rc.f0.b0.0"));
}

#[cfg(target_os = "macos")]
#[test]
fn test_unsupported_construct_rejected_not_silent() {
    let dir = TmpDir::new("unsupported");
    let document = DocBuilder::new("themis.unsupported.probe")
        .termination("unwind")
        .export(export_fn(
            "themis_main",
            "themis.unsupported.probe/fn#0",
            vec![],
            t_i64(),
        ))
        .add_fn(
            "f0",
            "themis.unsupported.probe/fn#0",
            "themis_main",
            "public",
            vec![],
            t_i64(),
            vec![block("b0", vec![], vec![const_i64("v0", 1)], ret("v0"))],
            vec![],
        )
        .build();
    let exe = dir.path().join("bad");
    let error = build(BuildRequest {
        document,
        span_table: None,
        output: exe.clone(),
        driver_version: crate::PASS_VERSION.to_string(),
        host_bindings: Vec::new(),
    })
    .unwrap_err();
    assert_eq!(error.code, "LLVM-E-UNSUPPORTED");
    assert!(!exe.exists());
    assert!(error.message.contains("unwind"));
}

#[cfg(target_os = "macos")]
#[test]
fn test_missing_entry_rejected() {
    let dir = TmpDir::new("no-entry");
    let document = DocBuilder::new("themis.noentry.probe")
        .add_fn(
            "f0",
            "themis.noentry.probe/fn#0",
            "not_main",
            "public",
            vec![],
            t_i64(),
            vec![block("b0", vec![], vec![const_i64("v0", 1)], ret("v0"))],
            vec![],
        )
        .build();
    let error = build(BuildRequest {
        document,
        span_table: None,
        output: dir.path().join("lib"),
        driver_version: crate::PASS_VERSION.to_string(),
        host_bindings: Vec::new(),
    })
    .unwrap_err();
    assert_eq!(error.code, "BUILD-E-ENTRY");
}

// ---------------------------------------------------------------------------
// Debug projection and single-table trace
// ---------------------------------------------------------------------------

fn file_span(
    content: &str,
    line: usize,
    col_start: usize,
    len: usize,
) -> (i64, i64, i64, i64, i64, i64) {
    // line is 1-based, col_start is 1-based, len is bytes.
    let mut offset = 0usize;
    for (index, text_line) in content.split_inclusive('\n').enumerate() {
        if index + 1 == line {
            break;
        }
        offset += text_line.len();
    }
    let byte_start = offset + (col_start - 1);
    let byte_end = byte_start + len;
    (
        byte_start as i64,
        byte_end as i64,
        line as i64,
        col_start as i64,
        line as i64,
        (col_start + len) as i64,
    )
}

fn table_row(
    ordinal: i64,
    node_id: &str,
    node_kind: &str,
    placement: Option<(&str, &str, usize, usize, usize)>,
) -> Value {
    // placement: (file, content, line, col_start, len)
    let mut row = BTreeMap::new();
    row.insert("ordinal".to_string(), i(ordinal));
    row.insert("tir_node_id".to_string(), s(node_id));
    row.insert("node_kind".to_string(), s(node_kind));
    if let Some((file, content, line, col, len)) = placement {
        let (byte_start, byte_end, line_start, col_start, line_end, col_end) =
            file_span(content, line, col, len);
        row.insert("source_file".to_string(), s(file));
        row.insert("byte_start".to_string(), i(byte_start));
        row.insert("byte_end".to_string(), i(byte_end));
        row.insert("line_start".to_string(), i(line_start));
        row.insert("col_start".to_string(), i(col_start));
        row.insert("line_end".to_string(), i(line_end));
        row.insert("col_end".to_string(), i(col_end));
        row.insert("generated".to_string(), b(false));
    } else {
        row.insert("source_file".to_string(), s(""));
        for key in [
            "byte_start",
            "byte_end",
            "line_start",
            "col_start",
            "line_end",
            "col_end",
        ] {
            row.insert(key.to_string(), i(0));
        }
        row.insert("generated".to_string(), b(true));
    }
    Value::Object(row)
}

fn table_from_placements(
    document: &Value,
    placements: &[(&str, Option<(&str, &str, usize, usize, usize)>)],
) -> Value {
    let source_revision = document
        .get("source_revision")
        .and_then(Value::as_str)
        .unwrap();
    let module_id = document
        .get("module")
        .and_then(|m| m.get("module_id"))
        .and_then(Value::as_str)
        .unwrap();
    let mut rows = Vec::new();
    let mut ordinal = 0i64;
    let functions = document
        .get("module")
        .and_then(|m| m.get("functions"))
        .and_then(Value::as_array)
        .unwrap();
    let find = |node: &str| -> Option<(&str, &str, usize, usize, usize)> {
        placements
            .iter()
            .find(|(id, _)| *id == node)
            .and_then(|(_, placement)| *placement)
    };
    for function in functions {
        let fn_id = function.get("id").and_then(Value::as_str).unwrap();
        rows.push(table_row(ordinal, fn_id, "function", find(fn_id)));
        ordinal += 1;
        for region in function.get("regions").and_then(Value::as_array).unwrap() {
            for block in region.get("blocks").and_then(Value::as_array).unwrap() {
                let block_id = block.get("id").and_then(Value::as_str).unwrap();
                let block_node = format!("{}.{}", fn_id, block_id);
                rows.push(table_row(ordinal, &block_node, "block", find(&block_node)));
                ordinal += 1;
                for instr in block.get("instructions").and_then(Value::as_array).unwrap() {
                    let instr_id = instr.get("id").and_then(Value::as_str).unwrap();
                    let node = format!("{}.{}", block_node, instr_id);
                    rows.push(table_row(ordinal, &node, "instruction", find(&node)));
                    ordinal += 1;
                }
                let term_node = format!("{}.term", block_node);
                rows.push(table_row(
                    ordinal,
                    &term_node,
                    "terminator",
                    find(&term_node),
                ));
                ordinal += 1;
            }
        }
    }
    obj(vec![
        ("schema_version", s("1.0")),
        ("record_kind", s("span_table")),
        ("abi_profile_version", s("0.0.1")),
        ("tir_schema_version", s(crate::TIR_SCHEMA_VERSION)),
        ("source_revision", s(source_revision)),
        ("module_id", s(module_id)),
        ("rows", arr(rows)),
    ])
}

const SRC_A: &str =
    "// primary source file\nfn themis_main() -> Int do\n  let n = 5\n  ret inc(n)\nend\n";
const SRC_B: &str = "// helper source file\nfn inc(x: Int) -> Int do\n  let y = x add 1\n  let z = y mul 2\n  ret z\nend\n";

fn debug_fixture() -> (Value, Value, TmpDir) {
    let dir = TmpDir::new("debugfx");
    fs::create_dir_all(dir.path().join("src")).unwrap();
    fs::write(dir.path().join("src/a.themis"), SRC_A).unwrap();
    fs::write(dir.path().join("src/b.themis"), SRC_B).unwrap();
    let document = DocBuilder::new("themis.debug.probe")
        .revision("sha256:debug-fixture")
        .export(export_fn(
            "themis_main",
            "themis.debug.probe/fn#0",
            vec![],
            t_i64(),
        ))
        .add_fn(
            "f0",
            "themis.debug.probe/fn#0",
            "themis_main",
            "public",
            vec![],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![const_i64("v0", 5), call("v1", "f1", t_i64(), vec!["v0"])],
                ret("v1"),
            )],
            vec![],
        )
        .add_fn(
            "f1",
            "themis.debug.probe/fn#1",
            "inc",
            "private",
            vec![t_i64()],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![
                    const_i64("v1", 1),
                    binop("v2", "add", t_i64(), "v0", "v1"),
                    const_i64("v3", 2),
                    binop("v4", "mul", t_i64(), "v2", "v3"),
                ],
                ret("v4"),
            )],
            vec![],
        )
        .build();
    let placements = vec![
        ("f0", Some(("src/a.themis", SRC_A, 2, 3, 4))),
        // f0.b0 block row is synthetic (no placement -> generated: true)
        ("f0.b0.v0", Some(("src/a.themis", SRC_A, 3, 3, 9))),
        ("f0.b0.v1", Some(("src/a.themis", SRC_A, 4, 3, 11))),
        ("f0.b0.term", Some(("src/a.themis", SRC_A, 4, 3, 11))),
        ("f1", Some(("src/b.themis", SRC_B, 2, 3, 4))),
        ("f1.b0.v1", Some(("src/b.themis", SRC_B, 3, 3, 10))),
        ("f1.b0.v2", Some(("src/b.themis", SRC_B, 3, 3, 10))),
        ("f1.b0.v3", Some(("src/b.themis", SRC_B, 4, 3, 10))),
        ("f1.b0.v4", Some(("src/b.themis", SRC_B, 4, 3, 10))),
        ("f1.b0.term", Some(("src/b.themis", SRC_B, 5, 3, 3))),
    ];
    let table = table_from_placements(&document, &placements);
    (document, table, dir)
}

#[cfg(target_os = "macos")]
#[test]
fn test_source_map_projection_and_trace_resolve() {
    let (document, table, dir) = debug_fixture();
    let exe = dir.path().join("app");
    let artifacts = build_doc(&document, &exe, Some(table));
    let map_value = themis_tir::parse_json_strict(&artifacts.source_map_text.as_bytes()).unwrap();
    assert_eq!(map_value.get("version").and_then(Value::as_i64), Some(3));
    assert!(map_value.get("sourceRoot").is_none());
    assert!(map_value.get("sourcesContent").is_none());
    assert_eq!(
        map_value.get("file").and_then(Value::as_str),
        Some("themis.debug.probe.s")
    );
    let sources: Vec<&str> = map_value
        .get("sources")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(sources, vec!["src/a.themis", "src/b.themis"]);
    let names: Vec<&str> = map_value
        .get("names")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["themis_main", "inc"]);
    let segments =
        decode_mappings(map_value.get("mappings").and_then(Value::as_str).unwrap()).unwrap();
    let located_rows = artifacts
        .span_table_text
        .as_str()
        .len()
        .checked_sub(0)
        .map(|_| ())
        .unwrap();
    let _ = located_rows;
    let span_value = themis_tir::parse_json_strict(artifacts.span_table_text.as_bytes()).unwrap();
    let non_generated = span_value
        .get("rows")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .filter(|row| row.get("generated").and_then(Value::as_bool) == Some(false))
        .count();
    assert_eq!(segments.len(), non_generated);
    // Trace from source map through span table to the real source files.
    let entries = verify_trace(
        &artifacts.span_table_text,
        &artifacts.source_map_text,
        Some(&artifacts.provenance_text),
        dir.path(),
    )
    .expect("trace resolves");
    assert_eq!(entries.len(), non_generated);
    assert!(entries.iter().any(|e| e.source_file == "src/a.themis"));
    assert!(entries.iter().any(|e| e.source_file == "src/b.themis"));
    // Generated rows appear in neither projection.
    let generated_ids: Vec<String> = span_value
        .get("rows")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .filter(|row| row.get("generated").and_then(Value::as_bool) == Some(true))
        .map(|row| {
            row.get("tir_node_id")
                .and_then(Value::as_str)
                .unwrap()
                .to_string()
        })
        .collect();
    assert!(generated_ids.contains(&"f0.b0".to_string()));
    assert!(!entries.iter().any(|e| e.tir_node_id == "f0.b0"));
}

#[cfg(target_os = "macos")]
#[test]
fn test_negative_mutated_span_row_detected() {
    let (document, table, dir) = debug_fixture();
    let exe = dir.path().join("app");
    let artifacts = build_doc(&document, &exe, Some(table));
    // Mutate one row's line_start without regenerating the source map.
    let span_value = themis_tir::parse_json_strict(artifacts.span_table_text.as_bytes()).unwrap();
    let mut root = span_value.as_object().unwrap().clone();
    let mut rows = root.get("rows").unwrap().as_array().unwrap().clone();
    let mut changed = false;
    for row in rows.iter_mut() {
        if row.get("generated").and_then(Value::as_bool) == Some(false)
            && row.get("node_kind").and_then(Value::as_str) == Some("instruction")
        {
            let mut map = row.as_object().unwrap().clone();
            let line = map.get("line_start").and_then(Value::as_i64).unwrap();
            map.insert("line_start".to_string(), i(line + 1));
            *row = Value::Object(map);
            changed = true;
            break;
        }
    }
    assert!(changed);
    root.insert("rows".to_string(), arr(rows));
    let mutated = crate::build::canonical_text(&Value::Object(root)).unwrap();
    // No provenance: the map itself disagrees with the mutated row.
    let error = verify_trace(&mutated, &artifacts.source_map_text, None, dir.path()).unwrap_err();
    assert!(
        error.contains("trace mismatch") || error.contains("coordinates"),
        "unexpected error: {}",
        error
    );
    // With provenance: the span-table hash mismatch is detected too.
    let error = verify_trace(
        &mutated,
        &artifacts.source_map_text,
        Some(&artifacts.provenance_text),
        dir.path(),
    )
    .unwrap_err();
    assert!(
        error.contains("span_table_sha256 mismatch"),
        "unexpected: {}",
        error
    );
}

#[cfg(target_os = "macos")]
#[test]
fn test_negative_dropped_and_mutated_hash_binding_detected() {
    let (document, table, dir) = debug_fixture();
    let exe = dir.path().join("app");
    let artifacts = build_doc(&document, &exe, Some(table));
    let provenance_value =
        themis_tir::parse_json_strict(artifacts.provenance_text.as_bytes()).unwrap();
    // Drop the span_table_sha256 input from the provenance record.
    let mut root = provenance_value.as_object().unwrap().clone();
    let mut inputs = root.get("inputs").unwrap().as_object().unwrap().clone();
    inputs.remove("span_table_sha256");
    root.insert("inputs".to_string(), Value::Object(inputs));
    let dropped = crate::build::canonical_text(&Value::Object(root)).unwrap();
    let error = verify_trace(
        &artifacts.span_table_text,
        &artifacts.source_map_text,
        Some(&dropped),
        dir.path(),
    )
    .unwrap_err();
    assert!(error.contains("span_table_sha256"), "unexpected: {}", error);
    // Mutate the recorded hash.
    let mut root = provenance_value.as_object().unwrap().clone();
    let mut inputs = root.get("inputs").unwrap().as_object().unwrap().clone();
    inputs.insert("span_table_sha256".to_string(), s(&"0".repeat(64)));
    root.insert("inputs".to_string(), Value::Object(inputs));
    let mutated = crate::build::canonical_text(&Value::Object(root)).unwrap();
    let error = verify_trace(
        &artifacts.span_table_text,
        &artifacts.source_map_text,
        Some(&mutated),
        dir.path(),
    )
    .unwrap_err();
    assert!(
        error.contains("span_table_sha256 mismatch"),
        "unexpected: {}",
        error
    );
}

#[cfg(target_os = "macos")]
#[test]
fn test_dwarf5_debug_info_on_object() {
    let (document, table, dir) = debug_fixture();
    let exe = dir.path().join("app");
    let artifacts = build_doc(&document, &exe, Some(table));
    let out = Command::new("/usr/bin/dwarfdump")
        .arg("--debug-info")
        .arg(&artifacts.object_path)
        .output()
        .expect("run dwarfdump");
    assert!(out.status.success());
    let raw_text = String::from_utf8_lossy(&out.stdout).to_string();
    let text = raw_text
        .split_once(".debug_info contents:")
        .map(|(_, rest)| rest.to_string())
        .unwrap_or_else(|| raw_text.clone());
    assert!(
        text.contains("version = 0x0005"),
        "DWARF version 5 missing: {}",
        text
    );
    assert!(text.contains("DW_TAG_compile_unit"));
    assert!(text.contains(&format!(
        "DW_AT_producer\t(\"themis-llvm 0.0.1; Themis TIR {}; Themis ABI 0.0.1; clang {}; span_table_sha256={}\")",
        crate::TIR_SCHEMA_VERSION,
        crate::emit::PINNED_CLANG_VERSION,
        artifacts.span_table_sha256
    )) || text.contains(&artifacts.span_table_sha256));
    assert!(
        text.contains("DW_AT_language\t(0x8000)"),
        "language 0x8000 missing: {}",
        text
    );
    assert!(
        text.contains("DW_AT_name\t(\"src/a.themis\")"),
        "primary file missing: {}",
        text
    );
    // clang omits DW_AT_comp_dir when the DIFile directory is empty; what the
    // profile forbids is a host path, so assert none is present.
    assert!(
        !text.contains("/Users/"),
        "host path leaked into DWARF: {}",
        text
    );
    assert!(
        !text.contains("/var/"),
        "host path leaked into DWARF: {}",
        text
    );
    // Subprogram names: symbol_id and bare linkage name.
    assert!(
        text.contains("DW_AT_linkage_name\t(\"themis_main\")"),
        "{}",
        text
    );
    assert!(
        text.contains("DW_AT_name\t(\"themis.debug.probe/fn#0\")"),
        "{}",
        text
    );
    assert!(
        text.contains(
            "DW_AT_linkage_name\t(\"themis_fn_themis_x2edebug_x2eprobe__themis_x2edebug_x2eprobe_x2ffn_x231\")"
        ),
        "{}",
        text
    );
    // Base types.
    assert!(text.contains("DW_AT_name\t(\"i64\")"), "{}", text);
    assert!(text.contains("DW_AT_name\t(\"bool\")"), "{}", text);
    assert!(text.contains("DW_AT_name\t(\"f64\")"), "{}", text);
}

#[cfg(target_os = "macos")]
#[test]
fn test_dwarf5_debug_line_rows_match_span_table() {
    let (document, table, dir) = debug_fixture();
    let exe = dir.path().join("app");
    let artifacts = build_doc(&document, &exe, Some(table));
    let out = Command::new("/usr/bin/dwarfdump")
        .arg("--debug-line")
        .arg(&artifacts.object_path)
        .output()
        .expect("run dwarfdump");
    assert!(out.status.success());
    let raw_text = String::from_utf8_lossy(&out.stdout).to_string();
    let text = raw_text
        .split_once(".debug_line contents:")
        .map(|(_, rest)| rest.to_string())
        .unwrap_or_else(|| raw_text.clone());
    assert!(
        text.contains("version: 5"),
        "debug_line version 5 missing: {}",
        text
    );
    assert!(text.contains("include_directories[  0] = \"\""), "{}", text);
    assert!(text.contains("name: \"src/a.themis\""), "{}", text);
    assert!(text.contains("name: \"src/b.themis\""), "{}", text);
    assert!(
        !text.contains("/Users/"),
        "host path leaked into DWARF: {}",
        text
    );
    // At least one emitted line row matches a span-table instruction row.
    let span_value = themis_tir::parse_json_strict(artifacts.span_table_text.as_bytes()).unwrap();
    let mut matched = 0usize;
    for row in span_value.get("rows").and_then(Value::as_array).unwrap() {
        if row.get("generated").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        if row.get("node_kind").and_then(Value::as_str) != Some("instruction") {
            continue;
        }
        let line = row.get("line_start").and_then(Value::as_i64).unwrap();
        let col = row.get("col_start").and_then(Value::as_i64).unwrap();
        for dwarf_line in text.lines() {
            let fields: Vec<&str> = dwarf_line.split_whitespace().collect();
            if fields.len() >= 4
                && fields[0].starts_with("0x")
                && fields[1] == line.to_string()
                && fields[2] == col.to_string()
            {
                matched += 1;
                break;
            }
        }
    }
    assert!(
        matched >= 1,
        "no DWARF line row matched a span-table instruction row: {}",
        text
    );
}

#[cfg(target_os = "macos")]
#[test]
fn test_source_mode_span_table_trace_resolves() {
    let dir = TmpDir::new("src-trace");
    fs::write(dir.path().join("main.themis"), SOURCE_RET7).unwrap();
    let src = dir.path().join("main.themis");
    let (document, table) = load_source_document(&src, dir.path(), None).unwrap();
    let exe = dir.path().join("app");
    let artifacts = build_doc(&document, &exe, table);
    let entries = verify_trace(
        &artifacts.span_table_text,
        &artifacts.source_map_text,
        Some(&artifacts.provenance_text),
        dir.path(),
    )
    .expect("source-derived trace resolves");
    assert!(!entries.is_empty());
    for entry in &entries {
        assert_eq!(entry.source_file, "main.themis");
        assert!(entry.line_start >= 1);
        assert!(entry.col_start >= 1);
    }
}

// ---------------------------------------------------------------------------
// DB-0.1 5.2 three-path probes: VM-07 overflow and VM-08 call depth
// ---------------------------------------------------------------------------

fn c9a_overflow_doc(name: &str, left: i64, right: i64, op: &str) -> Value {
    let symbol = format!("{}/fn#0", name);
    let mut instructions = vec![const_i64("v0", left), const_i64("v1", right)];
    instructions.push(binop("v2", op, t_i64(), "v0", "v1"));
    DocBuilder::new(name)
        .export(export_fn("themis_main", &symbol, vec![], t_i64()))
        .add_fn(
            "f0",
            &symbol,
            "themis_main",
            "public",
            vec![],
            t_i64(),
            vec![block("b0", vec![], instructions, ret("v2"))],
            vec![],
        )
        .build()
}

fn c9a_countdown_doc(name: &str, start: i64) -> Value {
    let main_symbol = format!("{}/fn#0", name);
    let count_symbol = format!("{}/fn#1", name);
    DocBuilder::new(name)
        .export(export_fn("themis_main", &main_symbol, vec![], t_i64()))
        .add_fn(
            "f0",
            &main_symbol,
            "themis_main",
            "public",
            vec![],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![
                    const_i64("v0", start),
                    call("v1", "f1", t_i64(), vec!["v0"]),
                ],
                ret("v1"),
            )],
            vec![],
        )
        .add_fn(
            "f1",
            &count_symbol,
            "countdown",
            "private",
            vec![t_i64()],
            t_i64(),
            vec![
                block(
                    "b0",
                    vec![],
                    vec![const_i64("v1", 0), binop("v2", "eq", t_bool(), "v0", "v1")],
                    cond_br("v2", "b1", "b2"),
                ),
                block("b1", vec![], vec![const_i64("v3", 0)], ret("v3")),
                block(
                    "b2",
                    vec![],
                    vec![
                        const_i64("v4", 1),
                        binop("v5", "sub", t_i64(), "v0", "v4"),
                        call("v6", "f1", t_i64(), vec!["v5"]),
                    ],
                    ret("v6"),
                ),
            ],
            vec![],
        )
        .build()
}

/// Build the TIR document natively, evaluate it with the reference TIR/VM
/// oracle, and require the native observable outcome to agree.
fn assert_three_path(name: &str, document: &Value, expected_trap: Option<&str>) {
    let dir = TmpDir::new(name);
    let exec = themis_tir_opt::eval::document_to_vm(document)
        .unwrap_or_else(|e| panic!("{} not in DB-0.1: {}", name, e));
    let outcomes = themis_tir_opt::eval::evaluate(&exec).unwrap();
    assert_eq!(outcomes.len(), 1, "{}: single zero-arg vector", name);
    let vm_outcome = outcomes[0].clone();
    let exe = dir.path().join("app");
    build_doc(document, &exe, None);
    let out = run_exe(&exe);
    let stderr = String::from_utf8_lossy(&out.stderr);
    match expected_trap {
        Some(code) => {
            assert_eq!(
                vm_outcome,
                format!("trap:{}", code),
                "{}: reference/VM outcome",
                name
            );
            assert_eq!(
                out.status.signal(),
                Some(5),
                "{}: native must trap via themis_rt_panic/SIGTRAP, got {:?}",
                name,
                out.status
            );
            let kind = if code == "VM-07" {
                "overflow"
            } else {
                "resource_quota"
            };
            assert!(
                stderr.contains(&format!(";check_kind={};", kind)),
                "{}: stderr record missing check_kind={}: {}",
                name,
                kind,
                stderr
            );
            assert!(
                stderr.contains(";failure_behavior=trap;"),
                "{}: stderr record missing trap: {}",
                name,
                stderr
            );
        }
        None => {
            let value: i64 = vm_outcome
                .strip_prefix("value:i64:")
                .unwrap_or_else(|| panic!("{}: unexpected VM outcome {}", name, vm_outcome))
                .parse()
                .unwrap();
            assert_eq!(
                out.status.code(),
                Some((value & 0xFF) as i32),
                "{}: native exit must equal VM value {}",
                name,
                value
            );
            assert!(stderr.is_empty(), "{}: unexpected stderr {}", name, stderr);
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn test_overflow_add_traps_vm07_three_paths() {
    let document = c9a_overflow_doc("themis.c9a.overflow.add", i64::MAX, 1, "add");
    assert_three_path("c9a-ovf-add", &document, Some("VM-07"));
}

#[cfg(target_os = "macos")]
#[test]
fn test_overflow_sub_and_mul_trap_vm07_three_paths() {
    let sub = c9a_overflow_doc("themis.c9a.overflow.sub", i64::MIN, 1, "sub");
    assert_three_path("c9a-ovf-sub", &sub, Some("VM-07"));
    let mul = c9a_overflow_doc("themis.c9a.overflow.mul", 4611686018427387904, 4, "mul");
    assert_three_path("c9a-ovf-mul", &mul, Some("VM-07"));
}

#[cfg(target_os = "macos")]
#[test]
fn test_normal_checked_arithmetic_matches_vm_without_trap() {
    let name = "themis.c9a.normal";
    let symbol = format!("{}/fn#0", name);
    let document = DocBuilder::new(name)
        .export(export_fn("themis_main", &symbol, vec![], t_i64()))
        .add_fn(
            "f0",
            &symbol,
            "themis_main",
            "public",
            vec![],
            t_i64(),
            vec![block(
                "b0",
                vec![],
                vec![
                    const_i64("v0", 7),
                    const_i64("v1", 5),
                    binop("v2", "add", t_i64(), "v0", "v1"),
                    binop("v3", "sub", t_i64(), "v2", "v1"),
                    binop("v4", "mul", t_i64(), "v3", "v0"),
                ],
                ret("v4"),
            )],
            vec![],
        )
        .build();
    assert_three_path("c9a-normal", &document, None);
}

#[cfg(target_os = "macos")]
#[test]
fn test_call_depth_boundary_three_paths() {
    let ok = c9a_countdown_doc("themis.c9a.depth254", 254);
    assert_three_path("c9a-depth-ok", &ok, None);
    let act = c9a_countdown_doc("themis.c9a.depth255", 255);
    assert_three_path("c9a-depth-255", &act, Some("VM-08"));
    let deep = c9a_countdown_doc("themis.c9a.depth300", 300);
    assert_three_path("c9a-depth-300", &deep, Some("VM-08"));
}

#[test]
fn test_startup_stub_carries_argc_argv_and_process_init() {
    let text = startup_c_source("{}");
    assert!(text.contains("int main(int argc, char **argv)"), "{text}");
    assert!(
        text.contains("extern int themis_rt_process_init(long argc, long argv);"),
        "{text}"
    );
    assert!(
        text.contains("if (themis_rt_process_init((long)argc, (long)argv) != 0)"),
        "{text}"
    );
    assert!(text.contains("return 125;"), "{text}");
    assert!(!text.contains("int main(void)"), "{text}");
}

#[cfg(target_os = "macos")]
#[test]
fn test_capability_grant_library_metadata_and_asm() {
    let dir = TmpDir::new("cap-lib-meta");
    let src = dir.path().join("cap3.themis");
    fs::write(
        &src,
        "module m id \"std.fs.file\" generation 1 aliasing tree_borrows do\n  export version 1 capability filesystem_cap filesystem\n  grant filesystem_cap at boundary main\n  export version 1 fn rt_fs_stat_raw (grant cap: capability filesystem_cap, handle: Int, selector: Int) -> Int effects filesystem do\n    ret 0\n  end\n  export version 1 fn fixture_check (grant c: capability filesystem_cap) -> Int effects filesystem do\n    ret rt_fs_stat_raw(1, 1)\n  end\nend\n",
    )
    .unwrap();
    let (document, table) = load_source_document(&src, dir.path(), None).unwrap();
    let manifest_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../std/host-bindings.json");
    let bytes = fs::read(&manifest_path).unwrap();
    let host_bindings = parse_host_bindings(&bytes).unwrap();
    let artifacts = build_library(BuildRequest {
        document,
        span_table: table,
        output: dir.path().join("cap3.o"),
        driver_version: crate::PASS_VERSION.to_string(),
        host_bindings,
    })
    .expect("library build succeeds");
    let meta = themis_tir::parse_json_strict(artifacts.lowered.module_meta.as_bytes()).unwrap();
    let grants = meta.get("entry_grants").and_then(Value::as_array).unwrap();
    assert_eq!(grants.len(), 1);
    let item = &grants[0];
    assert_eq!(
        item.get("capability_symbol_id").and_then(Value::as_str),
        Some("std.fs.file/capability#0")
    );
    assert_eq!(item.get("boundary").and_then(Value::as_str), Some("main"));
    assert_eq!(
        item.get("class").and_then(Value::as_str),
        Some("filesystem")
    );
    assert_eq!(item.get("audit").and_then(Value::as_bool), Some(false));
    assert!(item.get("handle_register").is_none());
    assert!(!artifacts.lowered.module_meta.contains("handle_register"));
    assert!(
        artifacts
            .assembly_text
            .contains("bl\t_themis_rt_capability_grant"),
        "{}",
        artifacts.assembly_text
    );
    assert!(
        artifacts.assembly_text.contains("bl\t_themis_rt_fs_stat"),
        "{}",
        artifacts.assembly_text
    );
}

#[cfg(target_os = "macos")]
#[test]
fn test_capability_derive_and_revoke_lowering_and_runtime() {
    // Source: a boundary grant is attenuated to read only (TIR
    // capability_derive); two host capability checks observe the derived handle
    // (1 before the revoke, 0 after it). Source lowering now emits
    // capability_revoke automatically at lexical scope exit; the test also
    // injects an earlier revoke between the two calls so the native executable
    // observes the handle die mid-scope: exit status 0 means before == 1 and
    // after == 0, and the automatic exit revoke is idempotent on a dead handle.
    let dir = TmpDir::new("cap-derive-revoke");
    let manifest_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../std/host-bindings.json");
    let host_bindings = parse_host_bindings(&fs::read(&manifest_path).unwrap()).unwrap();

    // Library source (no program entry): the attenuate expression lowers to
    // capability_derive and the function return emits the lexical
    // capability_revoke for the derived handle.
    let lib_src = dir.path().join("cap_derive_lib.themis");
    fs::write(
        &lib_src,
        "module m id \"std.agent.policy\" generation 1 aliasing tree_borrows do\n  export version 1 capability policy_cap filesystem\n  grant policy_cap at boundary main\n  fn fx_consume (move v: capability policy_cap) -> capability policy_cap effects none do\n    ret v\n  end\n  export version 1 fn rt_capability_check_raw (grant cap: capability policy_cap requires read, rights_mask: Int) -> Int effects none do\n    ret 0\n  end\n  export version 1 fn fixture_check (grant c: capability policy_cap) -> Int effects none do\n    let d: capability policy_cap = attenuate c { read }\n    let before: Int = rt_capability_check_raw(1)\n    fx_consume(move d)\n    ret before\n  end\nend\n",
    )
    .unwrap();
    let (lib_document, lib_table) = load_source_document(&lib_src, dir.path(), None).unwrap();
    let lib = build_library(BuildRequest {
        document: lib_document,
        span_table: lib_table,
        output: dir.path().join("cap_derive.o"),
        driver_version: crate::PASS_VERSION.to_string(),
        host_bindings: host_bindings.clone(),
    })
    .expect("library build succeeds");
    assert!(
        lib.assembly_text
            .contains("bl\t_themis_rt_capability_derive"),
        "{}",
        lib.assembly_text
    );
    assert!(
        lib.assembly_text.contains("_themis_rt_capability_revoke"),
        "{}",
        lib.assembly_text
    );

    // Program source: two host capability checks on the derived handle; a
    // capability_revoke instruction is additionally injected between them
    // below, while the automatic lexical revoke is emitted at the return.
    let src = dir.path().join("cap_derive_main.themis");
    fs::write(
        &src,
        "module m id \"std.agent.policy\" generation 1 aliasing tree_borrows do\n  export version 1 capability policy_cap filesystem\n  grant policy_cap at boundary main\n  fn fx_consume (move v: capability policy_cap) -> capability policy_cap effects none do\n    ret v\n  end\n  export version 1 fn rt_capability_check_raw (grant cap: capability policy_cap requires read, rights_mask: Int) -> Int effects none do\n    ret 0\n  end\n  export version 1 fn themis_main (grant c: capability policy_cap) -> Int effects none do\n    let d: capability policy_cap = attenuate c { read }\n    let before: Int = rt_capability_check_raw(1)\n    let after: Int = rt_capability_check_raw(1)\n    fx_consume(move d)\n    ret if before eq 1 then (if after eq 0 then 0 else 1) else 2\n  end\nend\n",
    )
    .unwrap();
    let (document, _table) = load_source_document(&src, dir.path(), None).unwrap();

    // Inject capability_revoke between the two capability checks.
    let mut mutated = document.clone();
    let module = match &mut mutated {
        Value::Object(map) => map.get_mut("module").expect("module"),
        _ => panic!("document is not an object"),
    };
    let functions = match module {
        Value::Object(map) => map.get_mut("functions").expect("functions"),
        _ => panic!("module is not an object"),
    };
    let functions = match functions {
        Value::Array(items) => items,
        _ => panic!("functions is not an array"),
    };
    let main_fn = functions
        .iter_mut()
        .find(|f| {
            matches!(f, Value::Object(map)
                if map.get("display_name").and_then(Value::as_str) == Some("themis_main"))
        })
        .expect("themis_main function");
    let main_fn = match main_fn {
        Value::Object(map) => map,
        _ => panic!("function is not an object"),
    };
    let regions = match main_fn.get_mut("regions").expect("regions") {
        Value::Array(items) => items,
        _ => panic!("regions is not an array"),
    };
    let mut injected = false;
    for region in regions.iter_mut() {
        let region = match region {
            Value::Object(map) => map,
            _ => continue,
        };
        let blocks = match region.get_mut("blocks").expect("blocks") {
            Value::Array(items) => items,
            _ => continue,
        };
        for block in blocks.iter_mut() {
            let block = match block {
                Value::Object(map) => map,
                _ => continue,
            };
            let instructions = match block.get_mut("instructions").expect("instructions") {
                Value::Array(items) => items,
                _ => continue,
            };
            let derive_id = instructions.iter().find_map(|instr| match instr {
                Value::Object(map)
                    if map.get("kind").and_then(Value::as_str) == Some("capability_derive") =>
                {
                    map.get("id").and_then(Value::as_str).map(str::to_string)
                }
                _ => None,
            });
            let Some(derive_id) = derive_id else {
                continue;
            };
            let call_indices: Vec<usize> = instructions
                .iter()
                .enumerate()
                .filter_map(|(index, instr)| match instr {
                    Value::Object(map)
                        if map.get("kind").and_then(Value::as_str) == Some("call") =>
                    {
                        Some(index)
                    }
                    _ => None,
                })
                .collect();
            assert!(
                call_indices.len() >= 2,
                "expected two capability check calls, found {:?}",
                call_indices
            );
            // Insert the revoke between the first and the second capability
            // check: the first check observes the live derived handle, the
            // second observes the revoked handle.
            let insert_at = call_indices[0] + 1;
            let mut revoke = BTreeMap::new();
            revoke.insert("kind".to_string(), s("capability_revoke"));
            revoke.insert("id".to_string(), s("v9999"));
            revoke.insert("value".to_string(), s(&derive_id));
            revoke.insert("type".to_string(), obj(vec![("kind", s("unit"))]));
            instructions.insert(insert_at, Value::Object(revoke));
            injected = true;
            break;
        }
        if injected {
            break;
        }
    }
    assert!(injected, "capability_revoke was not injected");

    let exe = dir.path().join("cap_derive_exe");
    let artifacts = build(BuildRequest {
        document: mutated,
        span_table: None,
        output: exe.clone(),
        driver_version: crate::PASS_VERSION.to_string(),
        host_bindings,
    })
    .expect("executable build succeeds");
    assert!(
        artifacts
            .assembly_text
            .contains("bl\t_themis_rt_capability_derive"),
        "{}",
        artifacts.assembly_text
    );
    assert!(
        artifacts
            .assembly_text
            .contains("bl\t_themis_rt_capability_revoke"),
        "{}",
        artifacts.assembly_text
    );
    let out = run_exe(&exe);
    assert_eq!(
        out.status.code(),
        Some(0),
        "revoked handle must fail the second check (before == 1, after == 0); stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.stderr.is_empty(),
        "unexpected stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[cfg(target_os = "macos")]
#[test]
fn test_process_arg_count_uses_startup_argv() {
    let dir = TmpDir::new("proc-argv");
    let src = dir.path().join("proc.themis");
    fs::write(
        &src,
        "module m id \"std.os.process\" generation 1 aliasing tree_borrows do\n  export version 1 capability process_control_cap process_control\n  grant process_control_cap at boundary main audit\n  export version 1 fn rt_process_arg_count_raw (grant cap: capability process_control_cap) -> Int effects process_control do\n    ret 0\n  end\n  export version 1 fn themis_main (grant c: capability process_control_cap) -> Int effects process_control do\n    ret rt_process_arg_count_raw()\n  end\nend\n",
    )
    .unwrap();
    let (document, table) = load_source_document(&src, dir.path(), None).unwrap();
    let manifest_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../std/host-bindings.json");
    let bytes = fs::read(&manifest_path).unwrap();
    let host_bindings = parse_host_bindings(&bytes).unwrap();
    let exe = dir.path().join("proc");
    let artifacts = build(BuildRequest {
        document,
        span_table: table,
        output: exe.clone(),
        driver_version: crate::PASS_VERSION.to_string(),
        host_bindings,
    })
    .expect("executable build succeeds");
    let meta = themis_tir::parse_json_strict(artifacts.lowered.module_meta.as_bytes()).unwrap();
    let grants = meta.get("entry_grants").and_then(Value::as_array).unwrap();
    assert_eq!(grants.len(), 1);
    let item = &grants[0];
    assert_eq!(
        item.get("capability_symbol_id").and_then(Value::as_str),
        Some("std.os.process/capability#0")
    );
    assert_eq!(item.get("boundary").and_then(Value::as_str), Some("main"));
    assert_eq!(
        item.get("class").and_then(Value::as_str),
        Some("process_control")
    );
    assert_eq!(item.get("audit").and_then(Value::as_bool), Some(true));
    assert!(
        artifacts
            .assembly_text
            .contains("bl\t_themis_rt_capability_grant"),
        "{}",
        artifacts.assembly_text
    );
    assert!(
        artifacts
            .assembly_text
            .contains("bl\t_themis_rt_process_arg_count"),
        "{}",
        artifacts.assembly_text
    );
    let with_args = Command::new(&exe).args(["a", "b", "c"]).output().unwrap();
    assert_eq!(with_args.status.code(), Some(4));
    let no_args = Command::new(&exe).output().unwrap();
    assert_eq!(no_args.status.code(), Some(1));
}

#[cfg(target_os = "macos")]
#[test]
fn test_scope_body_value_used_by_continuation_block() {
    // A scope body is lowered into its own TIR region, while the continuation
    // block stays in the enclosing function_body region. The LLVM emitter must
    // lay blocks out in reverse postorder so the value defined in the scope
    // body is available to the continuation that reads the reassigned outer
    // variable; declaration order would put the continuation first.
    let dir = TmpDir::new("scope-continuation");
    let src = dir.path().join("scope.themis");
    fs::write(
        &src,
        "module m id \"themis.test.scope_continuation\" generation 1 aliasing tree_borrows do\n  export version 1 fn themis_main () -> Int effects none do\n    let mut x: Int = 0\n    scope s do\n      x = 1\n    end\n    ret x\n  end\nend\n",
    )
    .unwrap();
    let (document, table) = load_source_document(&src, dir.path(), None).unwrap();
    let exe = dir.path().join("scope");
    let _artifacts = build(BuildRequest {
        document,
        span_table: table,
        output: exe.clone(),
        driver_version: crate::PASS_VERSION.to_string(),
        host_bindings: Vec::new(),
    })
    .expect("scope continuation build succeeds");
    let out = run_exe(&exe);
    assert_eq!(
        out.status.code(),
        Some(1),
        "outer variable reassigned in the scope must be observed after the scope; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[cfg(target_os = "macos")]
#[test]
fn test_record_field_assignment_rebuilds_record() {
    // Lowering desugars field assignment to an immutable record rebuild. The
    // native build must run the rebuilt record, not a field write to a value
    // that was rebound to the assigned scalar.
    let dir = TmpDir::new("record-field-assign");
    let src = dir.path().join("record_assign.themis");
    fs::write(
        &src,
        "module m id \"themis.test.record_assign\" generation 1 aliasing tree_borrows do\n  record Point { x: Int, y: Int }\n  export version 1 fn themis_main () -> Int effects none do\n    let mut p: Point = { x: 1, y: 2 }\n    p.x = 7\n    ret p.x\n  end\nend\n",
    )
    .unwrap();
    let (document, table) = load_source_document(&src, dir.path(), None).unwrap();
    let exe = dir.path().join("record_assign");
    build(BuildRequest {
        document,
        span_table: table,
        output: exe.clone(),
        driver_version: crate::PASS_VERSION.to_string(),
        host_bindings: Vec::new(),
    })
    .expect("record field assignment build succeeds");
    let out = run_exe(&exe);
    assert_eq!(
        out.status.code(),
        Some(7),
        "the rebuilt record must expose the assigned field; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[cfg(target_os = "macos")]
#[test]
fn test_text_param_binding_passes_ptr_len() {
    let dir = TmpDir::new("log-text");
    let src = dir.path().join("logtext.themis");
    fs::write(
        &src,
        "module m id \"std.log.trace\" generation 1 aliasing tree_borrows do\n  export version 1 fn themis_main () -> Int effects none do\n    ret log_msg(\"abc\")\n  end\n  fn log_msg (msg: Text) -> Int effects none do\n    ret rt_log_write_raw(0, 1, msg)\n  end\n  fn rt_log_write_raw (sink: Int, severity: Int, msg: Text) -> Int effects none do\n    ret 0\n  end\nend\n",
    )
    .unwrap();
    let (document, table) = load_source_document(&src, dir.path(), None).unwrap();
    let host_bindings = vec![HostBinding {
        module_id: "std.log.trace".to_string(),
        function: "rt_log_write_raw".to_string(),
        host_symbol: "themis_rt_log_write".to_string(),
        params: vec![HostType::I64, HostType::I64, HostType::Text],
        result: HostType::I32,
    }];
    let exe = dir.path().join("logtext");
    let artifacts = build(BuildRequest {
        document,
        span_table: table,
        output: exe.clone(),
        driver_version: crate::PASS_VERSION.to_string(),
        host_bindings,
    })
    .expect("executable build succeeds");
    assert!(
        artifacts
            .ir_text
            .contains("call i32 @themis_rt_log_write(i64 0, i64 1, ptr %"),
        "{}",
        artifacts.ir_text
    );
    let call_line = artifacts
        .ir_text
        .lines()
        .find(|line| line.contains("call i32 @themis_rt_log_write"))
        .expect("call line");
    let open = call_line.find('(').unwrap();
    let close = call_line.find(')').unwrap();
    let segments: Vec<&str> = call_line[open + 1..close].split(',').collect();
    assert_eq!(segments.len(), 4, "{call_line}");
    assert!(
        artifacts
            .ir_text
            .contains("declare i32 @themis_rt_log_write(i64, i64, ptr, i64)"),
        "{}",
        artifacts.ir_text
    );
    assert!(
        artifacts.assembly_text.contains("bl\t_themis_rt_log_write"),
        "{}",
        artifacts.assembly_text
    );
    let out = run_exe(&exe);
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn provenance_patch_is_equivalent_to_second_validated_lowering() {
    // The build driver lowers once with a placeholder provenance digest and
    // patches the provenance global in the emitted IR instead of running a
    // second full lowering. Both records have the same length; the patched IR
    // and module metadata must be byte-identical to the two-lowering result.
    let source = "module m id \"qa.prov.patch\" generation 1 aliasing tree_borrows do\n  export version 1 fn themis_main () -> Int effects none do\n    ret 0\n  end\nend\n";
    let outcome = themis_tir_lower::lower_source("qa/prov.themis", source, None);
    assert!(outcome.ok);
    let document = outcome.tir.expect("tir");
    let module_id = document
        .get("module")
        .and_then(|module| module.get("module_id"))
        .and_then(Value::as_str)
        .expect("module id")
        .to_string();
    let placeholder = "0".repeat(64);
    let real = "a".repeat(64);
    let stub_options = crate::Options {
        debug_info: true,
        provenance: Some(placeholder.clone()),
        ..crate::Options::default()
    };
    let real_options = crate::Options {
        debug_info: true,
        provenance: Some(real.clone()),
        ..crate::Options::default()
    };
    let stub = crate::lower_document_with(&document, &stub_options).expect("placeholder lowering");
    let real_lowered = crate::lower_document_with(&document, &real_options).expect("real lowering");
    let placeholder_line =
        crate::emit::provenance_global_line(&module_id, &placeholder).expect("placeholder line");
    let real_line = crate::emit::provenance_global_line(&module_id, &real).expect("real line");
    assert_eq!(placeholder_line.len(), real_line.len());
    assert_eq!(stub.ir.matches(&placeholder_line).count(), 1);
    let patched = stub.ir.replacen(&placeholder_line, &real_line, 1);
    assert_eq!(patched, real_lowered.ir);
    assert_eq!(stub.module_meta, real_lowered.module_meta);
}

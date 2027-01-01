//! `themis-build` driver: TIR -> LLVM IR (`themis-llvm`) -> ARM64 Mach-O
//! executable through the pinned `/usr/bin/clang`, plus the build provenance
//! record, the single span table and its DWARF 5 / ECMA-426 projections.
//!
//! Trusted computing base (TCB per DR-ARCH-D05): `/usr/bin/clang` pinned to
//! `Apple clang 21.0.0 (clang-2100.5.3.3)`; any other version fails the build
//! with `BUILD-E-TOOLCHAIN-PIN`. The supported optimisation levels are `-O0`
//! (the default), `-O1` and `-O2`; any other level fails with
//! `BUILD-E-UNSUPPORTED-OPT`. The optimisation pipeline each level enables is
//! a declared TCB member (`TCB-LLVM-PASSES` in the per-profile TCB manifests)
//! and is recorded in the build record as `opt_level`, `llvm_pass_flags` and
//! `llvm_passes`.
//!
//! The linked executable is byte-reproducible: the debug map (which carries
//! object-file paths and mtimes) is stripped at link time (`-Wl,-S`), the
//! linker runs in its deterministic mode (`-Wl,-reproducible`), and the link
//! always writes a fixed-basename intermediate (`<tmp>/themis_out`) that is
//! copied to `-o` afterwards, so the linker's content-derived `LC_UUID` and
//! ad-hoc signature identifier do not depend on the output path or file name.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use themis_tir::{canonical_json, parse_json_strict, sha256_hex, Value};

use crate::{LowerError, Lowered, Options, PASS_VERSION};

pub const BUILD_DRIVER_NAME: &str = "themis-build";
pub const BUILD_DRIVER_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RECIPE_VERSION: &str = "themis.native_build.v1";

/// Supported optimisation levels. `O0` is the default; `O1` and `O2` are
/// opt-in and enable the pinned clang default optimisation pipeline declared
/// in `TCB-LLVM-PASSES`.
pub const OPT_LEVELS: &[&str] = &["O0", "O1", "O2"];
pub const DEFAULT_OPT_LEVEL: &str = "O0";

pub const CLANG_PATH: &str = "/usr/bin/clang";
pub const CLANG_PIN_TEXT: &str = "Apple clang version 21.0.0 (clang-2100.5.3.3)";
pub const CLANG_BUNDLE: &str = "Apple clang";
pub const CLANG_VERSION: &str = "21.0.0";
pub const CLANG_BUILD: &str = "clang-2100.5.3.3";
pub const CLANG_SDK_VERSION: &str = "27.3";
pub const CLANG_OS_VERSION: &str = "27.3.1 (26C91)";
pub const SEED_VERSION: &str = "1.101.0 (4fe83d837 2026-12-22)";
pub const SEED_MINIMUM_VERSION: &str = "1.101.0";
pub const SEED_BUILD: &str = "cargo 1.101.0 (6b5fa4792 2026-12-16)";
pub const TARGET_TRIPLE: &str = crate::TARGET_TRIPLE;
pub const DATA_LAYOUT: &str = crate::DATA_LAYOUT;

/// Flags used to compile the emitted LLVM IR to an object (and to emit the
/// assembly listing for the ECMA-426 source map) at `opt_level`. Recorded in
/// `<exe>.build.json` as `ir_compile_flags`; the `-O<level>` entry is the only
/// difference between levels. The pinned clang default pipeline for the level
/// is the declared pass set (`llvm_passes`).
pub fn ir_compile_flags(opt_level: &str) -> Vec<String> {
    vec![
        "-target".to_string(),
        TARGET_TRIPLE.to_string(),
        "-g".to_string(),
        "-gdwarf-5".to_string(),
        format!("-{}", opt_level),
        "-fno-color-diagnostics".to_string(),
        "-fno-omit-frame-pointer".to_string(),
    ]
}

/// Linker flags. `-Wl,-S` removes the debug map (N_OSO stabs carry object-file
/// paths and mtimes and would otherwise make the executable nondeterministic);
/// `-Wl,-reproducible` selects ld's deterministic output mode. The
/// `Security`/`CoreFoundation` frameworks are the system libraries the
/// host-runtime TLS provider (ABI 0.5.0) links against; a static archive does
/// not propagate its `#[link(kind = "framework")]` directive to the C linker
/// invocation. Recorded in `<exe>.build.json` as `link_flags`.
pub const LINK_FLAGS: &[&str] = &[
    "-target",
    TARGET_TRIPLE,
    "-fno-color-diagnostics",
    "-Wl,-S",
    "-Wl,-reproducible",
    "-framework",
    "Security",
    "-framework",
    "CoreFoundation",
];

/// Fixed basename of the intermediate linked executable. The ad-hoc code
/// signature identifier the linker derives from the output file name is then
/// constant, so the linked bytes do not depend on the `-o` path; the
/// intermediate is copied to the requested output path after linking.
pub const LINK_INTERMEDIATE_NAME: &str = "themis_out";

/// Declared LLVM pass names enabled by the pinned Apple clang 21.0.0
/// (`clang-2100.5.3.3`) default pipeline at each supported optimisation level.
/// The lists are the deduplicated pass names reported by
/// `clang -target <triple> -O<level> -S -mllvm -print-pipeline-passes` for the
/// pinned toolchain; they are recorded per build in `llvm_passes` and frozen
/// by `TCB-LLVM-PASSES`.
pub const LLVM_PASSES_O0: &[&str] = &[
    "ee-instrument",
    "always-inline",
    "lower-matrix-intrinsics",
    "loop-idiom-vectorize",
    "coro-early",
    "coro-split",
    "coro-cleanup",
    "globaldce",
    "annotation-remarks",
];
pub const LLVM_PASSES_O1: &[&str] = &[
    "annotation2metadata",
    "forceattrs",
    "inferattrs",
    "coro-early",
    "ee-instrument",
    "lower-expect",
    "simplifycfg",
    "sroa",
    "early-cse",
    "openmp-opt",
    "ipsccp",
    "called-value-propagation",
    "globalopt",
    "mem2reg",
    "instcombine",
    "always-inline",
    "invalidate",
    "inline",
    "function-attrs",
    "libcalls-shrinkwrap",
    "reassociate",
    "loop-instsimplify",
    "loop-simplifycfg",
    "licm",
    "loop-rotate",
    "simple-loop-unswitch",
    "loop-idiom",
    "indvars",
    "loop-idiom-vectorize",
    "loop-deletion",
    "loop-unroll-full",
    "memcpyopt",
    "sccp",
    "bdce",
    "coro-elide",
    "adce",
    "coro-split",
    "coro-annotation-elide",
    "deadargelim",
    "coro-cleanup",
    "globaldce",
    "elim-avail-extern",
    "rpo-function-attrs",
    "recompute-globalsaa",
    "float2int",
    "lower-constant-intrinsics",
    "lower-matrix-intrinsics",
    "loop-distribute",
    "inject-tli-mappings",
    "loop-vectorize",
    "infer-alignment",
    "loop-load-elim",
    "vector-combine",
    "loop-unroll",
    "transform-warning",
    "alignment-from-assumptions",
    "loop-sink",
    "instsimplify",
    "div-rem-pairs",
    "tailcallelim",
    "hotcoldsplit",
    "constmerge",
    "cg-profile",
    "rel-lookup-table-converter",
    "cpa-optimizer",
    "annotation-remarks",
];
pub const LLVM_PASSES_O2: &[&str] = &[
    "annotation2metadata",
    "forceattrs",
    "inferattrs",
    "coro-early",
    "ee-instrument",
    "lower-expect",
    "simplifycfg",
    "sroa",
    "early-cse",
    "openmp-opt",
    "ipsccp",
    "called-value-propagation",
    "globalopt",
    "mem2reg",
    "instcombine",
    "always-inline",
    "invalidate",
    "inline",
    "function-attrs",
    "openmp-opt-cgscc",
    "speculative-execution",
    "jump-threading",
    "correlated-propagation",
    "aggressive-instcombine",
    "libcalls-shrinkwrap",
    "tailcallelim",
    "reassociate",
    "constraint-elimination",
    "loop-instsimplify",
    "loop-simplifycfg",
    "licm",
    "loop-rotate",
    "simple-loop-unswitch",
    "loop-idiom",
    "indvars",
    "extra-simple-loop-unswitch-passes",
    "loop-idiom-vectorize",
    "loop-deletion",
    "loop-unroll-full",
    "vector-combine",
    "mldst-motion",
    "gvn",
    "sccp",
    "bdce",
    "adce",
    "memcpyopt",
    "dse",
    "move-auto-init",
    "coro-elide",
    "coro-split",
    "coro-annotation-elide",
    "deadargelim",
    "coro-cleanup",
    "globaldce",
    "elim-avail-extern",
    "rpo-function-attrs",
    "recompute-globalsaa",
    "float2int",
    "lower-constant-intrinsics",
    "lower-matrix-intrinsics",
    "loop-distribute",
    "inject-tli-mappings",
    "loop-vectorize",
    "infer-alignment",
    "loop-load-elim",
    "slp-vectorizer",
    "loop-unroll",
    "transform-warning",
    "alignment-from-assumptions",
    "loop-sink",
    "instsimplify",
    "div-rem-pairs",
    "hotcoldsplit",
    "constmerge",
    "cg-profile",
    "rel-lookup-table-converter",
    "cpa-optimizer",
    "annotation-remarks",
];

/// The declared pass names for an optimisation level (empty for an
/// unsupported level; callers validate the level first).
pub fn llvm_passes(opt_level: &str) -> &'static [&'static str] {
    match opt_level {
        "O0" => LLVM_PASSES_O0,
        "O1" => LLVM_PASSES_O1,
        "O2" => LLVM_PASSES_O2,
        _ => &[],
    }
}

/// The clang flags that enable the optimisation pipeline for a level. `-O0`
/// is the baseline and adds no optimisation flag; `-O1`/`-O2` are recorded as
/// the enabling flags of the declared pass sets.
pub fn llvm_pass_flags(opt_level: &str) -> Vec<String> {
    if opt_level == DEFAULT_OPT_LEVEL {
        Vec::new()
    } else {
        vec![format!("-{}", opt_level)]
    }
}

/// The build recipe identifier recorded in `themis.build_provenance.v1`.
/// `-O0` keeps the baseline recipe identifier; `-O1`/`-O2` add the level so
/// the ABI-closed provenance record still binds the optimisation level.
pub fn recipe_version_for(opt_level: &str) -> String {
    if opt_level == DEFAULT_OPT_LEVEL {
        RECIPE_VERSION.to_string()
    } else {
        format!("{}+{}", RECIPE_VERSION, opt_level)
    }
}

/// Host runtime archive built from `compiler/crates/host-runtime` by the
/// crate build script and embedded so the driver is self-contained. The
/// archive exports the sixteen ABI 0.1.0 section 3.4 host runtime symbols
/// `_themis_rt_*` (Mach-O names, C identifiers `themis_rt_*`).
pub const HOST_RUNTIME_ARCHIVE: &[u8] =
    include_bytes!(concat!(env!("OUT_DIR"), "/libthemis_host_runtime.a"));

/// Startup glue for the host startup object (ABI section 3.2). It keeps only
/// `_main` and the fixed `_themis_rt_init`, `_themis_main`, `_themis_rt_fini`
/// sequence; the runtime symbols come from the linked `themis-host-runtime`
/// static archive. The module metadata record bytes are embedded so `_main`
/// passes the object's own `themis.module_meta.v1` bytes to `_themis_rt_init`.
pub(crate) fn startup_c_source(module_meta: &str) -> String {
    let bytes = module_meta.as_bytes();
    let mut text = String::from(
        r#"#include <unistd.h>

static void themis_write2(const char *text, unsigned long len) {
  (void)write(2, text, len);
}

extern int themis_rt_init(long meta_ptr, long meta_len);
extern int themis_rt_process_init(long argc, long argv);
extern int themis_rt_fini(long status);
extern long themis_main(void);

"#,
    );
    text.push_str("static const unsigned char themis_module_meta[] = {\n  ");
    for (index, byte) in bytes.iter().enumerate() {
        if index % 16 == 0 && index > 0 {
            text.push_str("\n  ");
        }
        text.push_str(&format!("0x{:02x}, ", byte));
    }
    text.push_str("\n};\n\n");
    text.push_str(
        r#"int main(int argc, char **argv) {
  if (themis_rt_init((long)themis_module_meta, (long)sizeof themis_module_meta) != 0) {
    themis_write2("themis-runtime-check: init failed\n", 34);
    return 125;
  }
  if (themis_rt_process_init((long)argc, (long)argv) != 0) {
    themis_write2("themis-runtime-check: init failed\n", 34);
    return 125;
  }
  long result = themis_main();
  return themis_rt_fini(result);
}
"#,
    );
    text
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildError {
    pub code: String,
    pub message: String,
}

impl BuildError {
    pub fn new(code: &str, message: impl Into<String>) -> BuildError {
        BuildError {
            code: code.to_string(),
            message: message.into(),
        }
    }
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for BuildError {}

fn from_lower(error: LowerError) -> BuildError {
    BuildError::new(&error.code, error.message)
}

/// Check the pinned clang version string against the ABI profile pin. A missing
/// or floating version is rejected (DR-ARCH-D11 pin rule).
pub fn verify_clang_version(text: &str) -> Result<(), BuildError> {
    if text.contains(CLANG_PIN_TEXT) {
        Ok(())
    } else {
        Err(BuildError::new(
            "BUILD-E-TOOLCHAIN-PIN",
            format!(
                "clang version does not match the pinned toolchain: expected '{}', got '{}'",
                CLANG_PIN_TEXT,
                text.lines().next().unwrap_or("").trim()
            ),
        ))
    }
}

pub fn verify_opt_level(level: &str) -> Result<(), BuildError> {
    if OPT_LEVELS.contains(&level) {
        Ok(())
    } else {
        Err(BuildError::new(
            "BUILD-E-UNSUPPORTED-OPT",
            format!(
                "optimisation level {} is not supported by themis-build (supported: -O0 (default), -O1, -O2; the enabled LLVM pass sets are declared in TCB-LLVM-PASSES)",
                level
            ),
        ))
    }
}

pub fn clang_version_line() -> Result<String, BuildError> {
    let output = Command::new(CLANG_PATH)
        .arg("--version")
        .output()
        .map_err(|e| {
            BuildError::new("BUILD-E-CLANG", format!("cannot run {}: {}", CLANG_PATH, e))
        })?;
    if !output.status.success() {
        return Err(BuildError::new(
            "BUILD-E-CLANG",
            format!("{} --version failed", CLANG_PATH),
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    verify_clang_version(&text)?;
    Ok(text.lines().next().unwrap_or("").trim().to_string())
}

fn obj(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = BTreeMap::new();
    for (key, value) in pairs {
        map.insert(key.to_string(), value);
    }
    Value::Object(map)
}

fn s(text: &str) -> Value {
    Value::String(text.to_string())
}

fn digest_record(canonicalization_version: &str, digest: &str) -> Value {
    obj(vec![
        ("canonicalization_version", s(canonicalization_version)),
        ("hash_algorithm", s("sha-256")),
        ("digest", s(digest)),
    ])
}

/// `themis.build_provenance.v1` (ABI section 6.1, closed object).
///
/// The ABI record is closed, so the optimisation level is bound through the
/// `recipe_version` identifier (`themis.native_build.v1` for the default `-O0`
/// recipe, `themis.native_build.v1+O1`/`+O2` for the opt-in levels); the build
/// record records the level explicitly as `opt_level`, `llvm_pass_flags` and
/// `llvm_passes`.
pub fn provenance_value(
    tir_hash: &Value,
    span_table_sha256: &str,
    module_meta_sha256: &str,
    opt_level: &str,
) -> Value {
    obj(vec![
        ("schema_version", s("1.0")),
        ("record_kind", s("build_provenance")),
        ("abi_profile_version", s(crate::ABI_PROFILE_VERSION)),
        (
            "builder",
            obj(vec![
                ("name", s(BUILD_DRIVER_NAME)),
                ("version", s(BUILD_DRIVER_VERSION)),
            ]),
        ),
        ("recipe_version", s(&recipe_version_for(opt_level))),
        (
            "seed_compiler",
            obj(vec![
                ("language", s("Rust")),
                ("identity", s("rustc")),
                ("version", s(SEED_VERSION)),
                ("minimum_version", s(SEED_MINIMUM_VERSION)),
                ("build", s(SEED_BUILD)),
            ]),
        ),
        (
            "toolchain",
            obj(vec![
                ("bundle", s(CLANG_BUNDLE)),
                ("version", s(CLANG_VERSION)),
                ("build", s(CLANG_BUILD)),
                ("triple", s(TARGET_TRIPLE)),
                ("data_layout", s(DATA_LAYOUT)),
                ("sdk_version", s(CLANG_SDK_VERSION)),
                ("os_version", s(CLANG_OS_VERSION)),
                ("pin_form", s("major.minor.patch")),
            ]),
        ),
        (
            "target",
            obj(vec![
                ("triple", s(TARGET_TRIPLE)),
                ("cpu", s("generic")),
                ("features", Value::Array(Vec::new())),
            ]),
        ),
        (
            "inputs",
            obj(vec![
                ("tir_hash", tir_hash.clone()),
                ("span_table_sha256", s(span_table_sha256)),
                ("module_meta_sha256", s(module_meta_sha256)),
            ]),
        ),
        ("lock", Value::Null),
        // The driver links a byte-reproducible executable (fixed link
        // basename, `-Wl,-S`, `-Wl,-reproducible`), so the hermetic build
        // rules of ABI section 6.1 are met and the provenance claim is true.
        ("reproducible", Value::Bool(true)),
        ("attestation", Value::Null),
    ])
}

fn provenance_text(
    tir_hash: &Value,
    span_table_sha256: &str,
    module_meta_sha256: &str,
    opt_level: &str,
) -> Result<String, BuildError> {
    let value = provenance_value(tir_hash, span_table_sha256, module_meta_sha256, opt_level);
    let bytes = canonical_json(&value).map_err(|e| {
        BuildError::new(
            "BUILD-E-INPUT",
            format!("provenance canonicalization: {}", e),
        )
    })?;
    String::from_utf8(bytes)
        .map_err(|_| BuildError::new("BUILD-E-INPUT", "provenance JSON is not UTF-8"))
}

pub fn canonical_text(value: &Value) -> Result<String, BuildError> {
    let bytes = canonical_json(value)
        .map_err(|e| BuildError::new("BUILD-E-INPUT", format!("canonical JSON: {}", e)))?;
    String::from_utf8(bytes).map_err(|_| BuildError::new("BUILD-E-INPUT", "JSON is not UTF-8"))
}

pub fn sidecar(exe: &Path, suffix: &str) -> PathBuf {
    let mut os = exe.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

/// Derive the source table projection from the parsed ANS source spans.
/// Function rows map to the function declaration span, instruction rows to the
/// statement span of the lowered instruction, terminator rows to the last
/// statement span; block rows are compiler-introduced (`generated: true`).
pub fn span_table_from_source(
    document: &Value,
    source_file: &str,
    source: &str,
) -> Result<Value, BuildError> {
    let parsed = themis_parser::parse_module(source.as_bytes(), source_file);
    if parsed.module.is_none() || !parsed.diagnostics.is_empty() {
        return Err(BuildError::new(
            "BUILD-E-LOWER",
            "cannot parse source for span table",
        ));
    }
    let ast = parsed.module.expect("module present");
    let mut fn_spans: Vec<themis_parser::Span> = Vec::new();
    collect_fn_spans(&ast.items, &mut fn_spans);
    let module = document
        .get("module")
        .ok_or_else(|| BuildError::new("BUILD-E-INPUT", "document has no module"))?;
    let functions = module
        .get("functions")
        .and_then(Value::as_array)
        .ok_or_else(|| BuildError::new("BUILD-E-INPUT", "module has no functions"))?;
    let source_revision = document
        .get("source_revision")
        .and_then(Value::as_str)
        .ok_or_else(|| BuildError::new("BUILD-E-INPUT", "document has no source_revision"))?;
    let module_id = module
        .get("module_id")
        .and_then(Value::as_str)
        .ok_or_else(|| BuildError::new("BUILD-E-INPUT", "module has no module_id"))?;

    let mut rows: Vec<Value> = Vec::new();
    let mut ordinal = 0i64;
    for (fn_index, function) in functions.iter().enumerate() {
        let fn_id = function
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| BuildError::new("BUILD-E-INPUT", "function has no id"))?;
        let fn_span = fn_spans
            .get(fn_index)
            .cloned()
            .unwrap_or_else(|| ast.span.clone());
        let body_spans = fn_body_spans(&ast, fn_index);
        let stmt_span = |index: usize| -> themis_parser::Span {
            if body_spans.is_empty() {
                fn_span.clone()
            } else {
                body_spans[index.min(body_spans.len() - 1)].clone()
            }
        };
        rows.push(span_row(
            ordinal,
            fn_id,
            "function",
            source_file,
            &fn_span,
            false,
        ));
        ordinal += 1;
        let regions = function
            .get("regions")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut block_counter = 0usize;
        for region in regions {
            let blocks = region
                .get("blocks")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for block in blocks {
                let block_id = block.get("id").and_then(Value::as_str).unwrap_or("b0");
                let block_node = format!("{}.{}", fn_id, block_id);
                rows.push(span_row(ordinal, &block_node, "block", "", &fn_span, true));
                ordinal += 1;
                let instructions = block
                    .get("instructions")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                for (instr_index, instr) in instructions.iter().enumerate() {
                    let instr_id = instr.get("id").and_then(Value::as_str).unwrap_or("v0");
                    let node = format!("{}.{}", block_node, instr_id);
                    let span = stmt_span(block_counter * 4 + instr_index);
                    rows.push(span_row(
                        ordinal,
                        &node,
                        "instruction",
                        source_file,
                        &span,
                        false,
                    ));
                    ordinal += 1;
                }
                let term_node = format!("{}.term", block_node);
                let term_index = if body_spans.is_empty() {
                    0
                } else {
                    body_spans.len() - 1
                };
                let term_span = stmt_span(term_index);
                rows.push(span_row(
                    ordinal,
                    &term_node,
                    "terminator",
                    source_file,
                    &term_span,
                    false,
                ));
                ordinal += 1;
                block_counter += 1;
            }
        }
    }
    Ok(obj(vec![
        ("schema_version", s("1.0")),
        ("record_kind", s("span_table")),
        ("abi_profile_version", s(crate::ABI_PROFILE_VERSION)),
        ("tir_schema_version", s(crate::TIR_SCHEMA_VERSION)),
        ("source_revision", s(source_revision)),
        ("module_id", s(module_id)),
        ("rows", Value::Array(rows)),
    ]))
}

fn collect_fn_spans(items: &[themis_parser::Item], out: &mut Vec<themis_parser::Span>) {
    use themis_parser::{Exportable, Item};
    for item in items {
        match item {
            Item::Fn(decl) => out.push(decl.span.clone()),
            Item::Export(export) => {
                if let Exportable::Fn(decl) = &export.declaration {
                    out.push(decl.span.clone());
                }
            }
            Item::LowLevel { items, .. } => collect_fn_spans(items, out),
            _ => {}
        }
    }
}

fn fn_body_spans(ast: &themis_parser::Module, fn_index: usize) -> Vec<themis_parser::Span> {
    let mut decls: Vec<&themis_parser::FnDecl> = Vec::new();
    collect_fn_decls(&ast.items, &mut decls);
    let Some(decl) = decls.get(fn_index) else {
        return Vec::new();
    };
    decl.body.iter().map(stmt_span).collect()
}

fn collect_fn_decls<'a>(
    items: &'a [themis_parser::Item],
    out: &mut Vec<&'a themis_parser::FnDecl>,
) {
    use themis_parser::{Exportable, Item};
    for item in items {
        match item {
            Item::Fn(decl) => out.push(decl),
            Item::Export(export) => {
                if let Exportable::Fn(decl) = &export.declaration {
                    out.push(decl);
                }
            }
            Item::LowLevel { items, .. } => collect_fn_decls(items, out),
            _ => {}
        }
    }
}

fn stmt_span(stmt: &themis_parser::Stmt) -> themis_parser::Span {
    stmt.span().clone()
}

fn span_row(
    ordinal: i64,
    node_id: &str,
    node_kind: &str,
    source_file: &str,
    span: &themis_parser::Span,
    generated: bool,
) -> Value {
    if generated {
        let mut row = BTreeMap::new();
        row.insert("ordinal".to_string(), Value::Int(ordinal));
        row.insert("tir_node_id".to_string(), s(node_id));
        row.insert("node_kind".to_string(), s(node_kind));
        row.insert("source_file".to_string(), s(""));
        for field in [
            "byte_start",
            "byte_end",
            "line_start",
            "col_start",
            "line_end",
            "col_end",
        ] {
            row.insert(field.to_string(), Value::Int(0));
        }
        row.insert("generated".to_string(), Value::Bool(true));
        return Value::Object(row);
    }
    let start_byte = span.start_byte as i64;
    let mut end_byte = span.end_byte as i64;
    if end_byte <= start_byte {
        end_byte = start_byte + 1;
    }
    let mut line_start = span.start_line.max(1) as i64;
    let mut col_start = span.start_col.max(1) as i64;
    let mut line_end = span.end_line.max(line_start as u64) as i64;
    let mut col_end = span.end_col.max(1) as i64;
    if line_end < line_start {
        line_end = line_start;
    }
    if col_start < 1 {
        col_start = 1;
    }
    if col_end < 1 {
        col_end = 1;
    }
    if line_start < 1 {
        line_start = 1;
    }
    let mut row = BTreeMap::new();
    row.insert("ordinal".to_string(), Value::Int(ordinal));
    row.insert("tir_node_id".to_string(), s(node_id));
    row.insert("node_kind".to_string(), s(node_kind));
    row.insert("source_file".to_string(), s(source_file));
    row.insert("byte_start".to_string(), Value::Int(start_byte));
    row.insert("byte_end".to_string(), Value::Int(end_byte));
    row.insert("line_start".to_string(), Value::Int(line_start));
    row.insert("col_start".to_string(), Value::Int(col_start));
    row.insert("line_end".to_string(), Value::Int(line_end));
    row.insert("col_end".to_string(), Value::Int(col_end));
    row.insert("generated".to_string(), Value::Bool(false));
    Value::Object(row)
}

/// Resolve the source file path relative to `source_root` for the span table.
pub fn relative_source_path(source_path: &Path, source_root: &Path) -> Result<String, BuildError> {
    let rel = if source_path.is_absolute() {
        source_path
            .strip_prefix(source_root)
            .map_err(|_| {
                BuildError::new(
                    "BUILD-E-SOURCE-PATH",
                    format!(
                        "source {} is not under source root {}",
                        source_path.display(),
                        source_root.display()
                    ),
                )
            })?
            .to_path_buf()
    } else {
        source_path.to_path_buf()
    };
    let parts: Vec<String> = rel
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .collect();
    if parts.is_empty()
        || parts
            .iter()
            .any(|part| part == ".." || part == "/" || part.is_empty())
        || parts.iter().any(|part| {
            !part
                .bytes()
                .all(|b| b >= 0x20 && b <= 0x7E || b == b'.' || b == b'-' || b == b'_')
        })
    {
        return Err(BuildError::new(
            "BUILD-E-SOURCE-PATH",
            format!(
                "source path {} cannot be represented as a relative ASCII source_file",
                source_path.display()
            ),
        ));
    }
    Ok(parts.join("/"))
}

/// Parse and lower ANS source to a TIR document; when `span_table` is None the
/// span table is derived from the parsed AST source spans.
pub fn load_source_document(
    source_path: &Path,
    source_root: &Path,
    external_span_table: Option<Value>,
) -> Result<(Value, Option<Value>), BuildError> {
    let source = fs::read_to_string(source_path).map_err(|e| {
        BuildError::new(
            "BUILD-E-INPUT",
            format!("cannot read {}: {}", source_path.display(), e),
        )
    })?;
    let rel = relative_source_path(source_path, source_root)?;
    let outcome = themis_tir_lower::lower_source(&rel, &source, None);
    if !outcome.ok {
        let first = outcome
            .diagnostics
            .first()
            .map(|d| d.rendered.clone())
            .unwrap_or_else(|| {
                outcome
                    .internal_error
                    .clone()
                    .unwrap_or_else(|| "lowering failed".to_string())
            });
        return Err(BuildError::new("BUILD-E-LOWER", first));
    }
    let document = outcome
        .tir
        .ok_or_else(|| BuildError::new("BUILD-E-LOWER", "lowering produced no TIR"))?;
    let table = match external_span_table {
        Some(table) => Some(table),
        None => Some(span_table_from_source(&document, &rel, &source)?),
    };
    Ok((document, table))
}

pub fn load_tir_document(path: &Path) -> Result<Value, BuildError> {
    let bytes = fs::read(path).map_err(|e| {
        BuildError::new(
            "BUILD-E-INPUT",
            format!("cannot read {}: {}", path.display(), e),
        )
    })?;
    parse_json_strict(&bytes).map_err(|e| BuildError::new("BUILD-E-INPUT", e.to_string()))
}

pub struct BuildRequest {
    pub document: Value,
    pub span_table: Option<Value>,
    pub output: PathBuf,
    pub driver_version: String,
    pub host_bindings: Vec<crate::HostBinding>,
}

#[derive(Debug)]
pub struct BuildArtifacts {
    pub exe: PathBuf,
    pub ir_text: String,
    pub lowered: Lowered,
    pub opt_level: String,
    pub provenance_text: String,
    pub provenance_sha256: String,
    pub span_table_text: String,
    pub span_table_sha256: String,
    pub module_meta_sha256: String,
    pub source_map_text: String,
    pub source_map_sha256: String,
    pub assembly_path: PathBuf,
    pub assembly_text: String,
    pub build_record_text: String,
    pub ir_path: PathBuf,
    pub object_path: PathBuf,
    pub provenance_path: PathBuf,
    pub build_record_path: PathBuf,
    pub span_table_path: PathBuf,
    pub source_map_path: PathBuf,
    pub clang_version: String,
}

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new() -> Result<TempDir, BuildError> {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "themis-build-{}-{}-{}",
            std::process::id(),
            n,
            nanos
        ));
        fs::create_dir_all(&path).map_err(|e| {
            BuildError::new(
                "BUILD-E-IO",
                format!("cannot create {}: {}", path.display(), e),
            )
        })?;
        Ok(TempDir { path })
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn check_entry(document: &Value) -> Result<(), BuildError> {
    let module = document
        .get("module")
        .ok_or_else(|| BuildError::new("BUILD-E-ENTRY", "document has no module"))?;
    let exports = module
        .get("export_table")
        .and_then(|t| t.get("exports"))
        .and_then(Value::as_array)
        .ok_or_else(|| BuildError::new("BUILD-E-ENTRY", "module has no export_table"))?;
    for export in exports {
        if export.get("kind").and_then(Value::as_str) != Some("fn") {
            continue;
        }
        if export.get("export_name").and_then(Value::as_str) != Some("themis_main") {
            continue;
        }
        let signature = export.get("signature");
        let result = signature
            .and_then(|sig| sig.get("result"))
            .and_then(|ty| ty.get("kind"))
            .and_then(Value::as_str);
        let symbol_id = export.get("symbol_id").and_then(Value::as_str);
        let arguments = symbol_id.and_then(|sid| {
            module
                .get("functions")
                .and_then(Value::as_array)
                .and_then(|functions| {
                    functions.iter().find(|function| {
                        function.get("symbol_id").and_then(Value::as_str) == Some(sid)
                    })
                })
                .and_then(|function| function.get("arguments"))
                .and_then(Value::as_array)
        });
        let zero_caller_visible = arguments
            .map(|args| {
                args.iter()
                    .all(|arg| arg.get("modifier").and_then(Value::as_str) == Some("grant"))
            })
            .unwrap_or(false);
        if zero_caller_visible && result == Some("i64") {
            return Ok(());
        }
        return Err(BuildError::new(
            "BUILD-E-ENTRY",
            "themis_main must have signature () -> i64 (grant parameters are host-provisioned and excluded; ABI section 3.1)",
        ));
    }
    Err(BuildError::new(
        "BUILD-E-ENTRY",
        "module has no export_table entry kind=fn export_name=themis_main (library modules are not linked to an executable)",
    ))
}

/// Library mode (`themis-build --lib`) rejects a program entry: a module with
/// a `themis_main` fn export is an executable module, not a library module
/// (ABI section 3.1). Reopening: revisit if the ABI ever allows a module to
/// carry both a program entry and library exports.
fn check_library_entry(document: &Value) -> Result<(), BuildError> {
    let module = document
        .get("module")
        .ok_or_else(|| BuildError::new("BUILD-E-INPUT", "document has no module"))?;
    let exports = module
        .get("export_table")
        .and_then(|t| t.get("exports"))
        .and_then(Value::as_array);
    if let Some(exports) = exports {
        for export in exports {
            if export.get("kind").and_then(Value::as_str) == Some("fn")
                && export.get("export_name").and_then(Value::as_str) == Some("themis_main")
            {
                return Err(BuildError::new(
                    "BUILD-E-LIB-ENTRY",
                    "themis-build --lib rejects a module that exports themis_main (a library module must not declare a program entry)",
                ));
            }
        }
    }
    Ok(())
}

fn meta_sha256_of(module_meta: &str) -> Result<String, BuildError> {
    let value = parse_json_strict(module_meta.as_bytes())
        .map_err(|e| BuildError::new("BUILD-E-INPUT", format!("module_meta parse: {}", e)))?;
    value
        .get("meta_sha256")
        .and_then(Value::as_str)
        .map(|s| s.to_string())
        .ok_or_else(|| BuildError::new("BUILD-E-INPUT", "module_meta has no meta_sha256"))
}

fn run_clang(args: &[String]) -> Result<(), BuildError> {
    let output = Command::new(CLANG_PATH).args(args).output().map_err(|e| {
        BuildError::new("BUILD-E-CLANG", format!("cannot run {}: {}", CLANG_PATH, e))
    })?;
    if output.status.success() {
        return Ok(());
    }
    Err(BuildError::new(
        "BUILD-E-CLANG",
        format!(
            "clang failed ({} {}) status={} stderr={}",
            CLANG_PATH,
            args.join(" "),
            output
                .status
                .code()
                .map(|c| c.to_string())
                .unwrap_or_else(|| "signal".to_string()),
            String::from_utf8_lossy(&output.stderr).trim()
        ),
    ))
}

fn flags_strings<T: AsRef<str>>(flags: &[T]) -> Value {
    Value::Array(flags.iter().map(|flag| s(flag.as_ref())).collect())
}

/// Which artifact the driver produces: an executable (host startup glue,
/// runtime archive and link) or a library Mach-O object (`--lib`). The two
/// share the whole compile pipeline; only startup/host-runtime/link differ.
/// Reopening: add another variant only if the ABI gains a third artifact kind.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Executable,
    Library,
    /// One relocatable module object without host startup or linking
    /// (stage 2c per-module object emission). Both entry (`themis_main`) and
    /// library modules are accepted; the multi-object link enforces the
    /// one-entry rule.
    Module,
}

/// Build a native executable (ABI section 3.1): requires a `themis_main`
/// export with signature `() -> i64` under `BUILD-E-ENTRY`. Uses the default
/// `-O0` optimisation level; use [`build_with_opt`] for `-O1`/`-O2`.
pub fn build(request: BuildRequest) -> Result<BuildArtifacts, BuildError> {
    build_with_opt(request, DEFAULT_OPT_LEVEL)
}

/// Build a native executable at `opt_level` (`O0`, `O1` or `O2`).
pub fn build_with_opt(
    request: BuildRequest,
    opt_level: &str,
) -> Result<BuildArtifacts, BuildError> {
    build_mode(request, Mode::Executable, opt_level)
}

/// Build a library Mach-O object (ABI section 3.3): no `themis_main` export
/// allowed, no host startup object, no link, `_themis_rt_*` references stay
/// undefined. Uses the default `-O0` optimisation level.
pub fn build_library(request: BuildRequest) -> Result<BuildArtifacts, BuildError> {
    build_library_with_opt(request, DEFAULT_OPT_LEVEL)
}

/// Build a library Mach-O object at `opt_level` (`O0`, `O1` or `O2`).
pub fn build_library_with_opt(
    request: BuildRequest,
    opt_level: &str,
) -> Result<BuildArtifacts, BuildError> {
    build_mode(request, Mode::Library, opt_level)
}

/// Build one relocatable module object for a per-module workspace build. The
/// entry module may export `themis_main`; library modules need not. No host
/// startup object is compiled and no link runs. Uses `-O0`.
pub fn build_module_object(request: BuildRequest) -> Result<BuildArtifacts, BuildError> {
    build_module_object_with_opt(request, DEFAULT_OPT_LEVEL)
}

/// Build one relocatable module object at `opt_level`.
pub fn build_module_object_with_opt(
    request: BuildRequest,
    opt_level: &str,
) -> Result<BuildArtifacts, BuildError> {
    build_mode(request, Mode::Module, opt_level)
}

/// Link per-module objects into a deterministic executable. `entry_meta` is
/// the entry module's embedded `themis.module_meta.v1` record used by the host
/// startup glue; `objects` must be in deterministic link order (dependency
/// topological order, module ID ascending on ties). The startup object and the
/// host runtime archive are compiled/embedded the same way as the single-module
/// executable path, with the same fixed-basename intermediate and link flags so
/// identical inputs produce identical executable bytes.
pub fn link_module_objects(
    entry_meta: &str,
    objects: &[PathBuf],
    output: &Path,
    opt_level: &str,
) -> Result<(), BuildError> {
    verify_opt_level(opt_level)?;
    if objects.is_empty() {
        return Err(BuildError::new(
            "BUILD-E-LINK",
            "cannot link a module graph with no module objects",
        ));
    }
    let parent = match output.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    fs::create_dir_all(&parent).map_err(|e| {
        BuildError::new(
            "BUILD-E-IO",
            format!("cannot create {}: {}", parent.display(), e),
        )
    })?;
    let temp = TempDir::new()?;
    let startup_c = temp.path.join("themis_startup.c");
    let startup_o = temp.path.join("themis_startup.o");
    let host_runtime_a = temp.path.join("libthemis_host_runtime.a");
    let startup_text = startup_c_source(entry_meta);
    fs::write(&startup_c, startup_text.as_bytes()).map_err(|e| {
        BuildError::new(
            "BUILD-E-IO",
            format!("write {}: {}", startup_c.display(), e),
        )
    })?;
    fs::write(&host_runtime_a, HOST_RUNTIME_ARCHIVE).map_err(|e| {
        BuildError::new(
            "BUILD-E-IO",
            format!("write {}: {}", host_runtime_a.display(), e),
        )
    })?;
    let compile_startup: Vec<String> = vec![
        "-target".to_string(),
        TARGET_TRIPLE.to_string(),
        "-O0".to_string(),
        "-fno-color-diagnostics".to_string(),
        "-c".to_string(),
        startup_c.to_string_lossy().to_string(),
        "-o".to_string(),
        startup_o.to_string_lossy().to_string(),
    ];
    run_clang(&compile_startup)?;
    let link_output = temp.path.join(LINK_INTERMEDIATE_NAME);
    let mut link: Vec<String> = LINK_FLAGS.iter().map(|flag| flag.to_string()).collect();
    for object in objects {
        link.push(object.to_string_lossy().to_string());
    }
    link.push(startup_o.to_string_lossy().to_string());
    link.push(host_runtime_a.to_string_lossy().to_string());
    link.push("-o".to_string());
    link.push(link_output.to_string_lossy().to_string());
    run_clang(&link)?;
    fs::copy(&link_output, output).map_err(|e| {
        BuildError::new(
            "BUILD-E-IO",
            format!(
                "copy {} to {}: {}",
                link_output.display(),
                output.display(),
                e
            ),
        )
    })?;
    Ok(())
}

fn build_mode(
    request: BuildRequest,
    mode: Mode,
    opt_level: &str,
) -> Result<BuildArtifacts, BuildError> {
    verify_opt_level(opt_level)?;
    let clang_version = clang_version_line()?;
    let document = request.document;
    match mode {
        Mode::Executable => check_entry(&document)?,
        Mode::Library => check_library_entry(&document)?,
        Mode::Module => {}
    }

    // Validate the TIR once for the whole build; span-table construction and
    // the validated lowering below reuse this pass instead of each re-running
    // validate_document (three full validations previously).
    let validation_errors = themis_tir::validate_document(&document);
    if let Some(first) = validation_errors.first() {
        return Err(from_lower(LowerError::new(
            "LLVM-E-VALIDATION",
            format!("{}: {}", first.path, first.message),
        )));
    }

    let module = document
        .get("module")
        .ok_or_else(|| BuildError::new("BUILD-E-INPUT", "document has no module"))?;
    let module_id = module
        .get("module_id")
        .and_then(Value::as_str)
        .ok_or_else(|| BuildError::new("BUILD-E-INPUT", "module has no module_id"))?
        .to_string();

    let span_options = Options {
        span_table: request.span_table.clone(),
        ..Options::default()
    };
    let (span_table_text, span_table_sha256) =
        crate::span::build_span_table(&document, &span_options).map_err(from_lower)?;
    let span_table_value = parse_json_strict(span_table_text.as_bytes())
        .map_err(|e| BuildError::new("BUILD-E-INPUT", format!("span_table parse: {}", e)))?;
    let tir_hash = themis_tir::tir_hash_record(&document)
        .map_err(|e| BuildError::new("BUILD-E-TIR", format!("tir hash: {}", e)))?
        .to_value();

    // One validated lowering with a placeholder provenance digest of the same
    // length as the real SHA-256 hex digest. module_meta embeds only
    // provenance_len (not the provenance bytes), so the meta digest is final;
    // the provenance global in the IR is then patched from the placeholder to
    // the real record. Both lines have the same byte length and the resulting
    // IR is byte-identical to a second validated lowering with real provenance.
    let placeholder = "0".repeat(64);
    let placeholder_prov = provenance_text(&tir_hash, &span_table_sha256, &placeholder, opt_level)?;
    let placeholder_len = placeholder_prov.len();
    let options = Options {
        driver_version: Some(request.driver_version.clone()),
        span_table: Some(span_table_value.clone()),
        debug_info: true,
        provenance: Some(placeholder_prov.clone()),
        host_bindings: request.host_bindings.clone(),
    };
    let mut lowered = crate::emit::lower_validated(&document, &options).map_err(from_lower)?;
    let module_meta_sha256 = meta_sha256_of(&lowered.module_meta)?;
    let provenance_text = provenance_text(
        &tir_hash,
        &span_table_sha256,
        &module_meta_sha256,
        opt_level,
    )?;
    if provenance_text.len() != placeholder_len {
        return Err(BuildError::new(
            "BUILD-E-PROVENANCE",
            "provenance record length changed between placeholder and final record",
        ));
    }
    let placeholder_line =
        crate::emit::provenance_global_line(&module_id, &placeholder_prov).map_err(from_lower)?;
    let real_line =
        crate::emit::provenance_global_line(&module_id, &provenance_text).map_err(from_lower)?;
    if placeholder_line.len() != real_line.len() {
        return Err(BuildError::new(
            "BUILD-E-PROVENANCE",
            "provenance global line length changed between placeholder and final record",
        ));
    }
    let placeholder_matches = lowered.ir.matches(&placeholder_line).count();
    if placeholder_matches != 1 {
        return Err(BuildError::new(
            "BUILD-E-PROVENANCE",
            format!(
                "expected exactly one placeholder provenance global in lowered IR, found {}",
                placeholder_matches
            ),
        ));
    }
    let old_ir_hash = sha256_hex(lowered.ir.as_bytes());
    lowered.ir = lowered.ir.replacen(&placeholder_line, &real_line, 1);
    let new_ir_hash = sha256_hex(lowered.ir.as_bytes());
    if lowered.transform_record.contains(&old_ir_hash) {
        lowered.transform_record = lowered.transform_record.replace(&old_ir_hash, &new_ir_hash);
    }
    let final_meta_sha = meta_sha256_of(&lowered.module_meta)?;
    debug_assert_eq!(final_meta_sha, module_meta_sha256);

    let output_path = request.output;
    let parent = match output_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    fs::create_dir_all(&parent).map_err(|e| {
        BuildError::new(
            "BUILD-E-IO",
            format!("cannot create {}: {}", parent.display(), e),
        )
    })?;
    let ir_path = sidecar(&output_path, ".ll");
    // Library mode writes the final Mach-O directly at -o; executable mode
    // keeps the intermediate `<exe>.o` beside the linked executable. Reopening:
    // change only if the CLI contract for -o changes.
    let object_path = match mode {
        Mode::Executable => sidecar(&output_path, ".o"),
        Mode::Library | Mode::Module => output_path.clone(),
    };
    let provenance_path = sidecar(&output_path, ".provenance.json");
    let build_record_path = sidecar(&output_path, ".build.json");
    let span_table_path = sidecar(&output_path, ".span_table.json");
    let source_map_path = sidecar(&output_path, ".sourcemap.json");
    let assembly_name = format!("{}.s", module_id);
    let assembly_path = parent.join(&assembly_name);

    fs::write(&ir_path, lowered.ir.as_bytes()).map_err(|e| {
        BuildError::new("BUILD-E-IO", format!("write {}: {}", ir_path.display(), e))
    })?;
    fs::write(&provenance_path, provenance_text.as_bytes()).map_err(|e| {
        BuildError::new(
            "BUILD-E-IO",
            format!("write {}: {}", provenance_path.display(), e),
        )
    })?;
    fs::write(&span_table_path, span_table_text.as_bytes()).map_err(|e| {
        BuildError::new(
            "BUILD-E-IO",
            format!("write {}: {}", span_table_path.display(), e),
        )
    })?;

    let temp = TempDir::new()?;
    let startup_c = temp.path.join("themis_startup.c");
    let startup_o = temp.path.join("themis_startup.o");
    let host_runtime_a = temp.path.join("libthemis_host_runtime.a");
    let module_o = object_path.clone();
    // Library mode never compiles the host startup object or emits/uses the
    // host runtime archive: the object is not linked (ABI sections 3.1, 3.3).
    if mode == Mode::Executable {
        let startup_text = startup_c_source(&lowered.module_meta);
        fs::write(&startup_c, startup_text.as_bytes()).map_err(|e| {
            BuildError::new(
                "BUILD-E-IO",
                format!("write {}: {}", startup_c.display(), e),
            )
        })?;
        fs::write(&host_runtime_a, HOST_RUNTIME_ARCHIVE).map_err(|e| {
            BuildError::new(
                "BUILD-E-IO",
                format!("write {}: {}", host_runtime_a.display(), e),
            )
        })?;

        let compile_startup: Vec<String> = vec![
            "-target".to_string(),
            TARGET_TRIPLE.to_string(),
            "-O0".to_string(),
            "-fno-color-diagnostics".to_string(),
            "-c".to_string(),
            startup_c.to_string_lossy().to_string(),
            "-o".to_string(),
            startup_o.to_string_lossy().to_string(),
        ];
        run_clang(&compile_startup)?;
    }

    let mut assemble: Vec<String> = ir_compile_flags(opt_level);
    assemble.push("-S".to_string());
    assemble.push(ir_path.to_string_lossy().to_string());
    assemble.push("-o".to_string());
    assemble.push(assembly_path.to_string_lossy().to_string());
    run_clang(&assemble)?;

    let assembly_text = fs::read_to_string(&assembly_path).map_err(|e| {
        BuildError::new(
            "BUILD-E-IO",
            format!("read {}: {}", assembly_path.display(), e),
        )
    })?;
    let (source_map_text, _segments) = crate::sourcemap::build_source_map(
        &document,
        &span_table_value,
        &assembly_text,
        &assembly_name,
    )
    .map_err(from_lower)?;
    fs::write(&source_map_path, source_map_text.as_bytes()).map_err(|e| {
        BuildError::new(
            "BUILD-E-IO",
            format!("write {}: {}", source_map_path.display(), e),
        )
    })?;

    // Two assembler passes: the probe object resolves `.loc` labels to
    // instruction addresses; the final object carries our `.debug_line`.
    let prepared =
        crate::debug_line::prepare_assembly(&assembly_text, &span_table_value, &document)
            .map_err(from_lower)?;
    // Fast path: when there are no `.loc` events and prepare_assembly returns
    // the assembly listing unchanged, finalize_assembly adds nothing and the
    // probe object is unused. Compile that exact listing once instead of
    // compiling it for the probe and then compiling the same bytes again for
    // the final object (previously ~22 s on the selfhost TIR). Output bytes are
    // identical because the p2/p3 assembly bytes and final clang arguments are
    // the same as in the two-pass path.
    let no_debug_events = prepared.events.is_empty() && prepared.text == assembly_text;
    if !no_debug_events {
        let debug_s = temp.path.join("module.debug.s");
        fs::write(&debug_s, prepared.text.as_bytes()).map_err(|e| {
            BuildError::new("BUILD-E-IO", format!("write {}: {}", debug_s.display(), e))
        })?;
        let probe_o = temp.path.join("probe.o");
        let probe_command: Vec<String> = vec![
            "-target".to_string(),
            TARGET_TRIPLE.to_string(),
            "-c".to_string(),
            debug_s.to_string_lossy().to_string(),
            "-o".to_string(),
            probe_o.to_string_lossy().to_string(),
        ];
        run_clang(&probe_command)?;
        let probe_bytes = fs::read(&probe_o).map_err(|e| {
            BuildError::new("BUILD-E-IO", format!("read {}: {}", probe_o.display(), e))
        })?;
        let probe = crate::debug_line::parse_macho_object(&probe_bytes).map_err(from_lower)?;
        let fn_symbols = crate::metadata::function_symbols(module).map_err(from_lower)?;
        let line_bytes = crate::debug_line::generate_debug_line(&prepared, &probe, &fn_symbols)
            .map_err(from_lower)?;
        let final_text =
            crate::debug_line::finalize_assembly(&prepared, &line_bytes).map_err(from_lower)?;
        let final_s = temp.path.join("module.final.s");
        fs::write(&final_s, final_text.as_bytes()).map_err(|e| {
            BuildError::new("BUILD-E-IO", format!("write {}: {}", final_s.display(), e))
        })?;
        let final_object: Vec<String> = vec![
            "-target".to_string(),
            TARGET_TRIPLE.to_string(),
            "-c".to_string(),
            final_s.to_string_lossy().to_string(),
            "-o".to_string(),
            module_o.to_string_lossy().to_string(),
        ];
        run_clang(&final_object)?;
    } else {
        let final_object: Vec<String> = vec![
            "-target".to_string(),
            TARGET_TRIPLE.to_string(),
            "-c".to_string(),
            assembly_path.to_string_lossy().to_string(),
            "-o".to_string(),
            module_o.to_string_lossy().to_string(),
        ];
        run_clang(&final_object)?;
    }

    if mode == Mode::Executable {
        // Link to a fixed-basename intermediate inside the hermetic temp
        // directory, then copy it to the requested output path. The linker's
        // content-derived LC_UUID and ad-hoc signature identifier depend on
        // the output file name, so a fixed intermediate name makes the linked
        // bytes independent of the `-o` path and name; `-Wl,-S` removes the
        // debug map (object paths and mtimes) and `-Wl,-reproducible` selects
        // ld's deterministic output mode.
        let link_output = temp.path.join(LINK_INTERMEDIATE_NAME);
        let mut link: Vec<String> = LINK_FLAGS.iter().map(|flag| flag.to_string()).collect();
        link.push(module_o.to_string_lossy().to_string());
        link.push(startup_o.to_string_lossy().to_string());
        link.push(host_runtime_a.to_string_lossy().to_string());
        link.push("-o".to_string());
        link.push(link_output.to_string_lossy().to_string());
        run_clang(&link)?;
        fs::copy(&link_output, &output_path).map_err(|e| {
            BuildError::new(
                "BUILD-E-IO",
                format!(
                    "copy {} to {}: {}",
                    link_output.display(),
                    output_path.display(),
                    e
                ),
            )
        })?;
    }

    let source_map_sha256 = sha256_hex(source_map_text.as_bytes());
    let provenance_sha256 = sha256_hex(provenance_text.as_bytes());
    let output_bytes = fs::read(&output_path).map_err(|e| {
        BuildError::new(
            "BUILD-E-IO",
            format!("read {}: {}", output_path.display(), e),
        )
    })?;
    let output_digest = sha256_hex(&output_bytes);

    let object_name = name_of(&object_path);
    let driver_command = match mode {
        Mode::Executable => format!(
            "themis-build --target {} --opt {} -g -gdwarf-5 --ir {} --assembly {} --object {}",
            TARGET_TRIPLE,
            opt_level,
            name_of(&ir_path),
            assembly_name,
            object_name
        ),
        Mode::Library => format!(
            "themis-build --lib --target {} --opt {} -g -gdwarf-5 --ir {} --assembly {} --object {}",
            TARGET_TRIPLE,
            opt_level,
            name_of(&ir_path),
            assembly_name,
            object_name
        ),
        Mode::Module => format!(
            "themis-build --module-object --target {} --opt {} -g -gdwarf-5 --ir {} --assembly {} --object {}",
            TARGET_TRIPLE,
            opt_level,
            name_of(&ir_path),
            assembly_name,
            object_name
        ),
    };
    let mut recipe_commands = vec![
        driver_command,
        format!(
            "{} {}",
            CLANG_PATH,
            compile_ir_ext_flags(&object_name, opt_level)
        ),
        format!(
            "{} {}",
            CLANG_PATH,
            assemble_ext_flags(&assembly_name, opt_level)
        ),
    ];
    if mode == Mode::Executable {
        recipe_commands.push(format!(
            "{} {} {} <tmp>/themis_startup.o -o <tmp>/{}",
            CLANG_PATH,
            LINK_FLAGS.join(" "),
            object_name,
            LINK_INTERMEDIATE_NAME
        ));
        recipe_commands.push(format!(
            "copy <tmp>/{} -> {}",
            LINK_INTERMEDIATE_NAME,
            name_of(&output_path)
        ));
    }
    let ir_flags = ir_compile_flags(opt_level);
    let build_record = obj(vec![
        ("schema_version", s("1.0")),
        ("record_kind", s("build_record")),
        (
            "builder",
            obj(vec![
                ("name", s(BUILD_DRIVER_NAME)),
                ("version", s(BUILD_DRIVER_VERSION)),
            ]),
        ),
        (
            "toolchain",
            obj(vec![
                ("path", s(CLANG_PATH)),
                ("version_line", s(&clang_version)),
                ("pinned", s(CLANG_PIN_TEXT)),
                ("bundle", s(CLANG_BUNDLE)),
                ("version", s(CLANG_VERSION)),
                ("build", s(CLANG_BUILD)),
                ("pin_form", s("major.minor.patch")),
            ]),
        ),
        (
            "target",
            obj(vec![
                ("triple", s(TARGET_TRIPLE)),
                ("data_layout", s(DATA_LAYOUT)),
            ]),
        ),
        ("opt_level", s(opt_level)),
        (
            "llvm_pass_flags",
            Value::Array(llvm_pass_flags(opt_level).iter().map(|f| s(f)).collect()),
        ),
        (
            "llvm_passes",
            Value::Array(llvm_passes(opt_level).iter().map(|p| s(p)).collect()),
        ),
        ("tcb_members", Value::Array(vec![s(CLANG_PIN_TEXT)])),
        ("ir_compile_flags", flags_strings(&ir_flags)),
        ("link_flags", flags_strings(LINK_FLAGS)),
        (
            "commands",
            Value::Array(recipe_commands.iter().map(|c| s(c)).collect()),
        ),
        (
            "inputs",
            obj(vec![
                ("tir_hash", tir_hash.clone()),
                ("span_table_sha256", s(&span_table_sha256)),
                ("module_meta_sha256", s(&module_meta_sha256)),
                ("ir_sha256", s(&sha256_hex(lowered.ir.as_bytes()))),
            ]),
        ),
        (
            "outputs",
            obj(vec![
                (
                    "output_digest",
                    digest_record("binary-bytes", &output_digest),
                ),
                ("provenance_sha256", s(&provenance_sha256)),
                ("source_map_sha256", s(&source_map_sha256)),
                ("assembly_file", s(&assembly_name)),
                ("object_file", s(&object_name)),
            ]),
        ),
        ("source_map_file", s(&name_of(&source_map_path))),
        ("reproducible_binary", Value::Bool(true)),
    ]);
    let build_record_text = canonical_text(&build_record)?;
    fs::write(&build_record_path, build_record_text.as_bytes()).map_err(|e| {
        BuildError::new(
            "BUILD-E-IO",
            format!("write {}: {}", build_record_path.display(), e),
        )
    })?;

    Ok(BuildArtifacts {
        exe: output_path,
        ir_text: lowered.ir.clone(),
        lowered,
        opt_level: opt_level.to_string(),
        provenance_text,
        provenance_sha256,
        span_table_text,
        span_table_sha256,
        module_meta_sha256,
        source_map_text,
        source_map_sha256,
        assembly_path,
        assembly_text,
        build_record_text,
        ir_path,
        object_path,
        provenance_path,
        build_record_path,
        span_table_path,
        source_map_path,
        clang_version,
    })
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string())
}

fn compile_ir_ext_flags(object_name: &str, opt_level: &str) -> String {
    format!(
        "{} -c <ir>.ll -o {}",
        ir_compile_flags(opt_level).join(" "),
        object_name
    )
}

fn assemble_ext_flags(assembly_name: &str, opt_level: &str) -> String {
    format!(
        "{} -S <ir>.ll -o {}",
        ir_compile_flags(opt_level).join(" "),
        assembly_name
    )
}

pub fn version_text() -> String {
    format!("{} {}", BUILD_DRIVER_NAME, PASS_VERSION)
}

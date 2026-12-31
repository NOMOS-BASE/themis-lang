//! Integration tests for the TIR 0.0.7 `convert` and `propagate` lowering
//! (STD-LLVM-CONV). Identity conversion (`from == to`) keeps the value and
//! normalises its `Repr`; `propagate` returns the failure value through the
//! D-16 `result_failure_return` path. Non-identity relations fail closed with
//! `LLVM-E-CONVERT-UNSUPPORTED`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use themis_llvm::{lower_document, LowerError};
use themis_tir_lower::lower_source;

const BUILD_BIN: &str = env!("CARGO_BIN_EXE_themis-build");

const REPRO_SOURCE: &str = "module m id \"std.core.types\" generation 1 aliasing tree_borrows do\n  export version 1 fn helper (n: Int) -> Result <Bool, Text> effects none do\n    ret if n eq 0 then ok(true) else err(\"STD-E-COR-04\")\n  end\n  export version 1 fn fixture_check () -> Int effects none do\n    let b: Bool = match helper(0) { ok(v) -> v, err(_) -> false }\n    ret if b then 0 else 1\n  end\nend\n";

const OPTION_MATCH_SOURCE: &str = "module m id \"std.core.types\" generation 1 aliasing tree_borrows do\n  export version 1 fn wrap (n: Int) -> Option <Int> effects none do\n    ret if n eq 0 then some(5) else none\n  end\n  export version 1 fn fixture_check (n: Int) -> Int effects none do\n    let r: Option <Int> = wrap(n)\n    ret match r { some(v) -> v, none -> 7 }\n  end\nend\n";

const PROPAGATE_RUNTIME_SOURCE: &str = "module m id \"std.core.types\" generation 1 aliasing tree_borrows do\n  trait Convert [t] do\n    fn convert_err () -> t effects none\n  end\n  impl Convert for Text do\n    fn convert_err () -> Text effects none do\n      ret \"e\"\n    end\n  end\n  export version 1 fn helper (n: Int) -> Result <Int, Text> effects none do\n    ret if n eq 0 then ok(7) else err(\"STD-E-COR-09\")\n  end\n  export version 1 fn caller (n: Int) -> Result <Int, Text> effects none do\n    let v: Int = helper(n) propagate\n    ret ok(v)\n  end\n  export version 1 fn themis_main () -> Int effects none do\n    let r: Result <Int, Text> = caller(1)\n    ret match r { ok(v) -> v, err(e) -> if e eq \"STD-E-COR-09\" then 42 else 99 }\n  end\nend\n";

const PROPAGATE_OPTION_RUNTIME_SOURCE: &str = "module m id \"std.core.types\" generation 1 aliasing tree_borrows do\n  export version 1 fn wrap_opt (n: Int) -> Option <Int> effects none do\n    ret if n eq 0 then some(5) else none\n  end\n  export version 1 fn opt_caller (n: Int) -> Option <Int> effects none do\n    let v: Int = wrap_opt(n) propagate\n    ret some(v)\n  end\n  fn opt_check (n: Int) -> Int effects none do\n    let r: Option <Int> = opt_caller(n)\n    ret match r { some(v) -> v, none -> 77 }\n  end\n  export version 1 fn themis_main () -> Int effects none do\n    ret opt_check(1)\n  end\nend\n";

const CONVERT_TO_RUNTIME_SOURCE: &str = "module m id \"std.core.types\" generation 1 aliasing tree_borrows do\n  trait Convert [t] do\n    fn convert_err () -> t effects none\n  end\n  impl Convert for Text do\n    fn convert_err () -> Text effects none do\n      ret \"e\"\n    end\n  end\n  fn fail_with (msg: Text) -> Result <Int, Text> effects none do\n    ret err(convert_to Text (msg))\n  end\n  export version 1 fn themis_main () -> Int effects none do\n    let r: Result <Int, Text> = fail_with(\"STD-E-COR-05\")\n    ret match r { ok(v) -> v, err(e) -> if e eq \"STD-E-COR-05\" then 55 else 99 }\n  end\nend\n";

const NON_IDENTITY_PROPAGATE_SOURCE: &str = "module m id \"std.core.types\" generation 1 aliasing tree_borrows do\n  trait Convert [t] do\n    fn convert_err () -> t effects none\n  end\n  impl Convert for Text do\n    fn convert_err () -> Int effects none do\n      ret 1\n    end\n  end\n  fn f (r: Result <Int, Text>) -> Result <Int, Int> effects none do\n    let v: Int = r propagate\n    ret ok(v)\n  end\nend\n";

const NON_IDENTITY_CONVERT_SOURCE: &str = "module m id \"std.core.types\" generation 1 aliasing tree_borrows do\n  trait Convert [t] do\n    fn convert_err () -> t effects none\n  end\n  impl Convert for Text do\n    fn convert_err () -> Int effects none do\n      ret 1\n    end\n  end\n  fn to_int (msg: Text) -> Result <Int, Int> effects none do\n    ret err(convert_to Int (msg))\n  end\nend\n";

fn lower_ir(source: &str) -> Result<String, LowerError> {
    let outcome = lower_source("test.themis", source, Some("test:case"));
    assert!(
        outcome.ok,
        "lower_source failed: internal={:?} diagnostics={:?}",
        outcome.internal_error, outcome.diagnostics
    );
    let document = outcome.tir.expect("tir document");
    lower_document(&document).map(|lowered| lowered.ir)
}

#[test]
fn result_match_repro_lowers_identity_convert() {
    let ir = lower_ir(REPRO_SOURCE).expect("repro lowers");
    assert!(ir.contains("define "), "missing definition");
    assert!(!ir.contains("LLVM-E-UNSUPPORTED"));
}

#[test]
fn option_match_lowers() {
    let ir = lower_ir(OPTION_MATCH_SOURCE).expect("option match lowers");
    assert!(ir.contains("define "), "missing definition");
}

#[test]
fn propagate_identity_lowers_failure_return_path() {
    let ir = lower_ir(PROPAGATE_RUNTIME_SOURCE).expect("propagate lowers");
    // The failure tag returns the converted Err value via the x8 sret buffer;
    // the success tag loads the ok payload.
    assert!(ir.contains("prop.fail."), "missing propagate failure block");
    assert!(ir.contains("prop.ok."), "missing propagate success block");
    assert!(ir.contains("store i64 1, ptr %v2.fail"), "missing Err tag");
}

#[test]
fn convert_to_identity_lowers() {
    let ir = lower_ir(CONVERT_TO_RUNTIME_SOURCE).expect("convert_to lowers");
    assert!(ir.contains("define "), "missing definition");
}

#[test]
fn non_identity_propagate_fails_closed() {
    let outcome = lower_source(
        "test.themis",
        NON_IDENTITY_PROPAGATE_SOURCE,
        Some("test:case"),
    );
    assert!(
        outcome.ok,
        "lower_source failed: {:?}",
        outcome.internal_error
    );
    let document = outcome.tir.expect("tir document");
    let error = lower_document(&document).expect_err("must fail closed");
    assert_eq!(error.code, "LLVM-E-CONVERT-UNSUPPORTED");
}

#[test]
fn non_identity_convert_fails_closed() {
    let outcome = lower_source(
        "test.themis",
        NON_IDENTITY_CONVERT_SOURCE,
        Some("test:case"),
    );
    assert!(
        outcome.ok,
        "lower_source failed: {:?}",
        outcome.internal_error
    );
    let document = outcome.tir.expect("tir document");
    let error = lower_document(&document).expect_err("must fail closed");
    assert_eq!(error.code, "LLVM-E-CONVERT-UNSUPPORTED");
}

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TmpDir {
    path: PathBuf,
}

impl TmpDir {
    fn new(label: &str) -> TmpDir {
        let n = TMP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "themis-convert-propagate-{}-{}-{}",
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

#[cfg(target_os = "macos")]
fn build_exe(label: &str, source_text: &str) -> (TmpDir, PathBuf) {
    let dir = TmpDir::new(label);
    let source = dir.path().join("main.themis");
    fs::write(&source, source_text).unwrap();
    let exe = dir.path().join("app");
    let output = Command::new(BUILD_BIN)
        .args([
            source.to_str().unwrap(),
            "-o",
            exe.to_str().unwrap(),
            "--source-root",
            dir.path().to_str().unwrap(),
        ])
        .output()
        .expect("run themis-build");
    assert!(
        output.status.success(),
        "build failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    (dir, exe)
}

#[cfg(target_os = "macos")]
#[test]
fn propagate_returns_error_value_at_runtime() {
    let (_dir, exe) = build_exe("prop-run", PROPAGATE_RUNTIME_SOURCE);
    let run = Command::new(&exe).output().expect("run built executable");
    // 42 means the propagate failure path returned Err("STD-E-COR-09").
    assert_eq!(run.status.code(), Some(42));
}

#[cfg(target_os = "macos")]
#[test]
fn propagate_option_none_returns_none_at_runtime() {
    let (_dir, exe) = build_exe("opt-run", PROPAGATE_OPTION_RUNTIME_SOURCE);
    let run = Command::new(&exe).output().expect("run built executable");
    assert_eq!(run.status.code(), Some(77));
}

#[cfg(target_os = "macos")]
#[test]
fn convert_to_identity_returns_payload_at_runtime() {
    let (_dir, exe) = build_exe("conv-run", CONVERT_TO_RUNTIME_SOURCE);
    let run = Command::new(&exe).output().expect("run built executable");
    assert_eq!(run.status.code(), Some(55));
}

#[cfg(target_os = "macos")]
#[test]
fn library_build_accepts_result_returning_export() {
    let dir = TmpDir::new("result-lib");
    let source = dir.path().join("lib.themis");
    fs::write(&source, REPRO_SOURCE).unwrap();
    let out = dir.path().join("lib.o");
    let output = Command::new(BUILD_BIN)
        .args([
            "--lib",
            source.to_str().unwrap(),
            "-o",
            out.to_str().unwrap(),
            "--source-root",
            dir.path().to_str().unwrap(),
        ])
        .output()
        .expect("run themis-build");
    assert!(
        output.status.success(),
        "build failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(out.exists());
}

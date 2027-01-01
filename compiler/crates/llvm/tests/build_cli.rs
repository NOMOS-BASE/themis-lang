use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(target_os = "macos")]
use themis_tir::Value;

// The three macOS-gated tests invoke themis-build, whose toolchain pin requires Apple clang 21.0.0 (BUILD-E-TOOLCHAIN-PIN).
const BIN: &str = env!("CARGO_BIN_EXE_themis-build");

const SOURCE: &str = "module m id \"themis.cli.ret9\" generation 1 aliasing tree_borrows do\n  export version 1 fn themis_main () -> Int effects none do\n    ret 9\n  end\nend\n";

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TmpDir {
    path: PathBuf,
}

impl TmpDir {
    fn new(label: &str) -> TmpDir {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "themis-cli-test-{}-{}-{}",
            label,
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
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

fn run(args: &[&str]) -> std::process::Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("run themis-build")
}

#[cfg(target_os = "macos")]
#[test]
fn test_cli_source_mode_build_and_run() {
    let dir = TmpDir::new("src");
    let source = dir.path().join("main.themis");
    fs::write(&source, SOURCE).unwrap();
    let exe = dir.path().join("app");
    let output = run(&[
        source.to_str().unwrap(),
        "-o",
        exe.to_str().unwrap(),
        "--source-root",
        dir.path().to_str().unwrap(),
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(exe.exists());
    assert!(dir.path().join("app.provenance.json").exists());
    assert!(dir.path().join("app.sourcemap.json").exists());
    assert!(dir.path().join("app.span_table.json").exists());
    assert!(dir.path().join("app.build.json").exists());
    let run_out = Command::new(&exe).output().unwrap();
    assert_eq!(run_out.status.code(), Some(9));
    let file_out = Command::new("/usr/bin/file").arg(&exe).output().unwrap();
    assert!(String::from_utf8_lossy(&file_out.stdout).contains("Mach-O 64-bit executable arm64"));
    let provenance =
        themis_tir::parse_json_strict(&fs::read(dir.path().join("app.provenance.json")).unwrap())
            .unwrap();
    assert_eq!(
        provenance
            .get("toolchain")
            .and_then(|t| t.get("version"))
            .and_then(Value::as_str),
        Some("21.0.0")
    );
}

#[cfg(target_os = "macos")]
#[test]
fn test_cli_tir_mode_build_and_run() {
    let dir = TmpDir::new("tir");
    let source = dir.path().join("main.themis");
    fs::write(&source, SOURCE).unwrap();
    let outcome = themis_tir_lower::lower_source("main.themis", SOURCE, None);
    assert!(outcome.ok);
    let tir_json = outcome.tir_json.expect("tir json");
    let tir_path = dir.path().join("tir.json");
    fs::write(&tir_path, tir_json.as_bytes()).unwrap();
    let exe = dir.path().join("app");
    let output = run(&[
        "--tir",
        tir_path.to_str().unwrap(),
        "-o",
        exe.to_str().unwrap(),
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let run_out = Command::new(&exe).output().unwrap();
    assert_eq!(run_out.status.code(), Some(9));
}

#[cfg(target_os = "macos")]
#[test]
fn test_cli_opt_levels_o1_o2_accepted_and_unsupported_rejected() {
    let dir = TmpDir::new("opt");
    let source = dir.path().join("main.themis");
    fs::write(&source, SOURCE).unwrap();
    // -O0 (default), -O1 and -O2 are supported: the build succeeds, the
    // linked executable is byte-reproducible across output names and runs.
    for level in ["O0", "O1", "O2"] {
        let exe = dir.path().join(format!("app.{}", level));
        let exe2 = dir.path().join(format!("app2.{}", level));
        for output_path in [&exe, &exe2] {
            let output = run(&[
                source.to_str().unwrap(),
                "-o",
                output_path.to_str().unwrap(),
                "--source-root",
                dir.path().to_str().unwrap(),
                "--opt",
                level,
            ]);
            assert!(
                output.status.success(),
                "{} stderr: {}",
                level,
                String::from_utf8_lossy(&output.stderr)
            );
        }
        let run_out = Command::new(&exe).output().unwrap();
        assert_eq!(run_out.status.code(), Some(9), "{} executable runs", level);
        assert_eq!(
            fs::read(&exe).unwrap(),
            fs::read(&exe2).unwrap(),
            "{} builds under different output names must be byte-identical",
            level
        );
        let record = themis_tir::parse_json_strict(
            &fs::read(dir.path().join(format!("app.{}.build.json", level))).unwrap(),
        )
        .unwrap();
        assert_eq!(record.get("opt_level").and_then(Value::as_str), Some(level));
        assert_eq!(
            record.get("reproducible_binary").and_then(Value::as_bool),
            Some(true)
        );
        let provenance = themis_tir::parse_json_strict(
            &fs::read(dir.path().join(format!("app.{}.provenance.json", level))).unwrap(),
        )
        .unwrap();
        let expected_recipe = if level == "O0" {
            "themis.native_build.v1".to_string()
        } else {
            format!("themis.native_build.v1+{}", level)
        };
        assert_eq!(
            provenance.get("recipe_version").and_then(Value::as_str),
            Some(expected_recipe.as_str())
        );
        assert_eq!(
            provenance.get("reproducible").and_then(Value::as_bool),
            Some(true)
        );
    }
    // Any other level is rejected before an artifact is written.
    for level in ["O3", "Os", "Oz"] {
        let exe = dir.path().join(format!("bad.{}", level));
        let output = run(&[
            source.to_str().unwrap(),
            "-o",
            exe.to_str().unwrap(),
            "--source-root",
            dir.path().to_str().unwrap(),
            "--opt",
            level,
        ]);
        assert_eq!(output.status.code(), Some(1), "{} must be rejected", level);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("BUILD-E-UNSUPPORTED-OPT"),
            "{} stderr: {}",
            level,
            stderr
        );
        assert!(!exe.exists(), "{} must not write an executable", level);
    }
}

#[cfg(target_os = "macos")]
#[test]
fn test_cli_rejects_unsupported_tir_not_silent() {
    let dir = TmpDir::new("unsupported");
    let outcome = themis_tir_lower::lower_source("main.themis", SOURCE, None);
    assert!(outcome.ok);
    let document = outcome.tir.expect("tir document");
    let mut root = document.as_object().unwrap().clone();
    let mut module = root.get("module").unwrap().as_object().unwrap().clone();
    module.insert(
        "termination".to_string(),
        Value::String("unwind".to_string()),
    );
    root.insert("module".to_string(), Value::Object(module));
    let mutated = themis_tir::canonical_json(&Value::Object(root)).unwrap();
    let tir_path = dir.path().join("bad.json");
    fs::write(&tir_path, &mutated).unwrap();
    let exe = dir.path().join("bad");
    let output = run(&[
        "--tir",
        tir_path.to_str().unwrap(),
        "-o",
        exe.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("LLVM-E-UNSUPPORTED"), "stderr: {}", stderr);
    assert!(stderr.contains("unwind"), "stderr: {}", stderr);
    assert!(!exe.exists());
}

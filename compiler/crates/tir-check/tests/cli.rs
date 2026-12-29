use std::path::PathBuf;
use std::process::Command;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../spec/tir/fixtures")
        .canonicalize()
        .expect("fixtures directory")
}

#[test]
fn cli_verifies_fixtures_from_compiler_dir_and_any_cwd() {
    let compiler_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(env!("CARGO_BIN_EXE_tir-check"))
        .current_dir(&compiler_dir)
        .arg("../spec/tir/fixtures")
        .output()
        .expect("run tir-check from compiler dir");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("utf8 stdout");
    for name in [
        "TIR-01.json",
        "TIR-02.json",
        "TIR-03.json",
        "TIR-04.json",
        "TIR-05.json",
        "TIR-06.json",
    ] {
        assert!(
            stdout.contains(&format!("OK {} sha-256 ", name)),
            "missing OK line for {}: {}",
            name,
            stdout
        );
    }
    for (name, code) in [
        ("TIR-N01.json", "TIR-21"),
        ("TIR-N02.json", "TIR-18"),
        ("TIR-N03.json", "TIR-20"),
    ] {
        assert!(
            stdout.contains(&format!("REJECTED {} {}", name, code)),
            "missing REJECTED line for {}: {}",
            name,
            stdout
        );
    }
    assert!(
        stdout.contains("tir-check: 6 fixtures verified, 3 negative fixtures rejected, 0 failures")
    );

    let output = Command::new(env!("CARGO_BIN_EXE_tir-check"))
        .current_dir(std::env::temp_dir())
        .arg(fixtures_dir())
        .output()
        .expect("run tir-check from temp cwd");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

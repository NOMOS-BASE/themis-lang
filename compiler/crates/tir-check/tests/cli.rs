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
    for number in 1..=44 {
        let name = format!("TIR-{:02}.json", number);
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
        ("TIR-N04.json", "TIR-21"),
        ("TIR-N05.json", "TIR-21"),
        ("TIR-N06.json", "TIR-22"),
        ("TIR-N07.json", "TIR-21"),
        ("TIR-N08.json", "TIR-21"),
        ("TIR-N09.json", "TIR-21"),
        ("TIR-N10.json", "TIR-22"),
        ("TIR-N11.json", "TIR-18"),
        ("TIR-N12.json", "TIR-22"),
        ("TIR-N13.json", "TIR-22"),
        ("TIR-N14.json", "TIR-22"),
        ("TIR-N15.json", "TIR-22"),
        ("TIR-N16.json", "TIR-21"),
        ("TIR-N17.json", "TIR-21"),
        ("TIR-N18.json", "TIR-22"),
        ("TIR-N19.json", "TIR-22"),
        ("TIR-N20.json", "TIR-22"),
        ("TIR-N21.json", "TIR-21"),
        ("TIR-N22.json", "TIR-21"),
        ("TIR-N23.json", "TIR-21"),
        ("TIR-N24.json", "TIR-21"),
        ("TIR-N25.json", "TIR-21"),
        ("TIR-N26.json", "TIR-21"),
        ("TIR-N27.json", "TIR-21"),
        ("TIR-N28.json", "TIR-21"),
    ] {
        assert!(
            stdout.contains(&format!("REJECTED {} {}", name, code)),
            "missing REJECTED line for {}: {}",
            name,
            stdout
        );
    }
    assert!(stdout
        .contains("tir-check: 50 fixtures verified, 46 negative fixtures rejected, 0 failures"));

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

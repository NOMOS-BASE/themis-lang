mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use common::{dep, put_package, store_source, write_file, write_package, TempDir};
use themis_pkg::digest::Digest;
use themis_pkg::lock::LockRecord;
use themis_pkg::provenance;
use themis_pkg::repro::validate_report;
use themis_pkg::store;
use themis_tir::{parse_json_strict, Value};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_themis-pkg")
}

fn run_cli(cwd: &Path, args: &[&str]) -> Output {
    Command::new(bin())
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap()
}

fn setup(temp: &TempDir) -> Digest {
    let store = temp.join("store");
    fs::create_dir_all(&store).unwrap();
    let dep_manifest = write_package(
        temp.path(),
        "m",
        "m",
        "1.0.0",
        vec![],
        &[("src/lib.ans", "m source\n")],
    );
    let dep_digest = put_package(&store, &dep_manifest, &temp.join("m"));
    write_package(
        temp.path(),
        "root",
        "root_pkg",
        "0.1.0",
        vec![dep("m", "=1.0.0", store_source(&dep_digest))],
        &[("src/main.ans", "root source\n")],
    );
    dep_digest
}

fn resolve_args() -> Vec<&'static str> {
    vec![
        "resolve",
        "--manifest",
        "root/themis.manifest.json",
        "--lock-out",
        "root/themis.lock.json",
        "--store",
        "store",
        "--profile",
        "release",
    ]
}

#[test]
fn cli_resolve_twice_lock_identical_and_verify() {
    let temp = TempDir::new();
    let _dep_digest = setup(&temp);
    let first = run_cli(temp.path(), &resolve_args());
    assert!(
        first.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(String::from_utf8_lossy(&first.stdout).contains("resolved"));
    let lock1 = fs::read(temp.join("root/themis.lock.json")).unwrap();

    let second = run_cli(temp.path(), &resolve_args());
    assert!(second.status.success());
    let lock2 = fs::read(temp.join("root/themis.lock.json")).unwrap();
    assert_eq!(lock1, lock2);
    let record = LockRecord::parse_bytes(&lock1).unwrap();
    assert_eq!(record.pins().len(), 1);

    let verify = run_cli(
        temp.path(),
        &[
            "verify-lock",
            "--manifest",
            "root/themis.manifest.json",
            "--lock",
            "root/themis.lock.json",
            "--store",
            "store",
            "--profile",
            "release",
        ],
    );
    assert!(
        verify.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&verify.stderr)
    );
    assert!(String::from_utf8_lossy(&verify.stdout).contains("verify-lock: OK"));
}

#[test]
fn cli_verify_lock_mutated_content_fails() {
    let temp = TempDir::new();
    let _dep_digest = setup(&temp);
    let resolve = run_cli(temp.path(), &resolve_args());
    assert!(resolve.status.success());
    write_file(&temp.join("root"), "src/main.ans", b"mutated\n");
    let verify = run_cli(
        temp.path(),
        &[
            "verify-lock",
            "--manifest",
            "root/themis.manifest.json",
            "--lock",
            "root/themis.lock.json",
            "--store",
            "store",
            "--profile",
            "release",
        ],
    );
    assert!(!verify.status.success());
    assert_eq!(verify.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&verify.stderr).contains("PKG-ERR-HASH-MISMATCH"));
}

#[test]
fn cli_build_provenance_and_repro() {
    let temp = TempDir::new();
    let _dep_digest = setup(&temp);
    let resolve = run_cli(temp.path(), &resolve_args());
    assert!(resolve.status.success());

    let prov = run_cli(
        temp.path(),
        &[
            "build-provenance",
            "--package",
            "root",
            "--out",
            "root/themis.provenance.json",
            "--build-id",
            "PKG-BUILD-CLI-0001",
            "--artifact",
            "src/main.ans",
            "--source-date-epoch",
            "7",
            "--profile",
            "release",
        ],
    );
    assert!(
        prov.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&prov.stderr)
    );
    let prov_bytes = fs::read(temp.join("root/themis.provenance.json")).unwrap();
    let prov_value = parse_json_strict(&prov_bytes).unwrap();
    provenance::validate(&prov_value).unwrap();
    assert_eq!(
        prov_value
            .get("toolchain")
            .unwrap()
            .get("llvm_pin")
            .unwrap()
            .as_str(),
        Some("21.0.0")
    );

    let repro = run_cli(
        temp.path(),
        &[
            "repro",
            "--package",
            "root",
            "--out",
            "repro-report.json",
            "--report-id",
            "PKG-REPRO-CLI-0001",
            "--source-date-epoch",
            "7",
            "--profile",
            "release",
        ],
    );
    assert!(
        repro.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&repro.stderr)
    );
    let report_bytes = fs::read(temp.join("repro-report.json")).unwrap();
    let report_value = parse_json_strict(&report_bytes).unwrap();
    validate_report(&report_value).unwrap();
    assert_eq!(
        report_value.get("result").and_then(Value::as_str),
        Some("identical")
    );

    let package_p = write_package(
        temp.path(),
        "p",
        "p_pkg",
        "0.2.0",
        vec![],
        &[("src/main.ans", "p source\n")],
    );
    let add = run_cli(temp.path(), &["add", "--package", "p", "--store", "store"]);
    assert!(
        add.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&add.stderr)
    );
    assert!(String::from_utf8_lossy(&add.stdout).contains("stored"));
    let digest = package_p.content_hash().unwrap();
    let entry = store::entry_dir(&temp.join("store"), &digest);
    assert!(entry.join("manifest.json").is_file());
    assert!(entry.join("content/src/main.ans").is_file());
    assert_eq!(
        fs::read(entry.join("content/src/main.ans")).unwrap(),
        b"p source\n"
    );
}

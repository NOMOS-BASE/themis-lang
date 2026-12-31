mod common;

use std::fs;

use common::{
    release_setup, remove_nested, set_nested, write_file, write_package, ReleaseSetup, TempDir,
};
use themis_pkg::digest::{content_tree_files, Digest};
use themis_pkg::error::{
    PKG_ERR_HASH_MISMATCH, PKG_ERR_PATH_ABSOLUTE, PKG_ERR_SCHEMA, PKG_ERR_STORE_IMMUTABLE,
    PKG_ERR_UNPINNED_TOOLCHAIN,
};
use themis_pkg::json_util::canonical;
use themis_pkg::lock::BuildProfile;
use themis_pkg::provenance::{self, GenerateRequest};
use themis_pkg::repro::{build_content_hash, reproducibility_check, validate_report, REPRO_RULE};
use themis_pkg::store;
use themis_tir::Value;

fn generate_sample(temp: &TempDir) -> (ReleaseSetup, Vec<String>, Value) {
    let s = release_setup(temp);
    let artifacts: Vec<String> = content_tree_files(&s.root_dir)
        .unwrap()
        .into_iter()
        .map(|(path, _)| path)
        .collect();
    let lock_hash = s.lock.hash().unwrap();
    let request = GenerateRequest {
        package_dir: &s.root_dir,
        manifest: &s.manifest,
        lock_hash,
        build_id: "PKG-BUILD-TEST-0001",
        profile: BuildProfile::Release,
        source_date_epoch: 42,
        artifacts: &artifacts,
        recorded_at: None,
    };
    let value = provenance::generate(&request).unwrap();
    (s, artifacts, value)
}

#[test]
fn store_put_layout_and_immutability() {
    let temp = TempDir::new();
    let package = write_package(
        temp.path(),
        "pkg",
        "pkg_pkg",
        "0.1.0",
        vec![],
        &[("src/main.ans", "hello\n"), ("src/lib.ans", "lib\n")],
    );
    let package_dir = temp.join("pkg");
    let store_root = temp.join("store");
    let digest = package.content_hash().unwrap();

    let (entry, created) = store::put(&store_root, &package, &package_dir, None).unwrap();
    assert!(created);
    let expected = store_root
        .join("sha-256")
        .join(&digest.digest[..2])
        .join(&digest.digest);
    assert_eq!(entry, expected);
    assert_eq!(store::entry_dir(&store_root, &digest), expected);
    assert_eq!(
        store::entry_rel_path(&digest),
        format!("sha-256/{}/{}", &digest.digest[..2], digest.digest)
    );
    assert_eq!(
        fs::read(entry.join("manifest.json")).unwrap(),
        package.canonical_bytes().unwrap()
    );
    assert_eq!(
        fs::read(entry.join("content/src/main.ans")).unwrap(),
        b"hello\n"
    );
    assert_eq!(
        fs::read(entry.join("content/src/lib.ans")).unwrap(),
        b"lib\n"
    );
    assert!(!entry.join("provenance.json").exists());

    let (entry2, created2) = store::put(&store_root, &package, &package_dir, None).unwrap();
    assert!(!created2);
    assert_eq!(entry2, entry);

    write_file(
        &entry.join("content"),
        "src/main.ans",
        b"tampered payload\n",
    );
    let err = store::put(&store_root, &package, &package_dir, None).unwrap_err();
    assert_eq!(err.code, PKG_ERR_STORE_IMMUTABLE);
}

#[test]
fn store_verify_entry_detects_corruption() {
    let temp = TempDir::new();
    let package = write_package(
        temp.path(),
        "pkg",
        "pkg_pkg",
        "0.1.0",
        vec![],
        &[("src/main.ans", "hello\n")],
    );
    let package_dir = temp.join("pkg");
    let store_root = temp.join("store");
    let digest = package.content_hash().unwrap();
    let (entry, _) = store::put(&store_root, &package, &package_dir, None).unwrap();
    store::verify_entry(&store_root, &digest).unwrap();
    let loaded = store::load_entry_manifest(&store_root, &digest.locator()).unwrap();
    assert_eq!(loaded.name(), package.name());
    assert_eq!(loaded.version().unwrap(), package.version().unwrap());

    write_file(&entry.join("content"), "src/main.ans", b"corrupt\n");
    let err = store::verify_entry(&store_root, &digest).unwrap_err();
    assert_eq!(err.code, PKG_ERR_HASH_MISMATCH);
    assert_eq!(
        store::load_entry_manifest(&store_root, &digest.locator())
            .unwrap_err()
            .code,
        PKG_ERR_HASH_MISMATCH
    );

    let missing = Digest::sha256(b"missing-package");
    let err = store::verify_entry(&store_root, &missing).unwrap_err();
    assert_eq!(err.code, PKG_ERR_HASH_MISMATCH);
    assert_eq!(
        store::digest_from_locator(&digest.locator()),
        Some(("sha-256".to_string(), digest.digest.clone()))
    );
    assert!(store::digest_from_locator("sha-256:short").is_none());
}

#[test]
fn provenance_fields_and_clang_pin() {
    let temp = TempDir::new();
    let (s, artifacts, value) = generate_sample(&temp);
    provenance::validate(&value).unwrap();
    for key in [
        "schema_version",
        "record_kind",
        "build_id",
        "build_profile",
        "builder",
        "recipe",
        "toolchain",
        "inputs",
        "outputs",
        "target",
        "source_date_epoch",
        "recorded_at",
        "reproducible",
        "attestation",
    ] {
        assert!(value.get(key).is_some(), "missing {}", key);
    }
    let toolchain = value.get("toolchain").unwrap();
    assert_eq!(toolchain.get("llvm_pin").unwrap().as_str(), Some("21.0.0"));
    assert!(provenance::is_exact_version("21.0.0"));
    let seed = toolchain.get("seed_compiler").unwrap();
    assert_eq!(seed.get("identity").unwrap().as_str(), Some("rustc"));
    assert!(seed
        .get("version")
        .unwrap()
        .as_str()
        .unwrap()
        .contains("1.101.0"));
    assert_eq!(
        seed.get("minimum_version").unwrap().as_str(),
        Some("1.101.0")
    );

    let inputs = value.get("inputs").unwrap();
    assert_eq!(
        Digest::parse(inputs.get("manifest_hash").unwrap(), "test").unwrap(),
        s.manifest.body_hash().unwrap()
    );
    let lock_hash = s.lock.hash().unwrap();
    assert_eq!(
        Digest::parse(inputs.get("lock_hash").unwrap(), "test").unwrap(),
        lock_hash
    );
    assert_eq!(
        inputs.get("source_revision").unwrap().as_str(),
        Some(s.manifest.source_revision())
    );
    let input_artifacts = inputs.get("input_artifacts").unwrap().as_array().unwrap();
    let input_paths: Vec<&str> = input_artifacts
        .iter()
        .map(|entry| entry.get("path").unwrap().as_str().unwrap())
        .collect();
    let mut sorted_paths = input_paths.clone();
    sorted_paths.sort();
    assert_eq!(input_paths, sorted_paths);
    assert!(input_paths.contains(&"themis.lock.json"));
    assert!(input_paths.contains(&"src/main.ans"));
    let lock_entry = input_artifacts
        .iter()
        .find(|entry| entry.get("path").unwrap().as_str() == Some("themis.lock.json"))
        .unwrap();
    assert_eq!(
        Digest::parse(lock_entry.get("digest").unwrap(), "test").unwrap(),
        lock_hash
    );

    let outputs = value.get("outputs").unwrap();
    assert_eq!(
        Digest::parse(outputs.get("content_hash").unwrap(), "test").unwrap(),
        s.manifest.content_hash().unwrap()
    );
    let output_artifacts = outputs.get("artifacts").unwrap().as_array().unwrap();
    let output_paths: Vec<&str> = output_artifacts
        .iter()
        .map(|entry| entry.get("path").unwrap().as_str().unwrap())
        .collect();
    assert_eq!(output_paths, artifacts);
    for entry in output_artifacts {
        let path = entry.get("path").unwrap().as_str().unwrap();
        let bytes = fs::read(s.root_dir.join(path)).unwrap();
        assert_eq!(
            Digest::parse(entry.get("digest").unwrap(), "test").unwrap(),
            Digest::sha256(&bytes)
        );
    }

    assert!(matches!(value.get("attestation").unwrap(), Value::Null));
    assert!(matches!(value.get("recorded_at").unwrap(), Value::Null));
    assert_eq!(value.get("reproducible").unwrap().as_bool(), Some(true));
    assert_eq!(value.get("source_date_epoch").unwrap().as_i64(), Some(42));
    let target = value.get("target").unwrap();
    let (triple, abi) = s.manifest.target_profile().unwrap();
    assert_eq!(
        target.get("triple").unwrap().as_str(),
        Some(triple.as_str())
    );
    assert_eq!(
        target.get("abi_profile_version").unwrap().as_str(),
        Some(abi.as_str())
    );

    let request = GenerateRequest {
        package_dir: &s.root_dir,
        manifest: &s.manifest,
        lock_hash,
        build_id: "PKG-BUILD-TEST-0001",
        profile: BuildProfile::Release,
        source_date_epoch: 42,
        artifacts: &artifacts,
        recorded_at: None,
    };
    let again = provenance::generate(&request).unwrap();
    assert_eq!(canonical(&value).unwrap(), canonical(&again).unwrap());
}

#[test]
fn provenance_rejects_nonexact_llvm_pin() {
    let temp = TempDir::new();
    let (_, _, value) = generate_sample(&temp);
    for bad in ["latest", "21.0", "21.0.0-rc1"] {
        let mutated = set_nested(
            &value,
            &["toolchain", "llvm_pin"],
            Value::String(bad.to_string()),
        );
        let err = provenance::validate(&mutated).unwrap_err();
        assert_eq!(err.code, PKG_ERR_UNPINNED_TOOLCHAIN, "pin {}", bad);
    }
    for key in ["identity", "version", "minimum_version"] {
        let mutated = remove_nested(&value, &["toolchain", "seed_compiler", key]);
        let err = provenance::validate(&mutated).unwrap_err();
        assert_eq!(err.code, PKG_ERR_UNPINNED_TOOLCHAIN, "key {}", key);
    }
}

#[test]
fn provenance_rejects_absolute_artifact_path() {
    let temp = TempDir::new();
    let (_, _, value) = generate_sample(&temp);
    let outputs = value.get("outputs").unwrap().as_object().unwrap().clone();
    let mut artifacts = outputs
        .get("artifacts")
        .unwrap()
        .as_array()
        .unwrap()
        .clone();
    let mut first = artifacts[0].as_object().unwrap().clone();
    first.insert("path".to_string(), Value::String("/abs".to_string()));
    artifacts[0] = Value::Object(first);
    let mut new_outputs = outputs;
    new_outputs.insert("artifacts".to_string(), Value::Array(artifacts));
    let mutated = set_nested(&value, &["outputs"], Value::Object(new_outputs));
    let err = provenance::validate(&mutated).unwrap_err();
    assert_eq!(err.code, PKG_ERR_PATH_ABSOLUTE);
}

#[test]
fn repro_two_builds_equal_content_hash() {
    let temp = TempDir::new();
    let s = release_setup(&temp);
    let outcome = reproducibility_check(
        &s.root_dir,
        &s.manifest,
        &s.lock,
        BuildProfile::Release,
        100,
        "PKG-REPRO-0001",
    )
    .unwrap();
    assert!(outcome.identical);
    let report = &outcome.report;
    assert_eq!(report.get("result").unwrap().as_str(), Some("identical"));
    assert_eq!(report.get("rule").unwrap().as_str(), Some(REPRO_RULE));
    let builds = report.get("builds").unwrap().as_array().unwrap();
    assert_eq!(builds.len(), 2);
    let first = Digest::parse(
        builds[0].get("content_hash").unwrap(),
        "report.builds[0].content_hash",
    )
    .unwrap();
    let second = Digest::parse(
        builds[1].get("content_hash").unwrap(),
        "report.builds[1].content_hash",
    )
    .unwrap();
    assert_eq!(first, second);
    assert_eq!(
        outcome.content_hash,
        build_content_hash(&s.root_dir).unwrap()
    );
    assert_eq!(first, outcome.content_hash);
    assert_eq!(
        builds[0].get("build_id").unwrap().as_str(),
        Some("PKG-BUILD-0001-A")
    );
    assert_eq!(
        builds[1].get("build_id").unwrap().as_str(),
        Some("PKG-BUILD-0001-B")
    );
    validate_report(report).unwrap();

    let again = reproducibility_check(
        &s.root_dir,
        &s.manifest,
        &s.lock,
        BuildProfile::Release,
        100,
        "PKG-REPRO-0001",
    )
    .unwrap();
    assert_eq!(
        canonical(report).unwrap(),
        canonical(&again.report).unwrap()
    );
}

#[test]
fn repro_report_validation() {
    let temp = TempDir::new();
    let s = release_setup(&temp);
    let outcome = reproducibility_check(
        &s.root_dir,
        &s.manifest,
        &s.lock,
        BuildProfile::Release,
        100,
        "PKG-REPRO-0001",
    )
    .unwrap();
    let report = outcome.report.clone();
    let mut builds = report.get("builds").unwrap().as_array().unwrap().clone();
    let mut second = builds[1].as_object().unwrap().clone();
    let mut content_hash = second
        .get("content_hash")
        .unwrap()
        .as_object()
        .unwrap()
        .clone();
    content_hash.insert("digest".to_string(), Value::String("1".repeat(64)));
    second.insert("content_hash".to_string(), Value::Object(content_hash));
    builds[1] = Value::Object(second);
    let mutated = set_nested(&report, &["builds"], Value::Array(builds));
    let err = validate_report(&mutated).unwrap_err();
    assert_eq!(err.code, PKG_ERR_HASH_MISMATCH);

    let wrong_rule = set_nested(&report, &["rule"], Value::String("other".to_string()));
    assert_eq!(
        validate_report(&wrong_rule).unwrap_err().code,
        PKG_ERR_SCHEMA
    );

    let original_builds = report.get("builds").unwrap().as_array().unwrap().clone();
    let one_build = set_nested(
        &report,
        &["builds"],
        Value::Array(vec![original_builds[0].clone()]),
    );
    assert_eq!(
        validate_report(&one_build).unwrap_err().code,
        PKG_ERR_SCHEMA
    );
}

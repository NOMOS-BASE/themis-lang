mod common;

use std::path::PathBuf;

use common::{dep, local_source, manifest_value, set_nested, store_source, write_file, TempDir};
use themis_pkg::digest::{
    content_tree_files, package_content_hash, package_content_hash_from_files, validate_rel_path,
    Digest,
};
use themis_pkg::error::{PKG_ERR_BARE_DIGEST, PKG_ERR_PATH_ABSOLUTE, PKG_ERR_SCHEMA};
use themis_pkg::manifest::{validate_package_name, Manifest};
use themis_pkg::semver::{Requirement, Version};
use themis_tir::Value;

fn seed_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../spec/packaging/example-package")
}

#[test]
fn semver_parse_and_ordering() {
    let v = Version::parse("1.2.3").unwrap();
    assert_eq!(
        v,
        Version {
            major: 1,
            minor: 2,
            patch: 3
        }
    );
    assert_eq!(v.to_text(), "1.2.3");
    assert_eq!(Version::parse("0.0.0").unwrap().to_text(), "0.0.0");
    assert_eq!(Version::parse("10.20.30").unwrap().to_text(), "10.20.30");
    assert!(Version::parse("1.2.3").unwrap() < Version::parse("1.2.4").unwrap());
    assert!(Version::parse("1.10.0").unwrap() > Version::parse("1.2.9").unwrap());
    for bad in [
        "1.2",
        "01.2.3",
        "1.02.3",
        "1.2.3-rc1",
        "^1.2.3",
        "1.2.3.4",
        "",
        "a.b.c",
    ] {
        let err = Version::parse(bad).unwrap_err();
        assert_eq!(err.code, PKG_ERR_SCHEMA, "version {}", bad);
    }
}

#[test]
fn requirement_grammar() {
    let caret = Requirement::parse("^1.2.3").unwrap();
    assert_eq!(caret.lower_bound(), Version::parse("1.2.3").unwrap());
    assert_eq!(caret.upper_bound(), Some(Version::parse("2.0.0").unwrap()));
    assert!(caret.allows(Version::parse("1.2.3").unwrap()));
    assert!(caret.allows(Version::parse("1.9.9").unwrap()));
    assert!(!caret.allows(Version::parse("2.0.0").unwrap()));
    assert!(!caret.allows(Version::parse("1.2.2").unwrap()));
    assert_eq!(caret.to_text(), "^1.2.3");

    let zero = Requirement::parse("^0.2.3").unwrap();
    assert_eq!(zero.upper_bound(), Some(Version::parse("0.3.0").unwrap()));
    assert!(zero.allows(Version::parse("0.2.9").unwrap()));
    assert!(!zero.allows(Version::parse("0.3.0").unwrap()));

    let exact = Requirement::parse("=1.2.3").unwrap();
    assert_eq!(exact.lower_bound(), Version::parse("1.2.3").unwrap());
    assert_eq!(exact.upper_bound(), None);
    assert!(exact.allows(Version::parse("1.2.3").unwrap()));
    assert!(!exact.allows(Version::parse("1.2.4").unwrap()));
    assert_eq!(exact.to_text(), "=1.2.3");

    for bad in [">=1.0.0", "*", "latest", "^1.0", "1.2.3", ""] {
        assert_eq!(
            Requirement::parse(bad).unwrap_err().code,
            PKG_ERR_SCHEMA,
            "requirement {}",
            bad
        );
    }
}

#[test]
fn digest_record_rejects_bare_digest() {
    let hex = "a".repeat(64);
    let err = Digest::parse(&Value::String(hex), "test").unwrap_err();
    assert_eq!(err.code, PKG_ERR_BARE_DIGEST);
    assert!(err.message.contains("bare digest string is rejected"));
    assert!(err.message.contains("test"));
}

#[test]
fn digest_record_closed_shape() {
    let base = Digest::sha256(b"hello").to_value();

    let missing = themis_pkg::json_util::obj(vec![
        ("hash_algorithm", Value::String("sha-256".to_string())),
        ("digest", Value::String("a".repeat(64))),
    ]);
    assert_eq!(
        Digest::parse(&missing, "ctx").unwrap_err().code,
        PKG_ERR_SCHEMA
    );

    let md5 = set_nested(&base, &["hash_algorithm"], Value::String("md5".into()));
    assert_eq!(Digest::parse(&md5, "ctx").unwrap_err().code, PKG_ERR_SCHEMA);

    let short = set_nested(&base, &["digest"], Value::String("abc".into()));
    assert_eq!(
        Digest::parse(&short, "ctx").unwrap_err().code,
        PKG_ERR_SCHEMA
    );

    let upper = set_nested(&base, &["digest"], Value::String("A".repeat(64)));
    assert_eq!(
        Digest::parse(&upper, "ctx").unwrap_err().code,
        PKG_ERR_SCHEMA
    );

    let extra = set_nested(&base, &["extra"], Value::Bool(true));
    assert_eq!(
        Digest::parse(&extra, "ctx").unwrap_err().code,
        PKG_ERR_SCHEMA
    );

    let blake = set_nested(&base, &["hash_algorithm"], Value::String("blake3".into()));
    let parsed = Digest::parse(&blake, "ctx").unwrap();
    assert_eq!(parsed.hash_algorithm, "blake3");
    assert!(parsed.locator().starts_with("blake3:"));
    assert_eq!(parsed.shard().len(), 2);
    assert_eq!(parsed.hash_algorithm, "blake3");
    assert_eq!(parsed.canonicalization_version, "jcs-rfc8785-1");

    let sha = Digest::sha256(b"hello");
    assert_eq!(sha.hash_algorithm, "sha-256");
    assert_eq!(sha.locator(), format!("sha-256:{}", sha.digest));
    let text = sha.to_json();
    let parsed_json = themis_tir::parse_json_strict(text.as_bytes()).unwrap();
    assert_eq!(Digest::parse(&parsed_json, "ctx").unwrap(), sha);
}

#[test]
fn manifest_closed_schema_and_sorting() {
    let content = Digest::sha256(b"content");
    let valid = manifest_value("demo_app", "0.1.0", vec![], content);
    assert!(Manifest::parse_value(valid.clone()).is_ok());

    let unknown = set_nested(&valid, &["unexpected_field"], Value::Bool(true));
    assert_eq!(
        Manifest::parse_value(unknown).unwrap_err().code,
        PKG_ERR_SCHEMA
    );

    let wrong_schema = set_nested(&valid, &["schema_version"], Value::String("0.1".into()));
    assert_eq!(
        Manifest::parse_value(wrong_schema).unwrap_err().code,
        PKG_ERR_SCHEMA
    );

    let src = store_source(&Digest::sha256(b"dep"));
    let unsorted = set_nested(
        &valid,
        &["dependencies"],
        Value::Array(vec![
            dep("b_pkg", "^1.0.0", src.clone()),
            dep("a_pkg", "^1.0.0", src.clone()),
        ]),
    );
    assert_eq!(
        Manifest::parse_value(unsorted).unwrap_err().code,
        PKG_ERR_SCHEMA
    );

    let duplicate = set_nested(
        &valid,
        &["dependencies"],
        Value::Array(vec![
            dep("a_pkg", "^1.0.0", src.clone()),
            dep("a_pkg", "^1.0.0", src.clone()),
        ]),
    );
    assert_eq!(
        Manifest::parse_value(duplicate).unwrap_err().code,
        PKG_ERR_SCHEMA
    );

    let bare = set_nested(&valid, &["content_hash"], Value::String("a".repeat(64)));
    assert_eq!(
        Manifest::parse_value(bare).unwrap_err().code,
        PKG_ERR_BARE_DIGEST
    );

    let bad_req = set_nested(
        &valid,
        &["dependencies"],
        Value::Array(vec![dep("a_pkg", ">=1.0.0", src.clone())]),
    );
    assert_eq!(
        Manifest::parse_value(bad_req).unwrap_err().code,
        PKG_ERR_SCHEMA
    );

    let bad_local = set_nested(
        &valid,
        &["dependencies"],
        Value::Array(vec![dep("a_pkg", "^1.0.0", local_source("/opt/pkg"))]),
    );
    assert_eq!(
        Manifest::parse_value(bad_local).unwrap_err().code,
        PKG_ERR_PATH_ABSOLUTE
    );

    let bad_name = set_nested(&valid, &["name"], Value::String("Upper".into()));
    assert_eq!(
        Manifest::parse_value(bad_name).unwrap_err().code,
        PKG_ERR_SCHEMA
    );
    assert!(validate_package_name("a.b_c").is_ok());
    assert!(validate_package_name("A.b").is_err());
    assert!(validate_package_name("a..b").is_err());
    assert!(validate_package_name("1a").is_err());
}

#[test]
fn manifest_body_hash_excludes_provenance() {
    let content = Digest::sha256(b"content");
    let base = manifest_value("demo", "1.0.0", vec![], content.clone());
    let with_null = Manifest::parse_value(base.clone()).unwrap();
    let with_prov = Manifest::parse_value(set_nested(
        &base,
        &["provenance"],
        Digest::sha256(b"prov").to_value(),
    ))
    .unwrap();
    assert_eq!(
        with_null.body_hash().unwrap(),
        with_prov.body_hash().unwrap()
    );
    let renamed =
        Manifest::parse_value(set_nested(&base, &["name"], Value::String("demo2".into()))).unwrap();
    assert_ne!(with_null.body_hash().unwrap(), renamed.body_hash().unwrap());

    let seed = Manifest::from_file(&seed_dir().join("themis.manifest.json")).unwrap();
    assert_eq!(
        seed.body_hash().unwrap().digest,
        "4e593fcbc4a77a8ac6c2cdddbccd012ad7f5a6533b47107f7c021a089f7f1eb4"
    );
}

#[test]
fn package_content_hash_seed_conformance() {
    let dir = seed_dir();
    let files = content_tree_files(&dir).unwrap();
    let paths: Vec<&str> = files.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(paths, vec!["src/lib.ans", "src/main.ans"]);
    let digest = package_content_hash(&dir).unwrap();
    assert_eq!(
        digest.digest,
        "2275ed63ab71e9cfb0bcf9860b900674dc9eabd2e5bf636101ff66d03a00b0eb"
    );
    assert_eq!(digest.hash_algorithm, "sha-256");
    assert_eq!(digest.canonicalization_version, "jcs-rfc8785-1");
}

#[test]
fn package_content_hash_is_normalized() {
    let temp = TempDir::new();
    let dir_a = temp.join("a");
    let dir_b = temp.join("b");
    write_file(&dir_a, "src/x.txt", b"hello");
    write_file(&dir_a, "src/y.txt", b"world");
    write_file(&dir_a, "themis.manifest.json", b"{}");
    write_file(&dir_a, "themis.lock.json", b"{}");
    write_file(&dir_a, "themis.provenance.json", b"{}");
    write_file(&dir_a, "reproducibility-report.json", b"{}");
    write_file(&dir_a, "resolver-determinism-report.json", b"{}");
    write_file(&dir_a, ".themis/store/foo", b"store");
    write_file(&dir_a, ".hidden", b"hidden");

    write_file(&dir_b, "src/x.txt", b"hello");
    write_file(&dir_b, "src/y.txt", b"world");
    write_file(&dir_b, "themis.manifest.json", b"{\"different\":true}");
    write_file(&dir_b, ".themis/other", b"other");

    let hash_a = package_content_hash(&dir_a).unwrap();
    let hash_b = package_content_hash(&dir_b).unwrap();
    assert_eq!(hash_a, hash_b);

    write_file(&dir_b, "src/x.txt", b"hello!");
    let hash_changed = package_content_hash(&dir_b).unwrap();
    assert_ne!(hash_a, hash_changed);

    let empty = temp.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let empty_hash = package_content_hash(&empty).unwrap();
    assert_eq!(empty_hash, package_content_hash_from_files(&[]).unwrap());

    for bad in ["", "/abs", "a/", "a//b", "a/./b", "a/../b", "a\\b", "a b"] {
        let err = validate_rel_path(bad, "test").unwrap_err();
        assert_eq!(err.code, PKG_ERR_PATH_ABSOLUTE, "path {:?}", bad);
    }
    assert!(validate_rel_path("src/lib.ans", "test").is_ok());
}

use std::fs;
use std::path::PathBuf;

use themis_pkg::build_record::{
    package_build_record_hash, validate_package_build_record_schema,
    validate_package_build_record_value,
};
use themis_pkg::digest::Digest;
use themis_pkg::error::{PKG_ERR_BARE_DIGEST, PKG_ERR_HASH_MISMATCH, PKG_ERR_SCHEMA};
use themis_tir::{parse_json_strict, Value};

fn seed_record() -> Value {
    let path: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../spec/packaging/example-module-evidence/build-record.json");
    let bytes = fs::read(&path).expect("read build-record seed");
    parse_json_strict(&bytes).expect("parse build-record seed")
}

#[test]
fn seed_build_record_is_canonical_and_hash_verifies() {
    let path: PathBuf = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../spec/packaging/example-module-evidence/build-record.json");
    let bytes = fs::read(&path).expect("read seed");
    let record = parse_json_strict(&bytes).expect("parse seed");
    let canonical = themis_pkg::json_util::canonical(&record).expect("canonical");
    assert_eq!(bytes, canonical, "build-record seed must be canonical JCS bytes");
    validate_package_build_record_value(&record).expect("seed record verifies");
    let recorded = Digest::parse(
        record.get("record_hash").expect("record_hash"),
        "build_record.record_hash",
    )
    .unwrap();
    assert_eq!(recorded, package_build_record_hash(&record).unwrap());
    assert_eq!(recorded.digest, "a709c0b2c03d73868b290a26b6f9d6e58cf83d3c5d788f8bf497aef3d62f8ce9");
}

#[test]
fn record_hash_covers_every_other_member() {
    let record = seed_record();
    let mut tampered = record.clone();
    if let Value::Object(map) = &mut tampered {
        if let Some(Value::Object(plan_hash)) = map.get_mut("plan_hash") {
            plan_hash.insert(
                "digest".to_string(),
                Value::String("0".repeat(64)),
            );
        }
    }
    let error = validate_package_build_record_value(&tampered).unwrap_err();
    assert_eq!(error.code, PKG_ERR_HASH_MISMATCH);

    // Changing record_hash alone is also rejected.
    let mut hash_tampered = record.clone();
    if let Value::Object(map) = &mut hash_tampered {
        if let Some(Value::Object(record_hash)) = map.get_mut("record_hash") {
            record_hash.insert("digest".to_string(), Value::String("0".repeat(64)));
        }
    }
    assert_eq!(
        validate_package_build_record_value(&hash_tampered)
            .unwrap_err()
            .code,
        PKG_ERR_HASH_MISMATCH
    );
}

#[test]
fn closed_shape_and_tir_hash_record_are_enforced() {
    let record = seed_record();
    let mut unknown = record.clone();
    if let Value::Object(map) = &mut unknown {
        map.insert("unexpected".to_string(), Value::Null);
    }
    assert_eq!(
        validate_package_build_record_schema(&unknown)
            .unwrap_err()
            .code,
        PKG_ERR_SCHEMA
    );

    let mut bad_tir = record.clone();
    if let Value::Object(map) = &mut bad_tir {
        if let Value::Array(items) = map.get_mut("modules").unwrap() {
            let mut module = items[0].clone();
            if let Value::Object(module_map) = &mut module {
                let tir = module_map.get_mut("tir_hash").unwrap();
                if let Value::Object(tir_map) = tir {
                    tir_map.insert(
                        "canonicalization_version".to_string(),
                        Value::String("jcs-rfc8785-1".to_string()),
                    );
                }
            }
            items[0] = module;
        }
    }
    assert_eq!(
        validate_package_build_record_schema(&bad_tir)
            .unwrap_err()
            .code,
        PKG_ERR_SCHEMA
    );

    let mut bare = record;
    if let Value::Object(map) = &mut bare {
        if let Some(Value::Object(outputs)) = map.get_mut("outputs") {
            outputs.insert(
                "executable_hash".to_string(),
                Value::String("a".repeat(64)),
            );
        }
    }
    assert_eq!(
        validate_package_build_record_schema(&bare).unwrap_err().code,
        PKG_ERR_BARE_DIGEST
    );
}

#[test]
fn mode_and_artifact_shape_conditions_are_enforced() {
    let record = seed_record();
    let mut merged = record.clone();
    if let Value::Object(map) = &mut merged {
        map.insert(
            "build_mode".to_string(),
            Value::String("merged".to_string()),
        );
        if let Some(Value::Object(outputs)) = map.get_mut("outputs") {
            outputs.insert(
                "merged_tir_hash".to_string(),
                outputs.get("executable_hash").cloned().unwrap(),
            );
        }
    }
    assert_eq!(
        validate_package_build_record_schema(&merged)
            .unwrap_err()
            .code,
        PKG_ERR_SCHEMA
    );

    let mut wrong_kind = seed_record();
    if let Value::Object(map) = &mut wrong_kind {
        map.insert(
            "artifact_kind".to_string(),
            Value::String("object".to_string()),
        );
    }
    assert_eq!(
        validate_package_build_record_schema(&wrong_kind)
            .unwrap_err()
            .code,
        PKG_ERR_SCHEMA
    );
}

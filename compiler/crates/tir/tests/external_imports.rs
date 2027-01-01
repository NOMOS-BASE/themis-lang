// SPDX-License-Identifier: Apache-2.0

//! TIR 0.0.10 external-reference fixtures (stage 2b prototype).

use std::fs;
use std::path::PathBuf;

use themis_tir::{validate_document, Value};

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/tir/external")
}

fn fixture(name: &str) -> Value {
    let path = fixture_dir().join(name).join("document.json");
    let text = fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {}", path.display(), error));
    themis_tir::parse_json_strict(text.as_bytes()).expect("fixture parses")
}

fn codes(name: &str) -> Vec<String> {
    validate_document(&fixture(name))
        .into_iter()
        .map(|error| error.code.as_str().to_string())
        .collect()
}

#[test]
fn positive_external_fixture_validates() {
    assert!(codes("external_call_types").is_empty(), "{:?}", codes("external_call_types"));
}

#[test]
fn external_reference_negatives_are_rejected_with_expected_codes() {
    let cases = [
        ("unknown_import_module", "TIR-22"),
        ("missing_export", "TIR-22"),
        ("wrong_export_version", "TIR-22"),
        ("result_type_mismatch", "TIR-22"),
        ("external_type_unknown_module", "TIR-22"),
        ("external_type_missing_export", "TIR-22"),
        ("external_ref_without_imports", "TIR-22"),
        ("contract_signature_mismatch", "TIR-22"),
        ("imports_require_0_0_10", "TIR-21"),
        ("dispatch_external_requires_0_0_10", "TIR-21"),
        ("external_type_requires_0_0_10", "TIR-21"),
        ("imports_unsorted", "TIR-21"),
        ("exports_unsorted", "TIR-21"),
        ("interface_hash_algorithm", "TIR-21"),
    ];
    for (name, expected) in cases {
        let found = codes(name);
        assert!(
            found.iter().any(|code| code == expected),
            "{}: expected {}, got {:?}",
            name,
            expected,
            found
        );
    }
}

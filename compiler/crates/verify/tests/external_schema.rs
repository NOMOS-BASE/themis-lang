// SPDX-License-Identifier: Apache-2.0

//! The additive TIR 0.0.10 external-reference surface is accepted by the
//! verifier through the shared structural bridge; 0.0.7-0.0.9 keep the
//! independent checker. Obligations treat `dispatch_external` as an external
//! call edge with no local target (effect/capability checks for imported calls
//! are a later stage).

use std::fs;
use std::path::PathBuf;

use themis_verify::schema::first_structural_error;
use themis_verify::{verify_bytes, Verdict};

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/tir/external")
        .join(name)
        .join("document.json");
    fs::read(&path).unwrap_or_else(|error| panic!("read {}: {}", path.display(), error))
}

#[test]
fn external_fixture_passes_and_unknown_import_is_rejected() {
    let positive = fixture("external_call_types");
    let doc = themis_tir::parse_json_strict(&positive).expect("parse");
    assert_eq!(first_structural_error(&doc), None);
    let report = verify_bytes(&positive);
    assert!(
        matches!(report.verdict, Verdict::Pass | Verdict::Unknown),
        "unexpected verdict {:?}",
        report.verdict
    );

    let negative = fixture("unknown_import_module");
    let doc = themis_tir::parse_json_strict(&negative).expect("parse");
    assert_eq!(first_structural_error(&doc), Some("TIR-22"));
    let report = verify_bytes(&negative);
    assert!(
        matches!(report.verdict, Verdict::Fail { .. }),
        "unexpected verdict {:?}",
        report.verdict
    );
}

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use themis_tir::{
    canonical_json, cbor_decode, cbor_encode, check_bytes, is_negative_fixture_name,
    parse_json_strict, tir_hash_record, validate_document, Value,
};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../spec/tir/fixtures")
}

#[test]
fn golden_fixtures_validate_canonical_hash_and_negative_codes() {
    let dir = fixtures_dir();
    let expected_bytes =
        fs::read(dir.join("expected-tir-hashes.json")).expect("expected hashes file");
    let expected = parse_json_strict(&expected_bytes).expect("expected hashes parse");
    let fixtures = expected
        .get("fixtures")
        .and_then(Value::as_object)
        .expect("fixtures map");

    let mut names: Vec<String> = fs::read_dir(&dir)
        .expect("fixture directory")
        .map(|entry| entry.expect("dir entry").file_name())
        .filter_map(|name| name.to_str().map(|s| s.to_string()))
        .filter(|name| name.starts_with("TIR-") && name.ends_with(".json"))
        .collect();
    names.sort();

    let mut positives = 0usize;
    let mut negatives = 0usize;
    for name in &names {
        let bytes = fs::read(dir.join(name)).expect("fixture bytes");
        if is_negative_fixture_name(name) {
            assert!(!fixtures.contains_key(name), "{} must not be listed", name);
            let expected_code = match name.as_str() {
                "TIR-N01.json" => "TIR-21",
                "TIR-N02.json" => "TIR-18",
                "TIR-N03.json" => "TIR-20",
                "TIR-N04.json" => "TIR-21",
                "TIR-N05.json" => "TIR-21",
                "TIR-N06.json" => "TIR-22",
                "TIR-N07.json" => "TIR-21",
                "TIR-N08.json" => "TIR-21",
                "TIR-N09.json" => "TIR-21",
                "TIR-N10.json" => "TIR-22",
                "TIR-N11.json" => "TIR-18",
                "TIR-N12.json" => "TIR-22",
                "TIR-N13.json" => "TIR-22",
                "TIR-N14.json" => "TIR-22",
                "TIR-N15.json" => "TIR-22",
                "TIR-N16.json" => "TIR-21",
                "TIR-N17.json" => "TIR-21",
                "TIR-N18.json" => "TIR-22",
                "TIR-N19.json" => "TIR-22",
                "TIR-N20.json" => "TIR-22",
                "TIR-N21.json" => "TIR-21",
                "TIR-N22.json" => "TIR-21",
                "TIR-N23.json" => "TIR-21",
                "TIR-N24.json" => "TIR-21",
                "TIR-N25.json" => "TIR-21",
                "TIR-N26.json" => "TIR-21",
                "TIR-N27.json" => "TIR-21",
                "TIR-N28.json" => "TIR-21",
                "TIR-N29.json" => "TIR-22",
                "TIR-N30.json" => "TIR-22",
                "TIR-N31.json" => "TIR-22",
                "TIR-N32.json" => "TIR-20",
                "TIR-EXT-N01.json" => "TIR-22",
                "TIR-EXT-N02.json" => "TIR-21",
                "TIR-EXT-N03.json" => "TIR-21",
                "TIR-EXT-N04.json" => "TIR-22",
                "TIR-EXT-N05.json" => "TIR-22",
                "TIR-EXT-N06.json" => "TIR-21",
                "TIR-EXT-N07.json" => "TIR-22",
                "TIR-EXT-N08.json" => "TIR-21",
                "TIR-EXT-N09.json" => "TIR-21",
                "TIR-EXT-N10.json" => "TIR-21",
                "TIR-EXT-N11.json" => "TIR-22",
                "TIR-EXT-N12.json" => "TIR-22",
                "TIR-EXT-N13.json" => "TIR-22",
                "TIR-EXT-N14.json" => "TIR-22",
                other => panic!("unexpected negative fixture {}", other),
            };
            let diagnostic = check_bytes(name, &bytes)
                .err()
                .unwrap_or_else(|| panic!("{} must be rejected", name));
            assert_eq!(diagnostic.code.as_str(), expected_code);
            negatives += 1;
            continue;
        }

        let expected_record = fixtures
            .get(name)
            .unwrap_or_else(|| panic!("{} missing from expected hashes", name));
        let document = parse_json_strict(&bytes).expect("strict parse");
        assert_eq!(canonical_json(&document).unwrap(), bytes, "{}", name);
        assert!(
            validate_document(&document).is_empty(),
            "{} must validate",
            name
        );
        let cbor_bytes = cbor_encode(&document).unwrap();
        assert_eq!(
            cbor_encode(&cbor_decode(&cbor_bytes).unwrap()).unwrap(),
            cbor_bytes,
            "{} CBOR round trip",
            name
        );
        let record = tir_hash_record(&document).unwrap();
        assert_eq!(
            &record.to_value(),
            expected_record,
            "{} digest record",
            name
        );
        let checked = check_bytes(name, &bytes).expect("pipeline check");
        assert_eq!(checked.canonical_bytes, bytes);
        assert_eq!(checked.cbor_bytes, cbor_bytes);
        assert_eq!(checked.digest_record, record);
        positives += 1;
    }

    assert_eq!(positives, 50);
    assert_eq!(negatives, 46);
    let listed: BTreeSet<&str> = fixtures.keys().map(|key| key.as_str()).collect();
    let on_disk: BTreeSet<&str> = names.iter().map(|name| name.as_str()).collect();
    assert!(listed.is_subset(&on_disk));
    assert!(on_disk.contains("TIR-01.json"));
    for name in &names {
        if is_negative_fixture_name(name) {
            assert!(!listed.contains(name.as_str()));
        }
    }
}

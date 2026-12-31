mod common;

use common::{
    dep, fake_manifest, make_lock, make_pin, memory_provider, remove_nested, set_nested,
    source_local, yank_index,
};
use themis_pkg::digest::Digest;
use themis_pkg::error::{
    PKG_ERR_AMBIGUOUS_SOURCE, PKG_ERR_MUTABLE_DEP, PKG_ERR_MVS_CONFLICT, PKG_ERR_SCHEMA,
    PKG_ERR_YANKED_EXACT, PKG_WARN_YANKED_PIN,
};
use themis_pkg::json_util::canonical;
use themis_pkg::lock::{
    build_lock_value, BuildProfile, LockRecord, Pin, YankStatus, RESOLVER_TIE_BREAK,
};
use themis_pkg::manifest::Manifest;
use themis_pkg::resolver::{resolve, MemoryProvider, ResolveOptions, ResolveOutcome};
use themis_pkg::semver::Version;
use themis_pkg::yank::YankIndex;
use themis_tir::Value;

fn run_resolve(
    root: &Manifest,
    provider: &mut MemoryProvider,
    yanks: &YankIndex,
    profile: BuildProfile,
    existing: Option<LockRecord>,
) -> themis_pkg::error::Result<ResolveOutcome> {
    let options = ResolveOptions { profile, existing };
    resolve(root, provider, yanks, &options)
}

fn find_pin<'a>(outcome: &'a ResolveOutcome, name: &str) -> &'a Pin {
    outcome
        .pins
        .iter()
        .find(|pin| pin.name == name)
        .unwrap_or_else(|| panic!("missing pin {}", name))
}

#[test]
fn mvs_picks_lower_bound_max() {
    let src_a = source_local("deps/a");
    let src_b = source_local("deps/b");
    let src_m1 = source_local("deps/m1");
    let src_m2 = source_local("deps/m2");
    let mut provider = memory_provider(vec![
        (
            src_a.clone(),
            vec![fake_manifest(
                "a",
                "1.0.0",
                vec![dep("m", "^1.0.0", src_m1.to_value())],
                "a",
            )],
        ),
        (
            src_b.clone(),
            vec![fake_manifest(
                "b",
                "1.0.0",
                vec![dep("m", "^1.2.0", src_m2.to_value())],
                "b",
            )],
        ),
        (
            src_m1.clone(),
            vec![
                fake_manifest("m", "1.0.0", vec![], "m-1.0.0"),
                fake_manifest("m", "1.2.0", vec![], "m-1.2.0"),
            ],
        ),
        (
            src_m2.clone(),
            vec![
                fake_manifest("m", "1.2.0", vec![], "m-1.2.0"),
                fake_manifest("m", "1.4.0", vec![], "m-1.4.0"),
            ],
        ),
    ]);
    let root = fake_manifest(
        "root",
        "0.1.0",
        vec![
            dep("a", "=1.0.0", src_a.to_value()),
            dep("b", "=1.0.0", src_b.to_value()),
        ],
        "root",
    );
    let yanks = YankIndex::empty();
    let outcome = run_resolve(
        &root,
        &mut provider,
        &yanks,
        BuildProfile::Development,
        None,
    )
    .unwrap();
    assert_eq!(
        find_pin(&outcome, "m").version,
        Version::parse("1.2.0").unwrap()
    );
    assert_eq!(find_pin(&outcome, "m").source.locator, "deps/m1");
    assert_eq!(
        outcome
            .requirement_graph
            .iter()
            .map(|value| {
                (
                    value.get("name").unwrap().as_str().unwrap().to_string(),
                    value.get("version").unwrap().as_str().unwrap().to_string(),
                )
            })
            .collect::<Vec<_>>(),
        vec![
            ("a".to_string(), "1.0.0".to_string()),
            ("b".to_string(), "1.0.0".to_string()),
            ("m".to_string(), "1.0.0".to_string()),
            ("m".to_string(), "1.2.0".to_string()),
            ("m".to_string(), "1.4.0".to_string()),
        ]
    );
}

#[test]
fn mvs_smallest_available_above_bound() {
    let src = source_local("deps/m");
    let mut provider = memory_provider(vec![(
        src.clone(),
        vec![
            fake_manifest("m", "1.0.0", vec![], "m-1.0.0"),
            fake_manifest("m", "1.1.0", vec![], "m-1.1.0"),
        ],
    )]);
    let root = fake_manifest(
        "root",
        "0.1.0",
        vec![dep("m", "^1.0.0", src.to_value())],
        "root",
    );
    let outcome = run_resolve(
        &root,
        &mut provider,
        &YankIndex::empty(),
        BuildProfile::Development,
        None,
    )
    .unwrap();
    assert_eq!(
        find_pin(&outcome, "m").version,
        Version::parse("1.0.0").unwrap()
    );
}

#[test]
fn mvs_zero_major_caret_upper_bound() {
    let src = source_local("deps/m");
    let root = fake_manifest(
        "root",
        "0.1.0",
        vec![dep("m", "^0.2.0", src.to_value())],
        "root",
    );
    let mut provider = memory_provider(vec![(
        src.clone(),
        vec![
            fake_manifest("m", "0.2.5", vec![], "m-0.2.5"),
            fake_manifest("m", "0.3.0", vec![], "m-0.3.0"),
        ],
    )]);
    let outcome = run_resolve(
        &root,
        &mut provider,
        &YankIndex::empty(),
        BuildProfile::Development,
        None,
    )
    .unwrap();
    assert_eq!(
        find_pin(&outcome, "m").version,
        Version::parse("0.2.5").unwrap()
    );

    let mut provider = memory_provider(vec![(
        src,
        vec![fake_manifest("m", "0.3.0", vec![], "m-0.3.0")],
    )]);
    let err = run_resolve(
        &root,
        &mut provider,
        &YankIndex::empty(),
        BuildProfile::Development,
        None,
    )
    .unwrap_err();
    assert_eq!(err.code, PKG_ERR_MVS_CONFLICT);
}

#[test]
fn mvs_exact_select_and_distinct_exact_conflict() {
    let src = source_local("deps/m");
    let mut provider = memory_provider(vec![(
        src.clone(),
        vec![
            fake_manifest("m", "1.0.0", vec![], "m-1.0.0"),
            fake_manifest("m", "1.1.0", vec![], "m-1.1.0"),
        ],
    )]);
    let root = fake_manifest(
        "root",
        "0.1.0",
        vec![dep("m", "=1.0.0", src.to_value())],
        "root",
    );
    let outcome = run_resolve(
        &root,
        &mut provider,
        &YankIndex::empty(),
        BuildProfile::Development,
        None,
    )
    .unwrap();
    assert_eq!(
        find_pin(&outcome, "m").version,
        Version::parse("1.0.0").unwrap()
    );

    let src_a = source_local("deps/a");
    let src_b = source_local("deps/b");
    let mut provider = memory_provider(vec![
        (
            src_a.clone(),
            vec![fake_manifest(
                "a",
                "1.0.0",
                vec![dep("m", "=1.0.0", src.to_value())],
                "a",
            )],
        ),
        (
            src_b.clone(),
            vec![fake_manifest(
                "b",
                "1.0.0",
                vec![dep("m", "=1.1.0", src.to_value())],
                "b",
            )],
        ),
        (
            src.clone(),
            vec![
                fake_manifest("m", "1.0.0", vec![], "m-1.0.0"),
                fake_manifest("m", "1.1.0", vec![], "m-1.1.0"),
            ],
        ),
    ]);
    let root = fake_manifest(
        "root",
        "0.1.0",
        vec![
            dep("a", "=1.0.0", src_a.to_value()),
            dep("b", "=1.0.0", src_b.to_value()),
        ],
        "root",
    );
    let err = run_resolve(
        &root,
        &mut provider,
        &YankIndex::empty(),
        BuildProfile::Development,
        None,
    )
    .unwrap_err();
    assert_eq!(err.code, PKG_ERR_MVS_CONFLICT);
}

#[test]
fn mvs_exact_below_lower_bound_conflict() {
    let src_a = source_local("deps/a");
    let src_b = source_local("deps/b");
    let src_m = source_local("deps/m");
    let build = |root_req_a: &str, root_req_b: &str| {
        let root = fake_manifest(
            "root",
            "0.1.0",
            vec![
                dep("a", "=1.0.0", src_a.to_value()),
                dep("b", "=1.0.0", src_b.to_value()),
            ],
            "root",
        );
        let mut provider = memory_provider(vec![
            (
                src_a.clone(),
                vec![fake_manifest(
                    "a",
                    "1.0.0",
                    vec![dep("m", root_req_a, src_m.to_value())],
                    "a",
                )],
            ),
            (
                src_b.clone(),
                vec![fake_manifest(
                    "b",
                    "1.0.0",
                    vec![dep("m", root_req_b, src_m.to_value())],
                    "b",
                )],
            ),
            (
                src_m.clone(),
                vec![
                    fake_manifest("m", "1.0.0", vec![], "m-1.0.0"),
                    fake_manifest("m", "1.2.0", vec![], "m-1.2.0"),
                    fake_manifest("m", "2.0.0", vec![], "m-2.0.0"),
                ],
            ),
        ]);
        let err = run_resolve(
            &root,
            &mut provider,
            &YankIndex::empty(),
            BuildProfile::Development,
            None,
        )
        .unwrap_err();
        assert_eq!(err.code, PKG_ERR_MVS_CONFLICT);
    };
    build("=1.0.0", "^1.2.0");
    build("=2.0.0", "^1.0.0");
}

#[test]
fn mvs_no_satisfying_version_conflict() {
    let src = source_local("deps/m");
    let mut provider = memory_provider(vec![(
        src.clone(),
        vec![fake_manifest("m", "1.0.0", vec![], "m-1.0.0")],
    )]);
    let root_caret = fake_manifest(
        "root",
        "0.1.0",
        vec![dep("m", "^2.0.0", src.to_value())],
        "root",
    );
    let err = run_resolve(
        &root_caret,
        &mut provider,
        &YankIndex::empty(),
        BuildProfile::Development,
        None,
    )
    .unwrap_err();
    assert_eq!(err.code, PKG_ERR_MVS_CONFLICT);

    let root_exact = fake_manifest(
        "root",
        "0.1.0",
        vec![dep("m", "=9.9.9", src.to_value())],
        "root",
    );
    let err = run_resolve(
        &root_exact,
        &mut provider,
        &YankIndex::empty(),
        BuildProfile::Development,
        None,
    )
    .unwrap_err();
    assert_eq!(err.code, PKG_ERR_MVS_CONFLICT);
}

#[test]
fn mvs_ambiguous_source_same_version_different_hash() {
    let src_a = source_local("deps/a");
    let src_b = source_local("deps/b");
    let src_m1 = source_local("deps/m1");
    let src_m2 = source_local("deps/m2");
    let mut provider = memory_provider(vec![
        (
            src_a.clone(),
            vec![fake_manifest(
                "a",
                "1.0.0",
                vec![dep("m", "=1.0.0", src_m1.to_value())],
                "a",
            )],
        ),
        (
            src_b.clone(),
            vec![fake_manifest(
                "b",
                "1.0.0",
                vec![dep("m", "=1.0.0", src_m2.to_value())],
                "b",
            )],
        ),
        (src_m1, vec![fake_manifest("m", "1.0.0", vec![], "m-one")]),
        (src_m2, vec![fake_manifest("m", "1.0.0", vec![], "m-two")]),
    ]);
    let root = fake_manifest(
        "root",
        "0.1.0",
        vec![
            dep("a", "=1.0.0", src_a.to_value()),
            dep("b", "=1.0.0", src_b.to_value()),
        ],
        "root",
    );
    let err = run_resolve(
        &root,
        &mut provider,
        &YankIndex::empty(),
        BuildProfile::Development,
        None,
    )
    .unwrap_err();
    assert_eq!(err.code, PKG_ERR_AMBIGUOUS_SOURCE);
}

#[test]
fn mvs_same_content_hash_two_sources_one_pin() {
    let src_a = source_local("deps/a");
    let src_b = source_local("deps/b");
    let src_alpha = source_local("deps/alpha");
    let src_beta = source_local("deps/beta");
    let mut provider = memory_provider(vec![
        (
            src_a.clone(),
            vec![fake_manifest(
                "a",
                "1.0.0",
                vec![dep("m", "=1.0.0", src_alpha.to_value())],
                "a",
            )],
        ),
        (
            src_b.clone(),
            vec![fake_manifest(
                "b",
                "1.0.0",
                vec![dep("m", "=1.0.0", src_beta.to_value())],
                "b",
            )],
        ),
        (
            src_alpha,
            vec![fake_manifest("m", "1.0.0", vec![], "m-same")],
        ),
        (
            src_beta,
            vec![fake_manifest("m", "1.0.0", vec![], "m-same")],
        ),
    ]);
    let root = fake_manifest(
        "root",
        "0.1.0",
        vec![
            dep("a", "=1.0.0", src_a.to_value()),
            dep("b", "=1.0.0", src_b.to_value()),
        ],
        "root",
    );
    let outcome = run_resolve(
        &root,
        &mut provider,
        &YankIndex::empty(),
        BuildProfile::Development,
        None,
    )
    .unwrap();
    let m_pins: Vec<&Pin> = outcome.pins.iter().filter(|pin| pin.name == "m").collect();
    assert_eq!(m_pins.len(), 1);
    assert_eq!(m_pins[0].source.locator, "deps/alpha");
    assert_eq!(outcome.pins.len(), 3);
    let m_graph: Vec<&Value> = outcome
        .requirement_graph
        .iter()
        .filter(|value| value.get("name").and_then(Value::as_str) == Some("m"))
        .collect();
    assert_eq!(m_graph.len(), 1);
}

#[test]
fn resolve_lock_deterministic_twice() {
    let src_a = source_local("deps/a");
    let src_b = source_local("deps/b");
    let src_m = source_local("deps/m");
    let provider_entries = || {
        memory_provider(vec![
            (
                src_a.clone(),
                vec![fake_manifest(
                    "a",
                    "1.0.0",
                    vec![dep("m", "^1.0.0", src_m.to_value())],
                    "a",
                )],
            ),
            (
                src_b.clone(),
                vec![fake_manifest(
                    "b",
                    "1.0.0",
                    vec![dep("m", "^1.2.0", src_m.to_value())],
                    "b",
                )],
            ),
            (
                src_m.clone(),
                vec![
                    fake_manifest("m", "1.0.0", vec![], "m-1.0.0"),
                    fake_manifest("m", "1.2.0", vec![], "m-1.2.0"),
                    fake_manifest("m", "1.4.0", vec![], "m-1.4.0"),
                ],
            ),
        ])
    };
    let root = fake_manifest(
        "root",
        "0.1.0",
        vec![
            dep("a", "=1.0.0", src_a.to_value()),
            dep("b", "=1.0.0", src_b.to_value()),
        ],
        "root",
    );
    let yanks = YankIndex::empty();
    let mut provider1 = provider_entries();
    let mut provider2 = provider_entries();
    let outcome1 = run_resolve(
        &root,
        &mut provider1,
        &yanks,
        BuildProfile::Development,
        None,
    )
    .unwrap();
    let outcome2 = run_resolve(
        &root,
        &mut provider2,
        &yanks,
        BuildProfile::Development,
        None,
    )
    .unwrap();
    assert_eq!(outcome1.lock, outcome2.lock);

    let record = LockRecord::parse_bytes(&outcome1.lock).unwrap();
    assert_eq!(record.to_canonical_bytes().unwrap(), outcome1.lock);
    assert_eq!(
        record.value.get("schema_version").unwrap().as_str(),
        Some("1.0")
    );
    assert_eq!(
        record.value.get("record_kind").unwrap().as_str(),
        Some("package_lock")
    );
    assert_eq!(
        record.resolver().unwrap(),
        ("themis-pkg-resolver".to_string(), "0.1.0".to_string())
    );
    assert_eq!(
        record
            .value
            .get("resolver")
            .unwrap()
            .get("policy")
            .unwrap()
            .as_str(),
        Some("mvs")
    );
    assert_eq!(
        record
            .value
            .get("resolver")
            .unwrap()
            .get("tie_break")
            .unwrap()
            .as_str(),
        Some(RESOLVER_TIE_BREAK)
    );
    let names: Vec<&str> = record.pins().iter().map(|pin| pin.name.as_str()).collect();
    assert_eq!(names, vec!["a", "b", "m"]);
    assert_eq!(record.build_profile(), BuildProfile::Development);
    assert!(matches!(
        record.value.get("attestation").unwrap(),
        Value::Null
    ));
    assert_eq!(
        record.root_manifest_hash().unwrap(),
        root.body_hash().unwrap()
    );
    assert_eq!(record.hash().unwrap(), Digest::sha256(&outcome1.lock));
}

#[test]
fn resolve_yank_caret_skips_yanked() {
    let src = source_local("deps/m");
    let mut provider = memory_provider(vec![(
        src.clone(),
        vec![
            fake_manifest("m", "1.0.0", vec![], "m-1.0.0"),
            fake_manifest("m", "1.1.0", vec![], "m-1.1.0"),
        ],
    )]);
    let root = fake_manifest(
        "root",
        "0.1.0",
        vec![dep("m", "^1.0.0", src.to_value())],
        "root",
    );
    let yanks = yank_index(&[("m", "1.0.0")]);
    let outcome = run_resolve(
        &root,
        &mut provider,
        &yanks,
        BuildProfile::Development,
        None,
    )
    .unwrap();
    let pin = find_pin(&outcome, "m");
    assert_eq!(pin.version, Version::parse("1.1.0").unwrap());
    assert_eq!(pin.yank_status, YankStatus::Current);
    assert!(outcome.warnings.is_empty());
}

#[test]
fn resolve_yank_exact_new_resolution_errors() {
    let src = source_local("deps/m");
    let mut provider = memory_provider(vec![(
        src.clone(),
        vec![fake_manifest("m", "1.0.0", vec![], "m-1.0.0")],
    )]);
    let root = fake_manifest(
        "root",
        "0.1.0",
        vec![dep("m", "=1.0.0", src.to_value())],
        "root",
    );
    let yanks = yank_index(&[("m", "1.0.0")]);
    let err = run_resolve(
        &root,
        &mut provider,
        &yanks,
        BuildProfile::Development,
        None,
    )
    .unwrap_err();
    assert_eq!(err.code, PKG_ERR_YANKED_EXACT);
}

#[test]
fn resolve_existing_lock_yanked_pin_warns() {
    let src = source_local("deps/m");
    let m = fake_manifest("m", "1.0.0", vec![], "m-1.0.0");
    let mut provider = memory_provider(vec![(src.clone(), vec![m.clone()])]);
    let root = fake_manifest(
        "root",
        "0.1.0",
        vec![dep("m", "=1.0.0", src.to_value())],
        "root",
    );
    let yanks = yank_index(&[("m", "1.0.0")]);
    let existing = make_lock(
        &root,
        BuildProfile::Development,
        &[make_pin(
            "m",
            "1.0.0",
            m.content_hash().unwrap(),
            src,
            YankStatus::Yanked,
        )],
    );
    let outcome = run_resolve(
        &root,
        &mut provider,
        &yanks,
        BuildProfile::Development,
        Some(existing),
    )
    .unwrap();
    let pin = find_pin(&outcome, "m");
    assert_eq!(pin.version, Version::parse("1.0.0").unwrap());
    assert_eq!(pin.yank_status, YankStatus::Yanked);
    assert!(outcome
        .warnings
        .iter()
        .any(|warning| warning.contains(PKG_WARN_YANKED_PIN)));
}

#[test]
fn resolve_release_rejects_local_path_dep() {
    let src = source_local("deps/m");
    let mut provider = memory_provider(vec![(
        src.clone(),
        vec![fake_manifest("m", "1.0.0", vec![], "m-1.0.0")],
    )]);
    let root = fake_manifest(
        "root",
        "0.1.0",
        vec![dep("m", "^1.0.0", src.to_value())],
        "root",
    );
    let err = run_resolve(
        &root,
        &mut provider,
        &YankIndex::empty(),
        BuildProfile::Release,
        None,
    )
    .unwrap_err();
    assert_eq!(err.code, PKG_ERR_MUTABLE_DEP);
}

#[test]
fn lock_canonical_bytes_and_closed_schema() {
    let root = fake_manifest("root_pkg", "0.1.0", vec![], "root");
    let m = fake_manifest("m", "1.0.0", vec![], "m");
    let pin = make_pin(
        "m",
        "1.0.0",
        m.content_hash().unwrap(),
        source_local("deps/m"),
        YankStatus::Current,
    );
    let value =
        build_lock_value(&root, BuildProfile::Development, std::slice::from_ref(&pin)).unwrap();
    let bytes = canonical(&value).unwrap();
    let _ = LockRecord::parse_bytes(&bytes).unwrap();

    let mut pretty = bytes.clone();
    pretty.push(b'\n');
    let err = LockRecord::parse_bytes(&pretty).unwrap_err();
    assert_eq!(err.code, PKG_ERR_SCHEMA);

    let policy = set_nested(
        &value,
        &["resolver", "policy"],
        Value::String("cargo".into()),
    );
    assert_eq!(
        LockRecord::parse_value(policy).unwrap_err().code,
        PKG_ERR_SCHEMA
    );
    let tie_break = set_nested(
        &value,
        &["resolver", "tie_break"],
        Value::String("source-order".into()),
    );
    assert_eq!(
        LockRecord::parse_value(tie_break).unwrap_err().code,
        PKG_ERR_SCHEMA
    );

    let pin_value = Pin::parse(
        value
            .get("pins")
            .unwrap()
            .as_array()
            .unwrap()
            .get(0)
            .unwrap(),
        "pin",
    )
    .unwrap();
    let short_version = make_pin(
        &pin_value.name,
        "0.2.0",
        pin_value.content_hash.clone(),
        pin_value.source.clone(),
        YankStatus::Current,
    );
    let mut short_value = short_version.to_value();
    short_value = set_nested(&short_value, &["version"], Value::String("0.2".into()));
    let bad_pin_value = set_nested(&value, &["pins"], Value::Array(vec![short_value]));
    assert_eq!(
        LockRecord::parse_value(bad_pin_value).unwrap_err().code,
        PKG_ERR_SCHEMA
    );

    let a_pin = make_pin(
        "a_pkg",
        "0.1.0",
        Digest::sha256(b"a"),
        source_local("deps/a"),
        YankStatus::Current,
    );
    let unsorted = set_nested(
        &value,
        &["pins"],
        Value::Array(vec![pin.to_value(), a_pin.to_value()]),
    );
    assert_eq!(
        LockRecord::parse_value(unsorted).unwrap_err().code,
        PKG_ERR_SCHEMA
    );

    let field = set_nested(&value, &["attestation"], Value::String("signed".into()));
    assert_eq!(
        LockRecord::parse_value(field).unwrap_err().code,
        PKG_ERR_SCHEMA
    );
    let missing_attestation = remove_nested(&value, &["attestation"]);
    assert_eq!(
        LockRecord::parse_value(missing_attestation)
            .unwrap_err()
            .code,
        PKG_ERR_SCHEMA
    );
}

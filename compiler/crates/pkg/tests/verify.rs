mod common;

use common::{make_lock, release_setup, set_nested, write_file, yank_index, TempDir};
use themis_pkg::error::{
    PKG_ERR_HASH_MISMATCH, PKG_ERR_LOCK_STALE, PKG_ERR_MUTABLE_DEP, PKG_ERR_UNPINNED_DEP,
    PKG_WARN_YANKED_PIN,
};
use themis_pkg::json_util::canonical;
use themis_pkg::lock::{BuildProfile, YankStatus};
use themis_pkg::manifest::{Manifest, Source, SourceKind};
use themis_pkg::store;
use themis_pkg::verify;
use themis_pkg::yank::YankIndex;
use themis_tir::Value;

#[test]
fn verify_lock_accepts_valid_release_package() {
    let temp = TempDir::new();
    let s = release_setup(&temp);
    let warnings = verify::verify_lock(
        &s.root_dir,
        &s.lock,
        &s.store,
        &YankIndex::empty(),
        BuildProfile::Release,
    )
    .unwrap();
    assert!(warnings.is_empty());
}

#[test]
fn verify_lock_hash_mismatch_package_content_mutated() {
    let temp = TempDir::new();
    let s = release_setup(&temp);
    write_file(&s.root_dir, "src/main.ans", b"tampered root source\n");
    let err = verify::verify_lock(
        &s.root_dir,
        &s.lock,
        &s.store,
        &YankIndex::empty(),
        BuildProfile::Release,
    )
    .unwrap_err();
    assert_eq!(err.code, PKG_ERR_HASH_MISMATCH);
}

#[test]
fn verify_lock_hash_mismatch_store_entry_mutated() {
    let temp = TempDir::new();
    let s = release_setup(&temp);
    let entry = store::entry_dir(&s.store, &s.dep_digest);
    write_file(
        &entry.join("content"),
        "src/lib.ans",
        b"tampered store content\n",
    );
    let err = verify::verify_lock(
        &s.root_dir,
        &s.lock,
        &s.store,
        &YankIndex::empty(),
        BuildProfile::Release,
    )
    .unwrap_err();
    assert_eq!(err.code, PKG_ERR_HASH_MISMATCH);
}

#[test]
fn verify_lock_unpinned_dependency_fails() {
    let temp = TempDir::new();
    let s = release_setup(&temp);
    let lock = make_lock(&s.manifest, BuildProfile::Release, &[]);
    let err = verify::verify_lock(
        &s.root_dir,
        &lock,
        &s.store,
        &YankIndex::empty(),
        BuildProfile::Release,
    )
    .unwrap_err();
    assert_eq!(err.code, PKG_ERR_UNPINNED_DEP);
}

#[test]
fn verify_lock_development_lock_in_release_fails() {
    let temp = TempDir::new();
    let s = release_setup(&temp);
    let lock = make_lock(&s.manifest, BuildProfile::Development, s.lock.pins());
    let err = verify::verify_lock(
        &s.root_dir,
        &lock,
        &s.store,
        &YankIndex::empty(),
        BuildProfile::Release,
    )
    .unwrap_err();
    assert_eq!(err.code, PKG_ERR_UNPINNED_DEP);
}

#[test]
fn verify_lock_mutable_pin_in_release_fails() {
    let temp = TempDir::new();
    let s = release_setup(&temp);
    let mut pin = s.lock.pins()[0].clone();
    pin.source = Source {
        kind: SourceKind::LocalPath,
        locator: "m".to_string(),
    };
    let lock = make_lock(&s.manifest, BuildProfile::Release, &[pin]);
    let err = verify::verify_lock(
        &s.root_dir,
        &lock,
        &s.store,
        &YankIndex::empty(),
        BuildProfile::Release,
    )
    .unwrap_err();
    assert_eq!(err.code, PKG_ERR_MUTABLE_DEP);
}

#[test]
fn verify_lock_stale_manifest_hash_fails() {
    let temp = TempDir::new();
    let s = release_setup(&temp);
    let changed = set_nested(
        &s.manifest.value,
        &["license"],
        Value::String("MIT".to_string()),
    );
    let new_manifest = Manifest::parse_value(changed).unwrap();
    write_file(
        &s.root_dir,
        "themis.manifest.json",
        &canonical(&new_manifest.value).unwrap(),
    );
    let err = verify::verify_lock(
        &s.root_dir,
        &s.lock,
        &s.store,
        &YankIndex::empty(),
        BuildProfile::Release,
    )
    .unwrap_err();
    assert_eq!(err.code, PKG_ERR_LOCK_STALE);
}

#[test]
fn verify_lock_yanked_pin_warns_and_succeeds() {
    let temp = TempDir::new();
    let s = release_setup(&temp);

    let mut pin = s.lock.pins()[0].clone();
    pin.yank_status = YankStatus::Yanked;
    let yanked_lock = make_lock(&s.manifest, BuildProfile::Release, &[pin]);
    let warnings = verify::verify_lock(
        &s.root_dir,
        &yanked_lock,
        &s.store,
        &YankIndex::empty(),
        BuildProfile::Release,
    )
    .unwrap();
    assert!(warnings
        .iter()
        .any(|warning| warning.contains(PKG_WARN_YANKED_PIN)));

    let yanks = yank_index(&[("m", "1.0.0")]);
    let warnings = verify::verify_lock(
        &s.root_dir,
        &s.lock,
        &s.store,
        &yanks,
        BuildProfile::Release,
    )
    .unwrap();
    assert!(warnings
        .iter()
        .any(|warning| warning.contains(PKG_WARN_YANKED_PIN)));
}

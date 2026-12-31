use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::digest::package_content_hash;
use crate::error::{
    hash_mismatch, lock_stale, mutable_dep, unpinned_dep, Result, PKG_WARN_YANKED_PIN,
};
use crate::lock::{BuildProfile, LockRecord, Pin, YankStatus};
use crate::manifest::{Manifest, SourceKind};
use crate::store;
use crate::yank::YankIndex;

pub fn verify_lock(
    manifest_dir: &Path,
    lock: &LockRecord,
    store_root: &Path,
    yanks: &YankIndex,
    profile: BuildProfile,
) -> Result<Vec<String>> {
    let manifest_path = manifest_dir.join("themis.manifest.json");
    let manifest = Manifest::from_file(&manifest_path)?;
    verify_lock_with_manifest(&manifest_path, &manifest, lock, store_root, yanks, profile)
}

fn local_path_dir(package_dir: &Path, locator: &str) -> PathBuf {
    let mut candidates = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join(locator));
    }
    candidates.push(package_dir.join(locator));
    if let Some(parent) = package_dir.parent() {
        candidates.push(parent.join(locator));
    }
    for candidate in &candidates {
        if candidate.is_dir() {
            return candidate.clone();
        }
    }
    PathBuf::from(locator)
}

pub fn verify_lock_with_manifest(
    manifest_path: &Path,
    manifest: &Manifest,
    lock: &LockRecord,
    store_root: &Path,
    yanks: &YankIndex,
    profile: BuildProfile,
) -> Result<Vec<String>> {
    let package_dir = manifest_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    let recomputed = package_content_hash(package_dir)?;
    let recorded = manifest.content_hash()?;
    if recomputed != recorded {
        return Err(hash_mismatch(format!(
            "manifest content_hash {} != recomputed {}",
            recorded.locator(),
            recomputed.locator()
        )));
    }

    if lock.root_name() != manifest.name()
        || lock.root_version()? != manifest.version()?
        || lock.root_manifest_hash()? != manifest.body_hash()?
    {
        return Err(lock_stale(
            "lock root does not agree with the manifest name, version or body hash",
        ));
    }
    if lock.source_revision() != manifest.source_revision() {
        return Err(lock_stale(
            "lock source_revision does not agree with the manifest",
        ));
    }

    if profile == BuildProfile::Release {
        if lock.build_profile() != BuildProfile::Release {
            return Err(unpinned_dep(
                "release build requires a lock with build_profile release",
            ));
        }
        for dep in manifest.dependencies()? {
            if dep.source.kind != SourceKind::Store {
                return Err(mutable_dep(format!(
                    "release build dependency '{}' uses a local_path source",
                    dep.name
                )));
            }
        }
        for pin in lock.pins() {
            if pin.source.kind != SourceKind::Store {
                return Err(mutable_dep(format!(
                    "release build pin '{}' uses a local_path source",
                    pin.name
                )));
            }
        }
        let pin_by_name: BTreeMap<&str, &Pin> = lock
            .pins()
            .iter()
            .map(|pin| (pin.name.as_str(), pin))
            .collect();
        let mut pending: Vec<String> = manifest
            .dependencies()?
            .into_iter()
            .map(|dep| dep.name)
            .collect();
        let mut processed: BTreeSet<String> = BTreeSet::new();
        while let Some(name) = pending.pop() {
            let pin = match pin_by_name.get(name.as_str()) {
                Some(pin) => *pin,
                None => {
                    return Err(unpinned_dep(format!(
                        "release build dependency '{}' is not pinned in the lock",
                        name
                    )))
                }
            };
            if !processed.insert(name) {
                continue;
            }
            if pin.source.kind != SourceKind::Store {
                return Err(mutable_dep(format!(
                    "release build pin '{}' uses a local_path source",
                    pin.name
                )));
            }
            if pin.source.locator != pin.content_hash.locator() {
                return Err(hash_mismatch(format!(
                    "pin '{}' store locator does not equal its content_hash locator",
                    pin.name
                )));
            }
            let entry_manifest =
                store::load_entry_manifest(store_root, &pin.content_hash.locator())?;
            for dep in entry_manifest.dependencies()? {
                if dep.source.kind != SourceKind::Store {
                    return Err(mutable_dep(format!(
                        "release build dependency '{}' uses a local_path source",
                        dep.name
                    )));
                }
                pending.push(dep.name);
            }
        }
    }

    let mut warnings = Vec::new();
    for pin in lock.pins() {
        match pin.source.kind {
            SourceKind::Store => {
                if pin.source.locator != pin.content_hash.locator() {
                    return Err(hash_mismatch(format!(
                        "pin '{}' store locator does not equal its content_hash locator",
                        pin.name
                    )));
                }
                store::verify_entry(store_root, &pin.content_hash)?;
                let entry_manifest =
                    store::load_entry_manifest(store_root, &pin.content_hash.locator())?;
                if entry_manifest.name() != pin.name || entry_manifest.version()? != pin.version {
                    return Err(hash_mismatch(format!(
                        "store entry for pin '{}' {} names '{}' {}",
                        pin.name,
                        pin.version.to_text(),
                        entry_manifest.name(),
                        entry_manifest.version()?.to_text()
                    )));
                }
            }
            SourceKind::LocalPath => {
                if profile == BuildProfile::Release {
                    return Err(mutable_dep(format!(
                        "release build pin '{}' uses a local_path source",
                        pin.name
                    )));
                }
                let dir = local_path_dir(package_dir, &pin.source.locator);
                let dep_manifest = Manifest::from_file(&dir.join("themis.manifest.json"))?;
                let recomputed = package_content_hash(&dir)?;
                if recomputed != pin.content_hash {
                    return Err(hash_mismatch(format!(
                        "local_path pin '{}' content_hash {} != recomputed {}",
                        pin.name,
                        pin.content_hash.locator(),
                        recomputed.locator()
                    )));
                }
                if dep_manifest.name() != pin.name || dep_manifest.version()? != pin.version {
                    return Err(hash_mismatch(format!(
                        "local_path package for pin '{}' {} names '{}' {}",
                        pin.name,
                        pin.version.to_text(),
                        dep_manifest.name(),
                        dep_manifest.version()?.to_text()
                    )));
                }
            }
        }
        if pin.yank_status == YankStatus::Yanked || yanks.contains(&pin.name, pin.version) {
            warnings.push(format!(
                "{}: pin {} {} is yanked; resolves from the content-addressed store",
                PKG_WARN_YANKED_PIN,
                pin.name,
                pin.version.to_text()
            ));
        }
    }
    Ok(warnings)
}

// SPDX-License-Identifier: Apache-2.0
//! Content-addressed registry store.
//!
//! Layout under the registry root:
//!
//! ```text
//! <root>/blobs/sha-256/<digest[0..2]>/<digest>   canonical package blob bytes
//! <root>/index.json                              themis.registry_index.v1
//! <root>/yanks.json                              themis.package_yank_index.v1
//! ```
//!
//! Blobs are immutable and write-once; the index and yank state are written
//! canonically through a temporary file and a rename. A publish writes the
//! blob before the index entry, so a crash leaves at most an unreferenced
//! blob. Yanks never delete a blob.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use themis_pkg::digest::Digest;
use themis_pkg::manifest::validate_package_name;
use themis_pkg::semver::Version;
use themis_tir::Value;

use crate::blob::PackageBlob;
use crate::digest::{require_sha256, sha256_digest};
use crate::error::{
    RegistryError, Result, REG_ERR_BLOB_IMMUTABLE, REG_ERR_HASH_MISMATCH, REG_ERR_NOT_FOUND,
    REG_ERR_STORE, REG_ERR_VERSION_EXISTS, REG_ERR_YANK_CONFLICT,
};
use crate::index::{PackageEntry, RegistryIndex, YankInfo, YankState};
use crate::json::{canonical, is_ascii_non_empty, parse_json, schema};
use crate::records::{listing_record, package_list_record, PackageView};

pub const BLOB_DIR: &str = "blobs";
pub const BLOB_ALGORITHM_DIR: &str = "sha-256";
pub const INDEX_FILE: &str = "index.json";
pub const YANKS_FILE: &str = "yanks.json";

/// Upper bound on the on-disk index or yank index read at startup.
pub const MAX_STATE_BYTES: usize = 16 * 1024 * 1024;
/// Upper bound on a stored package blob read from disk. Larger files are
/// refused as corrupt before they are allocated.
pub const MAX_BLOB_BYTES: usize = 256 * 1024 * 1024;
/// Upper bound on a yank reason or explicit source revision.
pub const MAX_YANK_TEXT_BYTES: usize = 1024;

#[derive(Debug, Clone)]
pub struct PublishOutcome {
    pub package: PackageView,
    pub created: bool,
}

#[derive(Debug, Clone)]
pub struct YankOutcome {
    pub package: PackageView,
    pub already_yanked: bool,
}

fn store_error(message: impl Into<String>) -> RegistryError {
    RegistryError::new(REG_ERR_STORE, message)
}

fn not_found(message: impl Into<String>) -> RegistryError {
    RegistryError::new(REG_ERR_NOT_FOUND, message)
}

fn hash_mismatch(message: impl Into<String>) -> RegistryError {
    RegistryError::new(REG_ERR_HASH_MISMATCH, message)
}

pub fn blob_path_for(root: &Path, digest: &Digest) -> PathBuf {
    root.join(BLOB_DIR)
        .join(&digest.hash_algorithm)
        .join(&digest.digest[..2])
        .join(&digest.digest)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            store_error(format!(
                "cannot create directory {}: {}",
                parent.display(),
                e
            ))
        })?;
    }
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, bytes)
        .map_err(|e| store_error(format!("cannot write {}: {}", temporary.display(), e)))?;
    fs::rename(&temporary, path).map_err(|e| {
        store_error(format!(
            "cannot rename {} to {}: {}",
            temporary.display(),
            path.display(),
            e
        ))
    })?;
    Ok(())
}

fn verify_blob_bytes(digest: &Digest, bytes: &[u8]) -> Result<()> {
    let computed = sha256_digest(bytes);
    if computed != *digest {
        return Err(hash_mismatch(format!(
            "blob {} failed SHA-256 verification: computed {}",
            digest.locator(),
            computed.locator()
        )));
    }
    Ok(())
}

/// Read at most `limit` bytes: the file length is checked with `metadata`
/// before opening, and the reader is capped at `limit + 1` bytes so a file
/// that grows after the metadata check cannot be allocated without bound.
fn read_file_bounded(path: &Path, limit: usize) -> std::io::Result<Vec<u8>> {
    let metadata = fs::metadata(path)?;
    if metadata.len() > limit as u64 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!(
                "file is {} bytes, above the {} byte read limit",
                metadata.len(),
                limit
            ),
        ));
    }
    let file = fs::File::open(path)?;
    let mut handle = file.take((limit as u64).saturating_add(1));
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    handle.read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("file exceeds the {} byte read limit", limit),
        ));
    }
    Ok(bytes)
}

fn check_state_file(path: &Path, label: &str) -> Result<Option<Value>> {
    if !path.exists() {
        return Ok(None);
    }
    let bytes = read_file_bounded(path, MAX_STATE_BYTES).map_err(|e| {
        store_error(format!(
            "cannot read {} {} within the {} byte state limit: {}",
            label,
            path.display(),
            MAX_STATE_BYTES,
            e
        ))
    })?;
    let value = parse_json(&bytes)
        .map_err(|e| store_error(format!("{} is not valid JSON: {}", label, e.message)))?;
    let canonical_bytes = canonical(&value)
        .map_err(|e| store_error(format!("{} canonicalization failed: {}", label, e.message)))?;
    if canonical_bytes != bytes {
        return Err(store_error(format!(
            "{} bytes are not the canonical JCS form of the record",
            label
        )));
    }
    Ok(Some(value))
}

#[derive(Debug, Clone)]
pub struct RegistryStore {
    root: PathBuf,
    pub index: RegistryIndex,
    pub yanks: YankState,
}

impl RegistryStore {
    /// Open or create a registry root and load its index and yank state.
    pub fn open(root: &Path) -> Result<RegistryStore> {
        if root.exists() && !root.is_dir() {
            return Err(store_error(format!(
                "registry root {} is not a directory",
                root.display()
            )));
        }
        fs::create_dir_all(root.join(BLOB_DIR).join(BLOB_ALGORITHM_DIR)).map_err(|e| {
            store_error(format!(
                "cannot create registry root {}: {}",
                root.display(),
                e
            ))
        })?;
        let mut index = RegistryIndex::empty();
        if let Some(value) = check_state_file(&root.join(INDEX_FILE), "registry index")? {
            index = RegistryIndex::parse(&value)
                .map_err(|e| store_error(format!("registry index: {}", e.message)))?;
            for (name, versions) in &index.packages {
                for (version, entry) in versions {
                    let path = blob_path_for(root, &entry.blob_hash);
                    if !path.is_file() {
                        return Err(store_error(format!(
                            "registry index references missing blob {} for {}@{}",
                            entry.blob_hash.locator(),
                            name,
                            version.to_text()
                        )));
                    }
                }
            }
        }
        let mut yanks = YankState::empty();
        if let Some(value) = check_state_file(&root.join(YANKS_FILE), "yank index")? {
            yanks = YankState::parse(&value)
                .map_err(|e| store_error(format!("yank index: {}", e.message)))?;
            for ((name, version), info) in &yanks.entries {
                let entry = index.get(name, *version).ok_or_else(|| {
                    store_error(format!(
                        "yank index names {}@{} which is not in the registry index",
                        name,
                        version.to_text()
                    ))
                })?;
                if entry.content_hash != info.content_hash {
                    return Err(store_error(format!(
                        "yank entry {}@{} content_hash {} != registry content_hash {}",
                        name,
                        version.to_text(),
                        info.content_hash.locator(),
                        entry.content_hash.locator()
                    )));
                }
            }
        }
        Ok(RegistryStore {
            root: root.to_path_buf(),
            index,
            yanks,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Read a blob by digest for the blob route. A missing blob is
    /// `REG-ERR-NOT-FOUND`; a present blob with wrong bytes is
    /// `REG-ERR-HASH-MISMATCH`.
    pub fn read_blob(&self, digest: &Digest) -> Result<Vec<u8>> {
        require_sha256(digest, "blob")?;
        let path = blob_path_for(&self.root, digest);
        let bytes = match read_file_bounded(&path, MAX_BLOB_BYTES) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(not_found(format!("blob {} not found", digest.locator())))
            }
            Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
                return Err(hash_mismatch(format!(
                    "blob {} cannot be read within the {} byte limit: {}",
                    digest.locator(),
                    MAX_BLOB_BYTES,
                    error
                )))
            }
            Err(error) => {
                return Err(store_error(format!(
                    "cannot read blob {}: {}",
                    digest.locator(),
                    error
                )))
            }
        };
        verify_blob_bytes(digest, &bytes)?;
        Ok(bytes)
    }

    /// Read a blob referenced by the index. A missing or corrupt referenced
    /// blob is an integrity failure (`REG-ERR-HASH-MISMATCH`).
    fn read_referenced_blob(&self, digest: &Digest) -> Result<Vec<u8>> {
        require_sha256(digest, "blob")?;
        let path = blob_path_for(&self.root, digest);
        let bytes = match read_file_bounded(&path, MAX_BLOB_BYTES) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(hash_mismatch(format!(
                    "referenced blob {} is missing from the registry store",
                    digest.locator()
                )))
            }
            Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
                return Err(hash_mismatch(format!(
                    "referenced blob {} exceeds the {} byte read limit: {}",
                    digest.locator(),
                    MAX_BLOB_BYTES,
                    error
                )))
            }
            Err(error) => {
                return Err(store_error(format!(
                    "cannot read referenced blob {}: {}",
                    digest.locator(),
                    error
                )))
            }
        };
        verify_blob_bytes(digest, &bytes)?;
        Ok(bytes)
    }

    /// Store a blob once. An existing path with different bytes is never
    /// overwritten (`REG-ERR-BLOB-IMMUTABLE`).
    fn ensure_blob(&self, digest: &Digest, bytes: &[u8]) -> Result<bool> {
        require_sha256(digest, "blob")?;
        let computed = sha256_digest(bytes);
        if computed != *digest {
            return Err(hash_mismatch(format!(
                "blob content hashes to {}, not to its key {}",
                computed.locator(),
                digest.locator()
            )));
        }
        let path = blob_path_for(&self.root, digest);
        if path.exists() {
            let existing = read_file_bounded(&path, MAX_BLOB_BYTES).map_err(|e| {
                if e.kind() == std::io::ErrorKind::InvalidData {
                    hash_mismatch(format!(
                        "existing blob {} exceeds the {} byte read limit: {}",
                        digest.locator(),
                        MAX_BLOB_BYTES,
                        e
                    ))
                } else {
                    store_error(format!("cannot read blob {}: {}", path.display(), e))
                }
            })?;
            if existing == bytes {
                return Ok(false);
            }
            return Err(RegistryError::new(
                REG_ERR_BLOB_IMMUTABLE,
                format!(
                    "blob {} already exists with different bytes; blobs are write-once",
                    digest.locator()
                ),
            ));
        }
        write_atomic(&path, bytes)?;
        Ok(true)
    }

    fn save_index(&self, index: &RegistryIndex) -> Result<()> {
        let bytes = index.canonical_bytes()?;
        write_atomic(&self.root.join(INDEX_FILE), &bytes)
    }

    fn save_yanks(&self, yanks: &YankState) -> Result<()> {
        let bytes = yanks.canonical_bytes()?;
        write_atomic(&self.root.join(YANKS_FILE), &bytes)
    }

    fn build_view(
        &self,
        name: &str,
        version: Version,
        entry: &PackageEntry,
        blob: &PackageBlob,
    ) -> Result<PackageView> {
        let (yanked, yank_reason) = match self.yanks.get(name, version) {
            Some(info) => {
                if info.content_hash != entry.content_hash {
                    return Err(store_error(format!(
                        "yank entry {}@{} content_hash {} != registry content_hash {}",
                        name,
                        version.to_text(),
                        info.content_hash.locator(),
                        entry.content_hash.locator()
                    )));
                }
                (true, Some(info.reason.clone()))
            }
            None => (false, None),
        };
        Ok(PackageView {
            name: name.to_string(),
            version: version.to_text(),
            content_hash: entry.content_hash.clone(),
            blob_hash: entry.blob_hash.clone(),
            yanked,
            yank_reason,
            manifest: blob.manifest.clone(),
        })
    }

    /// Publish a canonical package blob. Identical re-publish is an idempotent
    /// no-op (`created: false`); a differing payload for an existing
    /// name@version is `REG-ERR-VERSION-EXISTS`.
    pub fn publish(&mut self, blob_bytes: &[u8]) -> Result<PublishOutcome> {
        let value = parse_json(blob_bytes).map_err(|e| {
            RegistryError::new(
                crate::error::REG_ERR_SCHEMA,
                format!("publish body: {}", e.message),
            )
        })?;
        let blob = PackageBlob::parse_value(value)?;
        let canonical_bytes = blob.canonical_bytes()?;
        if canonical_bytes != blob_bytes {
            return Err(schema(
                "publish body bytes are not the canonical JCS form of themis.registry_package_blob.v1",
            ));
        }
        let blob_hash = sha256_digest(blob_bytes);
        let content_hash = blob.content_hash.clone();
        let name = blob.name.clone();
        let version = Version::parse(&blob.version).map_err(RegistryError::server_from_pkg)?;
        if let Some(existing) = self.index.get(&name, version).cloned() {
            if existing.content_hash == content_hash && existing.blob_hash == blob_hash {
                let stored = self.read_referenced_blob(&existing.blob_hash)?;
                if stored != blob_bytes {
                    return Err(RegistryError::new(
                        REG_ERR_BLOB_IMMUTABLE,
                        format!(
                            "blob {} already exists with different bytes; blobs are write-once",
                            blob_hash.locator()
                        ),
                    ));
                }
                let package = self.build_view(&name, version, &existing, &blob)?;
                return Ok(PublishOutcome {
                    package,
                    created: false,
                });
            }
            return Err(RegistryError::new(
                REG_ERR_VERSION_EXISTS,
                format!(
                    "package {}@{} already exists with a different content (existing content_hash {})",
                    name,
                    version.to_text(),
                    existing.content_hash.locator()
                ),
            ));
        }
        self.ensure_blob(&blob_hash, blob_bytes)?;
        let mut index = self.index.clone();
        index.insert(
            &name,
            version,
            PackageEntry {
                content_hash: content_hash.clone(),
                blob_hash: blob_hash.clone(),
            },
        );
        self.save_index(&index)?;
        self.index = index;
        let entry = self
            .index
            .get(&name, version)
            .cloned()
            .ok_or_else(|| store_error("published index entry is missing after insert"))?;
        let package = self.build_view(&name, version, &entry, &blob)?;
        Ok(PublishOutcome {
            package,
            created: true,
        })
    }

    /// Yank a package version: hide it from new resolutions without deleting
    /// the blob. A repeated yank with the same reason and source revision is
    /// idempotent; a differing reason or source revision is
    /// `REG-ERR-YANK-CONFLICT`.
    pub fn yank(
        &mut self,
        name: &str,
        version: Version,
        reason: &str,
        source_revision: Option<&str>,
    ) -> Result<YankOutcome> {
        validate_package_name(name).map_err(RegistryError::server_from_pkg)?;
        if !is_ascii_non_empty(reason) || reason.len() > MAX_YANK_TEXT_BYTES {
            return Err(schema(format!(
                "yank reason must be non-empty ASCII of at most {} bytes",
                MAX_YANK_TEXT_BYTES
            )));
        }
        if let Some(text) = source_revision {
            if !is_ascii_non_empty(text) || text.len() > MAX_YANK_TEXT_BYTES {
                return Err(schema(format!(
                    "yank source_revision must be non-empty ASCII of at most {} bytes",
                    MAX_YANK_TEXT_BYTES
                )));
            }
        }
        let entry = self.index.get(name, version).cloned().ok_or_else(|| {
            not_found(format!("package {}@{} not found", name, version.to_text()))
        })?;
        let bytes = self.read_referenced_blob(&entry.blob_hash)?;
        let value = parse_json(&bytes)?;
        let blob = PackageBlob::parse_value(value)?;
        if blob.name != name || blob.version != version.to_text() {
            return Err(hash_mismatch(format!(
                "blob {} names {}@{} but the index entry is {}@{}",
                entry.blob_hash.locator(),
                blob.name,
                blob.version,
                name,
                version.to_text()
            )));
        }
        if blob.content_hash != entry.content_hash {
            return Err(hash_mismatch(format!(
                "blob {} content_hash {} != index content_hash {} for {}@{}",
                entry.blob_hash.locator(),
                blob.content_hash.locator(),
                entry.content_hash.locator(),
                name,
                version.to_text()
            )));
        }
        let resolved_revision = match source_revision {
            Some(text) => text.to_string(),
            None => blob.source_revision()?,
        };
        if let Some(existing) = self.yanks.get(name, version) {
            if existing.reason == reason && existing.source_revision == resolved_revision {
                let package = self.build_view(name, version, &entry, &blob)?;
                return Ok(YankOutcome {
                    package,
                    already_yanked: true,
                });
            }
            return Err(RegistryError::new(
                REG_ERR_YANK_CONFLICT,
                format!(
                    "package {}@{} is already yanked with a different reason or source revision",
                    name,
                    version.to_text()
                ),
            ));
        }
        let info = YankInfo {
            content_hash: entry.content_hash.clone(),
            reason: reason.to_string(),
            source_revision: resolved_revision,
        };
        let mut yanks = self.yanks.clone();
        yanks.insert(name, version, info);
        self.save_yanks(&yanks)?;
        self.yanks = yanks;
        let package = self.build_view(name, version, &entry, &blob)?;
        Ok(YankOutcome {
            package,
            already_yanked: false,
        })
    }

    /// Return the verified package record of one version.
    pub fn package(&self, name: &str, version: Version) -> Result<PackageView> {
        validate_package_name(name).map_err(RegistryError::server_from_pkg)?;
        let entry = self.index.get(name, version).cloned().ok_or_else(|| {
            not_found(format!("package {}@{} not found", name, version.to_text()))
        })?;
        let bytes = self.read_referenced_blob(&entry.blob_hash)?;
        let value = parse_json(&bytes)?;
        let blob = PackageBlob::parse_value(value)?;
        if blob.name != name || blob.version != version.to_text() {
            return Err(hash_mismatch(format!(
                "blob {} names {}@{} but the index entry is {}@{}",
                entry.blob_hash.locator(),
                blob.name,
                blob.version,
                name,
                version.to_text()
            )));
        }
        if blob.content_hash != entry.content_hash {
            return Err(hash_mismatch(format!(
                "blob {} content_hash {} != index content_hash {} for {}@{}",
                entry.blob_hash.locator(),
                blob.content_hash.locator(),
                entry.content_hash.locator(),
                name,
                version.to_text()
            )));
        }
        self.build_view(name, version, &entry, &blob)
    }

    pub fn listing(&self) -> Value {
        listing_record(&self.index, &self.yanks)
    }

    pub fn package_list(&self, name: &str) -> Result<Value> {
        validate_package_name(name).map_err(RegistryError::server_from_pkg)?;
        let versions = self
            .index
            .packages
            .get(name)
            .ok_or_else(|| not_found(format!("package '{}' not found", name)))?;
        package_list_record(name, versions, &self.yanks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blob::MANIFEST_FILE;
    use crate::index::PackageEntry;
    use themis_pkg::digest::package_content_hash_from_files;
    use themis_tir::parse_json_strict;

    fn temp_root(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!(
            "themis-registry-test-{}-{}",
            std::process::id(),
            tag
        ));
        let _ = fs::remove_dir_all(&base);
        base
    }

    fn package_dir(root: &Path, name: &str, version: &str, body: &[u8], revision: &str) -> PathBuf {
        let dir = root.join("pkg").join(format!("{}-{}", name, version));
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(dir.join("src/lib.ans"), body).unwrap();
        let files = vec![("src/lib.ans".to_string(), body.to_vec())];
        let content_hash = package_content_hash_from_files(&files).unwrap();
        let manifest = crate::json::obj(vec![
            ("schema_version", Value::String("1.0".to_string())),
            ("record_kind", Value::String("package_manifest".to_string())),
            ("name", Value::String(name.to_string())),
            ("version", Value::String(version.to_string())),
            ("source_revision", Value::String(revision.to_string())),
            ("content_hash", content_hash.to_value()),
            ("dependencies", Value::Array(Vec::new())),
            (
                "targets",
                Value::Array(vec![crate::json::obj(vec![
                    (
                        "triple",
                        Value::String("arm64-apple-macosx14.0.0".to_string()),
                    ),
                    ("abi_profile_version", Value::String("0.0.1".to_string())),
                    ("cpu", Value::String("generic".to_string())),
                    ("features", Value::Array(Vec::new())),
                ])]),
            ),
            ("capability_requirements", Value::Array(Vec::new())),
            ("license", Value::String("Apache-2.0".to_string())),
            ("policy_metadata", Value::Null),
            ("provenance", Value::Null),
        ]);
        fs::write(dir.join(MANIFEST_FILE), canonical(&manifest).unwrap()).unwrap();
        dir
    }

    #[test]
    fn publish_is_idempotent_and_version_is_immutable() {
        let root = temp_root("publish");
        let pkg = package_dir(
            &root,
            "demo_lib",
            "1.0.0",
            b"fn answer() -> Int { 42 }",
            "rev-1",
        );
        let (_, bytes, blob_hash) = PackageBlob::from_package_dir(&pkg).unwrap();
        let mut store = RegistryStore::open(&root).unwrap();
        let first = store.publish(&bytes).unwrap();
        assert!(first.created);
        assert_eq!(first.package.blob_hash, blob_hash);
        assert_eq!(first.package.version, "1.0.0");
        let second = store.publish(&bytes).unwrap();
        assert!(!second.created);
        assert_eq!(second.package, first.package);
        // A different content for the same version is refused.
        let other = package_dir(
            &root,
            "demo_lib",
            "1.0.0",
            b"fn answer() -> Int { 43 }",
            "rev-1",
        );
        let (_, other_bytes, _) = PackageBlob::from_package_dir(&other).unwrap();
        let error = store.publish(&other_bytes).unwrap_err();
        assert_eq!(error.code, REG_ERR_VERSION_EXISTS);
        // A second version with the first content is a new version.
        let copy = package_dir(
            &root,
            "demo_lib",
            "1.1.0",
            b"fn answer() -> Int { 42 }",
            "rev-1",
        );
        let (_, copy_bytes, _) = PackageBlob::from_package_dir(&copy).unwrap();
        let third = store.publish(&copy_bytes).unwrap();
        assert!(third.created);
        assert_eq!(third.package.version, "1.1.0");
        let listing = store.listing();
        let packages = listing.get("packages").unwrap().as_array().unwrap();
        assert_eq!(packages.len(), 1);
        assert_eq!(
            packages[0]
                .get("versions")
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn blob_immutability_and_tamper_detection() {
        let root = temp_root("tamper");
        let pkg = package_dir(&root, "demo_lib", "1.0.0", b"original", "rev-1");
        let (_, bytes, blob_hash) = PackageBlob::from_package_dir(&pkg).unwrap();
        let mut store = RegistryStore::open(&root).unwrap();
        store.publish(&bytes).unwrap();
        let path = blob_path_for(&root, &blob_hash);
        assert_eq!(fs::read(&path).unwrap(), bytes);
        // An existing path with different bytes is never overwritten.
        let error = store.ensure_blob(&blob_hash, b"different").unwrap_err();
        assert_eq!(error.code, REG_ERR_HASH_MISMATCH);
        // Corrupting the stored blob is detected on read.
        fs::write(&path, b"corrupted").unwrap();
        let error = store.read_blob(&blob_hash).unwrap_err();
        assert_eq!(error.code, REG_ERR_HASH_MISMATCH);
        let error = store
            .package("demo_lib", Version::parse("1.0.0").unwrap())
            .unwrap_err();
        assert_eq!(error.code, REG_ERR_HASH_MISMATCH);
        // A write-once violation for a present identical-digest path cannot be
        // produced by a SHA-256 collision, so exercise the immutable branch
        // with a stubbed path keyed by a digest of different bytes.
        let other = crate::digest::sha256_digest(b"other");
        fs::create_dir_all(blob_path_for(&root, &other).parent().unwrap()).unwrap();
        fs::write(blob_path_for(&root, &other), b"placeholder").unwrap();
        let error = store.ensure_blob(&other, b"other").unwrap_err();
        assert_eq!(error.code, REG_ERR_BLOB_IMMUTABLE);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn yank_semantics_and_reload() {
        let root = temp_root("yank");
        let pkg = package_dir(&root, "demo_lib", "1.0.0", b"content", "rev-1");
        let (_, bytes, blob_hash) = PackageBlob::from_package_dir(&pkg).unwrap();
        let mut store = RegistryStore::open(&root).unwrap();
        store.publish(&bytes).unwrap();
        let version = Version::parse("1.0.0").unwrap();
        let first = store
            .yank("demo_lib", version, "broken build", None)
            .unwrap();
        assert!(!first.already_yanked);
        assert!(first.package.yanked);
        assert_eq!(first.package.yank_reason.as_deref(), Some("broken build"));
        // The blob is not deleted by a yank.
        assert_eq!(store.read_blob(&blob_hash).unwrap(), bytes);
        // The same yank is idempotent.
        let second = store
            .yank("demo_lib", version, "broken build", None)
            .unwrap();
        assert!(second.already_yanked);
        // A differing reason is a conflict.
        let error = store
            .yank("demo_lib", version, "other reason", None)
            .unwrap_err();
        assert_eq!(error.code, REG_ERR_YANK_CONFLICT);
        // A missing version is NOT_FOUND.
        let error = store
            .yank(
                "demo_lib",
                Version::parse("9.9.9").unwrap(),
                "missing",
                None,
            )
            .unwrap_err();
        assert_eq!(error.code, REG_ERR_NOT_FOUND);
        // Reloading the store keeps the yank state; the yank record validates
        // against the THEMIS-PKG-001 yank index record.
        let reloaded = RegistryStore::open(&root).unwrap();
        assert!(reloaded.package("demo_lib", version).unwrap().yanked);
        let yank_value = parse_json_strict(&reloaded.yanks.canonical_bytes().unwrap()).unwrap();
        themis_pkg::yank::YankIndex::parse(&yank_value).unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn index_entry_roundtrip_and_unknown_package() {
        let root = temp_root("list");
        let store = RegistryStore::open(&root).unwrap();
        let error = store.package_list("missing").unwrap_err();
        assert_eq!(error.code, REG_ERR_NOT_FOUND);
        let mut index = RegistryIndex::empty();
        index.insert(
            "demo_lib",
            Version::parse("1.0.0").unwrap(),
            PackageEntry {
                content_hash: crate::digest::sha256_digest(b"c"),
                blob_hash: crate::digest::sha256_digest(b"b"),
            },
        );
        let bytes = index.canonical_bytes().unwrap();
        let value = parse_json_strict(&bytes).unwrap();
        assert_eq!(RegistryIndex::parse(&value).unwrap(), index);
        let _ = fs::remove_dir_all(&root);
    }
}

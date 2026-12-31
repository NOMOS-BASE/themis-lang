use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use themis_tir::{parse_json_strict, Value};

use crate::digest::{
    content_tree_files, package_content_hash, package_content_hash_from_files, Digest,
    CANONICALIZATION_VERSION, HASH_SHA256,
};
use crate::error::{hash_mismatch, schema, store_immutable, Result};
use crate::json_util::{canonical, is_lower_hex_64};
use crate::manifest::Manifest;

pub fn entry_dir(store_root: &Path, digest: &Digest) -> PathBuf {
    store_root
        .join(&digest.hash_algorithm)
        .join(digest.shard())
        .join(&digest.digest)
}

pub fn entry_rel_path(digest: &Digest) -> String {
    format!(
        "{}/{}/{}",
        digest.hash_algorithm,
        digest.shard(),
        digest.digest
    )
}

pub fn digest_from_locator(locator: &str) -> Option<(String, String)> {
    let (algo, digest) = locator.split_once(':')?;
    if algo != "sha-256" && algo != "blake3" {
        return None;
    }
    if !is_lower_hex_64(digest) {
        return None;
    }
    Some((algo.to_string(), digest.to_string()))
}

fn collect_entry_files(base: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) -> Result<()> {
    let entries =
        fs::read_dir(dir).map_err(|e| schema(format!("cannot read {}: {}", dir.display(), e)))?;
    for entry in entries {
        let entry = entry.map_err(|e| schema(format!("directory entry error: {}", e)))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|e| schema(format!("cannot stat {}: {}", path.display(), e)))?;
        if file_type.is_dir() {
            collect_entry_files(base, &path, out)?;
        } else if file_type.is_file() {
            let rel = path
                .strip_prefix(base)
                .map_err(|e| schema(format!("strip_prefix failed: {}", e)))?;
            let rel_text = rel
                .to_str()
                .ok_or_else(|| schema("store entry path is not UTF-8"))?
                .replace('\\', "/");
            let bytes = fs::read(&path)
                .map_err(|e| schema(format!("cannot read {}: {}", path.display(), e)))?;
            out.insert(rel_text, bytes);
        }
    }
    Ok(())
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| schema(format!("cannot create {}: {}", parent.display(), e)))?;
    }
    fs::write(path, bytes).map_err(|e| schema(format!("cannot write {}: {}", path.display(), e)))
}

pub fn put(
    store_root: &Path,
    manifest: &Manifest,
    package_dir: &Path,
    provenance: Option<&Value>,
) -> Result<(PathBuf, bool)> {
    let digest = manifest.content_hash()?;
    if digest.hash_algorithm != HASH_SHA256 {
        return Err(schema(
            "hash_algorithm 'blake3' is not computed by this implementation",
        ));
    }
    let recomputed = package_content_hash(package_dir)?;
    if recomputed != digest {
        return Err(hash_mismatch(format!(
            "manifest content_hash {} != recomputed {}",
            digest.locator(),
            recomputed.locator()
        )));
    }
    let content_files = content_tree_files(package_dir)?;
    let manifest_bytes = manifest.canonical_bytes()?;
    let provenance_bytes = match provenance {
        Some(value) => Some(canonical(value)?),
        None => None,
    };

    let mut expected: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    expected.insert("manifest.json".to_string(), manifest_bytes.clone());
    for (path, bytes) in &content_files {
        expected.insert(format!("content/{}", path), bytes.clone());
    }
    if let Some(bytes) = &provenance_bytes {
        expected.insert("provenance.json".to_string(), bytes.clone());
    }

    let entry = entry_dir(store_root, &digest);
    if entry.exists() {
        let mut actual: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        collect_entry_files(&entry, &entry, &mut actual)?;
        if actual == expected {
            return Ok((entry, false));
        }
        return Err(store_immutable(format!(
            "store entry {} already exists with a different payload",
            entry_rel_path(&digest)
        )));
    }

    fs::create_dir_all(entry.join("content"))
        .map_err(|e| schema(format!("cannot create entry {}: {}", entry.display(), e)))?;
    write_file(&entry.join("manifest.json"), &manifest_bytes)?;
    for (path, bytes) in &content_files {
        write_file(&entry.join("content").join(path), bytes)?;
    }
    if let Some(bytes) = &provenance_bytes {
        write_file(&entry.join("provenance.json"), bytes)?;
    }
    Ok((entry, true))
}

pub fn content_hash_of_dir(dir: &Path) -> Result<Digest> {
    let files = content_tree_files(dir)?;
    package_content_hash_from_files(&files)
}

pub fn verify_entry(store_root: &Path, digest: &Digest) -> Result<()> {
    digest.check_computed_algorithm()?;
    let entry = entry_dir(store_root, digest);
    let locator = digest.locator();
    if !entry.is_dir() {
        return Err(hash_mismatch(format!(
            "store entry missing for {}",
            locator
        )));
    }
    let manifest_path = entry.join("manifest.json");
    let manifest_bytes = fs::read(&manifest_path).map_err(|_| {
        hash_mismatch(format!(
            "store entry missing for {}: no manifest.json",
            locator
        ))
    })?;
    let value = parse_json_strict(&manifest_bytes)
        .map_err(|e| schema(format!("store manifest.json JSON error: {}", e)))?;
    if canonical(&value)? != manifest_bytes {
        return Err(hash_mismatch(format!(
            "store entry {}: manifest.json bytes are not canonical",
            locator
        )));
    }
    let manifest = Manifest::parse_value(value)?;
    let recorded = manifest.content_hash()?;
    if recorded != *digest {
        return Err(hash_mismatch(format!(
            "store entry {}: manifest content_hash {} != path key",
            locator,
            recorded.locator()
        )));
    }
    let content_dir = entry.join("content");
    if !content_dir.is_dir() {
        return Err(hash_mismatch(format!(
            "store entry {}: missing content directory",
            locator
        )));
    }
    let recomputed = content_hash_of_dir(&content_dir)?;
    if recomputed != *digest {
        return Err(hash_mismatch(format!(
            "store entry {}: recomputed content hash {} != path key",
            locator,
            recomputed.locator()
        )));
    }
    let _ = manifest.body_hash()?;
    let provenance_path = entry.join("provenance.json");
    if provenance_path.is_file() {
        let provenance_bytes = fs::read(&provenance_path)
            .map_err(|e| schema(format!("cannot read provenance.json: {}", e)))?;
        let provenance_value = parse_json_strict(&provenance_bytes)
            .map_err(|e| schema(format!("store provenance.json JSON error: {}", e)))?;
        if canonical(&provenance_value)? != provenance_bytes {
            return Err(hash_mismatch(format!(
                "store entry {}: provenance.json bytes are not canonical",
                locator
            )));
        }
    }
    Ok(())
}

pub fn load_entry_manifest(store_root: &Path, locator: &str) -> Result<Manifest> {
    let (algo, hex) = digest_from_locator(locator)
        .ok_or_else(|| schema(format!("invalid store locator '{}'", locator)))?;
    let digest = Digest {
        canonicalization_version: CANONICALIZATION_VERSION.to_string(),
        hash_algorithm: algo,
        digest: hex,
    };
    verify_entry(store_root, &digest)?;
    let manifest_path = entry_dir(store_root, &digest).join("manifest.json");
    let bytes = fs::read(&manifest_path)
        .map_err(|_| hash_mismatch(format!("store entry missing for {}", locator)))?;
    Manifest::parse_bytes(&bytes)
}

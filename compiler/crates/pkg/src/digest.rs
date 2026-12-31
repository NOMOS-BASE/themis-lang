use std::fs;
use std::path::Path;

use themis_tir::{sha256, sha256_hex, Value};

use crate::error::{bare_digest, path_absolute, schema, Result};
use crate::json_util::{canonical_string, check_closed, is_lower_hex_64, need_str, obj};

pub const CANONICALIZATION_VERSION: &str = "jcs-rfc8785-1";
pub const HASH_SHA256: &str = "sha-256";
pub const HASH_BLAKE3: &str = "blake3";
pub const PUBLIC_DIGEST_ALGORITHMS: [&str; 2] = [HASH_SHA256, HASH_BLAKE3];

const EXCLUDED_TOP_FILES: [&str; 5] = [
    "themis.manifest.json",
    "themis.lock.json",
    "themis.provenance.json",
    "reproducibility-report.json",
    "resolver-determinism-report.json",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Digest {
    pub canonicalization_version: String,
    pub hash_algorithm: String,
    pub digest: String,
}

impl Digest {
    pub fn sha256(data: &[u8]) -> Digest {
        Digest {
            canonicalization_version: CANONICALIZATION_VERSION.to_string(),
            hash_algorithm: HASH_SHA256.to_string(),
            digest: sha256_hex(data),
        }
    }

    pub fn sha256_of_record(value: &Value) -> Result<Digest> {
        Ok(Digest::sha256(&crate::json_util::canonical(value)?))
    }

    pub fn parse(value: &Value, ctx: &str) -> Result<Digest> {
        if matches!(value, Value::String(_)) {
            return Err(bare_digest(format!(
                "bare digest string is rejected where a digest record is required: {}",
                ctx
            )));
        }
        check_closed(
            value,
            &["canonicalization_version", "hash_algorithm", "digest"],
            ctx,
        )?;
        let canonicalization_version = need_str(value, "canonicalization_version", ctx)?;
        let hash_algorithm = need_str(value, "hash_algorithm", ctx)?;
        let digest = need_str(value, "digest", ctx)?;
        if canonicalization_version != CANONICALIZATION_VERSION {
            return Err(schema(format!(
                "{}: canonicalization_version must be '{}'",
                ctx, CANONICALIZATION_VERSION
            )));
        }
        if !PUBLIC_DIGEST_ALGORITHMS.contains(&hash_algorithm) {
            return Err(schema(format!(
                "{}: unsupported hash_algorithm '{}'",
                ctx, hash_algorithm
            )));
        }
        if !is_lower_hex_64(digest) {
            return Err(schema(format!(
                "{}: digest must be 64 lowercase hex characters",
                ctx
            )));
        }
        Ok(Digest {
            canonicalization_version: canonicalization_version.to_string(),
            hash_algorithm: hash_algorithm.to_string(),
            digest: digest.to_string(),
        })
    }

    pub fn to_value(&self) -> Value {
        obj(vec![
            (
                "canonicalization_version",
                Value::String(self.canonicalization_version.clone()),
            ),
            ("hash_algorithm", Value::String(self.hash_algorithm.clone())),
            ("digest", Value::String(self.digest.clone())),
        ])
    }

    pub fn to_json(&self) -> String {
        canonical_string(&self.to_value()).unwrap_or_default()
    }

    pub fn locator(&self) -> String {
        format!("{}:{}", self.hash_algorithm, self.digest)
    }

    pub fn shard(&self) -> &str {
        &self.digest[..2]
    }

    pub fn check_computed_algorithm(&self) -> Result<()> {
        if self.hash_algorithm == HASH_BLAKE3 {
            return Err(schema(
                "hash_algorithm 'blake3' is not computed by this implementation",
            ));
        }
        if self.hash_algorithm != HASH_SHA256 {
            return Err(schema(format!(
                "unsupported hash_algorithm '{}'",
                self.hash_algorithm
            )));
        }
        Ok(())
    }
}

pub fn validate_rel_path(path: &str, ctx: &str) -> Result<()> {
    let bad =
        |reason: &str| path_absolute(format!("{}: path {:?} is invalid: {}", ctx, path, reason));
    if path.is_empty() {
        return Err(bad("empty"));
    }
    if !path.is_ascii() {
        return Err(bad("not ASCII"));
    }
    if path.starts_with('/') {
        return Err(bad("absolute"));
    }
    if path.ends_with('/') {
        return Err(bad("trailing slash"));
    }
    if path.contains('\\') {
        return Err(bad("backslash"));
    }
    if path.contains("//") {
        return Err(bad("empty segment"));
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(bad("dot or empty segment"));
        }
        if !segment
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || b == b'-')
        {
            return Err(bad("invalid character"));
        }
    }
    Ok(())
}

pub fn length_prefix_bytes(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + data.len());
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(data);
    out
}

pub fn u64be(n: u64) -> [u8; 8] {
    n.to_be_bytes()
}

fn collect_files(
    base: &Path,
    dir: &Path,
    top_level: bool,
    out: &mut Vec<(String, Vec<u8>)>,
) -> Result<()> {
    let entries = fs::read_dir(dir)
        .map_err(|e| schema(format!("cannot read directory {}: {}", dir.display(), e)))?;
    let mut children = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| schema(format!("directory entry error: {}", e)))?;
        children.push(entry);
    }
    children.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    for child in children {
        let name = child.file_name();
        let name_str = name
            .to_str()
            .ok_or_else(|| schema("file name is not UTF-8"))?
            .to_string();
        let path = child.path();
        let file_type = child
            .file_type()
            .map_err(|e| schema(format!("cannot stat {}: {}", path.display(), e)))?;
        if top_level {
            if name_str.starts_with('.') {
                continue;
            }
            if EXCLUDED_TOP_FILES.contains(&name_str.as_str()) {
                continue;
            }
        }
        if file_type.is_dir() {
            if name_str == ".themis" {
                continue;
            }
            collect_files(base, &path, false, out)?;
        } else if file_type.is_file() {
            let rel = path
                .strip_prefix(base)
                .map_err(|e| schema(format!("strip_prefix failed: {}", e)))?;
            let rel_text = rel
                .to_str()
                .ok_or_else(|| schema("relative path is not UTF-8"))?
                .replace('\\', "/");
            validate_rel_path(&rel_text, "content tree")?;
            let bytes = fs::read(&path)
                .map_err(|e| schema(format!("cannot read {}: {}", path.display(), e)))?;
            out.push((rel_text, bytes));
        }
    }
    Ok(())
}

pub fn content_tree_files(package_dir: &Path) -> Result<Vec<(String, Vec<u8>)>> {
    let mut files = Vec::new();
    if !package_dir.exists() {
        return Err(schema(format!(
            "package directory {} does not exist",
            package_dir.display()
        )));
    }
    collect_files(package_dir, package_dir, true, &mut files)?;
    files.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    Ok(files)
}

pub fn package_content_hash_from_files(files: &[(String, Vec<u8>)]) -> Result<Digest> {
    let mut body = Vec::new();
    body.extend_from_slice(b"themis.package_content.v1");
    body.extend_from_slice(&length_prefix_bytes(CANONICALIZATION_VERSION.as_bytes()));
    body.extend_from_slice(&length_prefix_bytes(HASH_SHA256.as_bytes()));
    body.extend_from_slice(&u64be(files.len() as u64));
    for (path, data) in files {
        validate_rel_path(path, "content tree")?;
        body.extend_from_slice(&length_prefix_bytes(path.as_bytes()));
        body.extend_from_slice(&u64be(data.len() as u64));
        body.extend_from_slice(&sha256(data));
    }
    Ok(Digest::sha256(&body))
}

pub fn package_content_hash(package_dir: &Path) -> Result<Digest> {
    let files = content_tree_files(package_dir)?;
    package_content_hash_from_files(&files)
}

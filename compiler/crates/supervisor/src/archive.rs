//! Retained rollback artifacts: generation archives stored under
//! `<durable-dir>/archives/<generation>/`.
//!
//! Layout per retained generation:
//!   archive.json                  `themis.generation_archive.v1` record
//!   artifact-<index>-<kind>       copied artifact payload bytes
//!
//! The `archive_digest` recorded in durable metadata is the SHA-256 of the
//! exact `archive.json` bytes. A rollback verifies both that digest and every
//! artifact payload digest; any mismatch fails closed with `REVO-ERR-ARCHIVE`.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Result, SupervisorError};
use crate::records::{ArchiveArtifact, ArchiveSpec, GenerationArchive, HashRecord};

/// Deliberately NOT supported: releasing a rollback-target archive. Retention
/// policy release belongs to a later slice; the supervisor keeps every
/// retained archive while it is the rollback target or current generation.

fn sanitize(generation: &str) -> String {
    generation
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn archives_root(durable_dir: &Path) -> PathBuf {
    durable_dir.join("archives")
}

pub fn generation_dir(durable_dir: &Path, generation: &str) -> PathBuf {
    archives_root(durable_dir).join(sanitize(generation))
}

fn artifact_file_name(index: usize, kind: &str) -> String {
    format!("artifact-{}-{}", index, kind)
}

/// Copies the artifact payload bytes into the archive directory and writes
/// the `themis.generation_archive.v1` record. Returns the record and the
/// archive digest (SHA-256 over the record bytes).
pub fn retain_archive(
    durable_dir: &Path,
    spec: &ArchiveSpec,
) -> Result<(GenerationArchive, HashRecord)> {
    if spec.files.is_empty() {
        return Err(SupervisorError::archive(format!(
            "generation '{}' archive has no artifact files",
            spec.generation
        )));
    }
    let dir = generation_dir(durable_dir, &spec.generation);
    fs::create_dir_all(&dir)
        .map_err(|e| SupervisorError::archive(format!("cannot create archive dir: {}", e)))?;

    let mut artifacts = Vec::new();
    for (index, file) in spec.files.iter().enumerate() {
        let bytes = fs::read(&file.path).map_err(|e| {
            SupervisorError::archive(format!(
                "cannot read artifact source '{}': {}",
                file.path.display(),
                e
            ))
        })?;
        let digest = HashRecord::of_bytes(&bytes);
        let dest = dir.join(artifact_file_name(index, file.artifact_kind.as_str()));
        fs::write(&dest, &bytes).map_err(|e| {
            SupervisorError::archive(format!(
                "cannot write archive payload '{}': {}",
                dest.display(),
                e
            ))
        })?;
        artifacts.push(ArchiveArtifact {
            artifact_kind: file.artifact_kind,
            artifact_digest: digest,
        });
    }

    let record = GenerationArchive {
        module_id: spec.module_id.clone(),
        generation: spec.generation.clone(),
        tier: spec.tier.clone(),
        carrier: spec.carrier.clone(),
        tir_hash: spec.tir_hash.clone(),
        bytecode_version: spec.bytecode_version.clone(),
        abi_profile: spec.abi_profile.clone(),
        artifacts,
        retained_for_rollback: spec.retained_for_rollback,
    };
    let record_bytes = record.to_json().to_string_compact().into_bytes();
    let archive_digest = HashRecord::of_bytes(&record_bytes);
    let record_path = dir.join("archive.json");
    fs::write(&record_path, &record_bytes).map_err(|e| {
        SupervisorError::archive(format!(
            "cannot write archive record '{}': {}",
            record_path.display(),
            e
        ))
    })?;
    Ok((record, archive_digest))
}

/// Result of verifying a retained archive for rollback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveCheck {
    Ok(Box<GenerationArchive>),
    Missing(String),
    DigestMismatch(String),
}

/// Verifies that the retained archive for `generation` exists, is readable,
/// matches `expected_archive_digest` (when provided) and that every artifact
/// payload still matches the digest recorded inside `archive.json`.
pub fn check_archive(
    durable_dir: &Path,
    generation: &str,
    expected_archive_digest: Option<&HashRecord>,
) -> ArchiveCheck {
    let dir = generation_dir(durable_dir, generation);
    let record_path = dir.join("archive.json");
    let record_bytes = match fs::read(&record_path) {
        Ok(bytes) => bytes,
        Err(e) => return ArchiveCheck::Missing(format!("archive record unreadable: {}", e)),
    };
    if let Some(expected) = expected_archive_digest {
        let actual = HashRecord::of_bytes(&record_bytes);
        if actual.digest != expected.digest {
            return ArchiveCheck::DigestMismatch(format!(
                "archive digest mismatch for '{}': expected {}, found {}",
                generation, expected.digest, actual.digest
            ));
        }
    }
    let text = match String::from_utf8(record_bytes) {
        Ok(t) => t,
        Err(_) => return ArchiveCheck::DigestMismatch("archive record is not utf-8".to_string()),
    };
    let json = match crate::json::Json::parse(&text) {
        Ok(v) => v,
        Err(e) => return ArchiveCheck::DigestMismatch(format!("archive record invalid: {}", e)),
    };
    let record = match GenerationArchive::from_json(&json) {
        Ok(r) => r,
        Err(e) => return ArchiveCheck::DigestMismatch(format!("archive record invalid: {}", e)),
    };
    for (index, artifact) in record.artifacts.iter().enumerate() {
        let payload_path = dir.join(artifact_file_name(index, artifact.artifact_kind.as_str()));
        let bytes = match fs::read(&payload_path) {
            Ok(b) => b,
            Err(e) => {
                return ArchiveCheck::Missing(format!(
                    "archive payload '{}' unreadable: {}",
                    artifact.artifact_kind.as_str(),
                    e
                ))
            }
        };
        let actual = HashRecord::of_bytes(&bytes);
        if actual.digest != artifact.artifact_digest.digest {
            return ArchiveCheck::DigestMismatch(format!(
                "artifact '{}' payload digest mismatch in generation '{}'",
                artifact.artifact_kind.as_str(),
                generation
            ));
        }
    }
    ArchiveCheck::Ok(Box::new(record))
}

/// Lists retained generation IDs in archive directory order (sorted).
pub fn list_retained(durable_dir: &Path) -> Vec<String> {
    let root = archives_root(durable_dir);
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(&root) {
        let mut dirs: Vec<String> = entries
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_dir())
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        dirs.sort();
        out = dirs;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::{AbiProfile, ArchiveFile, ArtifactKind};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "themis-supervisor-archive-{}-{}-{}",
            tag,
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn spec(dir: &Path, generation: &str, payload: &[u8]) -> ArchiveSpec {
        let src = dir.join(format!("src-{}.bin", generation.replace(['@', '.'], "_")));
        fs::write(&src, payload).unwrap();
        ArchiveSpec {
            module_id: "fixture.revevo.order".into(),
            generation: generation.into(),
            tier: "L4".into(),
            carrier: "bytecode".into(),
            tir_hash: HashRecord::of_bytes(b"tir-bytes"),
            bytecode_version: Some("0.0.1".into()),
            abi_profile: AbiProfile::default_v1(),
            files: vec![ArchiveFile {
                artifact_kind: ArtifactKind::BytecodeContainer,
                path: src,
            }],
            retained_for_rollback: true,
        }
    }

    #[test]
    fn retain_and_verify_archive() {
        let dir = temp_dir("retain");
        let spec = spec(&dir, "fixture.revevo.order@g1", b"bytecode-v1");
        let (rec, digest) = retain_archive(&dir, &spec).unwrap();
        assert_eq!(rec.artifacts.len(), 1);
        assert!(rec.retained_for_rollback);
        assert_eq!(
            check_archive(&dir, "fixture.revevo.order@g1", Some(&digest)),
            ArchiveCheck::Ok(Box::new(rec))
        );
    }

    fn native_spec(dir: &Path, generation: &str, payload: &[u8]) -> ArchiveSpec {
        let mut spec = spec(dir, generation, payload);
        spec.tier = "L2".into();
        spec.carrier = "aot_native".into();
        spec.bytecode_version = None;
        let path = spec.files[0].path.clone();
        spec.files = vec![ArchiveFile {
            artifact_kind: ArtifactKind::NativeObject,
            path,
        }];
        spec
    }

    #[test]
    fn retain_and_verify_native_generation_archive() {
        let dir = temp_dir("native");
        let spec = native_spec(&dir, "fixture.revevo.order@g1", b"native-object-v1");
        let (rec, digest) = retain_archive(&dir, &spec).unwrap();
        assert_eq!(rec.tier, "L2");
        assert_eq!(rec.carrier, "aot_native");
        assert_eq!(rec.bytecode_version, None);
        assert_eq!(rec.artifacts.len(), 1);
        assert_eq!(rec.artifacts[0].artifact_kind, ArtifactKind::NativeObject);
        assert_eq!(
            check_archive(&dir, "fixture.revevo.order@g1", Some(&digest)),
            ArchiveCheck::Ok(Box::new(rec.clone()))
        );
        let payload =
            generation_dir(&dir, "fixture.revevo.order@g1").join("artifact-0-native_object");
        assert_eq!(fs::read(&payload).unwrap(), b"native-object-v1");
        let record_json = rec.to_json().to_string_compact();
        assert!(record_json.contains("\"tier\":\"L2\""));
        assert!(record_json.contains("\"carrier\":\"aot_native\""));
        assert!(record_json.contains("\"bytecode_version\":null"));
        assert!(record_json.contains("\"artifact_kind\":\"native_object\""));
    }

    #[test]
    fn tampered_archive_record_fails_digest_comparison() {
        let dir = temp_dir("tamper-record");
        let spec = spec(&dir, "fixture.revevo.order@g1", b"bytecode-v1");
        let (_, digest) = retain_archive(&dir, &spec).unwrap();
        let record_path = generation_dir(&dir, "fixture.revevo.order@g1").join("archive.json");
        let mut bytes = fs::read(&record_path).unwrap();
        bytes.push(b' ');
        fs::write(&record_path, bytes).unwrap();
        match check_archive(&dir, "fixture.revevo.order@g1", Some(&digest)) {
            ArchiveCheck::DigestMismatch(_) => {}
            other => panic!("expected DigestMismatch, got {:?}", other),
        }
    }

    #[test]
    fn tampered_artifact_payload_fails_verification() {
        let dir = temp_dir("tamper-payload");
        let spec = spec(&dir, "fixture.revevo.order@g1", b"bytecode-v1");
        let (_, digest) = retain_archive(&dir, &spec).unwrap();
        let payload =
            generation_dir(&dir, "fixture.revevo.order@g1").join("artifact-0-bytecode_container");
        fs::write(&payload, b"bytecode-v2").unwrap();
        match check_archive(&dir, "fixture.revevo.order@g1", Some(&digest)) {
            ArchiveCheck::DigestMismatch(msg) => assert!(msg.contains("payload digest mismatch")),
            other => panic!("expected DigestMismatch, got {:?}", other),
        }
    }

    #[test]
    fn missing_archive_is_reported_missing() {
        let dir = temp_dir("missing");
        match check_archive(&dir, "fixture.revevo.order@g9", None) {
            ArchiveCheck::Missing(_) => {}
            other => panic!("expected Missing, got {:?}", other),
        }
    }

    #[test]
    fn retain_is_deterministic_across_dirs() {
        let d1 = temp_dir("det-1");
        let d2 = temp_dir("det-2");
        let (r1, g1) =
            retain_archive(&d1, &spec(&d1, "fixture.revevo.order@g1", b"payload")).unwrap();
        let (_r2, g2) =
            retain_archive(&d2, &spec(&d2, "fixture.revevo.order@g2", b"payload")).unwrap();
        // Different generation IDs in the record change the archive digest,
        // but the same generation in a fresh dir yields the identical digest.
        assert_ne!(g1.digest, g2.digest);
        let d3 = temp_dir("det-3");
        let (_, g3) =
            retain_archive(&d3, &spec(&d3, "fixture.revevo.order@g1", b"payload")).unwrap();
        assert_eq!(g1.digest, g3.digest);
        assert_eq!(
            r1.to_json(),
            retain_archive(&d3, &spec(&d3, "fixture.revevo.order@g1", b"payload"))
                .unwrap()
                .0
                .to_json()
        );
    }
}

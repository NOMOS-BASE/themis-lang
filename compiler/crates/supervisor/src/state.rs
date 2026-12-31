//! Durable state files under `<durable-dir>/`:
//!
//!   state.json          `themis.supervisor_state.v1` durable metadata
//!   evidence.json       latest `themis.runtime_evidence.v1` record
//!   replacement_log.json committed replacement migrations (for rollback)
//!   pending.json        in-flight replacement details (removed on commit/abort)
//!   running.marker      present while a supervisor process is live; an
//!                       existing marker on startup means the previous
//!                       supervisor terminated uncleanly (SIGKILL)
//!   state-store/        durable state store named by `durable_state_ref`
//!   archives/           retained generation archives (see archive.rs)
//!
//! Every file write is atomic: write to `<name>.tmp` then rename over the
//! target. Timestamps are deliberately absent from these files and from the
//! evidence record so the same fault-free sequence produces identical bytes.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Result, SupervisorError};
use crate::json::Json;
use crate::records::{RuntimeEvidence, SupervisorState};

pub const STATE_FILE: &str = "state.json";
pub const EVIDENCE_FILE: &str = "evidence.json";
pub const REPLACEMENT_LOG_FILE: &str = "replacement_log.json";
pub const PENDING_FILE: &str = "pending.json";
pub const MARKER_FILE: &str = "running.marker";

pub fn state_path(durable_dir: &Path) -> PathBuf {
    durable_dir.join(STATE_FILE)
}
pub fn evidence_path(durable_dir: &Path) -> PathBuf {
    durable_dir.join(EVIDENCE_FILE)
}
pub fn replacement_log_path(durable_dir: &Path) -> PathBuf {
    durable_dir.join(REPLACEMENT_LOG_FILE)
}
pub fn pending_path(durable_dir: &Path) -> PathBuf {
    durable_dir.join(PENDING_FILE)
}
pub fn marker_path(durable_dir: &Path) -> PathBuf {
    durable_dir.join(MARKER_FILE)
}
pub fn state_store_dir(durable_dir: &Path) -> PathBuf {
    durable_dir.join("state-store")
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            SupervisorError::durable_state(format!(
                "cannot create directory '{}': {}",
                parent.display(),
                e
            ))
        })?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|e| {
        SupervisorError::durable_state(format!("cannot write '{}': {}", tmp.display(), e))
    })?;
    fs::rename(&tmp, path).map_err(|e| {
        SupervisorError::durable_state(format!(
            "cannot rename '{}' to '{}': {}",
            tmp.display(),
            path.display(),
            e
        ))
    })?;
    Ok(())
}

pub fn load_state(durable_dir: &Path) -> Result<Option<SupervisorState>> {
    let path = state_path(durable_dir);
    match fs::read_to_string(&path) {
        Ok(text) => {
            let json = crate::records::parse_json_text(&text)?;
            Ok(Some(SupervisorState::from_json(&json)?))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(SupervisorError::durable_state(format!(
            "cannot read durable state '{}': {}",
            path.display(),
            e
        ))),
    }
}

/// Writes durable metadata enforcing monotonic `write_seq` (a lower or equal
/// sequence than the last durable write is rejected as stale).
pub fn write_state(durable_dir: &Path, state: &SupervisorState) -> Result<()> {
    if let Some(previous) = load_state(durable_dir)? {
        if state.write_seq <= previous.write_seq {
            return Err(SupervisorError::stale(format!(
                "durable write_seq {} is not greater than last write {}",
                state.write_seq, previous.write_seq
            )));
        }
    }
    write_atomic(
        &state_path(durable_dir),
        state.to_json().to_string_pretty().as_bytes(),
    )
}

pub fn load_evidence(durable_dir: &Path) -> Result<Option<RuntimeEvidence>> {
    let path = evidence_path(durable_dir);
    match fs::read_to_string(&path) {
        Ok(text) => {
            let json = crate::records::parse_json_text(&text)?;
            Ok(Some(RuntimeEvidence::from_json(&json)?))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(SupervisorError::durable_state(format!(
            "cannot read durable evidence '{}': {}",
            path.display(),
            e
        ))),
    }
}

pub fn write_evidence(durable_dir: &Path, evidence: &RuntimeEvidence) -> Result<()> {
    write_atomic(
        &evidence_path(durable_dir),
        evidence.to_json_text().as_bytes(),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommittedMigration {
    pub replacement_id: String,
    pub migration_id: String,
    pub direction: String,
    pub from_generation: String,
    pub to_generation: String,
}

impl CommittedMigration {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("replacement_id", Json::str(self.replacement_id.clone())),
            ("migration_id", Json::str(self.migration_id.clone())),
            ("direction", Json::str(self.direction.clone())),
            ("from_generation", Json::str(self.from_generation.clone())),
            ("to_generation", Json::str(self.to_generation.clone())),
        ])
    }

    pub fn from_json(v: &Json) -> Result<CommittedMigration> {
        Ok(CommittedMigration {
            replacement_id: req(v, "replacement_id")?,
            migration_id: req(v, "migration_id")?,
            direction: req(v, "direction")?,
            from_generation: req(v, "from_generation")?,
            to_generation: req(v, "to_generation")?,
        })
    }
}

fn req(v: &Json, key: &str) -> Result<String> {
    v.get(key)
        .and_then(Json::as_str)
        .map(str::to_string)
        .ok_or_else(|| SupervisorError::protocol(format!("missing or non-string '{}'", key)))
}

pub fn load_replacement_log(durable_dir: &Path) -> Result<Vec<CommittedMigration>> {
    let path = replacement_log_path(durable_dir);
    match fs::read_to_string(&path) {
        Ok(text) => {
            let json = crate::records::parse_json_text(&text)?;
            let items = json
                .as_arr()
                .ok_or_else(|| SupervisorError::protocol("replacement_log must be an array"))?;
            items.iter().map(CommittedMigration::from_json).collect()
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(SupervisorError::durable_state(format!(
            "cannot read replacement log: {}",
            e
        ))),
    }
}

pub fn write_replacement_log(durable_dir: &Path, log: &[CommittedMigration]) -> Result<()> {
    let json = Json::Arr(log.iter().map(CommittedMigration::to_json).collect());
    write_atomic(
        &replacement_log_path(durable_dir),
        json.to_string_pretty().as_bytes(),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingReplacement {
    pub replacement_id: String,
    pub module_id: String,
    pub from_generation: String,
    pub to_generation: String,
    pub migration_id: String,
    pub direction: String,
}

impl PendingReplacement {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("replacement_id", Json::str(self.replacement_id.clone())),
            ("module_id", Json::str(self.module_id.clone())),
            ("from_generation", Json::str(self.from_generation.clone())),
            ("to_generation", Json::str(self.to_generation.clone())),
            ("migration_id", Json::str(self.migration_id.clone())),
            ("direction", Json::str(self.direction.clone())),
        ])
    }

    pub fn from_json(v: &Json) -> Result<PendingReplacement> {
        Ok(PendingReplacement {
            replacement_id: req(v, "replacement_id")?,
            module_id: req(v, "module_id")?,
            from_generation: req(v, "from_generation")?,
            to_generation: req(v, "to_generation")?,
            migration_id: req(v, "migration_id")?,
            direction: req(v, "direction")?,
        })
    }
}

pub fn write_pending(durable_dir: &Path, pending: &PendingReplacement) -> Result<()> {
    write_atomic(
        &pending_path(durable_dir),
        pending.to_json().to_string_pretty().as_bytes(),
    )
}

pub fn load_pending(durable_dir: &Path) -> Result<Option<PendingReplacement>> {
    let path = pending_path(durable_dir);
    match fs::read_to_string(&path) {
        Ok(text) => {
            let json = crate::records::parse_json_text(&text)?;
            Ok(Some(PendingReplacement::from_json(&json)?))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(SupervisorError::durable_state(format!(
            "cannot read pending replacement: {}",
            e
        ))),
    }
}

pub fn remove_pending(durable_dir: &Path) -> Result<()> {
    let path = pending_path(durable_dir);
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(SupervisorError::durable_state(format!(
            "cannot remove pending replacement: {}",
            e
        ))),
    }
}

pub fn write_marker(durable_dir: &Path, pid: u32) -> Result<()> {
    write_atomic(&marker_path(durable_dir), format!("{}\n", pid).as_bytes())
}

pub fn remove_marker(durable_dir: &Path) -> Result<()> {
    match fs::remove_file(marker_path(durable_dir)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(SupervisorError::durable_state(format!(
            "cannot remove running marker: {}",
            e
        ))),
    }
}

pub fn marker_exists(durable_dir: &Path) -> bool {
    marker_path(durable_dir).exists()
}

/// Verifies that the durable state store named by `durable_state_ref` is
/// readable; recovery is not complete otherwise.
pub fn verify_durable_state_store(durable_dir: &Path, durable_state_ref: &str) -> Result<()> {
    let path = state_store_dir(durable_dir).join(durable_state_ref);
    let bytes = fs::read(&path).map_err(|e| {
        SupervisorError::durable_state(format!(
            "durable state store '{}' is not readable: {}",
            durable_state_ref, e
        ))
    })?;
    if bytes.is_empty() {
        return Err(SupervisorError::durable_state(format!(
            "durable state store '{}' is empty",
            durable_state_ref
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::{GenerationRef, HashRecord, RollbackTarget, SupervisorState};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "themis-supervisor-state-{}-{}-{}",
            tag,
            std::process::id(),
            n
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_state(write_seq: i64) -> SupervisorState {
        SupervisorState {
            supervisor_id: "supervisor-01".into(),
            current_generation: GenerationRef {
                module_id: "fixture.revevo.order".into(),
                generation: "fixture.revevo.order@g1".into(),
            },
            rollback_target: RollbackTarget {
                module_id: "fixture.revevo.order".into(),
                generation: "fixture.revevo.order@g1".into(),
                archive_digest: HashRecord::of_bytes(b"archive"),
            },
            durable_state_ref: "cp-0001".into(),
            committed_replacement_id: None,
            pending_replacement_id: None,
            write_seq,
        }
    }

    #[test]
    fn state_write_load_roundtrip() {
        let dir = temp_dir("roundtrip");
        let state = sample_state(1);
        write_state(&dir, &state).unwrap();
        let loaded = load_state(&dir).unwrap().unwrap();
        assert_eq!(loaded, state);
    }

    #[test]
    fn lower_or_equal_write_seq_is_rejected_as_stale() {
        let dir = temp_dir("stale");
        write_state(&dir, &sample_state(2)).unwrap();
        let err = write_state(&dir, &sample_state(2)).unwrap_err();
        assert_eq!(err.code, crate::error::codes::REVO_ERR_STALE);
        let err = write_state(&dir, &sample_state(1)).unwrap_err();
        assert_eq!(err.code, crate::error::codes::REVO_ERR_STALE);
        write_state(&dir, &sample_state(3)).unwrap();
    }

    #[test]
    fn pending_replacement_roundtrip_and_removal() {
        let dir = temp_dir("pending");
        let pending = PendingReplacement {
            replacement_id: "repl-0001".into(),
            module_id: "fixture.revevo.order".into(),
            from_generation: "fixture.revevo.order@g1".into(),
            to_generation: "fixture.revevo.order@g2".into(),
            migration_id: "mig.order.g1-g2".into(),
            direction: "forward".into(),
        };
        write_pending(&dir, &pending).unwrap();
        assert_eq!(load_pending(&dir).unwrap().unwrap(), pending);
        remove_pending(&dir).unwrap();
        assert!(load_pending(&dir).unwrap().is_none());
        remove_pending(&dir).unwrap();
    }

    #[test]
    fn replacement_log_roundtrip() {
        let dir = temp_dir("log");
        assert!(load_replacement_log(&dir).unwrap().is_empty());
        let log = vec![CommittedMigration {
            replacement_id: "repl-0001".into(),
            migration_id: "mig.order.g1-g2".into(),
            direction: "forward".into(),
            from_generation: "fixture.revevo.order@g1".into(),
            to_generation: "fixture.revevo.order@g2".into(),
        }];
        write_replacement_log(&dir, &log).unwrap();
        assert_eq!(load_replacement_log(&dir).unwrap(), log);
    }

    #[test]
    fn durable_state_store_readability_check() {
        let dir = temp_dir("store");
        assert!(verify_durable_state_store(&dir, "cp-0001").is_err());
        fs::create_dir_all(state_store_dir(&dir)).unwrap();
        fs::write(state_store_dir(&dir).join("cp-0001"), b"generation=@g1\n").unwrap();
        assert!(verify_durable_state_store(&dir, "cp-0001").is_ok());
    }

    #[test]
    fn marker_lifecycle() {
        let dir = temp_dir("marker");
        assert!(!marker_exists(&dir));
        write_marker(&dir, 1234).unwrap();
        assert!(marker_exists(&dir));
        remove_marker(&dir).unwrap();
        assert!(!marker_exists(&dir));
    }
}

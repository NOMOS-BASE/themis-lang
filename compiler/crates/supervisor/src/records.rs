//! THEMIS-REVEVO-001 record types carried by the supervisor.
//!
//! Every record serializes to the closed JSON object shape of
//! spec/runtime/themis-runtime-evolution.schema.json (fields in fixture
//! order). The control records `themis.supervisor_control_request.v1` and
//! `themis.supervisor_control_response.v1` are a crate-local protocol
//! extension for the supervisor <-> worker channel; they are not part of the
//! published artifact.

use crate::error::{codes, Result, SupervisorError};
use crate::json::Json;
use crate::sha256::sha256_hex;

pub const RECORD_KIND_ARCHIVE: &str = "themis.generation_archive.v1";
pub const RECORD_KIND_EVIDENCE: &str = "themis.runtime_evidence.v1";
pub const RECORD_KIND_STATE: &str = "themis.supervisor_state.v1";
pub const RECORD_KIND_HEALTH_REQUEST: &str = "themis.supervisor_health_request.v1";
pub const RECORD_KIND_HEALTH_RESPONSE: &str = "themis.supervisor_health_response.v1";
pub const RECORD_KIND_RESTART_POLICY: &str = "themis.supervisor_restart_policy.v1";
pub const RECORD_KIND_DEPLOYMENT: &str = "themis.deployment_record.v1";
pub const RECORD_KIND_CONTROL_REQUEST: &str = "themis.supervisor_control_request.v1";
pub const RECORD_KIND_CONTROL_RESPONSE: &str = "themis.supervisor_control_response.v1";

pub const SCHEMA_VERSION: &str = "1.0";
pub const RUNTIME_EVIDENCE_VERSION: &str = "0.0.1";

pub fn is_valid_module_id(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let first = bytes[0] as char;
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || *b == b'.' || *b == b'_' || *b == b'-')
}

pub fn is_valid_generation_id(s: &str) -> bool {
    let Some((module, suffix)) = s.rsplit_once("@g") else {
        return false;
    };
    if !is_valid_module_id(module) {
        return false;
    }
    let sb = suffix.as_bytes();
    if sb.is_empty() || sb[0] == b'0' || !sb[0].is_ascii_digit() {
        return false;
    }
    sb.iter().all(|b| b.is_ascii_digit())
}

pub fn is_hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HashRecord {
    pub canonicalization_version: String,
    pub hash_algorithm: String,
    pub digest: String,
}

impl HashRecord {
    pub fn of_bytes(data: &[u8]) -> HashRecord {
        HashRecord {
            canonicalization_version: "jcs-rfc8785-1".to_string(),
            hash_algorithm: "sha-256".to_string(),
            digest: sha256_hex(data),
        }
    }

    pub fn from_digest(digest: &str) -> HashRecord {
        HashRecord {
            canonicalization_version: "jcs-rfc8785-1".to_string(),
            hash_algorithm: "sha-256".to_string(),
            digest: digest.to_string(),
        }
    }

    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            (
                "canonicalization_version",
                Json::str(self.canonicalization_version.clone()),
            ),
            ("hash_algorithm", Json::str(self.hash_algorithm.clone())),
            ("digest", Json::str(self.digest.clone())),
        ])
    }

    pub fn from_json(v: &Json) -> Result<HashRecord> {
        let canonicalization_version = req_str(v, "canonicalization_version")?;
        let hash_algorithm = req_str(v, "hash_algorithm")?;
        let digest = req_str(v, "digest")?;
        if hash_algorithm != "sha-256" && hash_algorithm != "blake3" {
            return Err(SupervisorError::protocol(format!(
                "unsupported hash_algorithm '{}'",
                hash_algorithm
            )));
        }
        if !is_hex64(&digest) {
            return Err(SupervisorError::protocol(format!(
                "digest is not 64 lowercase hex chars: '{}'",
                digest
            )));
        }
        Ok(HashRecord {
            canonicalization_version,
            hash_algorithm,
            digest,
        })
    }
}

fn req_str(v: &Json, key: &str) -> Result<String> {
    match v.get(key) {
        Some(Json::Str(s)) if !s.is_empty() => Ok(s.clone()),
        Some(Json::Str(_)) => Err(SupervisorError::protocol(format!(
            "field '{}' must not be empty",
            key
        ))),
        Some(_) => Err(SupervisorError::protocol(format!(
            "field '{}' must be a string",
            key
        ))),
        None => Err(SupervisorError::protocol(format!(
            "missing required field '{}'",
            key
        ))),
    }
}

fn opt_str(v: &Json, key: &str) -> Result<Option<String>> {
    match v.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Str(s)) => Ok(Some(s.clone())),
        Some(_) => Err(SupervisorError::protocol(format!(
            "field '{}' must be a string or null",
            key
        ))),
    }
}

fn req_int(v: &Json, key: &str) -> Result<i64> {
    match v.get(key) {
        Some(Json::Int(n)) => Ok(*n),
        Some(_) => Err(SupervisorError::protocol(format!(
            "field '{}' must be an integer",
            key
        ))),
        None => Err(SupervisorError::protocol(format!(
            "missing required field '{}'",
            key
        ))),
    }
}

fn req_bool(v: &Json, key: &str) -> Result<bool> {
    match v.get(key) {
        Some(Json::Bool(b)) => Ok(*b),
        Some(_) => Err(SupervisorError::protocol(format!(
            "field '{}' must be a boolean",
            key
        ))),
        None => Err(SupervisorError::protocol(format!(
            "missing required field '{}'",
            key
        ))),
    }
}

fn check_identity(v: &Json, record_kind: &str) -> Result<()> {
    let kind = req_str(v, "record_kind")?;
    if kind != record_kind {
        return Err(SupervisorError::protocol(format!(
            "record_kind '{}' does not match expected '{}'",
            kind, record_kind
        )));
    }
    let version = req_str(v, "schema_version")?;
    if version != SCHEMA_VERSION {
        return Err(SupervisorError::stale(format!(
            "unsupported schema_version '{}'",
            version
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerationRef {
    pub module_id: String,
    pub generation: String,
}

impl GenerationRef {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("module_id", Json::str(self.module_id.clone())),
            ("generation", Json::str(self.generation.clone())),
        ])
    }

    pub fn from_json(v: &Json) -> Result<GenerationRef> {
        Ok(GenerationRef {
            module_id: req_str(v, "module_id")?,
            generation: req_str(v, "generation")?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackTarget {
    pub module_id: String,
    pub generation: String,
    pub archive_digest: HashRecord,
}

impl RollbackTarget {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("module_id", Json::str(self.module_id.clone())),
            ("generation", Json::str(self.generation.clone())),
            ("archive_digest", self.archive_digest.to_json()),
        ])
    }

    pub fn from_json(v: &Json) -> Result<RollbackTarget> {
        let archive = v
            .get("archive_digest")
            .ok_or_else(|| SupervisorError::protocol("missing rollback_target.archive_digest"))?;
        Ok(RollbackTarget {
            module_id: req_str(v, "module_id")?,
            generation: req_str(v, "generation")?,
            archive_digest: HashRecord::from_json(archive)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbiProfile {
    pub abi_profile_version: String,
    pub target_triple: String,
    pub structures: Vec<String>,
}

impl AbiProfile {
    pub fn default_v1() -> AbiProfile {
        AbiProfile {
            abi_profile_version: "0.0.1".to_string(),
            target_triple: "arm64-apple-macosx14.0.0".to_string(),
            structures: vec![
                "fat_value".to_string(),
                "handle".to_string(),
                "scalar".to_string(),
            ],
        }
    }

    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            (
                "abi_profile_version",
                Json::str(self.abi_profile_version.clone()),
            ),
            ("target_triple", Json::str(self.target_triple.clone())),
            (
                "structures",
                Json::Arr(self.structures.iter().cloned().map(Json::Str).collect()),
            ),
        ])
    }

    pub fn from_json(v: &Json) -> Result<AbiProfile> {
        let version = req_str(v, "abi_profile_version")?;
        if version != "0.0.1" {
            return Err(SupervisorError::protocol(format!(
                "unsupported abi_profile_version '{}'",
                version
            )));
        }
        let target_triple = req_str(v, "target_triple")?;
        let structures = v
            .get("structures")
            .and_then(Json::as_arr)
            .ok_or_else(|| SupervisorError::protocol("abi_profile.structures must be an array"))?
            .iter()
            .map(|s| {
                s.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| SupervisorError::protocol("structure entry must be a string"))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(AbiProfile {
            abi_profile_version: version,
            target_triple,
            structures,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactKind {
    BytecodeContainer,
    NativeObject,
    ModuleMeta,
    Tir,
}

impl ArtifactKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ArtifactKind::BytecodeContainer => "bytecode_container",
            ArtifactKind::NativeObject => "native_object",
            ArtifactKind::ModuleMeta => "module_meta",
            ArtifactKind::Tir => "tir",
        }
    }

    pub fn parse(s: &str) -> Option<ArtifactKind> {
        match s {
            "bytecode_container" => Some(ArtifactKind::BytecodeContainer),
            "native_object" => Some(ArtifactKind::NativeObject),
            "module_meta" => Some(ArtifactKind::ModuleMeta),
            "tir" => Some(ArtifactKind::Tir),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveArtifact {
    pub artifact_kind: ArtifactKind,
    pub artifact_digest: HashRecord,
}

impl ArchiveArtifact {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("artifact_kind", Json::str(self.artifact_kind.as_str())),
            ("artifact_digest", self.artifact_digest.to_json()),
        ])
    }

    pub fn from_json(v: &Json) -> Result<ArchiveArtifact> {
        let kind = req_str(v, "artifact_kind")?;
        let artifact_kind = ArtifactKind::parse(&kind).ok_or_else(|| {
            SupervisorError::protocol(format!("unknown artifact_kind '{}'", kind))
        })?;
        let digest = v
            .get("artifact_digest")
            .ok_or_else(|| SupervisorError::protocol("missing artifact_digest"))?;
        Ok(ArchiveArtifact {
            artifact_kind,
            artifact_digest: HashRecord::from_json(digest)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerationArchive {
    pub module_id: String,
    pub generation: String,
    pub tier: String,
    pub carrier: String,
    pub tir_hash: HashRecord,
    pub bytecode_version: Option<String>,
    pub abi_profile: AbiProfile,
    pub artifacts: Vec<ArchiveArtifact>,
    pub retained_for_rollback: bool,
}

impl GenerationArchive {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("record_kind", Json::str(RECORD_KIND_ARCHIVE)),
            ("schema_version", Json::str(SCHEMA_VERSION)),
            ("module_id", Json::str(self.module_id.clone())),
            ("generation", Json::str(self.generation.clone())),
            ("tier", Json::str(self.tier.clone())),
            ("carrier", Json::str(self.carrier.clone())),
            ("tir_hash", self.tir_hash.to_json()),
            ("bytecode_version", Json::opt_str(&self.bytecode_version)),
            ("abi_profile", self.abi_profile.to_json()),
            (
                "artifacts",
                Json::Arr(
                    self.artifacts
                        .iter()
                        .map(ArchiveArtifact::to_json)
                        .collect(),
                ),
            ),
            (
                "retained_for_rollback",
                Json::Bool(self.retained_for_rollback),
            ),
        ])
    }

    pub fn from_json(v: &Json) -> Result<GenerationArchive> {
        check_identity(v, RECORD_KIND_ARCHIVE)?;
        let tir_hash = v
            .get("tir_hash")
            .ok_or_else(|| SupervisorError::protocol("missing tir_hash"))?;
        let abi = v
            .get("abi_profile")
            .ok_or_else(|| SupervisorError::protocol("missing abi_profile"))?;
        let artifacts = v
            .get("artifacts")
            .and_then(Json::as_arr)
            .ok_or_else(|| SupervisorError::protocol("artifacts must be an array"))?
            .iter()
            .map(ArchiveArtifact::from_json)
            .collect::<Result<Vec<_>>>()?;
        Ok(GenerationArchive {
            module_id: req_str(v, "module_id")?,
            generation: req_str(v, "generation")?,
            tier: req_str(v, "tier")?,
            carrier: req_str(v, "carrier")?,
            tir_hash: HashRecord::from_json(tir_hash)?,
            bytecode_version: opt_str(v, "bytecode_version")?,
            abi_profile: AbiProfile::from_json(abi)?,
            artifacts,
            retained_for_rollback: req_bool(v, "retained_for_rollback")?,
        })
    }
}

/// A single artifact source file handed to `retain_archive`.
#[derive(Debug, Clone)]
pub struct ArchiveFile {
    pub artifact_kind: ArtifactKind,
    pub path: std::path::PathBuf,
}

/// Input description for retaining one generation archive.
#[derive(Debug, Clone)]
pub struct ArchiveSpec {
    pub module_id: String,
    pub generation: String,
    pub tier: String,
    pub carrier: String,
    pub tir_hash: HashRecord,
    pub bytecode_version: Option<String>,
    pub abi_profile: AbiProfile,
    pub files: Vec<ArchiveFile>,
    pub retained_for_rollback: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GenerationState {
    Current,
    Old,
    Reclaimed,
    Quarantined,
}

impl GenerationState {
    pub fn as_str(self) -> &'static str {
        match self {
            GenerationState::Current => "current",
            GenerationState::Old => "old",
            GenerationState::Reclaimed => "reclaimed",
            GenerationState::Quarantined => "quarantined",
        }
    }

    pub fn parse(s: &str) -> Option<GenerationState> {
        match s {
            "current" => Some(GenerationState::Current),
            "old" => Some(GenerationState::Old),
            "reclaimed" => Some(GenerationState::Reclaimed),
            "quarantined" => Some(GenerationState::Quarantined),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleGeneration {
    pub module_id: String,
    pub generation: String,
    pub tier: String,
    pub carrier: String,
    pub state: GenerationState,
    pub tir_hash: HashRecord,
}

impl ModuleGeneration {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("module_id", Json::str(self.module_id.clone())),
            ("generation", Json::str(self.generation.clone())),
            ("tier", Json::str(self.tier.clone())),
            ("carrier", Json::str(self.carrier.clone())),
            ("state", Json::str(self.state.as_str())),
            ("tir_hash", self.tir_hash.to_json()),
        ])
    }

    pub fn from_json(v: &Json) -> Result<ModuleGeneration> {
        let state_s = req_str(v, "state")?;
        let state = GenerationState::parse(&state_s)
            .ok_or_else(|| SupervisorError::protocol(format!("unknown state '{}'", state_s)))?;
        let tir_hash = v
            .get("tir_hash")
            .ok_or_else(|| SupervisorError::protocol("missing tir_hash"))?;
        Ok(ModuleGeneration {
            module_id: req_str(v, "module_id")?,
            generation: req_str(v, "generation")?,
            tier: req_str(v, "tier")?,
            carrier: req_str(v, "carrier")?,
            state,
            tir_hash: HashRecord::from_json(tir_hash)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplacementOutcome {
    Committed,
    Aborted,
    RolledBack,
    RejectedThirdGeneration,
}

impl ReplacementOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            ReplacementOutcome::Committed => "committed",
            ReplacementOutcome::Aborted => "aborted",
            ReplacementOutcome::RolledBack => "rolled_back",
            ReplacementOutcome::RejectedThirdGeneration => "rejected_third_generation",
        }
    }

    pub fn parse(s: &str) -> Option<ReplacementOutcome> {
        match s {
            "committed" => Some(ReplacementOutcome::Committed),
            "aborted" => Some(ReplacementOutcome::Aborted),
            "rolled_back" => Some(ReplacementOutcome::RolledBack),
            "rejected_third_generation" => Some(ReplacementOutcome::RejectedThirdGeneration),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacementEvent {
    pub event_id: String,
    pub module_id: String,
    pub from_generation: String,
    pub to_generation: String,
    pub migration_id: Option<String>,
    pub outcome: ReplacementOutcome,
    pub rejection_code: Option<String>,
}

impl ReplacementEvent {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("event_id", Json::str(self.event_id.clone())),
            ("module_id", Json::str(self.module_id.clone())),
            ("from_generation", Json::str(self.from_generation.clone())),
            ("to_generation", Json::str(self.to_generation.clone())),
            ("migration_id", Json::opt_str(&self.migration_id)),
            ("outcome", Json::str(self.outcome.as_str())),
            ("rejection_code", Json::opt_str(&self.rejection_code)),
        ])
    }

    pub fn from_json(v: &Json) -> Result<ReplacementEvent> {
        let outcome_s = req_str(v, "outcome")?;
        let outcome = ReplacementOutcome::parse(&outcome_s)
            .ok_or_else(|| SupervisorError::protocol(format!("unknown outcome '{}'", outcome_s)))?;
        Ok(ReplacementEvent {
            event_id: req_str(v, "event_id")?,
            module_id: req_str(v, "module_id")?,
            from_generation: req_str(v, "from_generation")?,
            to_generation: req_str(v, "to_generation")?,
            migration_id: opt_str(v, "migration_id")?,
            outcome,
            rejection_code: opt_str(v, "rejection_code")?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollbackResult {
    Succeeded,
    FailedNotAvailable,
    FailedValidation,
}

impl RollbackResult {
    pub fn as_str(self) -> &'static str {
        match self {
            RollbackResult::Succeeded => "succeeded",
            RollbackResult::FailedNotAvailable => "failed_not_available",
            RollbackResult::FailedValidation => "failed_validation",
        }
    }

    pub fn parse(s: &str) -> Option<RollbackResult> {
        match s {
            "succeeded" => Some(RollbackResult::Succeeded),
            "failed_not_available" => Some(RollbackResult::FailedNotAvailable),
            "failed_validation" => Some(RollbackResult::FailedValidation),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateMigration {
    None,
    ReverseApplied,
    IrreversibleNoReverse,
}

impl StateMigration {
    pub fn as_str(self) -> &'static str {
        match self {
            StateMigration::None => "none",
            StateMigration::ReverseApplied => "reverse_applied",
            StateMigration::IrreversibleNoReverse => "irreversible_no_reverse",
        }
    }

    pub fn parse(s: &str) -> Option<StateMigration> {
        match s {
            "none" => Some(StateMigration::None),
            "reverse_applied" => Some(StateMigration::ReverseApplied),
            "irreversible_no_reverse" => Some(StateMigration::IrreversibleNoReverse),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackEvent {
    pub event_id: String,
    pub module_id: String,
    pub from_generation: String,
    pub to_generation: String,
    pub result: RollbackResult,
    pub state_migration: StateMigration,
}

impl RollbackEvent {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("event_id", Json::str(self.event_id.clone())),
            ("module_id", Json::str(self.module_id.clone())),
            ("from_generation", Json::str(self.from_generation.clone())),
            ("to_generation", Json::str(self.to_generation.clone())),
            ("result", Json::str(self.result.as_str())),
            ("state_migration", Json::str(self.state_migration.as_str())),
        ])
    }

    pub fn from_json(v: &Json) -> Result<RollbackEvent> {
        let result_s = req_str(v, "result")?;
        let result = RollbackResult::parse(&result_s)
            .ok_or_else(|| SupervisorError::protocol(format!("unknown result '{}'", result_s)))?;
        let migration_s = req_str(v, "state_migration")?;
        let state_migration = StateMigration::parse(&migration_s).ok_or_else(|| {
            SupervisorError::protocol(format!("unknown state_migration '{}'", migration_s))
        })?;
        Ok(RollbackEvent {
            event_id: req_str(v, "event_id")?,
            module_id: req_str(v, "module_id")?,
            from_generation: req_str(v, "from_generation")?,
            to_generation: req_str(v, "to_generation")?,
            result,
            state_migration,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupervisorEventKind {
    HealthProbe,
    Restart,
    Escalation,
    FaultInjection,
    Recovery,
    GenerationArchiveRetained,
    DurableStateRestored,
}

impl SupervisorEventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            SupervisorEventKind::HealthProbe => "health_probe",
            SupervisorEventKind::Restart => "restart",
            SupervisorEventKind::Escalation => "escalation",
            SupervisorEventKind::FaultInjection => "fault_injection",
            SupervisorEventKind::Recovery => "recovery",
            SupervisorEventKind::GenerationArchiveRetained => "generation_archive_retained",
            SupervisorEventKind::DurableStateRestored => "durable_state_restored",
        }
    }

    pub fn parse(s: &str) -> Option<SupervisorEventKind> {
        match s {
            "health_probe" => Some(SupervisorEventKind::HealthProbe),
            "restart" => Some(SupervisorEventKind::Restart),
            "escalation" => Some(SupervisorEventKind::Escalation),
            "fault_injection" => Some(SupervisorEventKind::FaultInjection),
            "recovery" => Some(SupervisorEventKind::Recovery),
            "generation_archive_retained" => Some(SupervisorEventKind::GenerationArchiveRetained),
            "durable_state_restored" => Some(SupervisorEventKind::DurableStateRestored),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupervisorEvent {
    pub event_id: String,
    pub supervisor_id: String,
    pub event: SupervisorEventKind,
    pub detail: String,
}

impl SupervisorEvent {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("event_id", Json::str(self.event_id.clone())),
            ("supervisor_id", Json::str(self.supervisor_id.clone())),
            ("event", Json::str(self.event.as_str())),
            ("detail", Json::str(self.detail.clone())),
        ])
    }

    pub fn from_json(v: &Json) -> Result<SupervisorEvent> {
        let event_s = req_str(v, "event")?;
        let event = SupervisorEventKind::parse(&event_s)
            .ok_or_else(|| SupervisorError::protocol(format!("unknown event '{}'", event_s)))?;
        Ok(SupervisorEvent {
            event_id: req_str(v, "event_id")?,
            supervisor_id: req_str(v, "supervisor_id")?,
            event,
            detail: req_str(v, "detail")?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeEvidence {
    pub runtime_evidence_version: String,
    pub build_artifact_hash: HashRecord,
    pub module_generations: Vec<ModuleGeneration>,
    pub replacement_events: Vec<ReplacementEvent>,
    pub rollback_events: Vec<RollbackEvent>,
    pub supervisor_events: Vec<SupervisorEvent>,
}

impl RuntimeEvidence {
    pub fn new(build_artifact_hash: HashRecord) -> RuntimeEvidence {
        RuntimeEvidence {
            runtime_evidence_version: RUNTIME_EVIDENCE_VERSION.to_string(),
            build_artifact_hash,
            module_generations: Vec::new(),
            replacement_events: Vec::new(),
            rollback_events: Vec::new(),
            supervisor_events: Vec::new(),
        }
    }

    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("record_kind", Json::str(RECORD_KIND_EVIDENCE)),
            ("schema_version", Json::str(SCHEMA_VERSION)),
            (
                "runtime_evidence_version",
                Json::str(self.runtime_evidence_version.clone()),
            ),
            ("evidence_class", Json::str("test")),
            ("build_artifact_hash", self.build_artifact_hash.to_json()),
            (
                "module_generations",
                Json::Arr(
                    self.module_generations
                        .iter()
                        .map(ModuleGeneration::to_json)
                        .collect(),
                ),
            ),
            (
                "replacement_events",
                Json::Arr(
                    self.replacement_events
                        .iter()
                        .map(ReplacementEvent::to_json)
                        .collect(),
                ),
            ),
            (
                "rollback_events",
                Json::Arr(
                    self.rollback_events
                        .iter()
                        .map(RollbackEvent::to_json)
                        .collect(),
                ),
            ),
            (
                "supervisor_events",
                Json::Arr(
                    self.supervisor_events
                        .iter()
                        .map(SupervisorEvent::to_json)
                        .collect(),
                ),
            ),
        ])
    }

    pub fn from_json(v: &Json) -> Result<RuntimeEvidence> {
        check_identity(v, RECORD_KIND_EVIDENCE)?;
        let version = req_str(v, "runtime_evidence_version")?;
        if version != RUNTIME_EVIDENCE_VERSION {
            return Err(SupervisorError::stale(format!(
                "unsupported runtime_evidence_version '{}'",
                version
            )));
        }
        let evidence_class = req_str(v, "evidence_class")?;
        if evidence_class != "test" {
            return Err(SupervisorError::protocol(format!(
                "unsupported evidence_class '{}'",
                evidence_class
            )));
        }
        let build_artifact_hash = v
            .get("build_artifact_hash")
            .ok_or_else(|| SupervisorError::protocol("missing build_artifact_hash"))?;
        let module_generations = v
            .get("module_generations")
            .and_then(Json::as_arr)
            .ok_or_else(|| SupervisorError::protocol("module_generations must be an array"))?
            .iter()
            .map(ModuleGeneration::from_json)
            .collect::<Result<Vec<_>>>()?;
        let replacement_events = v
            .get("replacement_events")
            .and_then(Json::as_arr)
            .ok_or_else(|| SupervisorError::protocol("replacement_events must be an array"))?
            .iter()
            .map(ReplacementEvent::from_json)
            .collect::<Result<Vec<_>>>()?;
        let rollback_events = v
            .get("rollback_events")
            .and_then(Json::as_arr)
            .ok_or_else(|| SupervisorError::protocol("rollback_events must be an array"))?
            .iter()
            .map(RollbackEvent::from_json)
            .collect::<Result<Vec<_>>>()?;
        let supervisor_events = v
            .get("supervisor_events")
            .and_then(Json::as_arr)
            .ok_or_else(|| SupervisorError::protocol("supervisor_events must be an array"))?
            .iter()
            .map(SupervisorEvent::from_json)
            .collect::<Result<Vec<_>>>()?;
        Ok(RuntimeEvidence {
            runtime_evidence_version: version,
            build_artifact_hash: HashRecord::from_json(build_artifact_hash)?,
            module_generations,
            replacement_events,
            rollback_events,
            supervisor_events,
        })
    }

    pub fn to_json_text(&self) -> String {
        self.to_json().to_string_pretty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupervisorState {
    pub supervisor_id: String,
    pub current_generation: GenerationRef,
    pub rollback_target: RollbackTarget,
    pub durable_state_ref: String,
    pub committed_replacement_id: Option<String>,
    pub pending_replacement_id: Option<String>,
    pub write_seq: i64,
}

impl SupervisorState {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("record_kind", Json::str(RECORD_KIND_STATE)),
            ("schema_version", Json::str(SCHEMA_VERSION)),
            ("supervisor_id", Json::str(self.supervisor_id.clone())),
            ("current_generation", self.current_generation.to_json()),
            ("rollback_target", self.rollback_target.to_json()),
            (
                "durable_state_ref",
                Json::str(self.durable_state_ref.clone()),
            ),
            (
                "committed_replacement_id",
                Json::opt_str(&self.committed_replacement_id),
            ),
            (
                "pending_replacement_id",
                Json::opt_str(&self.pending_replacement_id),
            ),
            ("write_seq", Json::Int(self.write_seq)),
        ])
    }

    pub fn from_json(v: &Json) -> Result<SupervisorState> {
        check_identity(v, RECORD_KIND_STATE)?;
        let current = v
            .get("current_generation")
            .ok_or_else(|| SupervisorError::protocol("missing current_generation"))?;
        let rollback = v
            .get("rollback_target")
            .ok_or_else(|| SupervisorError::protocol("missing rollback_target"))?;
        let write_seq = req_int(v, "write_seq")?;
        if write_seq < 1 {
            return Err(SupervisorError::stale("write_seq must be at least 1"));
        }
        Ok(SupervisorState {
            supervisor_id: req_str(v, "supervisor_id")?,
            current_generation: GenerationRef::from_json(current)?,
            rollback_target: RollbackTarget::from_json(rollback)?,
            durable_state_ref: req_str(v, "durable_state_ref")?,
            committed_replacement_id: opt_str(v, "committed_replacement_id")?,
            pending_replacement_id: opt_str(v, "pending_replacement_id")?,
            write_seq,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthRequest {
    pub supervisor_id: String,
    pub probe_seq: i64,
    pub target_process_id: i64,
    pub target_generation: String,
}

impl HealthRequest {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("record_kind", Json::str(RECORD_KIND_HEALTH_REQUEST)),
            ("schema_version", Json::str(SCHEMA_VERSION)),
            ("supervisor_id", Json::str(self.supervisor_id.clone())),
            ("probe_seq", Json::Int(self.probe_seq)),
            ("target_process_id", Json::Int(self.target_process_id)),
            (
                "target_generation",
                Json::str(self.target_generation.clone()),
            ),
        ])
    }

    pub fn from_json(v: &Json) -> Result<HealthRequest> {
        check_identity(v, RECORD_KIND_HEALTH_REQUEST)?;
        let probe_seq = req_int(v, "probe_seq")?;
        if probe_seq < 1 {
            return Err(SupervisorError::protocol("probe_seq must be at least 1"));
        }
        let target_process_id = req_int(v, "target_process_id")?;
        if target_process_id < 1 {
            return Err(SupervisorError::protocol(
                "target_process_id must be at least 1",
            ));
        }
        Ok(HealthRequest {
            supervisor_id: req_str(v, "supervisor_id")?,
            probe_seq,
            target_process_id,
            target_generation: req_str(v, "target_generation")?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
    Unreachable,
}

impl HealthStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            HealthStatus::Healthy => "healthy",
            HealthStatus::Degraded => "degraded",
            HealthStatus::Unhealthy => "unhealthy",
            HealthStatus::Unreachable => "unreachable",
        }
    }

    pub fn parse(s: &str) -> Option<HealthStatus> {
        match s {
            "healthy" => Some(HealthStatus::Healthy),
            "degraded" => Some(HealthStatus::Degraded),
            "unhealthy" => Some(HealthStatus::Unhealthy),
            "unreachable" => Some(HealthStatus::Unreachable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthResponse {
    pub supervisor_id: String,
    pub probe_seq: i64,
    pub target_process_id: i64,
    pub generation: String,
    pub status: HealthStatus,
    pub last_heartbeat_seq: i64,
    pub durable_state_checkpoint: String,
    pub observed_replacements: i64,
    pub detail: Option<String>,
}

impl HealthResponse {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("record_kind", Json::str(RECORD_KIND_HEALTH_RESPONSE)),
            ("schema_version", Json::str(SCHEMA_VERSION)),
            ("supervisor_id", Json::str(self.supervisor_id.clone())),
            ("probe_seq", Json::Int(self.probe_seq)),
            ("target_process_id", Json::Int(self.target_process_id)),
            ("generation", Json::str(self.generation.clone())),
            ("status", Json::str(self.status.as_str())),
            ("last_heartbeat_seq", Json::Int(self.last_heartbeat_seq)),
            (
                "durable_state_checkpoint",
                Json::str(self.durable_state_checkpoint.clone()),
            ),
            (
                "observed_replacements",
                Json::Int(self.observed_replacements),
            ),
            ("detail", Json::opt_str(&self.detail)),
        ])
    }

    pub fn from_json(v: &Json) -> Result<HealthResponse> {
        check_identity(v, RECORD_KIND_HEALTH_RESPONSE)?;
        let status_s = req_str(v, "status")?;
        let status = HealthStatus::parse(&status_s)
            .ok_or_else(|| SupervisorError::protocol(format!("unknown status '{}'", status_s)))?;
        let last_heartbeat_seq = req_int(v, "last_heartbeat_seq")?;
        if last_heartbeat_seq < 0 {
            return Err(SupervisorError::protocol(
                "last_heartbeat_seq must not be negative",
            ));
        }
        let observed_replacements = req_int(v, "observed_replacements")?;
        if observed_replacements < 0 {
            return Err(SupervisorError::protocol(
                "observed_replacements must not be negative",
            ));
        }
        Ok(HealthResponse {
            supervisor_id: req_str(v, "supervisor_id")?,
            probe_seq: req_int(v, "probe_seq")?,
            target_process_id: req_int(v, "target_process_id")?,
            generation: req_str(v, "generation")?,
            status,
            last_heartbeat_seq,
            durable_state_checkpoint: req_str(v, "durable_state_checkpoint")?,
            observed_replacements,
            detail: opt_str(v, "detail")?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlOp {
    Replace,
    Rollback,
    Health,
    Shutdown,
    Status,
}

impl ControlOp {
    pub fn as_str(self) -> &'static str {
        match self {
            ControlOp::Replace => "replace",
            ControlOp::Rollback => "rollback",
            ControlOp::Health => "health",
            ControlOp::Shutdown => "shutdown",
            ControlOp::Status => "status",
        }
    }

    pub fn parse(s: &str) -> Option<ControlOp> {
        match s {
            "replace" => Some(ControlOp::Replace),
            "rollback" => Some(ControlOp::Rollback),
            "health" => Some(ControlOp::Health),
            "shutdown" => Some(ControlOp::Shutdown),
            "status" => Some(ControlOp::Status),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationContract {
    pub migration_id: String,
    pub direction: String,
    pub validated: bool,
}

impl MigrationContract {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("migration_id", Json::str(self.migration_id.clone())),
            ("direction", Json::str(self.direction.clone())),
            ("validated", Json::Bool(self.validated)),
        ])
    }

    pub fn from_json(v: &Json) -> Result<MigrationContract> {
        Ok(MigrationContract {
            migration_id: req_str(v, "migration_id")?,
            direction: req_str(v, "direction")?,
            validated: req_bool(v, "validated")?,
        })
    }
}

/// Supervisor -> worker control message: `{op, generation, contract?}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlRequest {
    pub op: ControlOp,
    pub generation: String,
    pub contract: Option<MigrationContract>,
}

impl ControlRequest {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("record_kind", Json::str(RECORD_KIND_CONTROL_REQUEST)),
            ("schema_version", Json::str(SCHEMA_VERSION)),
            ("op", Json::str(self.op.as_str())),
            ("generation", Json::str(self.generation.clone())),
            (
                "contract",
                match &self.contract {
                    Some(c) => c.to_json(),
                    None => Json::Null,
                },
            ),
        ])
    }

    pub fn from_json(v: &Json) -> Result<ControlRequest> {
        check_identity(v, RECORD_KIND_CONTROL_REQUEST)?;
        let op_s = req_str(v, "op")?;
        let op = ControlOp::parse(&op_s)
            .ok_or_else(|| SupervisorError::protocol(format!("unknown op '{}'", op_s)))?;
        let contract = match v.get("contract") {
            None | Some(Json::Null) => None,
            Some(c) => Some(MigrationContract::from_json(c)?),
        };
        Ok(ControlRequest {
            op,
            generation: req_str(v, "generation")?,
            contract,
        })
    }
}

/// Worker -> supervisor control result: current generation + evidence snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlResponse {
    pub op: ControlOp,
    pub ok: bool,
    pub generation: String,
    pub durable_state_checkpoint: String,
    pub observed_replacements: i64,
    pub rejection_code: Option<String>,
    pub detail: Option<String>,
}

impl ControlResponse {
    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("record_kind", Json::str(RECORD_KIND_CONTROL_RESPONSE)),
            ("schema_version", Json::str(SCHEMA_VERSION)),
            ("op", Json::str(self.op.as_str())),
            ("ok", Json::Bool(self.ok)),
            ("generation", Json::str(self.generation.clone())),
            (
                "evidence_snapshot",
                Json::obj(vec![
                    ("generation", Json::str(self.generation.clone())),
                    (
                        "durable_state_checkpoint",
                        Json::str(self.durable_state_checkpoint.clone()),
                    ),
                    (
                        "observed_replacements",
                        Json::Int(self.observed_replacements),
                    ),
                ]),
            ),
            ("rejection_code", Json::opt_str(&self.rejection_code)),
            ("detail", Json::opt_str(&self.detail)),
        ])
    }

    pub fn from_json(v: &Json) -> Result<ControlResponse> {
        check_identity(v, RECORD_KIND_CONTROL_RESPONSE)?;
        let op_s = req_str(v, "op")?;
        let op = ControlOp::parse(&op_s)
            .ok_or_else(|| SupervisorError::protocol(format!("unknown op '{}'", op_s)))?;
        let ok = req_bool(v, "ok")?;
        let snapshot = v
            .get("evidence_snapshot")
            .ok_or_else(|| SupervisorError::protocol("missing evidence_snapshot"))?;
        Ok(ControlResponse {
            op,
            ok,
            generation: req_str(v, "generation")?,
            durable_state_checkpoint: req_str(snapshot, "durable_state_checkpoint")?,
            observed_replacements: req_int(snapshot, "observed_replacements")?,
            rejection_code: opt_str(v, "rejection_code")?,
            detail: opt_str(v, "detail")?,
        })
    }
}

/// A side effect declared on a deployment record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalSideEffect {
    pub side_effect_id: String,
    pub target: String,
    pub mechanism: String,
    pub compensated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeploymentRecord {
    pub deployment_id: String,
    pub build_artifact_hash: HashRecord,
    pub current_generation: GenerationRef,
    pub rollback_target: RollbackTarget,
    pub external_side_effects: Vec<ExternalSideEffect>,
    pub rollback_limitation_documented: bool,
    pub rollback_limitation: String,
}

impl DeploymentRecord {
    pub fn from_json(v: &Json) -> Result<DeploymentRecord> {
        check_identity(v, RECORD_KIND_DEPLOYMENT)?;
        let hash = v
            .get("build_artifact_hash")
            .ok_or_else(|| SupervisorError::deployment("missing build_artifact_hash"))?;
        let current = v
            .get("current_generation")
            .ok_or_else(|| SupervisorError::deployment("missing current_generation"))?;
        let rollback = v
            .get("rollback_target")
            .ok_or_else(|| SupervisorError::deployment("missing rollback_target"))?;
        let documented = match v.get("rollback_limitation_documented") {
            Some(Json::Bool(true)) => true,
            _ => {
                return Err(SupervisorError::deployment(
                    "deployment record does not document the rollback limitation",
                ))
            }
        };
        let limitation = match v.get("rollback_limitation") {
            Some(Json::Str(s)) if !s.is_empty() => s.clone(),
            _ => {
                return Err(SupervisorError::deployment(
                    "deployment record needs a non-empty rollback_limitation statement",
                ))
            }
        };
        let effects_json = v
            .get("external_side_effects")
            .and_then(Json::as_arr)
            .ok_or_else(|| SupervisorError::deployment("external_side_effects must be an array"))?;
        let mut effects = Vec::new();
        for e in effects_json {
            let id = req_deployment_str(e, "side_effect_id")?;
            let target = req_deployment_str(e, "target")?;
            let mechanism = req_deployment_str(e, "mechanism")?;
            let compensated = match e.get("compensated") {
                Some(Json::Bool(b)) => *b,
                _ => return Err(SupervisorError::deployment("compensated must be a boolean")),
            };
            match mechanism.as_str() {
                "transaction"
                | "idempotency_key"
                | "durable_log"
                | "outbox"
                | "compensating_action"
                | "none" => {}
                other => {
                    return Err(SupervisorError::deployment(format!(
                        "unknown side effect mechanism '{}'",
                        other
                    )))
                }
            }
            if mechanism == "none" && compensated {
                return Err(SupervisorError::deployment(format!(
                    "side effect '{}' declares mechanism none with compensated true",
                    id
                )));
            }
            effects.push(ExternalSideEffect {
                side_effect_id: id,
                target,
                mechanism,
                compensated,
            });
        }
        Ok(DeploymentRecord {
            deployment_id: req_deployment_str(v, "deployment_id")?,
            build_artifact_hash: HashRecord::from_json(hash)
                .map_err(|e| SupervisorError::deployment(e.message))?,
            current_generation: GenerationRef::from_json(current)
                .map_err(|e| SupervisorError::deployment(e.message))?,
            rollback_target: RollbackTarget::from_json(rollback)
                .map_err(|e| SupervisorError::deployment(e.message))?,
            external_side_effects: effects,
            rollback_limitation_documented: documented,
            rollback_limitation: limitation,
        })
    }

    pub fn parse_json(text: &str) -> Result<DeploymentRecord> {
        let v = Json::parse(text)
            .map_err(|e| SupervisorError::deployment(format!("invalid JSON: {}", e)))?;
        DeploymentRecord::from_json(&v)
    }
}

fn req_deployment_str(v: &Json, key: &str) -> Result<String> {
    match v.get(key) {
        Some(Json::Str(s)) if !s.is_empty() => Ok(s.clone()),
        Some(Json::Str(_)) => Err(SupervisorError::deployment(format!(
            "field '{}' must not be empty",
            key
        ))),
        Some(_) => Err(SupervisorError::deployment(format!(
            "field '{}' must be a string",
            key
        ))),
        None => Err(SupervisorError::deployment(format!(
            "missing required field '{}'",
            key
        ))),
    }
}

/// Identity check used by policy parsing so a bad record reports
/// `REVO-ERR-RESTART-POLICY` rather than a generic protocol error.
pub fn check_record_identity_for_policy(v: &Json, record_kind: &str) -> Result<()> {
    let kind = v.get("record_kind").and_then(Json::as_str).ok_or_else(|| {
        SupervisorError::restart_policy(format!("missing record_kind; expected '{}'", record_kind))
    })?;
    if kind != record_kind {
        return Err(SupervisorError::restart_policy(format!(
            "record_kind '{}' does not match expected '{}'",
            kind, record_kind
        )));
    }
    let version = v
        .get("schema_version")
        .and_then(Json::as_str)
        .ok_or_else(|| SupervisorError::restart_policy("missing schema_version"))?;
    if version != SCHEMA_VERSION {
        return Err(SupervisorError::restart_policy(format!(
            "unsupported schema_version '{}'",
            version
        )));
    }
    Ok(())
}

/// Parses a JSON string into a `Json` value with protocol error mapping.
pub fn parse_json_text(text: &str) -> Result<Json> {
    Json::parse(text).map_err(|e| SupervisorError::protocol(format!("invalid JSON: {}", e)))
}

/// Ensures the stable code is referenced so dead-code lints stay quiet when a
/// module is compiled without its integration tests.
pub fn known_codes() -> &'static [&'static str] {
    &[
        codes::REVO_ERR_HEALTH_ECHO,
        codes::REVO_ERR_RESTART_POLICY,
        codes::REVO_ERR_ARCHIVE,
        codes::REVO_ERR_DEPLOYMENT,
        codes::REVO_ERR_STALE,
        codes::REVO_ERR_MIGRATION_VALIDATION,
        codes::REVO_ERR_MIGRATION,
        codes::BC_GEN_THIRD_LOAD,
        codes::REVO_ERR_DURABLE_STATE,
        codes::REVO_ERR_PROTOCOL,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn fixture(name: &str) -> Json {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../spec/runtime/fixtures")
            .join(name);
        let text = fs::read_to_string(&path).expect("fixture read");
        Json::parse(&text).expect("fixture json")
    }

    #[test]
    fn generation_id_format_validation() {
        assert!(is_valid_generation_id("fixture.revevo.order@g1"));
        assert!(is_valid_generation_id("m@g23"));
        assert!(!is_valid_generation_id("fixture.revevo.order@g0"));
        assert!(!is_valid_generation_id("fixture.revevo.order"));
        assert!(!is_valid_generation_id("@g1"));
        assert!(!is_valid_generation_id("x@g1a"));
    }

    #[test]
    fn state_roundtrip_matches_fixture_shape() {
        let v = fixture("supervisor-state.json");
        let state = SupervisorState::from_json(&v).unwrap();
        assert_eq!(state.write_seq, 18);
        assert_eq!(
            state.current_generation.generation,
            "fixture.revevo.order@g2"
        );
        assert_eq!(state.rollback_target.generation, "fixture.revevo.order@g1");
        let roundtrip = state.to_json();
        assert_eq!(roundtrip, v);
    }

    #[test]
    fn archive_roundtrip_matches_fixture_shape() {
        let v = fixture("generation-archive.json");
        let archive = GenerationArchive::from_json(&v).unwrap();
        assert_eq!(archive.artifacts.len(), 2);
        assert_eq!(archive.to_json(), v);
    }

    #[test]
    fn evidence_roundtrip_matches_fixture_shape() {
        let v = fixture("runtime-evidence.json");
        let evidence = RuntimeEvidence::from_json(&v).unwrap();
        assert_eq!(evidence.replacement_events.len(), 1);
        assert_eq!(evidence.supervisor_events.len(), 2);
        assert_eq!(evidence.to_json(), v);
    }

    #[test]
    fn health_request_and_response_match_fixture_shapes() {
        let req_v = fixture("supervisor-health-request.json");
        let req = HealthRequest::from_json(&req_v).unwrap();
        assert_eq!(req.probe_seq, 12);
        assert_eq!(req.to_json(), req_v);
        let resp_v = fixture("supervisor-health-response.json");
        let resp = HealthResponse::from_json(&resp_v).unwrap();
        assert_eq!(resp.status, HealthStatus::Healthy);
        assert_eq!(resp.to_json(), resp_v);
    }

    #[test]
    fn deployment_record_fixture_validates_and_rejects_undocumented() {
        let v = fixture("deployment-record.json");
        let rec = DeploymentRecord::from_json(&v).unwrap();
        assert_eq!(rec.external_side_effects.len(), 1);
        assert!(rec.rollback_limitation_documented);

        let mut bad = v.clone();
        if let Json::Obj(fields) = &mut bad {
            for (k, val) in fields.iter_mut() {
                if k == "rollback_limitation_documented" {
                    *val = Json::Bool(false);
                }
            }
        }
        let err = DeploymentRecord::from_json(&bad).unwrap_err();
        assert_eq!(err.code, codes::REVO_ERR_DEPLOYMENT);
    }

    #[test]
    fn deployment_record_rejects_none_mechanism_compensated_true() {
        let v = fixture("deployment-record.json");
        let mut bad = v.clone();
        if let Json::Obj(fields) = &mut bad {
            for (k, val) in fields.iter_mut() {
                if k == "external_side_effects" {
                    if let Json::Arr(items) = val {
                        if let Json::Obj(effect) = &mut items[0] {
                            for (ek, ev) in effect.iter_mut() {
                                if ek == "mechanism" {
                                    *ev = Json::str("none");
                                }
                                if ek == "compensated" {
                                    *ev = Json::Bool(true);
                                }
                            }
                        }
                    }
                }
            }
        }
        let err = DeploymentRecord::from_json(&bad).unwrap_err();
        assert_eq!(err.code, codes::REVO_ERR_DEPLOYMENT);
    }

    #[test]
    fn control_request_roundtrip() {
        let req = ControlRequest {
            op: ControlOp::Replace,
            generation: "fixture.revevo.order@g2".into(),
            contract: Some(MigrationContract {
                migration_id: "mig.order.g1-g2".into(),
                direction: "forward".into(),
                validated: true,
            }),
        };
        let json = req.to_json();
        assert_eq!(json.get("op").unwrap().as_str(), Some("replace"));
        let back = ControlRequest::from_json(&json).unwrap();
        assert_eq!(back, req);
    }

    #[test]
    fn control_response_roundtrip_and_rejects_bad_op() {
        let resp = ControlResponse {
            op: ControlOp::Status,
            ok: true,
            generation: "fixture.revevo.order@g2".into(),
            durable_state_checkpoint: "cp-0002".into(),
            observed_replacements: 1,
            rejection_code: None,
            detail: None,
        };
        let json = resp.to_json();
        let back = ControlResponse::from_json(&json).unwrap();
        assert_eq!(back, resp);
        let mut bad = json.clone();
        if let Json::Obj(fields) = &mut bad {
            for (k, val) in fields.iter_mut() {
                if k == "op" {
                    *val = Json::str("explode");
                }
            }
        }
        assert!(ControlResponse::from_json(&bad).is_err());
    }
}

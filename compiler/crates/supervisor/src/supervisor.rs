//! External supervisor engine: process-generation replacement, bounded
//! restart policy, retained rollback artifacts, durable-state recovery,
//! runtime evidence and the rollback limitation.
//!
//! Rollback limitation (THEMIS-REVEVO-001 section 4.7): rollback restores the
//! previous process generation and the reverse-migrated durable state only.
//! External side effects outside the worker process (external file flags,
//! payment captures, messages sent to an external system) are NOT rolled
//! back. The deployment record must document the limitation, and rollback
//! fails closed with `REVO-ERR-DEPLOYMENT` when it does not.
//!
//! Deliberately NOT implemented in this crate: reachability registry, state
//! migration transforms, quiesce/drain, and integration with the F1 runtime
//! host. The worker is an external binary speaking the protocol of
//! `protocol.rs`; tests use the stub worker binary `themis-supervisor-stub`.
//! The real runtime host plugs in through the same protocol later.

use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use crate::archive::{self, ArchiveCheck};
use crate::error::{codes, Result, SupervisorError};
use crate::json::Json;
use crate::policy::{backoff_ms, Escalation, FailureCondition, RestartPolicy, RestartTracker};
use crate::protocol::{
    parse_message, validate_control_response, validate_health_echo, ProtocolMessage,
};
use crate::records::{
    AbiProfile, ArchiveSpec, ControlOp, ControlRequest, DeploymentRecord, GenerationArchive,
    GenerationRef, GenerationState, HashRecord, HealthRequest, HealthStatus, MigrationContract,
    ModuleGeneration, ReplacementEvent, ReplacementOutcome, RollbackEvent, RollbackResult,
    RollbackTarget, RuntimeEvidence, StateMigration, SupervisorEvent, SupervisorEventKind,
    SupervisorState,
};
use crate::state::{self, CommittedMigration, PendingReplacement};
use crate::worker::{WorkerLaunch, WorkerLauncher, WorkerTransport};

/// Timing parameters supplied by policy/configuration; version 0.0.1 fixes no
/// numeric interval, so the supervisor caller declares them.
#[derive(Debug, Clone)]
pub struct Timing {
    pub probe_timeout_ms: u64,
    pub worker_start_timeout_ms: u64,
    pub backoff_base_ms: u64,
    pub backoff_cap_ms: u64,
}

impl Timing {
    pub fn fast() -> Timing {
        Timing {
            probe_timeout_ms: 300,
            worker_start_timeout_ms: 2000,
            backoff_base_ms: 0,
            backoff_cap_ms: 0,
        }
    }
}

pub trait Clock {
    fn now_ms(&mut self) -> u64;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&mut self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

/// Deterministic clock for tests.
pub struct ManualClock {
    pub now: u64,
}

impl ManualClock {
    pub fn new(start: u64) -> ManualClock {
        ManualClock { now: start }
    }
}

impl Clock for ManualClock {
    fn now_ms(&mut self) -> u64 {
        self.now
    }
}

#[derive(Debug, Clone)]
pub struct SupervisorConfig {
    pub supervisor_id: String,
    pub durable_dir: PathBuf,
    pub build_artifact_hash: HashRecord,
    pub evidence_out: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryOutcome {
    NoFailure,
    Recovered { attempt: u64 },
    Escalated { to: Escalation },
    FailClosedStop,
    AbortedPending,
}

impl RecoveryOutcome {
    pub fn is_error(&self) -> bool {
        matches!(
            self,
            RecoveryOutcome::Escalated { .. } | RecoveryOutcome::FailClosedStop
        )
    }
}

pub struct Supervisor {
    config: SupervisorConfig,
    policy: RestartPolicy,
    timing: Timing,
    tracker: RestartTracker,
    clock: Box<dyn Clock>,
    launcher: Box<dyn WorkerLauncher>,
    state: SupervisorState,
    evidence: RuntimeEvidence,
    replacement_log: Vec<CommittedMigration>,
    worker: Option<Box<dyn WorkerTransport>>,
    probe_seq: i64,
    stopped: bool,
}

impl std::fmt::Debug for Supervisor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Supervisor")
            .field("state", &self.state)
            .field("stopped", &self.stopped)
            .field("replacement_log", &self.replacement_log)
            .finish()
    }
}

impl Supervisor {
    /// Starts the supervisor: recovers from the durable directory when durable
    /// metadata exists, otherwise initializes from `init` (mandatory on a
    /// fresh durable directory). The running marker is written on success and
    /// removed only by a graceful stop.
    pub fn start(
        config: SupervisorConfig,
        policy: RestartPolicy,
        timing: Timing,
        mut clock: Box<dyn Clock>,
        mut launcher: Box<dyn WorkerLauncher>,
        init: Option<ArchiveSpec>,
    ) -> Result<Supervisor> {
        std::fs::create_dir_all(&config.durable_dir).map_err(|e| {
            SupervisorError::durable_state(format!(
                "cannot create durable dir '{}': {}",
                config.durable_dir.display(),
                e
            ))
        })?;

        let existing = state::load_state(&config.durable_dir)?;
        let tracker = RestartTracker::from_policy(&policy);
        let _ = &mut clock;
        let _ = &mut launcher;

        let (state, evidence, replacement_log, recovered) = match existing {
            Some(loaded) => {
                state::verify_durable_state_store(&config.durable_dir, &loaded.durable_state_ref)?;
                let evidence = match state::load_evidence(&config.durable_dir)? {
                    Some(e) => e,
                    None => RuntimeEvidence::new(config.build_artifact_hash.clone()),
                };
                let log = state::load_replacement_log(&config.durable_dir)?;
                (loaded, evidence, log, true)
            }
            None => {
                let spec = init.ok_or_else(|| {
                    SupervisorError::durable_state(
                        "no durable state found and no initial generation archive supplied",
                    )
                })?;
                let (record, digest) = archive::retain_archive(&config.durable_dir, &spec)?;
                let durable_state_ref = "cp-0001".to_string();
                let state = SupervisorState {
                    supervisor_id: config.supervisor_id.clone(),
                    current_generation: GenerationRef {
                        module_id: record.module_id.clone(),
                        generation: record.generation.clone(),
                    },
                    rollback_target: RollbackTarget {
                        module_id: record.module_id.clone(),
                        generation: record.generation.clone(),
                        archive_digest: digest.clone(),
                    },
                    durable_state_ref,
                    committed_replacement_id: None,
                    pending_replacement_id: None,
                    write_seq: 1,
                };
                let mut evidence = RuntimeEvidence::new(config.build_artifact_hash.clone());
                evidence.module_generations.push(ModuleGeneration {
                    module_id: record.module_id.clone(),
                    generation: record.generation.clone(),
                    tier: record.tier.clone(),
                    carrier: record.carrier.clone(),
                    state: GenerationState::Current,
                    tir_hash: record.tir_hash.clone(),
                });
                evidence.supervisor_events.push(SupervisorEvent {
                    event_id: "sup-0001".to_string(),
                    supervisor_id: config.supervisor_id.clone(),
                    event: SupervisorEventKind::GenerationArchiveRetained,
                    detail: format!(
                        "retained archive for generation {} with {} artifact(s)",
                        record.generation,
                        record.artifacts.len()
                    ),
                });
                state::write_state(&config.durable_dir, &state)?;
                state::write_evidence(&config.durable_dir, &evidence)?;
                (state, evidence, Vec::new(), false)
            }
        };

        let mut sup = Supervisor {
            config,
            policy,
            timing,
            tracker,
            clock,
            launcher,
            state,
            evidence,
            replacement_log,
            worker: None,
            probe_seq: 0,
            stopped: false,
        };

        if recovered {
            sup.recover_durable_state()?;
        }
        state::write_marker(&sup.config.durable_dir, std::process::id())?;
        Ok(sup)
    }

    fn recover_durable_state(&mut self) -> Result<()> {
        // Pending replacement left in flight by a supervisor crash: abort it,
        // keep the old generation as current (THEMIS-REVEVO-001 section 4.6).
        if let Some(pending) = state::load_pending(&self.config.durable_dir)? {
            self.evidence.replacement_events.push(ReplacementEvent {
                event_id: pending.replacement_id.clone(),
                module_id: pending.module_id.clone(),
                from_generation: pending.from_generation.clone(),
                to_generation: pending.to_generation.clone(),
                migration_id: Some(pending.migration_id.clone()),
                outcome: ReplacementOutcome::Aborted,
                rejection_code: None,
            });
            self.state.pending_replacement_id = None;
            self.state.write_seq += 1;
            state::write_state(&self.config.durable_dir, &self.state)?;
            state::remove_pending(&self.config.durable_dir)?;
            self.push_supervisor_event(
                SupervisorEventKind::FaultInjection,
                format!(
                    "supervisor restarted with pending replacement {} in flight; abort_keep_old_generation",
                    pending.replacement_id
                ),
            )?;
            self.push_supervisor_event(
                SupervisorEventKind::Recovery,
                format!(
                    "pending replacement {} discarded; generation {} kept as current",
                    pending.replacement_id, pending.from_generation
                ),
            )?;
        } else if self.state.pending_replacement_id.is_some() {
            // Covers the crash window where state.json carries the pending flag
            // but pending.json was never written, so pending can never stay stuck.
            let pending_id = self.state.pending_replacement_id.clone().unwrap();
            let current_module_id = self.state.current_generation.module_id.clone();
            self.evidence.replacement_events.push(ReplacementEvent {
                event_id: pending_id.clone(),
                module_id: current_module_id,
                from_generation: self.state.current_generation.generation.clone(),
                // pending.json absent -> no target known; current/from generation keeps the record schema-valid (spec leaves this field undefined for the missing-pending row)
                to_generation: self.state.current_generation.generation.clone(),
                migration_id: None,
                outcome: ReplacementOutcome::Aborted,
                rejection_code: None,
            });
            self.state.pending_replacement_id = None;
            self.state.write_seq += 1;
            state::write_state(&self.config.durable_dir, &self.state)?;
            self.push_supervisor_event(
                SupervisorEventKind::FaultInjection,
                format!(
                    "supervisor restarted with pending_replacement_id {} in durable state but no pending.json; abort_keep_old_generation",
                    pending_id
                ),
            )?;
            self.push_supervisor_event(
                SupervisorEventKind::Recovery,
                format!(
                    "pending replacement {} discarded; generation {} kept as current",
                    pending_id, self.state.current_generation.generation
                ),
            )?;
        }
        if state::marker_exists(&self.config.durable_dir) {
            self.push_supervisor_event(
                SupervisorEventKind::FaultInjection,
                "supervisor process terminated uncleanly before clean shutdown (SIGKILL); durable state read on restart".to_string(),
            )?;
            self.push_supervisor_event(
                SupervisorEventKind::Recovery,
                format!(
                    "recovered current_generation={} and rollback_target={} from durable state",
                    self.state.current_generation.generation, self.state.rollback_target.generation
                ),
            )?;
            self.push_supervisor_event(
                SupervisorEventKind::DurableStateRestored,
                format!(
                    "durable_state_ref={} verified readable",
                    self.state.durable_state_ref
                ),
            )?;
        }
        Ok(())
    }

    fn persist_evidence(&self) -> Result<()> {
        state::write_evidence(&self.config.durable_dir, &self.evidence)
    }

    fn push_supervisor_event(&mut self, kind: SupervisorEventKind, detail: String) -> Result<()> {
        let event_id = format!("sup-{:04}", self.evidence.supervisor_events.len() + 1);
        self.evidence.supervisor_events.push(SupervisorEvent {
            event_id,
            supervisor_id: self.config.supervisor_id.clone(),
            event: kind,
            detail,
        });
        self.persist_evidence()
    }

    pub fn state(&self) -> &SupervisorState {
        &self.state
    }

    pub fn evidence(&self) -> &RuntimeEvidence {
        &self.evidence
    }

    pub fn replacement_log(&self) -> &[CommittedMigration] {
        &self.replacement_log
    }

    pub fn policy(&self) -> &RestartPolicy {
        &self.policy
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped
    }

    pub fn worker_pid(&self) -> Option<u32> {
        self.worker.as_ref().map(|w| w.pid())
    }

    pub fn durable_dir(&self) -> &Path {
        &self.config.durable_dir
    }

    pub fn flush_evidence_out(&self) -> Result<()> {
        if let Some(path) = &self.config.evidence_out {
            state::write_atomic(path, self.evidence.to_json_text().as_bytes())?;
        }
        Ok(())
    }

    /// Retains an additional generation archive in the durable archive store.
    pub fn retain_generation(&mut self, spec: &ArchiveSpec) -> Result<HashRecord> {
        let (record, digest) = archive::retain_archive(&self.config.durable_dir, spec)?;
        let gen_state = if record.generation == self.state.current_generation.generation {
            GenerationState::Current
        } else {
            GenerationState::Old
        };
        self.upsert_generation(&record, gen_state);
        self.push_supervisor_event(
            SupervisorEventKind::GenerationArchiveRetained,
            format!(
                "retained archive for generation {} with {} artifact(s)",
                record.generation,
                record.artifacts.len()
            ),
        )?;
        Ok(digest)
    }

    fn upsert_generation(&mut self, record: &GenerationArchive, gen_state: GenerationState) {
        if let Some(existing) = self
            .evidence
            .module_generations
            .iter_mut()
            .find(|g| g.module_id == record.module_id && g.generation == record.generation)
        {
            existing.tier = record.tier.clone();
            existing.carrier = record.carrier.clone();
            existing.tir_hash = record.tir_hash.clone();
            if gen_state == GenerationState::Current || existing.state != GenerationState::Current {
                existing.state = gen_state;
            }
        } else {
            self.evidence.module_generations.push(ModuleGeneration {
                module_id: record.module_id.clone(),
                generation: record.generation.clone(),
                tier: record.tier.clone(),
                carrier: record.carrier.clone(),
                state: gen_state,
                tir_hash: record.tir_hash.clone(),
            });
        }
    }

    fn mark_generation_states(&mut self, new_current: &str) {
        for entry in self.evidence.module_generations.iter_mut() {
            if entry.generation == new_current {
                entry.state = GenerationState::Current;
            } else if entry.state == GenerationState::Current {
                entry.state = GenerationState::Old;
            }
        }
    }

    /// Spawns the worker for the generation named by durable metadata.
    pub fn start_worker(&mut self) -> Result<()> {
        let launch = WorkerLaunch {
            generation: self.state.current_generation.generation.clone(),
            checkpoint: self.state.durable_state_ref.clone(),
            durable_dir: self.config.durable_dir.clone(),
        };
        match self.launcher.spawn(&launch) {
            Ok(worker) => {
                self.worker = Some(worker);
                Ok(())
            }
            Err(e) => Err(SupervisorError::new(
                codes::REVO_ERR_WORKER_SPAWN,
                format!("cannot spawn worker process: {}", e),
            )),
        }
    }

    fn take_exited_worker(&mut self) -> Option<i32> {
        let exited = self.worker.as_mut().and_then(|w| w.try_exit());
        if exited.is_some() {
            self.worker = None;
        }
        exited
    }

    /// Sends one health probe and records a `health_probe` event. Returns
    /// `HealthStatus::Unreachable` when no response arrives within the probe
    /// timeout. A mismatched echo is rejected with `REVO-ERR-HEALTH-ECHO`.
    pub fn probe_health(&mut self) -> Result<HealthStatus> {
        self.probe_health_with_timeout(self.timing.probe_timeout_ms)
    }

    fn probe_health_with_timeout(&mut self, timeout_ms: u64) -> Result<HealthStatus> {
        self.probe_seq += 1;
        let target_generation = self.state.current_generation.generation.clone();
        let pid = self.worker.as_ref().map(|w| w.pid()).unwrap_or(0);
        let req = HealthRequest {
            supervisor_id: self.config.supervisor_id.clone(),
            probe_seq: self.probe_seq,
            target_process_id: pid as i64,
            target_generation: target_generation.clone(),
        };
        let line = match self.worker.as_mut() {
            Some(worker) => worker.request(&req.to_json().to_string_compact(), timeout_ms),
            None => None,
        };
        let Some(line) = line else {
            self.push_supervisor_event(
                SupervisorEventKind::HealthProbe,
                format!(
                    "probe_seq={} target_generation={} status=unreachable (no response within {}ms)",
                    self.probe_seq, target_generation, timeout_ms
                ),
            )?;
            return Ok(HealthStatus::Unreachable);
        };
        let resp = match parse_message(&line) {
            Ok(ProtocolMessage::HealthResponse(resp)) => resp,
            Ok(other) => {
                return Err(SupervisorError::protocol(format!(
                    "expected health_response, got {:?}",
                    other
                )))
            }
            Err(e) => return Err(e),
        };
        validate_health_echo(&req, &resp)?;
        let status = resp.status;
        self.push_supervisor_event(
            SupervisorEventKind::HealthProbe,
            format!(
                "probe_seq={} generation={} status={}",
                self.probe_seq,
                resp.generation,
                status.as_str()
            ),
        )?;
        Ok(status)
    }

    /// Probes the worker and applies the restart policy on failure.
    pub fn check_health(&mut self) -> Result<RecoveryOutcome> {
        if let Some(code) = self.take_exited_worker() {
            let _ = code;
            self.push_supervisor_event(
                SupervisorEventKind::FaultInjection,
                "worker process exited unexpectedly (process_exit)".to_string(),
            )?;
            return self.handle_failure(FailureCondition::ProcessExit);
        }
        let status = self.probe_health()?;
        match status {
            HealthStatus::Healthy | HealthStatus::Degraded => Ok(RecoveryOutcome::NoFailure),
            HealthStatus::Unhealthy => self.handle_failure(FailureCondition::Unhealthy),
            HealthStatus::Unreachable => self.handle_failure(FailureCondition::Unreachable),
        }
    }

    /// Fault injection: SIGKILL the worker process (`Child::kill`) and run
    /// the supervisor recovery path.
    pub fn inject_sigkill_worker(&mut self) -> Result<RecoveryOutcome> {
        if let Some(worker) = self.worker.as_mut() {
            worker.kill();
        }
        self.worker = None;
        self.push_supervisor_event(
            SupervisorEventKind::FaultInjection,
            "fault injected: SIGKILL worker process; process_exit observed".to_string(),
        )?;
        self.handle_failure(FailureCondition::ProcessExit)
    }

    /// Applies the bounded restart policy for a failure condition.
    pub fn handle_failure(&mut self, condition: FailureCondition) -> Result<RecoveryOutcome> {
        if self.stopped {
            return Err(SupervisorError::restart_policy(
                "supervisor is already stopped; no further restart permitted",
            ));
        }
        if !self.policy.restarts_on(condition) {
            let outcome = self.escalate(&format!(
                "failure condition {} is not in restart_on; escalation={}",
                condition.as_str(),
                self.policy.escalation.as_str()
            ))?;
            return Ok(outcome);
        }
        loop {
            let now = self.clock.now_ms();
            let Some(attempt) = self.tracker.next_attempt(now) else {
                let outcome = self.escalate(&format!(
                    "restart intensity exceeded: max_restarts={} in period_seconds={}; escalation={}",
                    self.policy.max_restarts,
                    self.policy.period_seconds,
                    self.policy.escalation.as_str()
                ))?;
                return Ok(outcome);
            };
            self.tracker.register_attempt(now);
            let delay = backoff_ms(
                attempt,
                self.timing.backoff_base_ms,
                self.timing.backoff_cap_ms,
            );
            if delay > 0 {
                thread::sleep(Duration::from_millis(delay));
            }
            if let Some(worker) = self.worker.as_mut() {
                worker.kill();
            }
            self.worker = None;
            if let Err(err) = self.start_worker() {
                self.push_supervisor_event(
                    SupervisorEventKind::Restart,
                    format!(
                        "restart attempt {} for generation {} failed to spawn worker: {}",
                        attempt, self.state.current_generation.generation, err.code
                    ),
                )?;
                continue;
            }
            self.push_supervisor_event(
                SupervisorEventKind::Restart,
                format!(
                    "restart attempt {} for generation {} after {}ms backoff",
                    attempt, self.state.current_generation.generation, delay
                ),
            )?;
            // Readiness: wait for the restarted worker to answer up to worker_start_timeout_ms before treating it as failed, so a slow-starting worker is not killed again (GATE-08 F4-1).
            // Retrying health probes could read a late stale echo (REVO-ERR-HEALTH-ECHO), which is why one readiness probe with the bounded start timeout is used.
            let status = self.probe_health_with_timeout(self.timing.worker_start_timeout_ms)?;
            match status {
                HealthStatus::Healthy | HealthStatus::Degraded => {
                    self.push_supervisor_event(
                        SupervisorEventKind::Recovery,
                        format!(
                            "worker restarted on generation {}; durable_state_ref {} intact",
                            self.state.current_generation.generation, self.state.durable_state_ref
                        ),
                    )?;
                    return Ok(RecoveryOutcome::Recovered { attempt });
                }
                HealthStatus::Unhealthy | HealthStatus::Unreachable => {
                    if let Some(worker) = self.worker.as_mut() {
                        worker.kill();
                    }
                    self.worker = None;
                    continue;
                }
            }
        }
    }

    fn escalate(&mut self, detail: &str) -> Result<RecoveryOutcome> {
        self.push_supervisor_event(SupervisorEventKind::Escalation, detail.to_string())?;
        self.stopped = true;
        match self.policy.escalation {
            Escalation::ParentSupervisor => Ok(RecoveryOutcome::Escalated {
                to: Escalation::ParentSupervisor,
            }),
            Escalation::FailClosedStop => Ok(RecoveryOutcome::FailClosedStop),
        }
    }

    fn next_replacement_id(&self) -> String {
        format!("repl-{:04}", self.evidence.replacement_events.len() + 1)
    }

    fn next_rollback_id(&self) -> String {
        format!("rb-{:04}", self.evidence.rollback_events.len() + 1)
    }

    fn record_replacement_event(
        &mut self,
        repl_id: String,
        from: &str,
        to: &str,
        migration_id: Option<String>,
        outcome: ReplacementOutcome,
        rejection_code: Option<String>,
    ) -> Result<()> {
        let module_id = self.state.current_generation.module_id.clone();
        self.evidence.replacement_events.push(ReplacementEvent {
            event_id: repl_id,
            module_id,
            from_generation: from.to_string(),
            to_generation: to.to_string(),
            migration_id,
            outcome,
            rejection_code,
        });
        self.persist_evidence()
    }

    fn archive_digest_of(&self, generation: &str) -> Result<HashRecord> {
        let path =
            archive::generation_dir(&self.config.durable_dir, generation).join("archive.json");
        let bytes = std::fs::read(&path).map_err(|e| {
            SupervisorError::archive(format!(
                "cannot read archive record for '{}': {}",
                generation, e
            ))
        })?;
        Ok(HashRecord::of_bytes(&bytes))
    }

    fn control_request(
        &mut self,
        req: &ControlRequest,
    ) -> Option<Result<crate::records::ControlResponse>> {
        let line = self.worker.as_mut()?.request(
            &req.to_json().to_string_compact(),
            self.timing.probe_timeout_ms,
        )?;
        match parse_message(&line) {
            Ok(ProtocolMessage::ControlResponse(resp)) => {
                if let Err(e) = validate_control_response(req, &resp) {
                    return Some(Err(e));
                }
                Some(Ok(resp))
            }
            Ok(_) => Some(Err(SupervisorError::protocol("expected control_response"))),
            Err(e) => Some(Err(e)),
        }
    }

    /// Requests a process-generation replacement from the current generation
    /// to `to_generation`, following THEMIS-REVEVO-001 section 3.3 and the
    /// durable-write rules of section 4.5.
    pub fn request_replace(
        &mut self,
        to_generation: &str,
        migration_id: &str,
        direction: &str,
        validated: bool,
    ) -> Result<ReplacementOutcome> {
        if !crate::records::is_valid_generation_id(to_generation) {
            return Err(SupervisorError::protocol(format!(
                "invalid target generation id '{}'",
                to_generation
            )));
        }
        let module_id = self.state.current_generation.module_id.clone();
        let from = self.state.current_generation.generation.clone();
        let repl_id = self.next_replacement_id();
        let mig = Some(migration_id.to_string());

        const DIRECTIONS: [&str; 3] = ["forward", "reverse", "irreversible"];
        if !DIRECTIONS.contains(&direction) || migration_id.trim().is_empty() {
            self.record_replacement_event(
                repl_id,
                &from,
                to_generation,
                mig,
                ReplacementOutcome::Aborted,
                Some(codes::REVO_ERR_MIGRATION.to_string()),
            )?;
            return Err(SupervisorError::new(
                codes::REVO_ERR_MIGRATION,
                format!(
                    "migration contract direction '{}' is outside the closed set forward|reverse|irreversible or migration_id is empty",
                    direction
                ),
            ));
        }

        // Validation before the durable pending write (section 3.1/3.2).
        if !validated {
            self.record_replacement_event(
                repl_id,
                &from,
                to_generation,
                mig,
                ReplacementOutcome::Aborted,
                Some(codes::REVO_ERR_MIGRATION_VALIDATION.to_string()),
            )?;
            return Err(SupervisorError::migration_validation(
                "migration validation did not pass; traffic must not shift",
            ));
        }

        // Two-generation bound (D-13): a third generation while `old` exists
        // fails closed with no purge-and-kill.
        let old_exists = self.state.rollback_target.generation != from;
        if old_exists
            && to_generation != from
            && to_generation != self.state.rollback_target.generation
        {
            self.record_replacement_event(
                repl_id.clone(),
                &from,
                to_generation,
                mig,
                ReplacementOutcome::RejectedThirdGeneration,
                Some(codes::BC_GEN_THIRD_LOAD.to_string()),
            )?;
            return Err(SupervisorError::new(
                codes::BC_GEN_THIRD_LOAD,
                format!(
                    "third generation '{}' rejected while old generation '{}' is still retained",
                    to_generation, self.state.rollback_target.generation
                ),
            ));
        }
        if to_generation == from {
            self.record_replacement_event(
                repl_id,
                &from,
                to_generation,
                mig,
                ReplacementOutcome::Aborted,
                Some(codes::REVO_ERR_MIGRATION.to_string()),
            )?;
            return Err(SupervisorError::new(
                codes::REVO_ERR_MIGRATION,
                "target generation equals current generation",
            ));
        }

        // Target generation archive must be retained and readable.
        match archive::check_archive(&self.config.durable_dir, to_generation, None) {
            ArchiveCheck::Ok(_) => {}
            ArchiveCheck::Missing(_) | ArchiveCheck::DigestMismatch(_) => {
                self.record_replacement_event(
                    repl_id,
                    &from,
                    to_generation,
                    mig,
                    ReplacementOutcome::Aborted,
                    Some(codes::REVO_ERR_ARCHIVE.to_string()),
                )?;
                return Err(SupervisorError::archive(format!(
                    "target generation '{}' has no valid retained archive",
                    to_generation
                )));
            }
        }

        // Durable pending metadata before any traffic shift.
        let pending = PendingReplacement {
            replacement_id: repl_id.clone(),
            module_id: module_id.clone(),
            from_generation: from.clone(),
            to_generation: to_generation.to_string(),
            migration_id: migration_id.to_string(),
            direction: direction.to_string(),
        };
        self.state.pending_replacement_id = Some(repl_id.clone());
        self.state.write_seq += 1;
        // Write pending.json before state.json: a crash between the two writes then
        // leaves the pending record visible to recovery, which aborts it.
        state::write_pending(&self.config.durable_dir, &pending)?;
        state::write_state(&self.config.durable_dir, &self.state)?;

        let req = ControlRequest {
            op: ControlOp::Replace,
            generation: to_generation.to_string(),
            contract: Some(MigrationContract {
                migration_id: migration_id.to_string(),
                direction: direction.to_string(),
                validated: true,
            }),
        };
        let outcome = self.control_request(&req);
        let committed = match &outcome {
            Some(Ok(resp)) => resp.ok && resp.generation == to_generation,
            _ => false,
        };
        if committed {
            let resp = match outcome {
                Some(Ok(resp)) => resp,
                _ => unreachable!(),
            };
            let old_digest = self.archive_digest_of(&from)?;
            self.replacement_log.push(CommittedMigration {
                replacement_id: repl_id.clone(),
                migration_id: migration_id.to_string(),
                direction: direction.to_string(),
                from_generation: from.clone(),
                to_generation: to_generation.to_string(),
            });
            state::write_replacement_log(&self.config.durable_dir, &self.replacement_log)?;
            self.state.current_generation = GenerationRef {
                module_id,
                generation: to_generation.to_string(),
            };
            self.state.rollback_target = RollbackTarget {
                module_id: self.state.current_generation.module_id.clone(),
                generation: from.clone(),
                archive_digest: old_digest,
            };
            if !resp.durable_state_checkpoint.is_empty() {
                self.state.durable_state_ref = resp.durable_state_checkpoint;
            }
            self.state.committed_replacement_id = Some(repl_id.clone());
            self.state.pending_replacement_id = None;
            self.state.write_seq += 1;
            state::write_state(&self.config.durable_dir, &self.state)?;
            state::remove_pending(&self.config.durable_dir)?;
            self.mark_generation_states(to_generation);
            self.record_replacement_event(
                repl_id,
                &from,
                to_generation,
                mig,
                ReplacementOutcome::Committed,
                None,
            )?;
            return Ok(ReplacementOutcome::Committed);
        }

        // Abort path: keep the old generation as current and clear pending.
        self.state.pending_replacement_id = None;
        self.state.write_seq += 1;
        state::write_state(&self.config.durable_dir, &self.state)?;
        state::remove_pending(&self.config.durable_dir)?;
        let rejection = match &outcome {
            Some(Ok(resp)) => resp.rejection_code.clone(),
            _ => None,
        };
        self.record_replacement_event(
            repl_id.clone(),
            &from,
            to_generation,
            mig,
            ReplacementOutcome::Aborted,
            rejection.clone(),
        )?;
        self.push_supervisor_event(
            SupervisorEventKind::FaultInjection,
            format!(
                "worker failed during pending replacement {}; abort_keep_old_generation",
                repl_id
            ),
        )?;
        self.push_supervisor_event(
            SupervisorEventKind::Recovery,
            format!(
                "pending replacement {} discarded; generation {} kept as current",
                repl_id, from
            ),
        )?;
        match &outcome {
            None => {
                self.worker = None;
                let _ = self.handle_failure(FailureCondition::ProcessExit)?;
            }
            Some(Ok(_)) => {}
            Some(Err(e)) => return Err(e.clone()),
        }
        Ok(ReplacementOutcome::Aborted)
    }

    /// Rolls back to the durable rollback target, verifying the retained
    /// archive and the documented rollback limitation first.
    pub fn request_rollback(&mut self, deployment: &DeploymentRecord) -> Result<RollbackResult> {
        if !deployment.rollback_limitation_documented {
            return Err(SupervisorError::deployment(
                "deployment record does not document the rollback limitation",
            ));
        }
        for effect in &deployment.external_side_effects {
            if effect.mechanism == "none" && effect.compensated {
                return Err(SupervisorError::deployment(format!(
                    "side effect '{}' declares mechanism none with compensated true",
                    effect.side_effect_id
                )));
            }
        }
        let current = self.state.current_generation.generation.clone();
        let module_id = self.state.current_generation.module_id.clone();
        let target = self.state.rollback_target.clone();
        let rb_id = self.next_rollback_id();

        // Irreversible migration: rollback must fail closed with no reverse
        // transform attempted or invented.
        let committed_entry = self
            .replacement_log
            .iter()
            .rev()
            .find(|e| e.to_generation == current)
            .cloned();
        if let Some(entry) = &committed_entry {
            if entry.direction == "irreversible" {
                self.evidence.rollback_events.push(RollbackEvent {
                    event_id: rb_id.clone(),
                    module_id: module_id.clone(),
                    from_generation: current.clone(),
                    to_generation: target.generation.clone(),
                    result: RollbackResult::FailedNotAvailable,
                    state_migration: StateMigration::IrreversibleNoReverse,
                });
                self.push_supervisor_event(
                    SupervisorEventKind::Recovery,
                    format!(
                        "rollback to {} failed closed: migration {} is irreversible and declares no reverse transform",
                        target.generation, entry.migration_id
                    ),
                )?;
                return Ok(RollbackResult::FailedNotAvailable);
            }
        }

        // Retained rollback artifact verification (`REVO-ERR-ARCHIVE`).
        match archive::check_archive(
            &self.config.durable_dir,
            &target.generation,
            Some(&target.archive_digest),
        ) {
            ArchiveCheck::Ok(_) => {}
            ArchiveCheck::Missing(_) => {
                self.evidence.rollback_events.push(RollbackEvent {
                    event_id: rb_id.clone(),
                    module_id: module_id.clone(),
                    from_generation: current.clone(),
                    to_generation: target.generation.clone(),
                    result: RollbackResult::FailedNotAvailable,
                    state_migration: StateMigration::None,
                });
                self.push_supervisor_event(
                    SupervisorEventKind::Recovery,
                    format!(
                        "rollback to {} failed closed: rollback target archive missing or unreadable",
                        target.generation
                    ),
                )?;
                return Err(SupervisorError::archive(format!(
                    "rollback target archive for '{}' is missing or unreadable",
                    target.generation
                )));
            }
            ArchiveCheck::DigestMismatch(_) => {
                self.evidence.rollback_events.push(RollbackEvent {
                    event_id: rb_id.clone(),
                    module_id: module_id.clone(),
                    from_generation: current.clone(),
                    to_generation: target.generation.clone(),
                    result: RollbackResult::FailedValidation,
                    state_migration: StateMigration::None,
                });
                self.push_supervisor_event(
                    SupervisorEventKind::Recovery,
                    format!(
                        "rollback to {} failed closed: rollback target archive digest mismatch",
                        target.generation
                    ),
                )?;
                return Err(SupervisorError::archive(format!(
                    "rollback target archive digest mismatch for '{}'",
                    target.generation
                )));
            }
        }

        let (migration_id, state_migration) = match &committed_entry {
            Some(entry) => (
                entry.migration_id.clone(),
                if entry.direction == "reverse" {
                    StateMigration::ReverseApplied
                } else {
                    StateMigration::None
                },
            ),
            None => ("mig.rollback".to_string(), StateMigration::None),
        };
        let req = ControlRequest {
            op: ControlOp::Rollback,
            generation: target.generation.clone(),
            contract: Some(MigrationContract {
                migration_id,
                direction: "reverse".to_string(),
                validated: true,
            }),
        };
        let outcome = self.control_request(&req);
        let confirmed =
            matches!(&outcome, Some(Ok(resp)) if resp.ok && resp.generation == target.generation);
        if !confirmed {
            self.evidence.rollback_events.push(RollbackEvent {
                event_id: rb_id,
                module_id,
                from_generation: current.clone(),
                to_generation: target.generation.clone(),
                result: RollbackResult::FailedValidation,
                state_migration: StateMigration::None,
            });
            self.push_supervisor_event(
                SupervisorEventKind::Recovery,
                format!(
                    "rollback to {} failed closed: worker did not confirm the generation switch",
                    target.generation
                ),
            )?;
            return Err(SupervisorError::protocol("worker did not confirm rollback"));
        }
        let resp = match outcome {
            Some(Ok(resp)) => resp,
            _ => unreachable!(),
        };
        let prev_digest = self
            .archive_digest_of(&current)
            .unwrap_or_else(|_| target.archive_digest.clone());
        self.state.current_generation = GenerationRef {
            module_id: self.state.current_generation.module_id.clone(),
            generation: target.generation.clone(),
        };
        self.state.rollback_target = RollbackTarget {
            module_id: self.state.current_generation.module_id.clone(),
            generation: current.clone(),
            archive_digest: prev_digest,
        };
        if !resp.durable_state_checkpoint.is_empty() {
            self.state.durable_state_ref = resp.durable_state_checkpoint;
        }
        self.state.write_seq += 1;
        state::write_state(&self.config.durable_dir, &self.state)?;
        self.mark_generation_states(&target.generation);
        self.evidence.rollback_events.push(RollbackEvent {
            event_id: rb_id,
            module_id,
            from_generation: current.clone(),
            to_generation: target.generation.clone(),
            result: RollbackResult::Succeeded,
            state_migration,
        });
        // Limitation recorded in evidence: rollback is not an undo of external
        // side effects, and the deployment record documents the compensating
        // mechanism for each uncompensated effect.
        let uncompensated: Vec<String> = deployment
            .external_side_effects
            .iter()
            .filter(|e| !e.compensated)
            .map(|e| e.side_effect_id.clone())
            .collect();
        let uncompensated_text = if uncompensated.is_empty() {
            "none declared uncompensated".to_string()
        } else {
            format!(
                "uncompensated side effects [{}] require their declared compensating action",
                uncompensated.join(", ")
            )
        };
        self.push_supervisor_event(
            SupervisorEventKind::Recovery,
            format!(
                "rollback to {} succeeded; process generation and durable state only, external side effects are NOT rolled back; deployment {} documents the limitation: {}; {}",
                target.generation, deployment.deployment_id, deployment.rollback_limitation, uncompensated_text
            ),
        )?;
        Ok(RollbackResult::Succeeded)
    }

    /// Graceful stop: asks the worker to shut down, removes the running
    /// marker and flushes the evidence record to `--evidence-out`.
    pub fn stop_gracefully(&mut self) -> Result<()> {
        if let Some(worker) = self.worker.as_mut() {
            let req = ControlRequest {
                op: ControlOp::Shutdown,
                generation: self.state.current_generation.generation.clone(),
                contract: None,
            };
            let _ = worker.request(
                &req.to_json().to_string_compact(),
                self.timing.probe_timeout_ms,
            );
            if !worker.wait_exit(self.timing.worker_start_timeout_ms) {
                worker.kill();
            }
        }
        self.worker = None;
        state::remove_marker(&self.config.durable_dir)?;
        self.persist_evidence()?;
        self.flush_evidence_out()?;
        Ok(())
    }

    /// Writes the current evidence to the durable dir and `--evidence-out`.
    pub fn flush(&self) -> Result<()> {
        self.persist_evidence()?;
        self.flush_evidence_out()
    }

    /// Convenience helper used by tests and tools to build an `ArchiveSpec`
    /// with the default ABI profile for a single bytecode artifact.
    pub fn simple_archive_spec(
        module_id: &str,
        generation: &str,
        tir_bytes: &[u8],
        payload_path: &Path,
    ) -> ArchiveSpec {
        ArchiveSpec {
            module_id: module_id.to_string(),
            generation: generation.to_string(),
            tier: "L4".to_string(),
            carrier: "bytecode".to_string(),
            tir_hash: HashRecord::of_bytes(tir_bytes),
            bytecode_version: Some("0.0.1".to_string()),
            abi_profile: AbiProfile::default_v1(),
            files: vec![crate::records::ArchiveFile {
                artifact_kind: crate::records::ArtifactKind::BytecodeContainer,
                path: payload_path.to_path_buf(),
            }],
            retained_for_rollback: true,
        }
    }
}

/// Keep `Json` import used when compiled without tests.
#[allow(dead_code)]
fn _json_anchor(_: &Json) {}

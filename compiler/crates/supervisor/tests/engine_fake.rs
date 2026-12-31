//! Engine unit-level tests driven by an in-process fake worker transport.
//! Covers protocol/health/restart policy, durable-state transitions,
//! replacement/rollback, fault recovery and deterministic evidence.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use themis_supervisor::error::codes;
use themis_supervisor::json::Json;
use themis_supervisor::policy::{Escalation, FailureCondition, RestartPolicy};
use themis_supervisor::protocol::{parse_message, ProtocolMessage};
use themis_supervisor::records::{
    AbiProfile, ArchiveFile, ArchiveSpec, ArtifactKind, ControlOp, ControlResponse,
    DeploymentRecord, GenerationRef, HashRecord, HealthResponse, HealthStatus, ReplacementOutcome,
    RollbackResult, RollbackTarget, RuntimeEvidence, SupervisorState,
};
use themis_supervisor::state as durable;
use themis_supervisor::supervisor::{
    Clock, ManualClock, RecoveryOutcome, Supervisor, SupervisorConfig, Timing,
};
use themis_supervisor::worker::{WorkerLaunch, WorkerLauncher, WorkerTransport};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn temp_dir(tag: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "themis-supervisor-engine-{}-{}-{}",
        tag,
        std::process::id(),
        n
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HealthMode {
    Healthy,
    Degraded,
    Unhealthy,
    NoResponse,
    WrongEcho,
    Exited,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReplaceMode {
    Ok,
    Fail,
    Crash,
}

struct FakeConfig {
    health_per_spawn: VecDeque<HealthMode>,
    default_health: HealthMode,
    replace: ReplaceMode,
    generation: String,
    checkpoint: String,
    observed: i64,
    last_heartbeat: i64,
    spawned: usize,
    launches: Vec<WorkerLaunch>,
    side_effect_file: Option<PathBuf>,
    exited: bool,
    rollback_generation: Option<String>,
}

struct Shared {
    cfg: RefCell<FakeConfig>,
}

struct FakeLauncher {
    shared: Rc<Shared>,
}

impl WorkerLauncher for FakeLauncher {
    fn spawn(&mut self, launch: &WorkerLaunch) -> std::io::Result<Box<dyn WorkerTransport>> {
        let mut cfg = self.shared.cfg.borrow_mut();
        cfg.spawned += 1;
        cfg.launches.push(launch.clone());
        cfg.generation = launch.generation.clone();
        cfg.checkpoint = launch.checkpoint.clone();
        cfg.exited = false;
        cfg.observed = 0;
        cfg.last_heartbeat = 0;
        drop(cfg);
        Ok(Box::new(FakeWorker {
            shared: self.shared.clone(),
        }))
    }
}

struct FakeWorker {
    shared: Rc<Shared>,
}

impl WorkerTransport for FakeWorker {
    fn pid(&self) -> u32 {
        4242
    }

    fn request(&mut self, line: &str, _timeout_ms: u64) -> Option<String> {
        let mut cfg = self.shared.cfg.borrow_mut();
        if cfg.exited {
            return None;
        }
        let msg = parse_message(line).ok()?;
        match msg {
            ProtocolMessage::HealthRequest(req) => {
                let mode = if cfg.health_per_spawn.is_empty() {
                    cfg.default_health
                } else {
                    cfg.health_per_spawn.pop_front().unwrap()
                };
                match mode {
                    HealthMode::NoResponse => None,
                    HealthMode::Exited => {
                        cfg.exited = true;
                        None
                    }
                    other => {
                        cfg.last_heartbeat += 1;
                        let status = match other {
                            HealthMode::Healthy => HealthStatus::Healthy,
                            HealthMode::Degraded => HealthStatus::Degraded,
                            HealthMode::Unhealthy => HealthStatus::Unhealthy,
                            _ => HealthStatus::Healthy,
                        };
                        let probe_seq = if other == HealthMode::WrongEcho {
                            req.probe_seq + 1
                        } else {
                            req.probe_seq
                        };
                        let resp = HealthResponse {
                            supervisor_id: req.supervisor_id,
                            probe_seq,
                            target_process_id: req.target_process_id,
                            generation: cfg.generation.clone(),
                            status,
                            last_heartbeat_seq: cfg.last_heartbeat,
                            durable_state_checkpoint: cfg.checkpoint.clone(),
                            observed_replacements: cfg.observed,
                            detail: None,
                        };
                        Some(resp.to_json().to_string_compact())
                    }
                }
            }
            ProtocolMessage::ControlRequest(req) => match req.op {
                ControlOp::Health | ControlOp::Status | ControlOp::Shutdown => {
                    let resp = ControlResponse {
                        op: req.op,
                        ok: true,
                        generation: cfg.generation.clone(),
                        durable_state_checkpoint: cfg.checkpoint.clone(),
                        observed_replacements: cfg.observed,
                        rejection_code: None,
                        detail: None,
                    };
                    Some(resp.to_json().to_string_compact())
                }
                ControlOp::Replace => match cfg.replace {
                    ReplaceMode::Crash => {
                        cfg.exited = true;
                        None
                    }
                    ReplaceMode::Fail => {
                        let resp = ControlResponse {
                            op: req.op,
                            ok: false,
                            generation: cfg.generation.clone(),
                            durable_state_checkpoint: cfg.checkpoint.clone(),
                            observed_replacements: cfg.observed,
                            rejection_code: Some(codes::REVO_ERR_MIGRATION_VALIDATION.to_string()),
                            detail: Some("rejected by fake worker".into()),
                        };
                        Some(resp.to_json().to_string_compact())
                    }
                    ReplaceMode::Ok => {
                        cfg.generation = req.generation.clone();
                        cfg.observed += 1;
                        cfg.checkpoint = format!("cp-{:04}", 1 + cfg.observed);
                        if let Some(path) = cfg.side_effect_file.clone() {
                            fs::write(
                                &path,
                                format!(
                                    "external side effect payment-capture-001 at {}; not reversed by rollback\n",
                                    cfg.generation
                                ),
                            )
                            .unwrap();
                        }
                        let resp = ControlResponse {
                            op: req.op,
                            ok: true,
                            generation: cfg.generation.clone(),
                            durable_state_checkpoint: cfg.checkpoint.clone(),
                            observed_replacements: cfg.observed,
                            rejection_code: None,
                            detail: None,
                        };
                        Some(resp.to_json().to_string_compact())
                    }
                },
                ControlOp::Rollback => {
                    cfg.generation = req.generation.clone();
                    cfg.rollback_generation = Some(req.generation.clone());
                    let resp = ControlResponse {
                        op: req.op,
                        ok: true,
                        generation: cfg.generation.clone(),
                        durable_state_checkpoint: cfg.checkpoint.clone(),
                        observed_replacements: cfg.observed,
                        rejection_code: None,
                        detail: None,
                    };
                    Some(resp.to_json().to_string_compact())
                }
            },
            _ => None,
        }
    }

    fn try_exit(&mut self) -> Option<i32> {
        let cfg = self.shared.cfg.borrow();
        if cfg.exited {
            Some(0)
        } else {
            None
        }
    }

    fn kill(&mut self) {
        self.shared.cfg.borrow_mut().exited = true;
    }

    fn wait_exit(&mut self, _timeout_ms: u64) -> bool {
        self.shared.cfg.borrow_mut().exited = true;
        true
    }
}

fn policy(max_restarts: i64, restart_on: Vec<FailureCondition>, esc: Escalation) -> RestartPolicy {
    RestartPolicy {
        policy_id: "restart-policy.v1".into(),
        policy_source: "engine tests".into(),
        max_restarts,
        period_seconds: 60,
        restart_on,
        escalation: esc,
    }
}

fn all_conditions() -> Vec<FailureCondition> {
    vec![
        FailureCondition::Unreachable,
        FailureCondition::Unhealthy,
        FailureCondition::ProcessExit,
    ]
}

fn fake_config(mode: HealthMode) -> Rc<Shared> {
    Rc::new(Shared {
        cfg: RefCell::new(FakeConfig {
            health_per_spawn: VecDeque::new(),
            default_health: mode,
            replace: ReplaceMode::Ok,
            generation: String::new(),
            checkpoint: String::new(),
            observed: 0,
            last_heartbeat: 0,
            spawned: 0,
            launches: Vec::new(),
            side_effect_file: None,
            exited: false,
            rollback_generation: None,
        }),
    })
}

fn make_spec(dir: &Path, generation: &str, payload: &[u8]) -> ArchiveSpec {
    let payload_path = dir.join(format!(
        "payload-{}.bin",
        generation.replace(['@', '.'], "_")
    ));
    fs::write(&payload_path, payload).unwrap();
    ArchiveSpec {
        module_id: "fixture.revevo.order".into(),
        generation: generation.into(),
        tier: "L4".into(),
        carrier: "bytecode".into(),
        tir_hash: HashRecord::of_bytes(generation.as_bytes()),
        bytecode_version: Some("0.0.1".into()),
        abi_profile: AbiProfile::default_v1(),
        files: vec![ArchiveFile {
            artifact_kind: ArtifactKind::BytecodeContainer,
            path: payload_path,
        }],
        retained_for_rollback: true,
    }
}

#[allow(dead_code)]
fn seed_state_store(dir: &Path, checkpoint: &str) {
    let store = durable::state_store_dir(dir);
    fs::create_dir_all(&store).unwrap();
    fs::write(store.join(checkpoint), b"generation=seed\n").unwrap();
}

fn config_for(dir: &Path) -> SupervisorConfig {
    SupervisorConfig {
        supervisor_id: "supervisor-01".into(),
        durable_dir: dir.to_path_buf(),
        build_artifact_hash: HashRecord::from_digest(
            "0000111122223333444455556666777788889999aaaabbbbccccddddeeeeffff",
        ),
        evidence_out: None,
    }
}

fn start(
    dir: &Path,
    health: Rc<Shared>,
    restart_policy: RestartPolicy,
    timing: Timing,
) -> Supervisor {
    let init = make_spec(dir, "fixture.revevo.order@g1", b"bytecode-v1");
    let launcher = FakeLauncher {
        shared: health.clone(),
    };
    let clock: Box<dyn Clock> = Box::new(ManualClock::new(1000));
    let mut sup = Supervisor::start(
        config_for(dir),
        restart_policy,
        timing,
        clock,
        Box::new(launcher),
        Some(init),
    )
    .unwrap();
    sup.start_worker().unwrap();
    sup
}

fn fresh_supervisor(
    tag: &str,
    health: HealthMode,
    max_restarts: i64,
) -> (PathBuf, Rc<Shared>, Supervisor) {
    let dir = temp_dir(tag);
    let rc = fake_config(health);
    let sup = start(
        &dir,
        rc.clone(),
        policy(max_restarts, all_conditions(), Escalation::FailClosedStop),
        Timing::fast(),
    );
    (dir, rc, sup)
}

fn deployment_fixture() -> DeploymentRecord {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../spec/runtime/fixtures/deployment-record.json");
    DeploymentRecord::parse_json(&fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn health_timeout_triggers_restart_and_recovers() {
    let dir = temp_dir("health-timeout");
    let rc = fake_config(HealthMode::NoResponse);
    {
        let mut cfg = rc.cfg.borrow_mut();
        cfg.health_per_spawn.push_back(HealthMode::NoResponse);
        cfg.health_per_spawn.push_back(HealthMode::Healthy);
        cfg.health_per_spawn.push_back(HealthMode::Healthy);
    }
    let mut sup = start(
        &dir,
        rc.clone(),
        policy(2, all_conditions(), Escalation::FailClosedStop),
        Timing::fast(),
    );
    let outcome = sup.check_health().unwrap();
    assert_eq!(outcome, RecoveryOutcome::Recovered { attempt: 1 });
    assert_eq!(rc.cfg.borrow().spawned, 2);
    let ev = sup.evidence();
    let kinds: Vec<&str> = ev
        .supervisor_events
        .iter()
        .map(|e| e.event.as_str())
        .collect();
    assert!(kinds.contains(&"health_probe"));
    assert!(kinds.contains(&"restart"));
    assert!(kinds.contains(&"recovery"));
    let probe_unreachable = ev
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "health_probe" && e.detail.contains("status=unreachable"));
    assert!(probe_unreachable);
    sup.stop_gracefully().unwrap();
}

#[test]
fn unhealthy_triggers_restart_and_recovers() {
    let dir = temp_dir("unhealthy");
    let rc = fake_config(HealthMode::Unhealthy);
    {
        let mut cfg = rc.cfg.borrow_mut();
        cfg.health_per_spawn.push_back(HealthMode::Unhealthy);
        cfg.health_per_spawn.push_back(HealthMode::Healthy);
    }
    let mut sup = start(
        &dir,
        rc.clone(),
        policy(2, all_conditions(), Escalation::FailClosedStop),
        Timing::fast(),
    );
    let outcome = sup.check_health().unwrap();
    assert_eq!(outcome, RecoveryOutcome::Recovered { attempt: 1 });
    assert!(sup
        .evidence()
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "health_probe" && e.detail.contains("status=unhealthy")));
    sup.stop_gracefully().unwrap();
}

#[test]
fn max_restarts_exhausted_fails_closed_with_evidence() {
    let dir = temp_dir("exhausted");
    let rc = fake_config(HealthMode::Unhealthy);
    let mut sup = start(
        &dir,
        rc.clone(),
        policy(2, all_conditions(), Escalation::FailClosedStop),
        Timing::fast(),
    );
    let outcome = sup.check_health().unwrap();
    assert_eq!(outcome, RecoveryOutcome::FailClosedStop);
    assert!(sup.is_stopped());
    assert_eq!(rc.cfg.borrow().spawned, 3); // initial + 2 restarts
    let escalation = sup
        .evidence()
        .supervisor_events
        .iter()
        .find(|e| e.event.as_str() == "escalation")
        .expect("escalation event");
    assert!(escalation.detail.contains("max_restarts=2"));
    assert!(escalation.detail.contains("fail_closed_stop"));
    let err = sup.handle_failure(FailureCondition::Unhealthy).unwrap_err();
    assert_eq!(err.code, codes::REVO_ERR_RESTART_POLICY);
    let _ = sup.stop_gracefully();
}

#[test]
fn parent_supervisor_escalation_stops_with_event() {
    let dir = temp_dir("escalate-parent");
    let rc = fake_config(HealthMode::Unhealthy);
    let mut sup = start(
        &dir,
        rc.clone(),
        policy(0, all_conditions(), Escalation::ParentSupervisor),
        Timing::fast(),
    );
    let outcome = sup.check_health().unwrap();
    assert_eq!(
        outcome,
        RecoveryOutcome::Escalated {
            to: Escalation::ParentSupervisor
        }
    );
    assert!(sup.is_stopped());
    assert_eq!(rc.cfg.borrow().spawned, 1);
    let _ = sup.stop_gracefully();
}

#[test]
fn failure_condition_not_in_restart_on_escalates_immediately() {
    let dir = temp_dir("not-in-restart-on");
    let rc = fake_config(HealthMode::NoResponse);
    let mut sup = start(
        &dir,
        rc.clone(),
        policy(
            3,
            vec![FailureCondition::Unhealthy],
            Escalation::FailClosedStop,
        ),
        Timing::fast(),
    );
    let outcome = sup.check_health().unwrap();
    assert_eq!(outcome, RecoveryOutcome::FailClosedStop);
    assert_eq!(rc.cfg.borrow().spawned, 1);
    let esc = sup
        .evidence()
        .supervisor_events
        .iter()
        .find(|e| e.event.as_str() == "escalation")
        .unwrap();
    assert!(esc.detail.contains("not in restart_on"));
    let _ = sup.stop_gracefully();
}

#[test]
fn restart_uses_generation_from_durable_state() {
    let (dir, rc, mut sup) = fresh_supervisor("restart-durable", HealthMode::Healthy, 2);
    let _ = dir;
    let spec2 = make_spec(
        &sup.durable_dir().to_path_buf(),
        "fixture.revevo.order@g2",
        b"bytecode-v2",
    );
    sup.retain_generation(&spec2).unwrap();
    assert_eq!(
        sup.request_replace(
            "fixture.revevo.order@g2",
            "mig.order.g1-g2",
            "forward",
            true
        )
        .unwrap(),
        ReplacementOutcome::Committed
    );
    let outcome = sup.inject_sigkill_worker().unwrap();
    assert_eq!(outcome, RecoveryOutcome::Recovered { attempt: 1 });
    let last = rc.cfg.borrow().launches.last().cloned().unwrap();
    assert_eq!(last.generation, "fixture.revevo.order@g2");
    assert_eq!(last.checkpoint, "cp-0002");
    assert_eq!(
        sup.state().current_generation.generation,
        "fixture.revevo.order@g2"
    );
    sup.stop_gracefully().unwrap();
}

#[test]
fn sigkill_worker_recovers_with_durable_state_intact() {
    let (_dir, rc, mut sup) = fresh_supervisor("sigkill-worker", HealthMode::Healthy, 2);
    let before = sup.state().clone();
    assert_eq!(sup.check_health().unwrap(), RecoveryOutcome::NoFailure);
    let outcome = sup.inject_sigkill_worker().unwrap();
    assert_eq!(outcome, RecoveryOutcome::Recovered { attempt: 1 });
    assert_eq!(sup.state(), &before);
    assert_eq!(rc.cfg.borrow().spawned, 2);
    let ev = sup.evidence();
    assert!(ev
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "fault_injection" && e.detail.contains("SIGKILL")));
    assert!(ev
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "recovery" && e.detail.contains("intact")));
    sup.stop_gracefully().unwrap();
}

#[test]
fn backoff_is_bounded_across_attempts() {
    let dir = temp_dir("backoff");
    let rc = fake_config(HealthMode::Unhealthy);
    let timing = Timing {
        probe_timeout_ms: 50,
        probe_interval_ms: 0,
        worker_start_timeout_ms: 100,
        backoff_base_ms: 10,
        backoff_cap_ms: 30,
    };
    let mut sup = start(
        &dir,
        rc.clone(),
        policy(3, all_conditions(), Escalation::FailClosedStop),
        timing,
    );
    let outcome = sup.check_health().unwrap();
    assert_eq!(outcome, RecoveryOutcome::FailClosedStop);
    let restarts: Vec<String> = sup
        .evidence()
        .supervisor_events
        .iter()
        .filter(|e| e.event.as_str() == "restart")
        .map(|e| e.detail.clone())
        .collect();
    assert_eq!(restarts.len(), 3);
    assert!(restarts[0].contains("attempt 1") && restarts[0].contains("after 10ms"));
    assert!(restarts[1].contains("attempt 2") && restarts[1].contains("after 20ms"));
    assert!(restarts[2].contains("attempt 3") && restarts[2].contains("after 30ms"));
    let _ = sup.stop_gracefully();
}

#[test]
fn replace_commit_writes_durable_pending_then_commits() {
    let (dir, _rc, mut sup) = fresh_supervisor("replace-commit", HealthMode::Healthy, 2);
    let spec2 = make_spec(&dir, "fixture.revevo.order@g2", b"bytecode-v2");
    let g2_digest = sup.retain_generation(&spec2).unwrap();
    let before_seq = sup.state().write_seq;
    let outcome = sup
        .request_replace(
            "fixture.revevo.order@g2",
            "mig.order.g1-g2",
            "forward",
            true,
        )
        .unwrap();
    assert_eq!(outcome, ReplacementOutcome::Committed);
    assert_eq!(sup.state().write_seq, before_seq + 2);
    assert_eq!(
        sup.state().current_generation.generation,
        "fixture.revevo.order@g2"
    );
    assert_eq!(
        sup.state().rollback_target.generation,
        "fixture.revevo.order@g1"
    );
    assert!(sup.state().pending_replacement_id.is_none());
    assert_eq!(
        sup.state().committed_replacement_id.as_deref(),
        Some("repl-0001")
    );
    assert_eq!(sup.state().durable_state_ref, "cp-0002");
    assert!(durable::load_pending(&dir).unwrap().is_none());
    assert_eq!(sup.replacement_log().len(), 1);
    assert_eq!(sup.replacement_log()[0].replacement_id, "repl-0001");
    let ev = sup.evidence();
    assert_eq!(ev.replacement_events.len(), 1);
    assert_eq!(ev.replacement_events[0].outcome.as_str(), "committed");
    assert!(ev.replacement_events[0].rejection_code.is_none());
    let g1 = ev
        .module_generations
        .iter()
        .find(|g| g.generation == "fixture.revevo.order@g1")
        .unwrap();
    let g2 = ev
        .module_generations
        .iter()
        .find(|g| g.generation == "fixture.revevo.order@g2")
        .unwrap();
    assert_eq!(g1.state.as_str(), "old");
    assert_eq!(g2.state.as_str(), "current");
    let _ = g2_digest;
    // Rollback target archive digest equals the g1 archive record digest.
    let expected_g1 = {
        let bytes = fs::read(
            themis_supervisor::archive::generation_dir(&dir, "fixture.revevo.order@g1")
                .join("archive.json"),
        )
        .unwrap();
        HashRecord::of_bytes(&bytes)
    };
    assert_eq!(sup.state().rollback_target.archive_digest, expected_g1);
    sup.stop_gracefully().unwrap();
}

#[test]
fn invalid_migration_validation_aborts_before_pending_write() {
    let (dir, _rc, mut sup) = fresh_supervisor("invalid-migration", HealthMode::Healthy, 2);
    let spec2 = make_spec(&dir, "fixture.revevo.order@g2", b"bytecode-v2");
    sup.retain_generation(&spec2).unwrap();
    let before = sup.state().clone();
    let err = sup
        .request_replace(
            "fixture.revevo.order@g2",
            "mig.order.g1-g2",
            "forward",
            false,
        )
        .unwrap_err();
    assert_eq!(err.code, codes::REVO_ERR_MIGRATION_VALIDATION);
    assert_eq!(sup.state(), &before);
    assert!(durable::load_pending(&dir).unwrap().is_none());
    let ev = sup.evidence();
    assert_eq!(ev.replacement_events.len(), 1);
    assert_eq!(ev.replacement_events[0].outcome.as_str(), "aborted");
    assert_eq!(
        ev.replacement_events[0].rejection_code.as_deref(),
        Some(codes::REVO_ERR_MIGRATION_VALIDATION)
    );
    sup.stop_gracefully().unwrap();
}

#[test]
fn third_generation_rejected_while_old_is_retained() {
    let (dir, _rc, mut sup) = fresh_supervisor("third-gen", HealthMode::Healthy, 2);
    let spec2 = make_spec(&dir, "fixture.revevo.order@g2", b"bytecode-v2");
    let spec3 = make_spec(&dir, "fixture.revevo.order@g3", b"bytecode-v3");
    sup.retain_generation(&spec2).unwrap();
    sup.retain_generation(&spec3).unwrap();
    sup.request_replace(
        "fixture.revevo.order@g2",
        "mig.order.g1-g2",
        "forward",
        true,
    )
    .unwrap();
    let err = sup
        .request_replace(
            "fixture.revevo.order@g3",
            "mig.order.g2-g3",
            "forward",
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, codes::BC_GEN_THIRD_LOAD);
    assert_eq!(
        sup.state().current_generation.generation,
        "fixture.revevo.order@g2"
    );
    assert_eq!(
        sup.state().rollback_target.generation,
        "fixture.revevo.order@g1"
    );
    let ev = sup.evidence();
    let last = ev.replacement_events.last().unwrap();
    assert_eq!(last.outcome.as_str(), "rejected_third_generation");
    assert_eq!(
        last.rejection_code.as_deref(),
        Some(codes::BC_GEN_THIRD_LOAD)
    );
    sup.stop_gracefully().unwrap();
}

#[test]
fn replace_to_missing_archive_fails_closed_with_revo_err_archive() {
    let (_dir, _rc, mut sup) = fresh_supervisor("missing-archive", HealthMode::Healthy, 2);
    let before = sup.state().clone();
    let err = sup
        .request_replace(
            "fixture.revevo.order@g9",
            "mig.order.g1-g9",
            "forward",
            true,
        )
        .unwrap_err();
    assert_eq!(err.code, codes::REVO_ERR_ARCHIVE);
    assert_eq!(sup.state(), &before);
    let last = sup.evidence().replacement_events.last().unwrap();
    assert_eq!(last.outcome.as_str(), "aborted");
    assert_eq!(
        last.rejection_code.as_deref(),
        Some(codes::REVO_ERR_ARCHIVE)
    );
    sup.stop_gracefully().unwrap();
}

#[test]
fn worker_crash_during_pending_replacement_aborts_and_keeps_old_generation() {
    let (dir, rc, mut sup) = fresh_supervisor("pending-crash", HealthMode::Healthy, 2);
    let spec2 = make_spec(&dir, "fixture.revevo.order@g2", b"bytecode-v2");
    sup.retain_generation(&spec2).unwrap();
    rc.cfg.borrow_mut().replace = ReplaceMode::Crash;
    let outcome = sup
        .request_replace(
            "fixture.revevo.order@g2",
            "mig.order.g1-g2",
            "forward",
            true,
        )
        .unwrap();
    assert_eq!(outcome, ReplacementOutcome::Aborted);
    assert_eq!(
        sup.state().current_generation.generation,
        "fixture.revevo.order@g1"
    );
    assert_eq!(
        sup.state().rollback_target.generation,
        "fixture.revevo.order@g1"
    );
    assert!(sup.state().pending_replacement_id.is_none());
    assert!(durable::load_pending(&dir).unwrap().is_none());
    let ev = sup.evidence();
    assert_eq!(ev.replacement_events.len(), 1);
    assert_eq!(ev.replacement_events[0].outcome.as_str(), "aborted");
    assert!(ev
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "fault_injection"
            && e.detail.contains("abort_keep_old_generation")));
    assert!(ev
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "recovery" && e.detail.contains("kept as current")));
    // Worker was restarted on the old generation by the restart policy.
    assert_eq!(rc.cfg.borrow().spawned, 2);
    assert_eq!(
        rc.cfg.borrow().launches.last().unwrap().generation,
        "fixture.revevo.order@g1"
    );
    sup.stop_gracefully().unwrap();
}

#[test]
fn worker_failure_response_aborts_pending_without_restart() {
    let (dir, rc, mut sup) = fresh_supervisor("pending-fail-response", HealthMode::Healthy, 2);
    let spec2 = make_spec(&dir, "fixture.revevo.order@g2", b"bytecode-v2");
    sup.retain_generation(&spec2).unwrap();
    rc.cfg.borrow_mut().replace = ReplaceMode::Fail;
    let outcome = sup
        .request_replace(
            "fixture.revevo.order@g2",
            "mig.order.g1-g2",
            "forward",
            true,
        )
        .unwrap();
    assert_eq!(outcome, ReplacementOutcome::Aborted);
    assert_eq!(
        sup.state().current_generation.generation,
        "fixture.revevo.order@g1"
    );
    assert_eq!(rc.cfg.borrow().spawned, 1);
    let last = sup.evidence().replacement_events.last().unwrap();
    assert_eq!(last.outcome.as_str(), "aborted");
    assert_eq!(
        last.rejection_code.as_deref(),
        Some(codes::REVO_ERR_MIGRATION_VALIDATION)
    );
    sup.stop_gracefully().unwrap();
}

#[test]
fn supervisor_restart_aborts_pending_replacement_from_durable_state() {
    let dir = temp_dir("supervisor-pending-recovery");
    let rc = fake_config(HealthMode::Healthy);
    let sup = start(
        &dir,
        rc.clone(),
        policy(2, all_conditions(), Escalation::FailClosedStop),
        Timing::fast(),
    );
    let _spec2 = make_spec(&dir, "fixture.revevo.order@g2", b"bytecode-v2");
    drop(sup);
    seed_state_store(&dir, "cp-0001");
    // Simulate a supervisor killed after the durable pending write: pending
    // metadata and state.pending_replacement_id are on disk, marker present.
    let mut state = durable::load_state(&dir).unwrap().unwrap();
    state.pending_replacement_id = Some("repl-0001".into());
    state.write_seq += 1;
    durable::write_state(&dir, &state).unwrap();
    durable::write_pending(
        &dir,
        &themis_supervisor::state::PendingReplacement {
            replacement_id: "repl-0001".into(),
            module_id: "fixture.revevo.order".into(),
            from_generation: "fixture.revevo.order@g1".into(),
            to_generation: "fixture.revevo.order@g2".into(),
            migration_id: "mig.order.g1-g2".into(),
            direction: "forward".into(),
        },
    )
    .unwrap();
    let launcher = FakeLauncher { shared: rc.clone() };
    let mut recovered = Supervisor::start(
        config_for(&dir),
        policy(2, all_conditions(), Escalation::FailClosedStop),
        Timing::fast(),
        Box::new(ManualClock::new(2000)),
        Box::new(launcher),
        None,
    )
    .unwrap();
    assert_eq!(
        recovered.state().current_generation.generation,
        "fixture.revevo.order@g1"
    );
    assert!(recovered.state().pending_replacement_id.is_none());
    assert!(durable::load_pending(&dir).unwrap().is_none());
    let ev = recovered.evidence();
    let last_rep = ev.replacement_events.last().unwrap();
    assert_eq!(last_rep.event_id, "repl-0001");
    assert_eq!(last_rep.outcome.as_str(), "aborted");
    let kinds: Vec<&str> = ev
        .supervisor_events
        .iter()
        .map(|e| e.event.as_str())
        .collect();
    assert!(kinds.contains(&"fault_injection"));
    assert!(kinds.contains(&"recovery"));
    assert!(kinds.contains(&"durable_state_restored"));
    assert!(ev
        .supervisor_events
        .iter()
        .any(|e| e.detail.contains("abort_keep_old_generation")));
    recovered.start_worker().unwrap();
    recovered.stop_gracefully().unwrap();
}

#[test]
fn rollback_succeeds_and_external_side_effect_is_not_undone() {
    let (dir, _rc, mut sup) = fresh_supervisor("rollback-limitation", HealthMode::Healthy, 2);
    let side_effect = dir.join("external-side-effect.flag");
    // Write the external side effect marker as if the worker produced it
    // during the replacement commit.
    let spec2 = make_spec(&dir, "fixture.revevo.order@g2", b"bytecode-v2");
    sup.retain_generation(&spec2).unwrap();
    sup.request_replace(
        "fixture.revevo.order@g2",
        "mig.order.g1-g2",
        "forward",
        true,
    )
    .unwrap();
    fs::write(&side_effect, b"payment-capture-001\n").unwrap();
    let dep = deployment_fixture();
    let result = sup.request_rollback(&dep).unwrap();
    assert_eq!(result, RollbackResult::Succeeded);
    // The process generation rolled back, the external side effect did not.
    assert_eq!(
        sup.state().current_generation.generation,
        "fixture.revevo.order@g1"
    );
    assert_eq!(
        sup.state().rollback_target.generation,
        "fixture.revevo.order@g2"
    );
    assert_eq!(fs::read(&side_effect).unwrap(), b"payment-capture-001\n");
    let ev = sup.evidence();
    let rb = ev.rollback_events.last().unwrap();
    assert_eq!(rb.result.as_str(), "succeeded");
    assert_eq!(rb.state_migration.as_str(), "none");
    let recovery = ev
        .supervisor_events
        .iter()
        .rev()
        .find(|e| e.event.as_str() == "recovery")
        .unwrap();
    assert!(recovery.detail.contains("NOT rolled back"));
    assert!(recovery.detail.contains("payment-capture-001"));
    assert!(recovery.detail.contains(&dep.rollback_limitation));
    sup.stop_gracefully().unwrap();
}

#[test]
fn rollback_fails_closed_when_limitation_not_documented() {
    let (dir, _rc, mut sup) = fresh_supervisor("rollback-undocumented", HealthMode::Healthy, 2);
    let spec2 = make_spec(&dir, "fixture.revevo.order@g2", b"bytecode-v2");
    sup.retain_generation(&spec2).unwrap();
    sup.request_replace(
        "fixture.revevo.order@g2",
        "mig.order.g1-g2",
        "forward",
        true,
    )
    .unwrap();
    let mut dep = deployment_fixture();
    dep.rollback_limitation_documented = false;
    let err = sup.request_rollback(&dep).unwrap_err();
    assert_eq!(err.code, codes::REVO_ERR_DEPLOYMENT);
    assert_eq!(
        sup.state().current_generation.generation,
        "fixture.revevo.order@g2"
    );
    assert!(sup.evidence().rollback_events.is_empty());
    sup.stop_gracefully().unwrap();
}

#[test]
fn irreversible_migration_rollback_fails_not_available() {
    let (dir, rc, mut sup) = fresh_supervisor("rollback-irreversible", HealthMode::Healthy, 2);
    let spec2 = make_spec(&dir, "fixture.revevo.order@g2", b"bytecode-v2");
    sup.retain_generation(&spec2).unwrap();
    sup.request_replace(
        "fixture.revevo.order@g2",
        "mig.order.g1-g2",
        "irreversible",
        true,
    )
    .unwrap();
    let dep = deployment_fixture();
    let result = sup.request_rollback(&dep).unwrap();
    assert_eq!(result, RollbackResult::FailedNotAvailable);
    assert_eq!(
        sup.state().current_generation.generation,
        "fixture.revevo.order@g2"
    );
    let rb = sup.evidence().rollback_events.last().unwrap().clone();
    assert_eq!(rb.result.as_str(), "failed_not_available");
    assert_eq!(rb.state_migration.as_str(), "irreversible_no_reverse");
    assert!(rc.cfg.borrow().rollback_generation.is_none());
    sup.stop_gracefully().unwrap();
}

#[test]
fn rollback_fails_closed_on_tampered_rollback_archive() {
    let (dir, _rc, mut sup) = fresh_supervisor("rollback-tamper", HealthMode::Healthy, 2);
    let spec2 = make_spec(&dir, "fixture.revevo.order@g2", b"bytecode-v2");
    sup.retain_generation(&spec2).unwrap();
    sup.request_replace(
        "fixture.revevo.order@g2",
        "mig.order.g1-g2",
        "forward",
        true,
    )
    .unwrap();
    let record_path = themis_supervisor::archive::generation_dir(&dir, "fixture.revevo.order@g1")
        .join("archive.json");
    let mut bytes = fs::read(&record_path).unwrap();
    bytes.push(b' ');
    fs::write(&record_path, bytes).unwrap();
    let dep = deployment_fixture();
    let err = sup.request_rollback(&dep).unwrap_err();
    assert_eq!(err.code, codes::REVO_ERR_ARCHIVE);
    assert_eq!(
        sup.state().current_generation.generation,
        "fixture.revevo.order@g2"
    );
    let rb = sup.evidence().rollback_events.last().unwrap().clone();
    assert_eq!(rb.result.as_str(), "failed_validation");
    assert_eq!(rb.state_migration.as_str(), "none");
    sup.stop_gracefully().unwrap();
}

#[test]
fn rollback_fails_closed_when_archive_missing() {
    let (dir, _rc, mut sup) = fresh_supervisor("rollback-missing", HealthMode::Healthy, 2);
    let spec2 = make_spec(&dir, "fixture.revevo.order@g2", b"bytecode-v2");
    sup.retain_generation(&spec2).unwrap();
    sup.request_replace(
        "fixture.revevo.order@g2",
        "mig.order.g1-g2",
        "forward",
        true,
    )
    .unwrap();
    fs::remove_dir_all(themis_supervisor::archive::generation_dir(
        &dir,
        "fixture.revevo.order@g1",
    ))
    .unwrap();
    let dep = deployment_fixture();
    let err = sup.request_rollback(&dep).unwrap_err();
    assert_eq!(err.code, codes::REVO_ERR_ARCHIVE);
    let rb = sup.evidence().rollback_events.last().unwrap().clone();
    assert_eq!(rb.result.as_str(), "failed_not_available");
    sup.stop_gracefully().unwrap();
}

#[test]
fn health_echo_mismatch_is_rejected_with_revo_err_health_echo() {
    let dir = temp_dir("echo-mismatch");
    let rc = fake_config(HealthMode::WrongEcho);
    let mut sup = start(
        &dir,
        rc.clone(),
        policy(2, all_conditions(), Escalation::FailClosedStop),
        Timing::fast(),
    );
    let err = sup.check_health().unwrap_err();
    assert_eq!(err.code, codes::REVO_ERR_HEALTH_ECHO);
    let _ = sup.stop_gracefully();
}

#[test]
fn durable_state_store_missing_fails_recovery() {
    let dir = temp_dir("store-missing");
    let rc = fake_config(HealthMode::Healthy);
    let mut sup = start(
        &dir,
        rc.clone(),
        policy(2, all_conditions(), Escalation::FailClosedStop),
        Timing::fast(),
    );
    sup.stop_gracefully().unwrap();
    seed_state_store(&dir, "cp-0001");
    fs::remove_dir_all(durable::state_store_dir(&dir)).unwrap();
    let launcher = FakeLauncher { shared: rc.clone() };
    let err = Supervisor::start(
        config_for(&dir),
        policy(2, all_conditions(), Escalation::FailClosedStop),
        Timing::fast(),
        Box::new(ManualClock::new(3000)),
        Box::new(launcher),
        None,
    )
    .unwrap_err();
    assert_eq!(err.code, codes::REVO_ERR_DURABLE_STATE);
}

#[test]
fn evidence_record_is_valid_and_deterministic_across_runs() {
    let run = |tag: &str| -> String {
        let (dir, _rc, mut sup) = fresh_supervisor(tag, HealthMode::Healthy, 2);
        sup.check_health().unwrap();
        let spec2 = make_spec(&dir, "fixture.revevo.order@g2", b"bytecode-v2");
        sup.retain_generation(&spec2).unwrap();
        sup.request_replace(
            "fixture.revevo.order@g2",
            "mig.order.g1-g2",
            "forward",
            true,
        )
        .unwrap();
        let dep = deployment_fixture();
        sup.request_rollback(&dep).unwrap();
        sup.check_health().unwrap();
        sup.stop_gracefully().unwrap();
        let ev = sup.evidence().clone();
        let text = ev.to_json_text();
        // Roundtrips through the published record shape check.
        let parsed = Json::parse(&text).unwrap();
        let back = RuntimeEvidence::from_json(&parsed).unwrap();
        assert_eq!(back, ev);
        assert_eq!(
            parsed.get("record_kind").unwrap().as_str(),
            Some("themis.runtime_evidence.v1")
        );
        assert_eq!(
            parsed.get("runtime_evidence_version").unwrap().as_str(),
            Some("0.0.1")
        );
        assert_eq!(parsed.get("evidence_class").unwrap().as_str(), Some("test"));
        text
    };
    let first = run("determinism-1");
    let second = run("determinism-2");
    assert_eq!(first, second);
}

#[test]
fn durable_state_from_disk_matches_evidence_after_sequence() {
    let (dir, _rc, mut sup) = fresh_supervisor("disk-state", HealthMode::Healthy, 2);
    let spec2 = make_spec(&dir, "fixture.revevo.order@g2", b"bytecode-v2");
    sup.retain_generation(&spec2).unwrap();
    sup.request_replace(
        "fixture.revevo.order@g2",
        "mig.order.g1-g2",
        "forward",
        true,
    )
    .unwrap();
    sup.stop_gracefully().unwrap();
    let loaded = durable::load_state(&dir).unwrap().unwrap();
    assert_eq!(loaded, *sup.state());
    assert_eq!(
        loaded.current_generation.generation,
        "fixture.revevo.order@g2"
    );
    assert_eq!(loaded.rollback_target.generation, "fixture.revevo.order@g1");
    let archive = fs::read(
        themis_supervisor::archive::generation_dir(&dir, "fixture.revevo.order@g1")
            .join("archive.json"),
    )
    .unwrap();
    assert_eq!(
        loaded.rollback_target.archive_digest.digest,
        themis_supervisor::sha256::sha256_hex(&archive)
    );
    let _ = GenerationRef {
        module_id: "x".into(),
        generation: "x@g1".into(),
    };
    let _ = RollbackTarget {
        module_id: "x".into(),
        generation: "x@g1".into(),
        archive_digest: HashRecord::of_bytes(b"x"),
    };
    let _ = SupervisorState::from_json(&loaded.to_json()).unwrap();
}

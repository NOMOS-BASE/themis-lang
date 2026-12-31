//! Integration tests using real child processes (std::process) and SIGKILL
//! (`Child::kill`) for the external supervisor and its stub worker.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use themis_supervisor::error::codes;
use themis_supervisor::json::Json;
use themis_supervisor::policy::{Escalation, FailureCondition, RestartPolicy};
use themis_supervisor::records::{
    AbiProfile, ArchiveFile, ArchiveSpec, ArtifactKind, DeploymentRecord, HashRecord,
    ReplacementOutcome, RollbackResult, RuntimeEvidence,
};
use themis_supervisor::state as durable;
use themis_supervisor::supervisor::{
    ManualClock, RecoveryOutcome, Supervisor, SupervisorConfig, SystemClock, Timing,
};
use themis_supervisor::worker::ProcessLauncher;
use themis_supervisor::Clock;

const STUB_BIN: &str = env!("CARGO_BIN_EXE_themis-supervisor-stub");
const SUP_BIN: &str = env!("CARGO_BIN_EXE_themis-supervisor");

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn temp_dir(tag: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "themis-supervisor-int-{}-{}-{}",
        tag,
        std::process::id(),
        n
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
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

fn config_for(dir: &Path, evidence_out: Option<PathBuf>) -> SupervisorConfig {
    SupervisorConfig {
        supervisor_id: "supervisor-01".into(),
        durable_dir: dir.to_path_buf(),
        build_artifact_hash: HashRecord::from_digest(
            "0000111122223333444455556666777788889999aaaabbbbccccddddeeeeffff",
        ),
        evidence_out,
    }
}

fn policy(max_restarts: i64, esc: Escalation) -> RestartPolicy {
    RestartPolicy {
        policy_id: "restart-policy.v1".into(),
        policy_source: "integration tests".into(),
        max_restarts,
        period_seconds: 60,
        restart_on: vec![
            FailureCondition::Unreachable,
            FailureCondition::Unhealthy,
            FailureCondition::ProcessExit,
        ],
        escalation: esc,
    }
}

fn worker_args(dir: &Path, extra: &str) -> Vec<String> {
    format!(
        "--module-id fixture.revevo.order --state-store-dir {} --generation {{generation}} --checkpoint {{checkpoint}} {}",
        dir.join("state-store").display(),
        extra
    )
    .split_whitespace()
    .map(str::to_string)
    .collect()
}

fn timing() -> Timing {
    Timing {
        probe_timeout_ms: 400,
        worker_start_timeout_ms: 2000,
        backoff_base_ms: 0,
        backoff_cap_ms: 0,
    }
}

fn deployment_fixture() -> DeploymentRecord {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../spec/runtime/fixtures/deployment-record.json");
    DeploymentRecord::parse_json(&fs::read_to_string(path).unwrap()).unwrap()
}

fn start_real(
    dir: &Path,
    stub_extra: &str,
    restart_policy: RestartPolicy,
    timing: Timing,
    evidence_out: Option<PathBuf>,
) -> Supervisor {
    let init = make_spec(dir, "fixture.revevo.order@g1", b"bytecode-v1");
    let launcher = ProcessLauncher::new(PathBuf::from(STUB_BIN), worker_args(dir, stub_extra));
    let clock: Box<dyn Clock> = Box::new(SystemClock);
    Supervisor::start(
        config_for(dir, evidence_out),
        restart_policy,
        timing,
        clock,
        Box::new(launcher),
        Some(init),
    )
    .unwrap()
}

fn pid_alive(pid: u32) -> bool {
    Command::new("/bin/kill")
        .arg("-0")
        .arg(pid.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn wait_until<F: Fn() -> bool>(timeout_ms: u64, cond: F) -> bool {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        if cond() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(15));
    }
}

fn write_spec_file(dir: &Path, generation: &str, payload_name: &str, payload: &[u8]) -> PathBuf {
    fs::write(dir.join(payload_name), payload).unwrap();
    let tir_hex = themis_supervisor::sha256::sha256_hex(generation.as_bytes());
    let spec = Json::obj(vec![
        ("generation", Json::str(generation)),
        ("tier", Json::str("L4")),
        ("carrier", Json::str("bytecode")),
        ("tir_hash", Json::str(tir_hex)),
        ("bytecode_version", Json::str("0.0.1")),
        (
            "artifacts",
            Json::Arr(vec![Json::obj(vec![
                ("artifact_kind", Json::str("bytecode_container")),
                ("path", Json::str(payload_name)),
            ])]),
        ),
        ("retained_for_rollback", Json::Bool(true)),
    ]);
    let path = dir.join(format!("spec-{}.json", generation.replace(['@', '.'], "_")));
    fs::write(&path, spec.to_string_pretty()).unwrap();
    path
}

#[test]
fn real_worker_health_probe_and_graceful_stop() {
    let dir = temp_dir("real-health");
    let evidence_out = dir.join("evidence-out.json");
    let mut sup = start_real(
        &dir,
        "",
        policy(2, Escalation::FailClosedStop),
        timing(),
        Some(evidence_out.clone()),
    );
    sup.start_worker().unwrap();
    let pid = sup.worker_pid().unwrap();
    assert_eq!(
        sup.probe_health().unwrap(),
        themis_supervisor::records::HealthStatus::Healthy
    );
    assert_eq!(sup.check_health().unwrap(), RecoveryOutcome::NoFailure);
    sup.stop_gracefully().unwrap();
    assert!(!durable::marker_exists(&dir));
    assert!(evidence_out.exists());
    let out = fs::read_to_string(&evidence_out).unwrap();
    assert_eq!(out, sup.evidence().to_json_text());
    let evidence = RuntimeEvidence::from_json(&Json::parse(&out).unwrap()).unwrap();
    // One archive-retained event from fresh init plus two health probes.
    assert_eq!(evidence.supervisor_events.len(), 3);
    assert!(
        evidence
            .supervisor_events
            .iter()
            .filter(|e| e.event.as_str() == "health_probe")
            .count()
            == 2
    );
    assert!(
        wait_until(3000, || !pid_alive(pid)),
        "worker must be gone after graceful stop"
    );
}

#[test]
fn real_health_timeout_restarts_and_recovers() {
    let dir = temp_dir("real-timeout-recover");
    let mut sup = start_real(
        &dir,
        "--mode timeout-once",
        policy(2, Escalation::FailClosedStop),
        Timing {
            probe_timeout_ms: 150,
            worker_start_timeout_ms: 5000,
            backoff_base_ms: 0,
            backoff_cap_ms: 0,
        },
        None,
    );
    sup.start_worker().unwrap();
    let pid_first = sup.worker_pid().unwrap();
    let outcome = sup.check_health().unwrap();
    match outcome {
        RecoveryOutcome::Recovered { attempt } => assert!(attempt >= 1),
        other => panic!("expected recovered, got {:?}", other),
    }
    let pid_second = sup.worker_pid().unwrap();
    assert_ne!(pid_first, pid_second);
    assert!(!pid_alive(pid_first));
    let ev = sup.evidence();
    let kinds: Vec<&str> = ev
        .supervisor_events
        .iter()
        .map(|e| e.event.as_str())
        .collect();
    assert!(ev
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "health_probe" && e.detail.contains("status=unreachable")));
    assert!(kinds.contains(&"restart"));
    assert!(kinds.contains(&"recovery"));
    assert!(ev
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "health_probe" && e.detail.contains("status=healthy")));
    assert_eq!(
        sup.probe_health().unwrap(),
        themis_supervisor::records::HealthStatus::Healthy
    );
    sup.stop_gracefully().unwrap();
}

#[test]
fn real_health_timeout_restarts_then_fails_closed() {
    let dir = temp_dir("real-timeout");
    let mut sup = start_real(
        &dir,
        "--mode no-response",
        policy(1, Escalation::FailClosedStop),
        Timing {
            probe_timeout_ms: 150,
            worker_start_timeout_ms: 1000,
            backoff_base_ms: 0,
            backoff_cap_ms: 0,
        },
        None,
    );
    sup.start_worker().unwrap();
    let outcome = sup.check_health().unwrap();
    assert_eq!(outcome, RecoveryOutcome::FailClosedStop);
    assert!(sup.is_stopped());
    let ev = sup.evidence();
    let restarts = ev
        .supervisor_events
        .iter()
        .filter(|e| e.event.as_str() == "restart")
        .count();
    let probes = ev
        .supervisor_events
        .iter()
        .filter(|e| e.event.as_str() == "health_probe")
        .count();
    let escalations = ev
        .supervisor_events
        .iter()
        .filter(|e| e.event.as_str() == "escalation")
        .count();
    assert_eq!(restarts, 1);
    assert_eq!(probes, 2);
    assert_eq!(escalations, 1);
    let esc = ev
        .supervisor_events
        .iter()
        .find(|e| e.event.as_str() == "escalation")
        .unwrap();
    assert!(esc.detail.contains("max_restarts=1"));
    let _ = sup.stop_gracefully();
}

#[test]
fn real_worker_sigkill_recovery_with_durable_state_intact() {
    let dir = temp_dir("real-sigkill-worker");
    let mut sup = start_real(
        &dir,
        "",
        policy(2, Escalation::FailClosedStop),
        timing(),
        None,
    );
    sup.start_worker().unwrap();
    let pid_before = sup.worker_pid().unwrap();
    let before_state = sup.state().clone();
    assert_eq!(sup.check_health().unwrap(), RecoveryOutcome::NoFailure);
    let outcome = sup.inject_sigkill_worker().unwrap();
    assert_eq!(outcome, RecoveryOutcome::Recovered { attempt: 1 });
    let pid_after = sup.worker_pid().unwrap();
    assert_ne!(pid_before, pid_after);
    assert!(!pid_alive(pid_before), "SIGKILLed worker must be dead");
    assert!(pid_alive(pid_after), "restarted worker must be alive");
    assert_eq!(sup.state(), &before_state);
    assert!(durable::load_state(&dir).unwrap().is_some());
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
    assert!(!pid_alive(pid_after));
}

#[test]
fn real_replace_and_rollback_external_side_effect_not_undone() {
    let dir = temp_dir("real-replace-rollback");
    let side_effect = dir.join("external-side-effect.flag");
    let extra = format!("--side-effect-file {}", side_effect.display());
    let mut sup = start_real(
        &dir,
        &extra,
        policy(2, Escalation::FailClosedStop),
        timing(),
        None,
    );
    sup.start_worker().unwrap();
    assert_eq!(sup.check_health().unwrap(), RecoveryOutcome::NoFailure);
    let spec2 = make_spec(&dir, "fixture.revevo.order@g2", b"bytecode-v2");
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
    assert!(side_effect.exists());
    assert_eq!(
        sup.state().current_generation.generation,
        "fixture.revevo.order@g2"
    );
    // Probe confirms the worker now reports g2.
    assert_eq!(sup.check_health().unwrap(), RecoveryOutcome::NoFailure);
    assert!(sup
        .evidence()
        .supervisor_events
        .iter()
        .rev()
        .find(|e| e.event.as_str() == "health_probe")
        .unwrap()
        .detail
        .contains("generation=fixture.revevo.order@g2"));

    let dep = deployment_fixture();
    assert_eq!(
        sup.request_rollback(&dep).unwrap(),
        RollbackResult::Succeeded
    );
    assert_eq!(
        sup.state().current_generation.generation,
        "fixture.revevo.order@g1"
    );
    assert_eq!(
        sup.state().rollback_target.generation,
        "fixture.revevo.order@g2"
    );
    // The external side effect file is still there: rollback is not an undo.
    assert!(side_effect.exists());
    let side_effect_bytes = fs::read(&side_effect).unwrap();
    assert!(String::from_utf8(side_effect_bytes)
        .unwrap()
        .contains("not reversed by rollback"));

    // Rollback artifact was used: worker switched back to g1.
    assert_eq!(sup.check_health().unwrap(), RecoveryOutcome::NoFailure);
    assert!(sup
        .evidence()
        .supervisor_events
        .iter()
        .rev()
        .find(|e| e.event.as_str() == "health_probe")
        .unwrap()
        .detail
        .contains("generation=fixture.revevo.order@g1"));
    let rb = sup.evidence().rollback_events.last().unwrap().clone();
    assert_eq!(rb.result.as_str(), "succeeded");
    assert_eq!(rb.to_generation, "fixture.revevo.order@g1");
    let recovery = sup
        .evidence()
        .supervisor_events
        .iter()
        .rev()
        .find(|e| e.event.as_str() == "recovery" && e.detail.contains("NOT rolled back"))
        .expect("limitation recorded in evidence");
    assert!(recovery.detail.contains(&dep.rollback_limitation));
    sup.stop_gracefully().unwrap();
}

#[test]
fn real_rollback_rejected_when_limitation_undocumented() {
    let dir = temp_dir("real-undocumented");
    let mut sup = start_real(
        &dir,
        "",
        policy(2, Escalation::FailClosedStop),
        timing(),
        None,
    );
    sup.start_worker().unwrap();
    assert_eq!(sup.check_health().unwrap(), RecoveryOutcome::NoFailure);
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
fn real_supervisor_sigkill_and_restart_from_durable_dir() {
    let dir = temp_dir("real-supervisor-kill");
    let durable_dir = dir.join("durable");
    let spec1 = write_spec_file(
        &dir,
        "fixture.revevo.order@g1",
        "g1.payload",
        b"bytecode-v1",
    );
    let spec2 = write_spec_file(
        &dir,
        "fixture.revevo.order@g2",
        "g2.payload",
        b"bytecode-v2",
    );
    let ready = dir.join("ready");
    let worker_pid_file = dir.join("worker.pid");
    let evidence_out = dir.join("evidence.json");
    let deployment = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../spec/runtime/fixtures/deployment-record.json");
    let worker_args_str = format!(
        "--module-id fixture.revevo.order --state-store-dir {{durable_dir}}/state-store --generation {{generation}} --checkpoint {{checkpoint}} --pid-file {}",
        worker_pid_file.display()
    );

    let spawn_serve = |probes: &str, interval: &str, ready: Option<&Path>| -> Child {
        let mut cmd = Command::new(SUP_BIN);
        cmd.arg("serve")
            .arg("--worker")
            .arg(STUB_BIN)
            .arg("--worker-args")
            .arg(&worker_args_str)
            .arg("--durable-dir")
            .arg(&durable_dir)
            .arg("--evidence-out")
            .arg(&evidence_out)
            .arg("--module-id")
            .arg("fixture.revevo.order")
            .arg("--init-spec")
            .arg(&spec1)
            .arg("--retain")
            .arg(&spec2)
            .arg("--deployment")
            .arg(&deployment)
            .arg("--supervisor-id")
            .arg("supervisor-01")
            .arg("--probes")
            .arg(probes)
            .arg("--probe-interval-ms")
            .arg(interval)
            .arg("--probe-timeout-ms")
            .arg("400")
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        if let Some(r) = ready {
            cmd.arg("--ready-file").arg(r);
        }
        cmd.spawn().expect("spawn supervisor")
    };

    struct ChildGuard(Option<Child>);
    impl ChildGuard {
        fn kill_now(&mut self) {
            if let Some(mut c) = self.0.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        }
    }
    impl Drop for ChildGuard {
        fn drop(&mut self) {
            self.kill_now();
        }
    }

    let mut child1 = ChildGuard(Some(spawn_serve("100000", "20", Some(&ready))));
    assert!(
        wait_until(8000, || ready.exists()),
        "supervisor did not become ready"
    );
    assert!(
        wait_until(4000, || {
            worker_pid_file.exists()
                && fs::read_to_string(&worker_pid_file)
                    .ok()
                    .and_then(|s| s.trim().parse::<u32>().ok())
                    .map(pid_alive)
                    .unwrap_or(false)
        }),
        "worker pid file never showed a live process"
    );
    let worker_pid: u32 = fs::read_to_string(&worker_pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    // Fault injection: SIGKILL the supervisor process itself.
    child1.kill_now();
    // The orphaned stub worker exits on stdin EOF when the supervisor dies.
    assert!(
        wait_until(4000, || !pid_alive(worker_pid)),
        "stub worker should exit after supervisor SIGKILL"
    );
    assert!(
        durable::marker_exists(&durable_dir),
        "unclean marker expected"
    );

    // Restart the supervisor against the same durable directory.
    let child2 = spawn_serve("2", "5", None);
    let output2 = child2.wait_with_output().unwrap();
    assert!(
        output2.status.success(),
        "restarted supervisor failed: {}",
        String::from_utf8_lossy(&output2.stderr)
    );
    assert!(!durable::marker_exists(&durable_dir));
    let state = durable::load_state(&durable_dir).unwrap().unwrap();
    assert_eq!(
        state.current_generation.generation,
        "fixture.revevo.order@g1"
    );
    assert_eq!(state.rollback_target.generation, "fixture.revevo.order@g1");
    // Retained rollback artifact still present after supervisor kill+restart.
    assert!(
        themis_supervisor::archive::generation_dir(&durable_dir, "fixture.revevo.order@g2")
            .join("archive.json")
            .exists()
    );

    let evidence_text = fs::read_to_string(&evidence_out).unwrap();
    let ev = RuntimeEvidence::from_json(&Json::parse(&evidence_text).unwrap()).unwrap();
    let kinds: Vec<&str> = ev
        .supervisor_events
        .iter()
        .map(|e| e.event.as_str())
        .collect();
    assert!(kinds.iter().filter(|k| **k == "health_probe").count() >= 1);
    assert!(kinds.contains(&"fault_injection"));
    assert!(kinds.contains(&"recovery"));
    assert!(kinds.contains(&"durable_state_restored"));
    assert!(ev
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "fault_injection" && e.detail.contains("SIGKILL")));
    assert!(ev
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "recovery"
            && e.detail
                .contains("recovered current_generation=fixture.revevo.order@g1")));
    assert!(ev
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "durable_state_restored"
            && e.detail
                .contains("durable_state_ref=cp-0001 verified readable")));
    // Evidence continuity: first run's archive-retained events are preserved.
    assert!(
        kinds
            .iter()
            .filter(|k| **k == "generation_archive_retained")
            .count()
            >= 2
    );
}

#[test]
fn real_supervisor_script_mode_is_deterministic_and_uses_rollback_artifact() {
    let root = temp_dir("real-script");
    let mut outputs = Vec::new();
    let mut evidence_texts = Vec::new();
    for (idx, tag) in ["run-1", "run-2"].iter().enumerate() {
        let base = root.join(tag);
        fs::create_dir_all(&base).unwrap();
        let durable_dir = base.join("durable");
        let spec1 = write_spec_file(
            &base,
            "fixture.revevo.order@g1",
            "g1.payload",
            b"bytecode-v1",
        );
        let spec2 = write_spec_file(
            &base,
            "fixture.revevo.order@g2",
            "g2.payload",
            b"bytecode-v2",
        );
        let deployment = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../spec/runtime/fixtures/deployment-record.json");
        let script = base.join("script.txt");
        fs::write(
            &script,
            "probe\nretain PLACEHOLDER\nreplace fixture.revevo.order@g2 mig.order.g1-g2 forward\nprobe\nrollback\nprobe\nstatus\n"
                .replace("PLACEHOLDER", &spec2.display().to_string()),
        )
        .unwrap();
        let side_effect = base.join("side-effect.flag");
        let evidence_out = base.join("evidence.json");
        let worker_args_str = format!(
            "--module-id fixture.revevo.order --state-store-dir {{durable_dir}}/state-store --generation {{generation}} --checkpoint {{checkpoint}} --side-effect-file {}",
            side_effect.display()
        );
        let output = Command::new(SUP_BIN)
            .arg("run")
            .arg("--worker")
            .arg(STUB_BIN)
            .arg("--worker-args")
            .arg(&worker_args_str)
            .arg("--durable-dir")
            .arg(&durable_dir)
            .arg("--evidence-out")
            .arg(&evidence_out)
            .arg("--module-id")
            .arg("fixture.revevo.order")
            .arg("--init-spec")
            .arg(&spec1)
            .arg("--deployment")
            .arg(&deployment)
            .arg("--script")
            .arg(&script)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "run {} failed: {}",
            idx,
            String::from_utf8_lossy(&output.stderr)
        );
        outputs.push(String::from_utf8(output.stdout).unwrap());
        let text = fs::read_to_string(&evidence_out).unwrap();
        // Side effect file survives the rollback (limitation).
        assert!(side_effect.exists());
        // Rollback artifact used: the worker was switched back to g1.
        let parsed = Json::parse(&text).unwrap();
        let ev = RuntimeEvidence::from_json(&parsed).unwrap();
        let last_probe = ev
            .supervisor_events
            .iter()
            .rev()
            .find(|e| e.event.as_str() == "health_probe")
            .unwrap();
        assert!(last_probe
            .detail
            .contains("generation=fixture.revevo.order@g1"));
        assert_eq!(ev.replacement_events.len(), 1);
        assert_eq!(ev.replacement_events[0].outcome.as_str(), "committed");
        assert_eq!(ev.rollback_events.len(), 1);
        assert_eq!(ev.rollback_events[0].result.as_str(), "succeeded");
        assert!(ev
            .supervisor_events
            .iter()
            .any(|e| e.event.as_str() == "recovery" && e.detail.contains("NOT rolled back")));
        evidence_texts.push(text);
    }
    // Same sequence -> byte-identical evidence and stdout across runs.
    assert_eq!(evidence_texts[0], evidence_texts[1]);
    assert_eq!(outputs[0], outputs[1]);
    assert!(outputs[0].contains("replace outcome=committed"));
    assert!(outputs[0].contains("rollback result=succeeded"));
    assert!(outputs[0].contains("status current_generation=fixture.revevo.order@g1"));
}

#[test]
fn real_supervisor_script_fail_closed_stop_exits_nonzero_and_records_evidence() {
    let dir = temp_dir("real-script-failclosed");
    let durable_dir = dir.join("durable");
    let spec1 = write_spec_file(
        &dir,
        "fixture.revevo.order@g1",
        "g1.payload",
        b"bytecode-v1",
    );
    let script = dir.join("script.txt");
    fs::write(&script, "probe\n").unwrap();
    let evidence_out = dir.join("evidence.json");
    let worker_args_str =
        "--module-id fixture.revevo.order --state-store-dir {durable_dir}/state-store --generation {generation} --checkpoint {checkpoint} --mode no-response";
    let output = Command::new(SUP_BIN)
        .arg("run")
        .arg("--worker")
        .arg(STUB_BIN)
        .arg("--worker-args")
        .arg(worker_args_str)
        .arg("--durable-dir")
        .arg(&durable_dir)
        .arg("--evidence-out")
        .arg(&evidence_out)
        .arg("--module-id")
        .arg("fixture.revevo.order")
        .arg("--init-spec")
        .arg(&spec1)
        .arg("--script")
        .arg(&script)
        .arg("--probe-timeout-ms")
        .arg("120")
        .arg("--max-restarts")
        .arg("1")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(3));
    let text = fs::read_to_string(&evidence_out).unwrap();
    let ev = RuntimeEvidence::from_json(&Json::parse(&text).unwrap()).unwrap();
    assert!(ev
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "escalation" && e.detail.contains("max_restarts=1")));
    assert_eq!(ev.rollback_events.len(), 0);
    let _ = ManualClock::new(1);
}

#[test]
fn real_slow_start_worker_readiness_avoids_spurious_restart() {
    let dir = temp_dir("real-slow-start");
    let mut sup = start_real(
        &dir,
        "--start-delay-ms 400",
        policy(1, Escalation::FailClosedStop),
        Timing {
            probe_timeout_ms: 120,
            worker_start_timeout_ms: 3000,
            backoff_base_ms: 0,
            backoff_cap_ms: 0,
        },
        None,
    );
    sup.start_worker().unwrap();
    let outcome = sup.check_health().unwrap();
    assert_eq!(outcome, RecoveryOutcome::Recovered { attempt: 1 });
    assert!(!sup.is_stopped());
    assert!(sup.worker_pid().is_some());
    let ev = sup.evidence();
    assert_eq!(
        ev.supervisor_events
            .iter()
            .filter(|e| e.event.as_str() == "restart")
            .count(),
        1
    );
    assert!(
        ev.supervisor_events
            .iter()
            .filter(|e| e.event.as_str() == "recovery")
            .count()
            >= 1
    );
    assert!(ev
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "health_probe" && e.detail.contains("status=unreachable")));
    assert!(ev
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "health_probe" && e.detail.contains("status=healthy")));
    sup.stop_gracefully().unwrap();
}

#[test]
fn real_replace_rejects_direction_outside_closed_set() {
    let dir = temp_dir("real-direction");
    let mut sup = start_real(
        &dir,
        "",
        policy(1, Escalation::FailClosedStop),
        timing(),
        None,
    );
    sup.start_worker().unwrap();
    assert_eq!(sup.check_health().unwrap(), RecoveryOutcome::NoFailure);
    let spec2 = make_spec(&dir, "fixture.revevo.order@g2", b"bytecode-v2");
    sup.retain_generation(&spec2).unwrap();
    let err = sup
        .request_replace("fixture.revevo.order@g2", "mig.bogus", "bogus", true)
        .unwrap_err();
    assert_eq!(err.code, codes::REVO_ERR_MIGRATION);
    assert_eq!(
        sup.state().current_generation.generation,
        "fixture.revevo.order@g1"
    );
    assert!(durable::load_pending(&dir).unwrap().is_none());
    assert!(sup.replacement_log().is_empty());
    let last = sup.evidence().replacement_events.last().unwrap();
    assert_eq!(last.outcome.as_str(), "aborted");
    assert_eq!(last.rejection_code.as_deref(), Some("REVO-ERR-MIGRATION"));
    assert!(sup.state().pending_replacement_id.is_none());
    let err = sup
        .request_replace("fixture.revevo.order@g2", "", "forward", true)
        .unwrap_err();
    assert_eq!(err.code, codes::REVO_ERR_MIGRATION);
    assert_eq!(
        sup.request_replace(
            "fixture.revevo.order@g2",
            "mig.order.g1-g2",
            "reverse",
            true
        )
        .unwrap(),
        ReplacementOutcome::Committed
    );
    sup.stop_gracefully().unwrap();
}

#[test]
fn real_supervisor_script_rejects_bogus_direction_cli() {
    let dir = temp_dir("real-script-bogus-direction");
    let durable_dir = dir.join("durable");
    let spec1 = write_spec_file(
        &dir,
        "fixture.revevo.order@g1",
        "g1.payload",
        b"bytecode-v1",
    );
    let spec2 = write_spec_file(
        &dir,
        "fixture.revevo.order@g2",
        "g2.payload",
        b"bytecode-v2",
    );
    let deployment = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../spec/runtime/fixtures/deployment-record.json");
    let script = dir.join("script.txt");
    fs::write(
        &script,
        "retain PLACEHOLDER\nreplace fixture.revevo.order@g2 mig.bogus bogus\nstatus\n"
            .replace("PLACEHOLDER", &spec2.display().to_string()),
    )
    .unwrap();
    let evidence_out = dir.join("evidence.json");
    let worker_args_str =
        "--module-id fixture.revevo.order --state-store-dir {durable_dir}/state-store --generation {generation} --checkpoint {checkpoint}";
    let output = Command::new(SUP_BIN)
        .arg("run")
        .arg("--worker")
        .arg(STUB_BIN)
        .arg("--worker-args")
        .arg(worker_args_str)
        .arg("--durable-dir")
        .arg(&durable_dir)
        .arg("--evidence-out")
        .arg(&evidence_out)
        .arg("--module-id")
        .arg("fixture.revevo.order")
        .arg("--init-spec")
        .arg(&spec1)
        .arg("--retain")
        .arg(&spec2)
        .arg("--deployment")
        .arg(&deployment)
        .arg("--script")
        .arg(&script)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "run failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("replace error code=REVO-ERR-MIGRATION"));
    assert!(stdout.contains("status current_generation=fixture.revevo.order@g1"));
    let text = fs::read_to_string(&evidence_out).unwrap();
    let ev = RuntimeEvidence::from_json(&Json::parse(&text).unwrap()).unwrap();
    let last = ev.replacement_events.last().expect("replacement event");
    assert_eq!(last.outcome.as_str(), "aborted");
    assert_eq!(last.rejection_code.as_deref(), Some("REVO-ERR-MIGRATION"));
    assert!(!ev
        .replacement_events
        .iter()
        .any(|e| e.outcome.as_str() == "committed"));
}

#[test]
fn crash_window_pending_record_without_state_flag_aborts_on_recovery() {
    let dir = temp_dir("crash-window-pending");
    let mut sup = start_real(
        &dir,
        "",
        policy(2, Escalation::FailClosedStop),
        timing(),
        None,
    );
    sup.start_worker().unwrap();
    let spec2 = make_spec(&dir, "fixture.revevo.order@g2", b"bytecode-v2");
    sup.retain_generation(&spec2).unwrap();
    sup.stop_gracefully().unwrap();
    durable::write_pending(
        &dir,
        &durable::PendingReplacement {
            replacement_id: "repl-0001".into(),
            module_id: "fixture.revevo.order".into(),
            from_generation: "fixture.revevo.order@g1".into(),
            to_generation: "fixture.revevo.order@g2".into(),
            migration_id: "mig.order.g1-g2".into(),
            direction: "forward".into(),
        },
    )
    .unwrap();
    let launcher = ProcessLauncher::new(PathBuf::from(STUB_BIN), worker_args(&dir, ""));
    let sup = Supervisor::start(
        config_for(&dir, None),
        policy(2, Escalation::FailClosedStop),
        timing(),
        Box::new(SystemClock),
        Box::new(launcher),
        None,
    )
    .unwrap();
    assert!(sup.state().pending_replacement_id.is_none());
    assert!(durable::load_pending(&dir).unwrap().is_none());
    assert_eq!(
        sup.state().current_generation.generation,
        "fixture.revevo.order@g1"
    );
    let ev = sup.evidence();
    let pending_event = ev
        .replacement_events
        .iter()
        .find(|e| e.event_id == "repl-0001")
        .expect("pending abort event");
    assert_eq!(pending_event.outcome, ReplacementOutcome::Aborted);
    assert_eq!(pending_event.from_generation, "fixture.revevo.order@g1");
    assert_eq!(pending_event.to_generation, "fixture.revevo.order@g2");
    assert!(ev
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "fault_injection" && e.detail.contains("repl-0001")));
    assert!(ev
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "recovery" && e.detail.contains("repl-0001")));
}

#[test]
fn crash_window_state_pending_flag_without_pending_record_aborts_on_recovery() {
    let dir = temp_dir("crash-window-state");
    let mut sup = start_real(
        &dir,
        "",
        policy(2, Escalation::FailClosedStop),
        timing(),
        None,
    );
    sup.start_worker().unwrap();
    let spec2 = make_spec(&dir, "fixture.revevo.order@g2", b"bytecode-v2");
    sup.retain_generation(&spec2).unwrap();
    sup.stop_gracefully().unwrap();
    let mut state = durable::load_state(&dir).unwrap().unwrap();
    state.pending_replacement_id = Some("repl-0001".into());
    state.write_seq += 1;
    let crash_seq = state.write_seq;
    durable::write_state(&dir, &state).unwrap();
    assert!(durable::load_pending(&dir).unwrap().is_none());
    let launcher = ProcessLauncher::new(PathBuf::from(STUB_BIN), worker_args(&dir, ""));
    let sup = Supervisor::start(
        config_for(&dir, None),
        policy(2, Escalation::FailClosedStop),
        timing(),
        Box::new(SystemClock),
        Box::new(launcher),
        None,
    )
    .unwrap();
    assert!(sup.state().pending_replacement_id.is_none());
    assert!(durable::load_pending(&dir).unwrap().is_none());
    let ev = sup.evidence();
    let pending_event = ev
        .replacement_events
        .iter()
        .find(|e| e.event_id == "repl-0001")
        .expect("pending abort event");
    assert_eq!(pending_event.outcome, ReplacementOutcome::Aborted);
    assert_eq!(pending_event.from_generation, "fixture.revevo.order@g1");
    assert_eq!(pending_event.to_generation, "fixture.revevo.order@g1");
    assert!(themis_supervisor::records::is_valid_generation_id(
        &pending_event.to_generation
    ));
    assert_eq!(pending_event.module_id, "fixture.revevo.order");
    assert!(ev
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "fault_injection" && e.detail.contains("no pending.json")));
    assert!(ev
        .supervisor_events
        .iter()
        .any(|e| e.event.as_str() == "recovery"));
    assert!(sup.state().write_seq > crash_seq);
}

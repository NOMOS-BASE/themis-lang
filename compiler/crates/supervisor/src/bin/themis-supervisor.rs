//! `themis-supervisor`: external supervisor process CLI.
//!
//! Modes:
//!   run   --script <file> : executes a scripted sequence of supervisor
//!                           operations (probe, retain, replace, rollback,
//!                           sigkill-worker, sleep, status) and writes the
//!                           runtime evidence record to `--evidence-out`.
//!   serve                 : starts the worker, runs `--probes` health checks
//!                           with the restart policy, persists evidence and
//!                           durable state after every step, touches
//!                           `--ready-file` after the first healthy probe and
//!                           stops gracefully at the end. A SIGKILLed
//!                           supervisor is recovered by restarting the same
//!                           command against the same `--durable-dir`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use themis_supervisor::error::{codes, Result, SupervisorError};
use themis_supervisor::json::Json;
use themis_supervisor::policy::{Escalation, FailureCondition, RestartPolicy};
use themis_supervisor::records::{
    AbiProfile, ArchiveFile, ArchiveSpec, ArtifactKind, DeploymentRecord, HashRecord,
    ReplacementOutcome, RollbackResult,
};
use themis_supervisor::supervisor::{
    ManualClock, RecoveryOutcome, Supervisor, SupervisorConfig, SystemClock, Timing,
};
use themis_supervisor::worker::ProcessLauncher;
use themis_supervisor::Clock;

struct Args {
    entries: Vec<(String, String)>,
}

impl Args {
    fn parse() -> Args {
        let raw: Vec<String> = std::env::args().collect();
        let mut entries = Vec::new();
        let mut i = 1;
        while i < raw.len() {
            let key = raw[i].clone();
            if key == "--harness-flag" {
                i += 1;
                continue;
            }
            if key.starts_with("--") {
                // Every flag in this CLI takes a value; the value may itself
                // start with `--` (e.g. a `--worker-args` string).
                let value = if i + 1 < raw.len() {
                    i += 1;
                    raw[i].clone()
                } else {
                    "true".to_string()
                };
                // Repeated keys such as --worker-arg are kept as separate entries.
                entries.push((key, value));
            }
            i += 1;
        }
        Args { entries }
    }

    fn one(&self, key: &str) -> Option<String> {
        self.entries
            .iter()
            .filter(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .last()
    }

    fn all(&self, key: &str) -> Vec<String> {
        self.entries
            .iter()
            .filter(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .collect()
    }

    fn u64_or(&self, key: &str, default: u64) -> u64 {
        self.one(key)
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(default)
    }

    fn i64_or(&self, key: &str, default: i64) -> i64 {
        self.one(key)
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(default)
    }
}

fn default_policy(args: &Args) -> Result<RestartPolicy> {
    if let Some(path) = args.one("--policy") {
        let text = fs::read_to_string(&path).map_err(|e| {
            SupervisorError::restart_policy(format!("cannot read policy '{}': {}", path, e))
        })?;
        return RestartPolicy::parse_json(&text);
    }
    let escalation = match args
        .one("--escalation")
        .unwrap_or_else(|| "fail_closed_stop".to_string())
        .as_str()
    {
        "fail_closed_stop" => Escalation::FailClosedStop,
        "parent_supervisor" => Escalation::ParentSupervisor,
        other => {
            return Err(SupervisorError::restart_policy(format!(
                "unknown escalation '{}'",
                other
            )))
        }
    };
    Ok(RestartPolicy {
        policy_id: "restart-policy.v1".to_string(),
        policy_source: "themis-supervisor CLI timing policy".to_string(),
        max_restarts: args.i64_or("--max-restarts", 3),
        period_seconds: args.i64_or("--period-seconds", 60),
        restart_on: vec![
            FailureCondition::Unreachable,
            FailureCondition::Unhealthy,
            FailureCondition::ProcessExit,
        ],
        escalation,
    })
}

/// Loads a generation archive spec file. Artifact paths are resolved
/// relative to the spec file directory.
fn load_archive_spec(path: &Path, module_id: &str) -> Result<ArchiveSpec> {
    let text = fs::read_to_string(path)
        .map_err(|e| SupervisorError::archive(format!("cannot read archive spec: {}", e)))?;
    let v = Json::parse(&text)
        .map_err(|e| SupervisorError::archive(format!("invalid archive spec JSON: {}", e)))?;
    let generation = v
        .get("generation")
        .and_then(Json::as_str)
        .ok_or_else(|| SupervisorError::archive("archive spec missing 'generation'"))?
        .to_string();
    if !themis_supervisor::records::is_valid_generation_id(&generation) {
        return Err(SupervisorError::archive(format!(
            "invalid generation id '{}'",
            generation
        )));
    }
    let tier = v
        .get("tier")
        .and_then(Json::as_str)
        .unwrap_or("L4")
        .to_string();
    let carrier = v
        .get("carrier")
        .and_then(Json::as_str)
        .unwrap_or("bytecode")
        .to_string();
    let tir_hex = v
        .get("tir_hash")
        .and_then(Json::as_str)
        .unwrap_or("0000000000000000000000000000000000000000000000000000000000000000");
    let bytecode_version = v
        .get("bytecode_version")
        .and_then(Json::as_str)
        .map(str::to_string);
    let abi_profile = match v.get("abi_profile") {
        Some(a) => AbiProfile::from_json(a)?,
        None => AbiProfile::default_v1(),
    };
    let retained_for_rollback = v
        .get("retained_for_rollback")
        .and_then(Json::as_bool)
        .unwrap_or(true);
    let base = path.parent().unwrap_or_else(|| Path::new("."));
    let mut files = Vec::new();
    let artifacts = v
        .get("artifacts")
        .and_then(Json::as_arr)
        .ok_or_else(|| SupervisorError::archive("archive spec missing 'artifacts'"))?;
    for item in artifacts {
        let kind_s = item
            .get("artifact_kind")
            .and_then(Json::as_str)
            .ok_or_else(|| SupervisorError::archive("artifact entry missing artifact_kind"))?;
        let kind = ArtifactKind::parse(kind_s).ok_or_else(|| {
            SupervisorError::archive(format!("unknown artifact_kind '{}'", kind_s))
        })?;
        let rel = item
            .get("path")
            .and_then(Json::as_str)
            .ok_or_else(|| SupervisorError::archive("artifact entry missing path"))?;
        let p = PathBuf::from(rel);
        let resolved = if p.is_absolute() { p } else { base.join(p) };
        files.push(ArchiveFile {
            artifact_kind: kind,
            path: resolved,
        });
    }
    Ok(ArchiveSpec {
        module_id: module_id.to_string(),
        generation,
        tier,
        carrier,
        tir_hash: HashRecord::from_digest(tir_hex),
        bytecode_version,
        abi_profile,
        files,
        retained_for_rollback,
    })
}

fn build_timing(args: &Args) -> Timing {
    Timing {
        probe_timeout_ms: args.u64_or("--probe-timeout-ms", 300),
        probe_interval_ms: args.u64_or("--probe-interval-ms", 10),
        worker_start_timeout_ms: args.u64_or("--worker-start-timeout-ms", 2000),
        backoff_base_ms: args.u64_or("--backoff-base-ms", 0),
        backoff_cap_ms: args.u64_or("--backoff-cap-ms", 0),
    }
}

fn build_supervisor(args: &Args) -> Result<Supervisor> {
    let durable_dir = PathBuf::from(
        args.one("--durable-dir")
            .ok_or_else(|| SupervisorError::protocol("missing --durable-dir"))?,
    );
    let worker = PathBuf::from(
        args.one("--worker")
            .ok_or_else(|| SupervisorError::protocol("missing --worker"))?,
    );
    let supervisor_id = args
        .one("--supervisor-id")
        .unwrap_or_else(|| "supervisor-01".to_string());
    let module_id = args
        .one("--module-id")
        .unwrap_or_else(|| "fixture.revevo.order".to_string());
    let build_hash = args.one("--build-hash").unwrap_or_else(|| {
        themis_supervisor::sha256::sha256_hex(b"themis-supervisor-build-artifact")
    });
    let config = SupervisorConfig {
        supervisor_id,
        durable_dir,
        build_artifact_hash: HashRecord::from_digest(&build_hash),
        evidence_out: args.one("--evidence-out").map(PathBuf::from),
    };
    let policy = default_policy(args)?;
    let timing = build_timing(args);
    let mut worker_args = args.all("--worker-arg");
    for chunk in args.all("--worker-args") {
        worker_args.extend(chunk.split_whitespace().map(str::to_string));
    }
    let launcher = ProcessLauncher::new(worker, worker_args);
    let init = match args.one("--init-spec") {
        Some(path) => Some(load_archive_spec(Path::new(&path), &module_id)?),
        None => None,
    };
    let clock: Box<dyn Clock> = match args.one("--fake-clock-start") {
        Some(start) => Box::new(ManualClock::new(start.parse().unwrap_or(1000))),
        None => Box::new(SystemClock),
    };
    Supervisor::start(config, policy, timing, clock, Box::new(launcher), init)
}

fn print_error(err: &SupervisorError) {
    eprintln!("error {}: {}", err.code, err.message);
}

fn run_script(args: &Args) -> std::result::Result<ExitCode, SupervisorError> {
    let module_id = args
        .one("--module-id")
        .unwrap_or_else(|| "fixture.revevo.order".to_string());
    let mut sup = build_supervisor(args)?;
    // Pre-retain any extra generations requested on the command line.
    for spec_path in args.all("--retain") {
        let spec = load_archive_spec(Path::new(&spec_path), &module_id)?;
        sup.retain_generation(&spec)?;
    }
    let deployment = match args.one("--deployment") {
        Some(path) => {
            let text = fs::read_to_string(&path).map_err(|e| {
                SupervisorError::deployment(format!("cannot read deployment: {}", e))
            })?;
            Some(DeploymentRecord::parse_json(&text)?)
        }
        None => None,
    };
    sup.start_worker()?;
    let stopped = sup.check_health()?;
    if stopped.is_error() {
        sup.stop_gracefully()?;
        return Ok(ExitCode::from(3));
    }
    let script_path = args
        .one("--script")
        .ok_or_else(|| SupervisorError::protocol("missing --script for run mode"))?;
    let script_text = fs::read_to_string(&script_path)
        .map_err(|e| SupervisorError::protocol(format!("cannot read script: {}", e)))?;
    let mut fail_closed = false;
    for raw_line in script_text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts[0] {
            "probe" => {
                let outcome = sup.check_health()?;
                println!("probe outcome={}", outcome_label(&outcome));
                if outcome.is_error() {
                    fail_closed = true;
                    break;
                }
            }
            "retain" => {
                if parts.len() < 2 {
                    return Err(SupervisorError::protocol("retain needs a spec path"));
                }
                let spec = load_archive_spec(Path::new(parts[1]), &module_id)?;
                let digest = sup.retain_generation(&spec)?;
                println!(
                    "retain generation={} digest={}",
                    spec.generation, digest.digest
                );
            }
            "replace" => {
                if parts.len() < 4 {
                    return Err(SupervisorError::protocol(
                        "replace needs <generation> <migration_id> <direction> [valid|invalid]",
                    ));
                }
                let validated = !matches!(parts.get(4), Some(&"invalid"));
                match sup.request_replace(parts[1], parts[2], parts[3], validated) {
                    Ok(ReplacementOutcome::Committed) => println!("replace outcome=committed"),
                    Ok(other) => {
                        println!("replace outcome={}", replacement_label(other));
                        fail_closed = true;
                    }
                    Err(e) => {
                        println!("replace error code={}", e.code);
                        if e.code == codes::BC_GEN_THIRD_LOAD
                            || e.code == codes::REVO_ERR_MIGRATION_VALIDATION
                        {
                            // Expected fail-closed rejection; keep running.
                            continue;
                        }
                        return Err(e);
                    }
                }
            }
            "rollback" => {
                let Some(dep) = deployment.as_ref() else {
                    println!("rollback error code={}", codes::REVO_ERR_DEPLOYMENT);
                    fail_closed = true;
                    continue;
                };
                match sup.request_rollback(dep) {
                    Ok(RollbackResult::Succeeded) => println!("rollback result=succeeded"),
                    Ok(other) => {
                        println!("rollback result={}", rollback_label(other));
                        fail_closed = true;
                    }
                    Err(e) => {
                        println!("rollback error code={}", e.code);
                        fail_closed = true;
                    }
                }
            }
            "sigkill-worker" => {
                let outcome = sup.inject_sigkill_worker()?;
                println!("sigkill-worker outcome={}", outcome_label(&outcome));
                if outcome.is_error() {
                    fail_closed = true;
                    break;
                }
            }
            "sleep" => {
                if let Some(ms) = parts.get(1).and_then(|s| s.parse::<u64>().ok()) {
                    thread::sleep(Duration::from_millis(ms));
                }
            }
            "status" => {
                println!(
                    "status current_generation={} rollback_target={} write_seq={} durable_state_ref={}",
                    sup.state().current_generation.generation,
                    sup.state().rollback_target.generation,
                    sup.state().write_seq,
                    sup.state().durable_state_ref
                );
            }
            other => {
                return Err(SupervisorError::protocol(format!(
                    "unknown script op '{}'",
                    other
                )))
            }
        }
    }
    sup.stop_gracefully()?;
    if fail_closed {
        Ok(ExitCode::from(3))
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

fn run_serve(args: &Args) -> std::result::Result<ExitCode, SupervisorError> {
    let probes = args.u64_or("--probes", 1000);
    let interval = args.u64_or("--probe-interval-ms", 100);
    let ready_file = args.one("--ready-file").map(PathBuf::from);
    let module_id = args
        .one("--module-id")
        .unwrap_or_else(|| "fixture.revevo.order".to_string());
    let mut sup = build_supervisor(args)?;
    // Retained archives supplied on the command line (idempotent re-retain on
    // recovery: the archive directory is rewritten with the same bytes).
    for spec_path in args.all("--retain") {
        let spec = load_archive_spec(Path::new(&spec_path), &module_id)?;
        sup.retain_generation(&spec)?;
    }
    let recovered = sup.state().write_seq > 1
        || sup
            .evidence()
            .supervisor_events
            .iter()
            .any(|e| e.event == themis_supervisor::records::SupervisorEventKind::Recovery);
    sup.flush()?;
    sup.start_worker()?;
    println!(
        "started generation={} recovered={}",
        sup.state().current_generation.generation,
        recovered
    );
    let mut ready_written = false;
    let mut fail_closed = false;
    for _ in 0..probes {
        let outcome = sup.check_health()?;
        sup.flush()?;
        if outcome.is_error() {
            fail_closed = true;
            break;
        }
        if !ready_written && outcome == RecoveryOutcome::NoFailure {
            if let Some(ready) = &ready_file {
                themis_supervisor::state::write_atomic(ready, b"ready\n")?;
            }
            ready_written = true;
        }
        thread::sleep(Duration::from_millis(interval));
    }
    sup.stop_gracefully()?;
    if fail_closed {
        Ok(ExitCode::from(3))
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

fn outcome_label(o: &RecoveryOutcome) -> String {
    match o {
        RecoveryOutcome::NoFailure => "no_failure".to_string(),
        RecoveryOutcome::Recovered { attempt } => format!("recovered(attempt={})", attempt),
        RecoveryOutcome::Escalated { to } => format!("escalated({})", to.as_str()),
        RecoveryOutcome::FailClosedStop => "fail_closed_stop".to_string(),
        RecoveryOutcome::AbortedPending => "aborted_pending".to_string(),
    }
}

fn replacement_label(o: ReplacementOutcome) -> &'static str {
    match o {
        ReplacementOutcome::Committed => "committed",
        ReplacementOutcome::Aborted => "aborted",
        ReplacementOutcome::RolledBack => "rolled_back",
        ReplacementOutcome::RejectedThirdGeneration => "rejected_third_generation",
    }
}

fn rollback_label(r: RollbackResult) -> &'static str {
    match r {
        RollbackResult::Succeeded => "succeeded",
        RollbackResult::FailedNotAvailable => "failed_not_available",
        RollbackResult::FailedValidation => "failed_validation",
    }
}

fn main() -> ExitCode {
    let args = Args::parse();
    let mode = std::env::args().nth(1).unwrap_or_default();
    let result = match mode.as_str() {
        "run" => run_script(&args),
        "serve" => run_serve(&args),
        _ => Err(SupervisorError::protocol(format!(
            "usage: themis-supervisor <run|serve> [options] (got '{}')",
            mode
        ))),
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            print_error(&e);
            ExitCode::from(2)
        }
    }
}

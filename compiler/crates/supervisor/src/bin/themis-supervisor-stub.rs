//! `themis-supervisor-stub`: worker stub speaking the supervisor protocol.
//!
//! This is the stand-in worker for tests and probes until the F1 runtime host
//! is integrated (the QA runtime integration replaces this binary with the
//! runtime host adapter on the same protocol). It is NOT the runtime.
//!
//! Behaviour:
//! - answers `themis.supervisor_health_request.v1` with a health response;
//! - answers `themis.supervisor_control_request.v1` ops status/health/
//!   replace/rollback/shutdown;
//! - writes its durable state checkpoint under `--state-store-dir`;
//! - `--side-effect-file` simulates an external side effect (outside the
//!   process) during `replace`: the file stays after rollback (limitation);
//! - exits on stdin EOF so an orphaned stub dies when the supervisor dies;
//! - `--mode` injects worker faults: `unhealthy`, `degraded`, `no-response`,
//!   `kill-on-replace`, `kill-on-rollback`, `crash-on-start`, `timeout-once`;
//! - `--start-delay-ms <n>` delays startup by `n` milliseconds (slow-start
//!   worker readiness tests).

use std::fs;
use std::io::{BufRead, Write};
use std::path::PathBuf;

use themis_supervisor::protocol::{parse_message, ProtocolMessage};
use themis_supervisor::records::{ControlOp, ControlResponse, HealthResponse, HealthStatus};

struct StubConfig {
    generation: String,
    checkpoint: String,
    state_store_dir: PathBuf,
    mode: String,
    side_effect_file: Option<PathBuf>,
    pid_file: Option<PathBuf>,
    start_delay_ms: u64,
}

fn parse_args() -> StubConfig {
    let args: Vec<String> = std::env::args().collect();
    let mut generation = "stub@g1".to_string();
    let mut checkpoint = "cp-0001".to_string();
    let mut state_store_dir = PathBuf::from(".");
    let mut mode = "normal".to_string();
    let mut side_effect_file = None;
    let mut pid_file = None;
    let mut start_delay_ms: u64 = 0;
    let mut i = 1;
    while i < args.len() {
        let key = args[i].as_str();
        let take = |i: &mut usize| -> String {
            *i += 1;
            if *i < args.len() {
                args[*i].clone()
            } else {
                String::new()
            }
        };
        match key {
            "--module-id" => {
                let _ = take(&mut i);
            }
            "--generation" => generation = take(&mut i),
            "--checkpoint" => checkpoint = take(&mut i),
            "--state-store-dir" => state_store_dir = PathBuf::from(take(&mut i)),
            "--mode" => mode = take(&mut i),
            "--side-effect-file" => side_effect_file = Some(PathBuf::from(take(&mut i))),
            "--pid-file" => pid_file = Some(PathBuf::from(take(&mut i))),
            "--start-delay-ms" => start_delay_ms = take(&mut i).parse().unwrap_or(0),
            _ => {}
        }
        i += 1;
    }
    StubConfig {
        generation,
        checkpoint,
        state_store_dir,
        mode,
        side_effect_file,
        pid_file,
        start_delay_ms,
    }
}

fn write_checkpoint(cfg: &StubConfig, checkpoint: &str, generation: &str, replacement: &str) {
    let _ = fs::create_dir_all(&cfg.state_store_dir);
    let content = format!(
        "checkpoint={}\ngeneration={}\nreplacement={}\n",
        checkpoint, generation, replacement
    );
    let _ = fs::write(cfg.state_store_dir.join(checkpoint), content);
}

fn record_external_side_effect(cfg: &StubConfig, generation: &str) {
    if let Some(path) = &cfg.side_effect_file {
        let content = format!(
            "external side effect payment-capture-001 recorded at generation {}; not reversed by rollback\n",
            generation
        );
        let _ = fs::write(path, content);
    }
}

fn emit<T: Into<String>>(line: T) {
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(line.into().as_bytes());
    let _ = out.write_all(b"\n");
    let _ = out.flush();
}

fn main() {
    let cfg = parse_args();
    if cfg.mode == "crash-on-start" {
        std::process::exit(1);
    }
    if cfg.start_delay_ms > 0 {
        std::thread::sleep(std::time::Duration::from_millis(cfg.start_delay_ms));
    }
    // `timeout-once`: the first worker instance started against a fresh
    // state-store directory answers nothing (health timeout); the restarted
    // worker instance is healthy. Used by probes/tests of timeout -> restart.
    let mode = if cfg.mode == "timeout-once" {
        let _ = fs::create_dir_all(&cfg.state_store_dir);
        let marker = cfg.state_store_dir.join("..").join("timeout-once.marker");
        if marker.exists() {
            "normal".to_string()
        } else {
            let _ = fs::write(&marker, b"first worker timed out\n");
            "no-response".to_string()
        }
    } else {
        cfg.mode.clone()
    };
    if let Some(pid_file) = &cfg.pid_file {
        let _ = fs::write(pid_file, format!("{}\n", std::process::id()));
    }
    // Initial checkpoint must be readable by the supervisor before recovery.
    write_checkpoint(&cfg, &cfg.checkpoint, &cfg.generation, "-");

    let mut generation = cfg.generation.clone();
    let mut checkpoint = cfg.checkpoint.clone();
    let mut observed_replacements: i64 = 0;
    let mut last_heartbeat_seq: i64 = 0;

    let stdin = std::io::stdin();
    let mut reader = stdin.lock();
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => std::process::exit(0),
            Ok(_) => {}
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let msg = match parse_message(trimmed) {
            Ok(m) => m,
            Err(_) => continue,
        };
        match msg {
            ProtocolMessage::HealthRequest(req) => {
                if mode == "no-response" {
                    continue;
                }
                last_heartbeat_seq += 1;
                let status = match mode.as_str() {
                    "unhealthy" => HealthStatus::Unhealthy,
                    "degraded" => HealthStatus::Degraded,
                    _ => HealthStatus::Healthy,
                };
                let resp = HealthResponse {
                    supervisor_id: req.supervisor_id,
                    probe_seq: req.probe_seq,
                    target_process_id: req.target_process_id,
                    generation: generation.clone(),
                    status,
                    last_heartbeat_seq,
                    durable_state_checkpoint: checkpoint.clone(),
                    observed_replacements,
                    detail: None,
                };
                emit(resp.to_json().to_string_compact());
            }
            ProtocolMessage::ControlRequest(req) => match req.op {
                ControlOp::Health | ControlOp::Status => {
                    let resp = control_response(
                        req.op,
                        true,
                        &generation,
                        &checkpoint,
                        observed_replacements,
                        None,
                        None,
                    );
                    emit(resp.to_json().to_string_compact());
                }
                ControlOp::Replace => {
                    if mode == "kill-on-replace" {
                        // Simulates a worker dying after the durable pending
                        // write and before the shift commits.
                        std::process::exit(0);
                    }
                    let migration = req
                        .contract
                        .as_ref()
                        .map(|c| c.migration_id.clone())
                        .unwrap_or_else(|| "-".to_string());
                    if let Some(contract) = &req.contract {
                        if !contract.validated {
                            let resp = control_response(
                                req.op,
                                false,
                                &generation,
                                &checkpoint,
                                observed_replacements,
                                Some("REVO-ERR-MIGRATION-VALIDATION".to_string()),
                                Some("migration contract not validated".to_string()),
                            );
                            emit(resp.to_json().to_string_compact());
                            continue;
                        }
                    }
                    generation = req.generation.clone();
                    observed_replacements += 1;
                    checkpoint = format!("cp-{:04}", 1 + observed_replacements);
                    write_checkpoint(&cfg, &checkpoint, &generation, &migration);
                    record_external_side_effect(&cfg, &generation);
                    let resp = control_response(
                        req.op,
                        true,
                        &generation,
                        &checkpoint,
                        observed_replacements,
                        None,
                        None,
                    );
                    emit(resp.to_json().to_string_compact());
                }
                ControlOp::Rollback => {
                    if mode == "kill-on-rollback" {
                        std::process::exit(0);
                    }
                    generation = req.generation.clone();
                    write_checkpoint(&cfg, &checkpoint, &generation, "rollback");
                    let resp = control_response(
                        req.op,
                        true,
                        &generation,
                        &checkpoint,
                        observed_replacements,
                        None,
                        None,
                    );
                    emit(resp.to_json().to_string_compact());
                }
                ControlOp::Shutdown => {
                    let resp = control_response(
                        req.op,
                        true,
                        &generation,
                        &checkpoint,
                        observed_replacements,
                        None,
                        None,
                    );
                    emit(resp.to_json().to_string_compact());
                    std::process::exit(0);
                }
            },
            ProtocolMessage::HealthResponse(_) | ProtocolMessage::ControlResponse(_) => {}
        }
    }
}

fn control_response(
    op: ControlOp,
    ok: bool,
    generation: &str,
    checkpoint: &str,
    observed_replacements: i64,
    rejection_code: Option<String>,
    detail: Option<String>,
) -> ControlResponse {
    ControlResponse {
        op,
        ok,
        generation: generation.to_string(),
        durable_state_checkpoint: checkpoint.to_string(),
        observed_replacements,
        rejection_code,
        detail,
    }
}

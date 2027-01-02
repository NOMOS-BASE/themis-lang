// SPDX-License-Identifier: Apache-2.0

//! `themis-run`: compute the effective runtime resource limits, translate them
//! into the `THEMIS_RESOURCE_*` environment contract, spawn the application,
//! pass its arguments through and supervise it as a best-effort watchdog.

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use crate::config;
use crate::detect::detect;
use crate::env::{
    ambient_requested, ambient_snapshot, apply_to_command, ENV_CPU_BUDGET_US, ENV_CPU_RATE_PERCENT,
    ENV_HOST_PREFLIGHT, ENV_JOBS, ENV_MAX_TASKS, ENV_MAX_THREADS, ENV_MEMORY_LIMIT_BYTES,
    ENV_MEMORY_METRIC,
};
use crate::error::{RunnerError, EXIT_CPU_BUDGET, EXIT_IO, EXIT_MEMORY_QUOTA, EXIT_TASK_LIMIT};
use crate::flags::{self, Parsed, RunArgs, USAGE, VERSION};
use crate::host_memory;
use crate::policy::{compute, Computed, Effective, MemoryPreflight, Requested};
use crate::preflight::{self, HostThresholds, PreflightDecision};
use crate::record::{ChildFacts, RunRecord, WatchdogFacts};
use crate::sys;

pub const TOOL: &str = "themis-run";
pub const VERSION_TAG: &str = "0.0.1";

/// Watchdog poll interval.
const POLL_INTERVAL: Duration = Duration::from_millis(20);
/// Grace above the memory budget before the wrapper kills the child. The
/// runtime's own quota should fire first; this covers a runtime that does not
/// honour the environment contract or an unaccounted allocation.
const MEMORY_GRACE_MIN: u64 = 32 * 1024 * 1024;
/// Grace above the absolute CPU-time budget.
const CPU_GRACE_US: u64 = 250_000;
/// Time between SIGTERM and SIGKILL for a child that ignores termination.
const KILL_AFTER: Duration = Duration::from_millis(150);

fn print_error(error: &RunnerError) {
    eprintln!("{}: {}", TOOL, error.rendered());
    if error.code == "RES-E-USAGE" || error.code == "RES-E-USAGE-DUPLICATE" {
        eprintln!("{}", USAGE);
    }
}

fn env_has(vars: &[(String, String)], name: &str) -> bool {
    vars.iter().any(|(key, _)| key == name)
}

fn merge_requested(
    flags: &RunArgs,
    ambient_vars: &[(String, String)],
    ambient: &Requested,
    config_requested: &Requested,
) -> Requested {
    let present = flags.present;
    let pick_u32 = |flag_value: Option<u32>,
                    flag_present: bool,
                    env_name: &str,
                    env_value: Option<u32>,
                    config_value: Option<u32>|
     -> Option<u32> {
        if flag_present {
            flag_value
        } else if env_has(ambient_vars, env_name) {
            env_value
        } else {
            config_value
        }
    };
    Requested {
        jobs: pick_u32(
            flags.requested.jobs,
            present.jobs,
            ENV_JOBS,
            ambient.jobs,
            config_requested.jobs,
        ),
        max_tasks: pick_u32(
            flags.requested.max_tasks,
            present.max_tasks,
            ENV_MAX_TASKS,
            ambient.max_tasks,
            config_requested.max_tasks,
        ),
        max_threads: pick_u32(
            flags.requested.max_threads,
            present.max_threads,
            ENV_MAX_THREADS,
            ambient.max_threads,
            config_requested.max_threads,
        ),
        memory_limit_bytes: if present.memory_limit {
            flags.requested.memory_limit_bytes
        } else if env_has(ambient_vars, ENV_MEMORY_LIMIT_BYTES) {
            ambient.memory_limit_bytes
        } else {
            config_requested.memory_limit_bytes
        },
        cpu_budget_us: if present.cpu_budget {
            flags.requested.cpu_budget_us
        } else if env_has(ambient_vars, ENV_CPU_BUDGET_US) {
            ambient.cpu_budget_us
        } else {
            config_requested.cpu_budget_us
        },
        cpu_rate_percent: pick_u32(
            flags.requested.cpu_rate_percent,
            present.cpu_rate,
            ENV_CPU_RATE_PERCENT,
            ambient.cpu_rate_percent,
            config_requested.cpu_rate_percent,
        ),
        memory_metric: if present.memory_metric {
            flags.requested.memory_metric
        } else if env_has(ambient_vars, ENV_MEMORY_METRIC) {
            ambient.memory_metric
        } else {
            config_requested.memory_metric
        },
        host_memory_preflight: if present.memory_preflight {
            flags.requested.host_memory_preflight
        } else if env_has(ambient_vars, ENV_HOST_PREFLIGHT) {
            ambient.host_memory_preflight
        } else {
            config_requested.host_memory_preflight
        },
    }
}

fn summary_line(computed: &Computed) -> String {
    let effective = &computed.effective;
    format!(
        "{}: resources policy={} jobs={} tasks={} threads={} memory_bytes={} memory_metric={} cpu_rate={} cpu_budget_us={}",
        TOOL,
        computed.policy,
        effective.jobs,
        effective.max_tasks,
        effective.max_threads,
        effective.memory_limit_bytes,
        effective.memory_metric.as_str(),
        effective.cpu_rate_percent,
        effective.cpu_budget_us
    )
}

fn spawn_failure(program: &OsString, error: std::io::Error) -> (i32, RunnerError) {
    let (exit, kind) = match error.kind() {
        std::io::ErrorKind::NotFound => (127i32, "was not found"),
        std::io::ErrorKind::PermissionDenied => (126i32, "is not executable"),
        _ => (126i32, "could not be executed"),
    };
    (
        exit,
        RunnerError::new(
            "RES-E-SPAWN",
            format!(
                "program `{}` {}: {}",
                program.to_string_lossy(),
                kind,
                error
            ),
            exit,
        ),
    )
}

struct Outcome {
    exit_status: i32,
    code: Option<&'static str>,
    child: ChildFacts,
    watchdog: WatchdogFacts,
    events: Vec<(&'static str, String)>,
}

#[cfg(unix)]
fn exit_signal(status: &ExitStatus) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt;
    status.signal()
}

#[cfg(not(unix))]
fn exit_signal(_status: &ExitStatus) -> Option<i32> {
    None
}

fn supervise(mut child: Child, effective: &Effective, verbose: bool) -> Outcome {
    let start = Instant::now();
    let pid = child.id();
    let mut child_facts = ChildFacts::default();
    let mut watchdog = WatchdogFacts {
        memory_metric: effective.memory_metric,
        ..WatchdogFacts::default()
    };
    let mut events: Vec<(&'static str, String)> = Vec::new();
    let mut forwarded_signal: Option<i32> = None;
    let mut kill_deadline: Option<Instant> = None;
    let memory_threshold = effective
        .memory_limit_bytes
        .saturating_add(MEMORY_GRACE_MIN.max(effective.memory_limit_bytes / 10));
    let cpu_threshold = if effective.cpu_budget_us > 0 {
        Some(effective.cpu_budget_us.saturating_add(CPU_GRACE_US))
    } else {
        None
    };

    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(error) => {
                // A wait error is not recoverable; terminate and report.
                let _ = sys::signal_group(pid, sys::SIGKILL);
                events.push((
                    "RES-E-SUPERVISE",
                    format!("waiting for the application failed: {}", error),
                ));
                break child.wait().unwrap_or_else(|_| {
                    // Fabricate a status through a signal of our own; this path
                    // is unreachable on a healthy OS.
                    std::process::exit(EXIT_IO)
                });
            }
        }
        if let Some(signal) = sys::take_signal() {
            if forwarded_signal.is_none() {
                forwarded_signal = Some(signal);
                sys::signal_group(pid, signal);
                events.push((
                    "RES-W-SIGNAL-FORWARDED",
                    format!(
                        "forwarded {} to the application process group",
                        sys::signal_name(signal)
                    ),
                ));
            } else {
                sys::signal_group(pid, sys::SIGKILL);
            }
        }
        if let Some(deadline) = kill_deadline {
            if Instant::now() >= deadline {
                sys::signal_group(pid, sys::SIGKILL);
                kill_deadline = None;
            }
        }
        let sample = sys::sample_child(pid);
        if let Some(resident) = sample.resident_bytes {
            child_facts.resident_bytes = Some(
                child_facts
                    .resident_bytes
                    .map_or(resident, |current| current.max(resident)),
            );
        }
        if let Some(footprint) = sample.footprint_bytes {
            child_facts.footprint_bytes = Some(
                child_facts
                    .footprint_bytes
                    .map_or(footprint, |current| current.max(footprint)),
            );
        }
        if let Some(selected) = sample.memory_bytes(effective.memory_metric) {
            child_facts.peak_rss_bytes = Some(
                child_facts
                    .peak_rss_bytes
                    .map_or(selected, |current| current.max(selected)),
            );
        }
        if let Some(cpu) = sample.cpu_us {
            child_facts.cpu_us = Some(child_facts.cpu_us.map_or(cpu, |current| current.max(cpu)));
        }
        if !watchdog.triggered {
            if let Some(selected) = sample.memory_bytes(effective.memory_metric) {
                if selected > memory_threshold {
                    watchdog.triggered = true;
                    watchdog.kind = "memory";
                    watchdog.observed_bytes = Some(selected);
                    watchdog.resident_bytes = sample.resident_bytes;
                    watchdog.footprint_bytes = sample.footprint_bytes;
                    sys::signal_group(pid, sys::SIGTERM);
                    kill_deadline = Some(Instant::now() + KILL_AFTER);
                }
            }
            if !watchdog.triggered {
                if let (Some(limit), Some(cpu)) = (cpu_threshold, sample.cpu_us) {
                    if cpu > limit {
                        watchdog.triggered = true;
                        watchdog.kind = "cpu";
                        watchdog.observed_cpu_us = Some(cpu);
                        watchdog.resident_bytes = sample.resident_bytes;
                        watchdog.footprint_bytes = sample.footprint_bytes;
                        sys::signal_group(pid, sys::SIGTERM);
                        kill_deadline = Some(Instant::now() + KILL_AFTER);
                    }
                }
            }
        }
        std::thread::sleep(POLL_INTERVAL);
    };

    child_facts.wall_us = start.elapsed().as_micros().min(u128::from(u64::MAX)) as u64;
    child_facts.exit_code = status.code();
    child_facts.signal = exit_signal(&status);

    if watchdog.triggered {
        let (exit_status, code, message) = match watchdog.kind {
            "memory" => (
                EXIT_MEMORY_QUOTA,
                "RES-E-MEMORY-QUOTA",
                format!(
                    "application exceeded the memory budget of {} bytes (metric={} observed={} bytes; resident={} bytes, footprint={} bytes); terminated by the wrapper watchdog",
                    effective.memory_limit_bytes,
                    effective.memory_metric.as_str(),
                    watchdog.observed_bytes.unwrap_or(0),
                    watchdog.resident_bytes.unwrap_or(0),
                    watchdog.footprint_bytes.unwrap_or(0)
                ),
            ),
            _ => (
                EXIT_CPU_BUDGET,
                "RES-E-CPU-BUDGET",
                format!(
                    "application exceeded the CPU budget of {} us (observed {} us); terminated by the wrapper watchdog",
                    effective.cpu_budget_us,
                    watchdog.observed_cpu_us.unwrap_or(0)
                ),
            ),
        };
        events.push((code, message));
        return Outcome {
            exit_status,
            code: Some(code),
            child: child_facts,
            watchdog,
            events,
        };
    }

    if let Some(signal) = forwarded_signal {
        return Outcome {
            exit_status: 128 + signal,
            code: Some("RES-E-APP-SIGNAL"),
            child: child_facts,
            watchdog,
            events,
        };
    }
    if let Some(signal) = child_facts.signal {
        let exit_status = match signal {
            // The runtime's own CPU budget may have been backed by RLIMIT_CPU
            // in a future profile; a SIGXCPU with a configured budget is
            // reported as the resource failure it represents.
            sys::SIGXCPU if effective.cpu_budget_us > 0 => EXIT_CPU_BUDGET,
            other => 128 + other,
        };
        let code = if exit_status == EXIT_CPU_BUDGET {
            "RES-E-CPU-BUDGET"
        } else {
            "RES-E-APP-SIGNAL"
        };
        let message = if exit_status == EXIT_CPU_BUDGET {
            format!(
                "application exceeded the CPU budget of {} us (terminated by {})",
                effective.cpu_budget_us,
                sys::signal_name(signal)
            )
        } else {
            format!(
                "application terminated by signal {} ({}); if the system killed it for memory, reduce --memory-limit or check the resource report",
                signal,
                sys::signal_name(signal)
            )
        };
        events.push((code, message));
        return Outcome {
            exit_status,
            code: Some(code),
            child: child_facts,
            watchdog,
            events,
        };
    }

    let code = child_facts.exit_code.unwrap_or(0);
    let exit_status = code & 0xFF;
    let mapped = match exit_status {
        EXIT_MEMORY_QUOTA => Some("RES-E-MEMORY-QUOTA"),
        EXIT_CPU_BUDGET => Some("RES-E-CPU-BUDGET"),
        EXIT_TASK_LIMIT => Some("RES-E-TASK-LIMIT"),
        _ => None,
    };
    if verbose {
        // The application's own diagnostics already explain a fail-fast;
        // verbose mode only confirms the status mapping.
        if let Some(mapped) = mapped {
            eprintln!(
                "{}: application exited with resource status {} ({})",
                TOOL, exit_status, mapped
            );
        }
    }
    Outcome {
        exit_status,
        code: mapped,
        child: child_facts,
        watchdog,
        events,
    }
}

/// Run one `themis-run` invocation and return the process exit status.
pub fn run(args: Vec<OsString>) -> i32 {
    let parsed = match flags::parse(&args) {
        Ok(parsed) => parsed,
        Err(error) => {
            print_error(&error);
            return error.exit_code;
        }
    };
    let run_args = match parsed {
        Parsed::Help => {
            print!("{}", USAGE);
            return 0;
        }
        Parsed::Version => {
            println!("{}", VERSION);
            return 0;
        }
        Parsed::Run(run_args) => run_args,
    };

    let ambient_vars = match ambient_snapshot() {
        Ok(vars) => vars,
        Err(error) => {
            print_error(&error);
            return error.exit_code;
        }
    };
    let ambient = match ambient_requested() {
        Ok(requested) => requested,
        Err(error) => {
            print_error(&error);
            return error.exit_code;
        }
    };
    let config_requested = match &run_args.resource_config {
        Some(path) => match config::load(&PathBuf::from(path)) {
            Ok(requested) => requested,
            Err(error) => {
                print_error(&error);
                return error.exit_code;
            }
        },
        None => Requested::default(),
    };
    let requested = merge_requested(&run_args, &ambient_vars, &ambient, &config_requested);

    let detected = detect();
    let computed = match compute(&detected, &requested) {
        Ok(computed) => computed,
        Err(error) => {
            print_error(&error);
            return error.exit_code;
        }
    };
    for warning in &computed.rendered {
        eprintln!("{}: {}: {}", TOOL, warning.code, warning.message);
    }
    if run_args.verbose {
        eprintln!("{}", summary_line(&computed));
    }

    // Host-memory preflight: one fresh sample before any child is spawned.
    // Off (the default) takes no sample and keeps the pre-preflight behavior.
    let preflight_mode = requested.host_memory_preflight.unwrap_or_default();
    let thresholds = HostThresholds {
        min_free_percent: run_args
            .host_min_free_percent
            .unwrap_or(preflight::DEFAULT_MIN_FREE_PERCENT),
        min_swap_free_mb: run_args
            .host_min_swap_free_mb
            .unwrap_or(preflight::DEFAULT_MIN_SWAP_FREE_MB),
    };
    let sample = if preflight_mode == MemoryPreflight::Off {
        None
    } else {
        host_memory::sample()
    };
    let preflight = preflight::evaluate(
        preflight_mode,
        sample.as_ref(),
        requested.memory_limit_bytes,
        computed.effective.memory_limit_bytes,
        &thresholds,
    );
    if run_args.verbose {
        eprintln!("{}: {}", TOOL, preflight::verbose_line(&preflight));
    }
    let mut preflight_events: Vec<(&'static str, String)> = Vec::new();
    match preflight.decision {
        PreflightDecision::Refuse => {
            // Refuse before spawning: no child process is created. The report
            // is still written when requested, with the refusal status and the
            // host sample.
            let message = preflight::diagnostic(&preflight);
            let error = RunnerError::host_memory(message.clone());
            print_error(&error);
            preflight_events.push(("RES-E-HOST-MEMORY", message));
            if let Some(report_path) = &run_args.resource_report {
                let mut events: Vec<(&'static str, String)> = computed
                    .rendered
                    .iter()
                    .map(|warning| (warning.code, warning.message.clone()))
                    .collect();
                events.extend(preflight_events.iter().cloned());
                let record = RunRecord {
                    tool: TOOL,
                    version: VERSION_TAG,
                    policy: computed.policy,
                    requested: &requested,
                    effective: &computed.effective,
                    detected: &detected,
                    program: run_args.program.to_string_lossy().into_owned(),
                    argc: run_args.program_args.len(),
                    events: &events,
                    child: ChildFacts::default(),
                    watchdog: WatchdogFacts {
                        memory_metric: computed.effective.memory_metric,
                        ..WatchdogFacts::default()
                    },
                    exit_status: error.exit_code,
                    code: Some("RES-E-HOST-MEMORY"),
                    preflight: &preflight,
                };
                if let Err(error) = crate::record::write_record(
                    &PathBuf::from(report_path),
                    &crate::record::render(&record),
                ) {
                    print_error(&error);
                }
            }
            return error.exit_code;
        }
        PreflightDecision::Warn | PreflightDecision::Unavailable => {
            // warn mode (and an unavailable sample in either enabled mode):
            // print one warning and launch the child unchanged.
            let message = preflight::diagnostic(&preflight);
            eprintln!("{}: RES-W-HOST-MEMORY: {}", TOOL, message);
            preflight_events.push(("RES-W-HOST-MEMORY", message));
        }
        PreflightDecision::Pass | PreflightDecision::Skipped => {}
    }

    let mut command = Command::new(&run_args.program);
    command
        .args(&run_args.program_args)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    apply_to_command(
        &mut command,
        &computed.effective,
        &detected,
        computed.policy,
    );
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // The child becomes its own process group leader so signal forwarding
        // and watchdog termination reach the whole application tree and never
        // the wrapper itself.
        command.process_group(0);
        // Backstop for the runtime's own CPU checkpoints: RLIMIT_CPU has
        // one-second granularity, so it is rounded up and delivers SIGXCPU.
        let cpu_seconds = if computed.effective.cpu_budget_us > 0 {
            (computed.effective.cpu_budget_us.saturating_add(999_999) / 1_000_000).max(1)
        } else {
            0
        };
        if cpu_seconds > 0 {
            // SAFETY: the closure calls only async-signal-safe setrlimit before
            // exec and captures no memory that is not trivially copied.
            unsafe {
                command.pre_exec(move || {
                    sys::apply_cpu_rlimit(cpu_seconds);
                    Ok(())
                });
            }
        }
    }
    sys::reset_signal();
    sys::install_signal_handlers();
    let child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            let (exit_status, runner_error) = spawn_failure(&run_args.program, error);
            print_error(&runner_error);
            if let Some(report_path) = &run_args.resource_report {
                let mut events = computed
                    .rendered
                    .iter()
                    .map(|warning| (warning.code, warning.message.clone()))
                    .collect::<Vec<_>>();
                events.extend(preflight_events.iter().cloned());
                let record = RunRecord {
                    tool: TOOL,
                    version: VERSION_TAG,
                    policy: computed.policy,
                    requested: &requested,
                    effective: &computed.effective,
                    detected: &detected,
                    program: run_args.program.to_string_lossy().into_owned(),
                    argc: run_args.program_args.len(),
                    events: &events,
                    child: ChildFacts {
                        exit_code: None,
                        signal: None,
                        peak_rss_bytes: None,
                        resident_bytes: None,
                        footprint_bytes: None,
                        cpu_us: None,
                        wall_us: 0,
                    },
                    watchdog: WatchdogFacts {
                        memory_metric: computed.effective.memory_metric,
                        ..WatchdogFacts::default()
                    },
                    exit_status,
                    code: Some("RES-E-SPAWN"),
                    preflight: &preflight,
                };
                if let Err(error) = crate::record::write_record(
                    &PathBuf::from(report_path),
                    &crate::record::render(&record),
                ) {
                    print_error(&error);
                }
            }
            return exit_status;
        }
    };

    let mut outcome = supervise(child, &computed.effective, run_args.verbose);
    for (code, message) in &outcome.events {
        if code.starts_with("RES-E-") {
            eprintln!("{}: {}: {}", TOOL, code, message);
        }
    }
    // Warnings precede watchdog/signal events in the record.
    let mut events: Vec<(&'static str, String)> = computed
        .rendered
        .iter()
        .map(|warning| (warning.code, warning.message.clone()))
        .collect();
    events.extend(preflight_events);
    events.append(&mut outcome.events);

    if let Some(report_path) = &run_args.resource_report {
        let record = RunRecord {
            tool: TOOL,
            version: VERSION_TAG,
            policy: computed.policy,
            requested: &requested,
            effective: &computed.effective,
            detected: &detected,
            program: run_args.program.to_string_lossy().into_owned(),
            argc: run_args.program_args.len(),
            events: &events,
            child: outcome.child.clone(),
            watchdog: outcome.watchdog.clone(),
            exit_status: outcome.exit_status,
            code: outcome.code,
            preflight: &preflight,
        };
        if let Err(error) = crate::record::write_record(
            &PathBuf::from(report_path),
            &crate::record::render(&record),
        ) {
            print_error(&error);
            if outcome.exit_status == 0 {
                outcome.exit_status = EXIT_IO;
            }
        }
    }
    outcome.exit_status
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flags::FieldPresence;
    use crate::policy::{MemoryMetric, MemoryPreflight};

    #[test]
    fn merge_prefers_flags_then_environment_then_config() {
        let mut flags = RunArgs {
            requested: Requested::default(),
            present: FieldPresence::default(),
            resource_config: None,
            resource_report: None,
            host_min_free_percent: None,
            host_min_swap_free_mb: None,
            verbose: false,
            program: OsString::from("prog"),
            program_args: Vec::new(),
        };
        flags.requested.jobs = Some(5);
        flags.present.jobs = true;
        let ambient_vars = vec![
            (ENV_JOBS.to_string(), "3".to_string()),
            (ENV_MAX_TASKS.to_string(), "9".to_string()),
        ];
        let ambient = Requested {
            jobs: Some(3),
            max_tasks: Some(9),
            ..Requested::default()
        };
        let config = Requested {
            jobs: Some(2),
            max_tasks: Some(20),
            max_threads: Some(8),
            ..Requested::default()
        };
        let merged = merge_requested(&flags, &ambient_vars, &ambient, &config);
        assert_eq!(merged.jobs, Some(5));
        assert_eq!(merged.max_tasks, Some(9));
        assert_eq!(merged.max_threads, Some(8));
    }

    #[test]
    fn explicit_auto_flag_suppresses_lower_layers() {
        let flags = RunArgs {
            requested: Requested::default(),
            present: FieldPresence {
                jobs: true,
                ..FieldPresence::default()
            },
            resource_config: None,
            resource_report: None,
            host_min_free_percent: None,
            host_min_swap_free_mb: None,
            verbose: false,
            program: OsString::from("prog"),
            program_args: Vec::new(),
        };
        let ambient_vars = vec![(ENV_JOBS.to_string(), "3".to_string())];
        let ambient = Requested {
            jobs: Some(3),
            ..Requested::default()
        };
        let merged = merge_requested(&flags, &ambient_vars, &ambient, &Requested::default());
        assert_eq!(merged.jobs, None);
    }

    #[test]
    fn memory_metric_precedence_is_flag_then_env_then_config() {
        let base_flags = RunArgs {
            requested: Requested::default(),
            present: FieldPresence::default(),
            resource_config: None,
            resource_report: None,
            host_min_free_percent: None,
            host_min_swap_free_mb: None,
            verbose: false,
            program: OsString::from("prog"),
            program_args: Vec::new(),
        };
        let config = Requested {
            memory_metric: Some(MemoryMetric::Rss),
            ..Requested::default()
        };
        let merged = merge_requested(&base_flags, &[], &Requested::default(), &config);
        assert_eq!(merged.memory_metric, Some(MemoryMetric::Rss));

        let ambient_vars = vec![(ENV_MEMORY_METRIC.to_string(), "footprint".to_string())];
        let ambient = Requested {
            memory_metric: Some(MemoryMetric::Footprint),
            ..Requested::default()
        };
        let merged = merge_requested(&base_flags, &ambient_vars, &ambient, &config);
        assert_eq!(merged.memory_metric, Some(MemoryMetric::Footprint));

        let mut flags = base_flags;
        flags.requested.memory_metric = Some(MemoryMetric::Rss);
        flags.present.memory_metric = true;
        let merged = merge_requested(&flags, &ambient_vars, &ambient, &config);
        assert_eq!(merged.memory_metric, Some(MemoryMetric::Rss));
    }

    #[test]
    fn memory_preflight_precedence_is_flag_then_env_then_config_then_default() {
        let base_flags = RunArgs {
            requested: Requested::default(),
            present: FieldPresence::default(),
            resource_config: None,
            resource_report: None,
            host_min_free_percent: None,
            host_min_swap_free_mb: None,
            verbose: false,
            program: OsString::from("prog"),
            program_args: Vec::new(),
        };
        let config = Requested {
            host_memory_preflight: Some(MemoryPreflight::Refuse),
            ..Requested::default()
        };
        // Default (no flag, no env, no config) resolves to None -> off.
        let merged = merge_requested(
            &base_flags,
            &[],
            &Requested::default(),
            &Requested::default(),
        );
        assert_eq!(merged.host_memory_preflight, None);
        // Config is the lowest layer.
        let merged = merge_requested(&base_flags, &[], &Requested::default(), &config);
        assert_eq!(merged.host_memory_preflight, Some(MemoryPreflight::Refuse));
        // Ambient env overrides config even when the config sets refuse.
        let ambient_vars = vec![(ENV_HOST_PREFLIGHT.to_string(), "warn".to_string())];
        let ambient = Requested {
            host_memory_preflight: Some(MemoryPreflight::Warn),
            ..Requested::default()
        };
        let merged = merge_requested(&base_flags, &ambient_vars, &ambient, &config);
        assert_eq!(merged.host_memory_preflight, Some(MemoryPreflight::Warn));
        // Flag overrides both; explicit --memory-preflight off is present and
        // suppresses the env and config values.
        let mut flags = base_flags;
        flags.requested.host_memory_preflight = Some(MemoryPreflight::Off);
        flags.present.memory_preflight = true;
        let merged = merge_requested(&flags, &ambient_vars, &ambient, &config);
        assert_eq!(merged.host_memory_preflight, Some(MemoryPreflight::Off));
    }
}

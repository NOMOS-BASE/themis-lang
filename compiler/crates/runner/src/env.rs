// SPDX-License-Identifier: Apache-2.0

//! Environment contract between `themis-run` (and any supervisor) and the
//! runtime that executes a Themis program.
//!
//! Every variable starts with `THEMIS_RESOURCE_`. The wrapper writes concrete
//! effective values after removing every inherited `THEMIS_RESOURCE_*`
//! variable, so the child cannot observe a stale or conflicting value. A
//! runtime launched directly reads the same variables itself.

use std::ffi::OsString;
use std::process::Command;

use crate::detect::Detected;
use crate::error::RunnerError;
use crate::policy::{Effective, MemoryMetric, MemoryPreflight, Requested};

pub const ENV_PREFIX: &str = "THEMIS_RESOURCE_";

pub const ENV_MEMORY_LIMIT_BYTES: &str = "THEMIS_RESOURCE_MEMORY_LIMIT_BYTES";
/// Wrapper-only ambient selector for the memory watchdog sample. It is read
/// from the wrapper's inherited environment (and config/flag precedence) but
/// is not one of the nine runtime contract variables written to the child.
pub const ENV_MEMORY_METRIC: &str = "THEMIS_RESOURCE_MEMORY_METRIC";
/// Wrapper-only ambient selector for the host-memory preflight mode
/// (`off`, `warn`, `refuse`; empty/`auto` means unset). Read from the
/// wrapper's inherited environment but not written to the child; like the
/// memory metric it is stripped from the child by the `THEMIS_RESOURCE_*`
/// prefix removal.
pub const ENV_HOST_PREFLIGHT: &str = "THEMIS_RESOURCE_HOST_PREFLIGHT";
pub const ENV_JOBS: &str = "THEMIS_RESOURCE_JOBS";
pub const ENV_MAX_TASKS: &str = "THEMIS_RESOURCE_MAX_TASKS";
pub const ENV_MAX_THREADS: &str = "THEMIS_RESOURCE_MAX_THREADS";
pub const ENV_CPU_BUDGET_US: &str = "THEMIS_RESOURCE_CPU_BUDGET_US";
pub const ENV_CPU_RATE_PERCENT: &str = "THEMIS_RESOURCE_CPU_RATE_PERCENT";
pub const ENV_TOTAL_CORES: &str = "THEMIS_RESOURCE_TOTAL_CORES";
pub const ENV_USABLE_CORES: &str = "THEMIS_RESOURCE_USABLE_CORES";
pub const ENV_POLICY: &str = "THEMIS_RESOURCE_POLICY";

/// Transitional aliases for the task scheduler design
/// (`docs/design/runtime-task-scheduler.md`) for the overlapping knobs.
/// `THEMIS_RESOURCE_*` is the canonical contract and the scheduler consumes
/// those names; these aliases are optional compatibility values that the
/// wrapper still writes and may be removed once the scheduler reads the
/// canonical names. `THEMIS_RUNTIME_TASK_MEMORY` is a scheduler-owned
/// sub-budget, distinct from the runtime-wide
/// `THEMIS_RESOURCE_MEMORY_LIMIT_BYTES`.
pub const ALIAS_WORKERS: &str = "THEMIS_RUNTIME_WORKERS";
pub const ALIAS_TASK_QUEUE: &str = "THEMIS_RUNTIME_TASK_QUEUE";
pub const ALIAS_TASK_MEMORY: &str = "THEMIS_RUNTIME_TASK_MEMORY";
pub const SCHEDULER_ALIASES: [&str; 3] = [ALIAS_WORKERS, ALIAS_TASK_QUEUE, ALIAS_TASK_MEMORY];

/// All variable names in the contract, in a stable order.
pub const CONTRACT_VARIABLES: [&str; 9] = [
    ENV_MEMORY_LIMIT_BYTES,
    ENV_JOBS,
    ENV_MAX_TASKS,
    ENV_MAX_THREADS,
    ENV_CPU_BUDGET_US,
    ENV_CPU_RATE_PERCENT,
    ENV_TOTAL_CORES,
    ENV_USABLE_CORES,
    ENV_POLICY,
];

fn parse_u32_var(name: &str, raw: &str, code: &'static str) -> Result<Option<u32>, RunnerError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    match trimmed.parse::<u32>() {
        Ok(value) if value <= u32::MAX => Ok(Some(value)),
        _ => Err(RunnerError::usage(
            code,
            format!(
                "environment variable {} expects an integer or auto, found `{}`",
                name, raw
            ),
        )),
    }
}

fn lookup<'a>(vars: &'a [(String, String)], name: &str) -> Option<&'a str> {
    vars.iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

/// Parse the resource variables of a snapshot. Used by the wrapper for the
/// ambient environment and by a runtime that reads its own environment.
pub fn parse_snapshot(vars: &[(String, String)]) -> Result<Requested, RunnerError> {
    let mut requested = Requested::default();
    if let Some(raw) = lookup(vars, ENV_MEMORY_LIMIT_BYTES) {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("auto") {
            // The environment variable carries an exact byte count, not a
            // unit-suffixed command-line size.
            if !trimmed.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(RunnerError::usage(
                    "RES-E-MEMORY-FORMAT",
                    format!(
                        "environment variable {} expects a decimal byte count or auto, found `{}`",
                        ENV_MEMORY_LIMIT_BYTES, raw
                    ),
                ));
            }
            requested.memory_limit_bytes = Some(trimmed.parse::<u64>().map_err(|_| {
                RunnerError::usage(
                    "RES-E-MEMORY-FORMAT",
                    format!(
                        "environment variable {} is out of range, found `{}`",
                        ENV_MEMORY_LIMIT_BYTES, raw
                    ),
                )
            })?);
        }
    }
    if let Some(raw) = lookup(vars, ENV_MEMORY_METRIC) {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("auto") {
            requested.memory_metric = Some(MemoryMetric::parse(trimmed).ok_or_else(|| {
                RunnerError::usage(
                    "RES-E-USAGE",
                    format!(
                        "environment variable {} expects rss or footprint, found `{}`",
                        ENV_MEMORY_METRIC, raw
                    ),
                )
            })?);
        }
    }
    if let Some(raw) = lookup(vars, ENV_HOST_PREFLIGHT) {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("auto") {
            requested.host_memory_preflight =
                Some(MemoryPreflight::parse(trimmed).ok_or_else(|| {
                    RunnerError::usage(
                        "RES-E-USAGE",
                        format!(
                            "environment variable {} expects off, warn or refuse, found `{}`",
                            ENV_HOST_PREFLIGHT, raw
                        ),
                    )
                })?);
        }
    }
    if let Some(raw) = lookup(vars, ENV_JOBS) {
        requested.jobs = parse_u32_var(ENV_JOBS, raw, "RES-E-JOBS-RANGE")?;
    }
    if let Some(raw) = lookup(vars, ENV_MAX_TASKS) {
        requested.max_tasks = parse_u32_var(ENV_MAX_TASKS, raw, "RES-E-TASKS-RANGE")?;
    }
    if let Some(raw) = lookup(vars, ENV_MAX_THREADS) {
        requested.max_threads = parse_u32_var(ENV_MAX_THREADS, raw, "RES-E-THREADS-RANGE")?;
    }
    if let Some(raw) = lookup(vars, ENV_CPU_BUDGET_US) {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("auto") {
            let micros = trimmed.parse::<u64>().map_err(|_| {
                RunnerError::usage(
                    "RES-E-CPU-BUDGET-FORMAT",
                    format!(
                        "environment variable {} expects a positive integer number of microseconds or auto, found `{}`",
                        ENV_CPU_BUDGET_US, raw
                    ),
                )
            })?;
            if micros == 0 {
                // Reviewer/task-30 contract: an explicit zero CPU budget is a
                // configuration error, never a silent no-cap. The wrapper
                // writes `auto` (not 0) when the effective budget is no-cap.
                return Err(RunnerError::usage(
                    "RES-E-CPU-BUDGET-FORMAT",
                    format!(
                        "environment variable {} expects a positive integer number of microseconds or auto, found `0`",
                        ENV_CPU_BUDGET_US
                    ),
                ));
            }
            requested.cpu_budget_us = Some(micros);
        }
    }
    if let Some(raw) = lookup(vars, ENV_CPU_RATE_PERCENT) {
        requested.cpu_rate_percent =
            parse_u32_var(ENV_CPU_RATE_PERCENT, raw, "RES-E-CPU-RATE-RANGE")?;
    }
    Ok(requested)
}

/// Read the ambient process environment into a stable snapshot. Non-resource
/// variables are ignored; non-UTF-8 resource values are a configuration error.
pub fn ambient_snapshot() -> Result<Vec<(String, String)>, RunnerError> {
    let mut vars = Vec::new();
    for (key, value) in std::env::vars_os() {
        let key_text = key.to_string_lossy();
        if !key_text.starts_with(ENV_PREFIX) {
            continue;
        }
        let value_text = value.to_string_lossy().into_owned();
        if value_text.contains('\u{fffd}') {
            return Err(RunnerError::usage(
                "RES-E-CONFIG",
                format!("environment variable {} is not valid UTF-8", key_text),
            ));
        }
        vars.push((key_text.into_owned(), value_text));
    }
    vars.sort();
    Ok(vars)
}

/// Read and parse the ambient resource environment in one step.
pub fn ambient_requested() -> Result<Requested, RunnerError> {
    parse_snapshot(&ambient_snapshot()?)
}

/// The concrete environment written to the child. Every contract variable is
/// present exactly once with an effective value; nothing is left to the child
/// to infer.
pub fn effective_pairs(
    effective: &Effective,
    detected: &Detected,
    policy: &str,
) -> Vec<(String, String)> {
    vec![
        (
            ENV_MEMORY_LIMIT_BYTES.to_string(),
            effective.memory_limit_bytes.to_string(),
        ),
        (ENV_JOBS.to_string(), effective.jobs.to_string()),
        (ENV_MAX_TASKS.to_string(), effective.max_tasks.to_string()),
        (
            ENV_MAX_THREADS.to_string(),
            effective.max_threads.to_string(),
        ),
        (
            ENV_CPU_BUDGET_US.to_string(),
            if effective.cpu_budget_us == 0 {
                // The runtime contract accepts absent/auto as no-cap and
                // rejects an explicit 0 as RES-E-CPU-BUDGET-FORMAT; keep all
                // nine variables present, using auto for no absolute cap.
                "auto".to_string()
            } else {
                effective.cpu_budget_us.to_string()
            },
        ),
        (
            ENV_CPU_RATE_PERCENT.to_string(),
            effective.cpu_rate_percent.to_string(),
        ),
        (
            ENV_TOTAL_CORES.to_string(),
            detected.cores_total.max(1).to_string(),
        ),
        (
            ENV_USABLE_CORES.to_string(),
            detected.cores_usable.max(1).to_string(),
        ),
        (ENV_POLICY.to_string(), policy.to_string()),
    ]
}

/// Scheduler-design aliases for the overlapping knobs. The queue alias is
/// `max(1, max_tasks - jobs)`; the memory alias is the effective runtime
/// budget rounded down to whole MiB (the scheduler sugar accepts only
/// MB/MiB/GB/GiB or a bare MiB integer).
pub fn scheduler_alias_pairs(effective: &Effective) -> Vec<(String, String)> {
    let queue = effective.max_tasks.saturating_sub(effective.jobs).max(1);
    let mib = (effective.memory_limit_bytes / (1024 * 1024)).max(1);
    vec![
        (ALIAS_WORKERS.to_string(), effective.jobs.to_string()),
        (ALIAS_TASK_QUEUE.to_string(), queue.to_string()),
        (ALIAS_TASK_MEMORY.to_string(), format!("{}MiB", mib)),
    ]
}

/// Remove every inherited `THEMIS_RESOURCE_*` value (and stale scheduler
/// aliases) from `command` and write the effective contract. Returns the
/// canonical pairs written (for tests and records).
pub fn apply_to_command(
    command: &mut Command,
    effective: &Effective,
    detected: &Detected,
    policy: &str,
) -> Vec<(String, String)> {
    // Remove any ambient resource variables, including ones outside the
    // current contract, so the child sees only this wrapper's decision.
    for (key, _) in std::env::vars_os() {
        if let Some(key) = key.to_str() {
            if key.starts_with(ENV_PREFIX) || SCHEDULER_ALIASES.contains(&key) {
                command.env_remove(key);
            }
        }
    }
    let pairs = effective_pairs(effective, detected, policy);
    for (key, value) in &pairs {
        command.env(key, value);
    }
    for (key, value) in scheduler_alias_pairs(effective) {
        command.env(key, value);
    }
    pairs
}

/// Render the effective pairs as an `OsString` list for tests.
pub fn pairs_to_os(pairs: &[(String, String)]) -> Vec<(OsString, OsString)> {
    pairs
        .iter()
        .map(|(key, value)| (OsString::from(key), OsString::from(value)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_parses_every_contract_variable() {
        let vars = vec![
            (ENV_MEMORY_LIMIT_BYTES.to_string(), "1073741824".to_string()),
            (ENV_JOBS.to_string(), "4".to_string()),
            (ENV_MAX_TASKS.to_string(), "12".to_string()),
            (ENV_MAX_THREADS.to_string(), "6".to_string()),
            (ENV_CPU_BUDGET_US.to_string(), "2500000".to_string()),
            (ENV_CPU_RATE_PERCENT.to_string(), "50".to_string()),
        ];
        let requested = parse_snapshot(&vars).expect("snapshot");
        assert_eq!(requested.memory_limit_bytes, Some(1_073_741_824));
        assert_eq!(requested.jobs, Some(4));
        assert_eq!(requested.max_tasks, Some(12));
        assert_eq!(requested.max_threads, Some(6));
        assert_eq!(requested.cpu_budget_us, Some(2_500_000));
        assert_eq!(requested.cpu_rate_percent, Some(50));
    }

    #[test]
    fn memory_metric_env_is_parsed_but_is_not_a_runtime_contract_variable() {
        let vars = vec![(ENV_MEMORY_METRIC.to_string(), "rss".to_string())];
        let requested = parse_snapshot(&vars).expect("snapshot");
        assert_eq!(requested.memory_metric, Some(MemoryMetric::Rss));
        assert_eq!(requested.jobs, None);
        assert!(!CONTRACT_VARIABLES.contains(&ENV_MEMORY_METRIC));

        for value in ["", "auto", "AUTO"] {
            let vars = vec![(ENV_MEMORY_METRIC.to_string(), value.to_string())];
            assert_eq!(
                parse_snapshot(&vars).expect("auto").memory_metric,
                None,
                "value {:?}",
                value
            );
        }
        for value in ["resident", "phys_footprint", "rss,footprint"] {
            let vars = vec![(ENV_MEMORY_METRIC.to_string(), value.to_string())];
            let error = parse_snapshot(&vars).expect_err("invalid metric");
            assert_eq!(error.code, "RES-E-USAGE", "value {:?}", value);
            assert_eq!(error.exit_code, 2);
        }
    }

    #[test]
    fn host_preflight_env_is_parsed_but_is_not_a_runtime_contract_variable() {
        for (value, expected) in [
            ("off", Some(MemoryPreflight::Off)),
            ("warn", Some(MemoryPreflight::Warn)),
            ("REFUSE", Some(MemoryPreflight::Refuse)),
            (" refuse ", Some(MemoryPreflight::Refuse)),
        ] {
            let vars = vec![(ENV_HOST_PREFLIGHT.to_string(), value.to_string())];
            let requested = parse_snapshot(&vars).expect("snapshot");
            assert_eq!(
                requested.host_memory_preflight, expected,
                "value {:?}",
                value
            );
            assert_eq!(requested.jobs, None);
        }
        assert!(!CONTRACT_VARIABLES.contains(&ENV_HOST_PREFLIGHT));
        // Wrapper-only: it is not one of the pairs written to the child.
        let effective = Effective {
            jobs: 4,
            max_tasks: 16,
            max_threads: 6,
            memory_limit_bytes: 1_073_741_824,
            cpu_budget_us: 0,
            cpu_rate_percent: 85,
            memory_metric: MemoryMetric::Footprint,
        };
        let detected = Detected::synthetic(8, 8, 16 * 1024 * 1024 * 1024, 12 * 1024 * 1024 * 1024);
        let pairs = effective_pairs(&effective, &detected, "auto");
        assert!(pairs.iter().all(|(key, _)| key != ENV_HOST_PREFLIGHT));

        for value in ["", "auto", "AUTO"] {
            let vars = vec![(ENV_HOST_PREFLIGHT.to_string(), value.to_string())];
            assert_eq!(
                parse_snapshot(&vars).expect("auto").host_memory_preflight,
                None,
                "value {:?}",
                value
            );
        }
        for value in ["block", "on", "refuse,off", "0"] {
            let vars = vec![(ENV_HOST_PREFLIGHT.to_string(), value.to_string())];
            let error = parse_snapshot(&vars).expect_err("invalid preflight");
            assert_eq!(error.code, "RES-E-USAGE", "value {:?}", value);
            assert_eq!(error.exit_code, 2);
        }
    }

    #[test]
    fn auto_and_absent_values_mean_unset() {
        let vars = vec![
            (ENV_MEMORY_LIMIT_BYTES.to_string(), "auto".to_string()),
            (ENV_JOBS.to_string(), "auto".to_string()),
            (ENV_CPU_BUDGET_US.to_string(), "auto".to_string()),
            (ENV_CPU_BUDGET_US.to_string(), "".to_string()),
        ];
        let requested = parse_snapshot(&vars).expect("snapshot");
        assert_eq!(requested, Requested::default());
    }

    #[test]
    fn malformed_environment_values_are_configuration_errors() {
        let cases = [
            (ENV_JOBS, "abc", "RES-E-JOBS-RANGE"),
            (ENV_MAX_TASKS, "0x10", "RES-E-TASKS-RANGE"),
            (ENV_MAX_THREADS, "-1", "RES-E-THREADS-RANGE"),
            (ENV_MEMORY_LIMIT_BYTES, "12XB", "RES-E-MEMORY-FORMAT"),
            (ENV_CPU_BUDGET_US, "soon", "RES-E-CPU-BUDGET-FORMAT"),
            (ENV_CPU_BUDGET_US, "0", "RES-E-CPU-BUDGET-FORMAT"),
            (ENV_CPU_BUDGET_US, "-1", "RES-E-CPU-BUDGET-FORMAT"),
            (ENV_CPU_RATE_PERCENT, "lots", "RES-E-CPU-RATE-RANGE"),
        ];
        for (name, value, code) in cases {
            let vars = vec![(name.to_string(), value.to_string())];
            let error = parse_snapshot(&vars).expect_err("error");
            assert_eq!(error.code, code, "{}={}", name, value);
            assert_eq!(error.exit_code, 2);
        }
    }

    #[test]
    fn effective_pairs_cover_the_contract() {
        let effective = Effective {
            jobs: 4,
            max_tasks: 16,
            max_threads: 6,
            memory_limit_bytes: 1_073_741_824,
            cpu_budget_us: 5_000_000,
            cpu_rate_percent: 85,
            memory_metric: MemoryMetric::Footprint,
        };
        let detected = Detected::synthetic(8, 8, 16 * 1024 * 1024 * 1024, 12 * 1024 * 1024 * 1024);
        let pairs = effective_pairs(&effective, &detected, "explicit");
        let keys: Vec<&str> = pairs.iter().map(|(key, _)| key.as_str()).collect();
        for name in CONTRACT_VARIABLES {
            assert!(keys.contains(&name), "missing {}", name);
        }
        assert_eq!(pairs.len(), CONTRACT_VARIABLES.len());
        let snapshot = parse_snapshot(&pairs).expect("snapshot");
        assert_eq!(snapshot.memory_limit_bytes, Some(1_073_741_824));
        assert_eq!(snapshot.jobs, Some(4));
        assert_eq!(snapshot.max_tasks, Some(16));
        assert_eq!(snapshot.max_threads, Some(6));
        assert_eq!(snapshot.cpu_budget_us, Some(5_000_000));
        assert_eq!(snapshot.cpu_rate_percent, Some(85));

        // No absolute cap is rendered as `auto` (never 0): all nine contract
        // variables stay present and the child runtime accepts auto as no-cap.
        let no_cap = Effective {
            cpu_budget_us: 0,
            ..effective
        };
        let pairs = effective_pairs(&no_cap, &detected, "auto");
        let budget = pairs
            .iter()
            .find(|(key, _)| key == ENV_CPU_BUDGET_US)
            .map(|(_, value)| value.as_str());
        assert_eq!(budget, Some("auto"));
        let snapshot = parse_snapshot(&pairs).expect("no-cap snapshot");
        assert_eq!(snapshot.cpu_budget_us, None);
    }
}

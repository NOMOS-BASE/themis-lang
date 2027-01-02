// SPDX-License-Identifier: Apache-2.0

//! Exact default policy, clamps and value parsers of the runtime resource
//! manager. The formulas mirror `docs/design/compiler-resource-manager.md`
//! with runtime specific minimums and a CPU-time budget.

use crate::detect::Detected;
use crate::error::{RunnerError, EXIT_MEMORY_QUOTA};

/// The default share of total hardware capacity: 85 percent.
pub const PERCENT: u64 = 85;
/// Hard cap on worker slots.
pub const MAX_JOBS: u32 = 256;
/// Hard cap on live task handles.
pub const MAX_TASKS_HARD: u32 = 4096;
/// Hard cap on runtime-created OS threads.
pub const MAX_THREADS_HARD: u32 = 4096;
/// Process main thread plus one runtime monitor/helper thread. Task workers
/// are in addition to these.
pub const FIXED_THREADS: u32 = 2;
/// Minimum effective memory budget. A derived budget below it is refused
/// before the application starts.
pub const MIN_RUNTIME_MEMORY: u64 = 16 * 1024 * 1024;
/// Conservative memory budget when detection fails.
pub const FALLBACK_MEMORY: u64 = 128 * 1024 * 1024;
/// Default CPU-time rate ceiling as a percentage of total online cores.
pub const DEFAULT_CPU_RATE_PERCENT: u32 = 85;
pub const MAX_CPU_RATE_PERCENT: u32 = 100;
/// Fixed overhead reserved out of the memory budget for runtime bookkeeping,
/// thread stacks and allocator slack. Accounted allocations may use
/// `memory_limit - overhead_reserve`.
pub fn overhead_reserve_bytes(memory_limit_bytes: u64) -> u64 {
    let tenth = memory_limit_bytes / 10;
    tenth.clamp(2 * 1024 * 1024, 32 * 1024 * 1024)
}

/// The accounted-allocation capacity left after the fixed overhead reserve.
pub fn allocation_capacity_bytes(memory_limit_bytes: u64) -> u64 {
    memory_limit_bytes.saturating_sub(overhead_reserve_bytes(memory_limit_bytes))
}

/// Which memory sample the `themis-run` wrapper watchdog compares against the
/// effective memory budget. `Footprint` is the default for application safety
/// (it includes compressed/IOKit/other dirty memory that RSS omits); `Rss`
/// selects the resident-size sample for hosts/workloads where the footprint
/// multiplier would cause a false kill.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MemoryMetric {
    Rss,
    #[default]
    Footprint,
}

impl MemoryMetric {
    pub fn as_str(self) -> &'static str {
        match self {
            MemoryMetric::Rss => "rss",
            MemoryMetric::Footprint => "footprint",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "rss" => Some(MemoryMetric::Rss),
            "footprint" => Some(MemoryMetric::Footprint),
            _ => None,
        }
    }
}

impl std::fmt::Display for MemoryMetric {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Host-memory preflight mode of `themis-run`: whether the wrapper samples
/// host headroom before spawning the child and what it does when the requested
/// budget or the host's free/swap headroom is unsafe. `Off` is the default and
/// preserves the behavior from before the preflight guard existed; the
/// evaluation and thresholds live in `crate::preflight`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MemoryPreflight {
    #[default]
    Off,
    Warn,
    Refuse,
}

impl MemoryPreflight {
    pub fn as_str(self) -> &'static str {
        match self {
            MemoryPreflight::Off => "off",
            MemoryPreflight::Warn => "warn",
            MemoryPreflight::Refuse => "refuse",
        }
    }

    /// Parse `off`, `warn` or `refuse` (case-insensitive, surrounding
    /// whitespace ignored). `auto` is handled by the callers that accept it as
    /// "unset" (ambient environment and config file), consistent with
    /// `MemoryMetric`.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "off" => Some(MemoryPreflight::Off),
            "warn" => Some(MemoryPreflight::Warn),
            "refuse" => Some(MemoryPreflight::Refuse),
            _ => None,
        }
    }
}

impl std::fmt::Display for MemoryPreflight {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Requested limits after merging defaults, config, environment and flags.
/// `None` means `auto`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Requested {
    pub jobs: Option<u32>,
    pub max_tasks: Option<u32>,
    pub max_threads: Option<u32>,
    pub memory_limit_bytes: Option<u64>,
    /// Absolute total CPU-time budget in microseconds. `None` means no
    /// absolute cap (the worker cap still bounds parallelism).
    pub cpu_budget_us: Option<u64>,
    pub cpu_rate_percent: Option<u32>,
    /// Watchdog memory metric; `None` resolves to the default `footprint`.
    pub memory_metric: Option<MemoryMetric>,
    /// Host-memory preflight mode; `None` resolves to the default `off`
    /// (no sampling, no behavior change).
    pub host_memory_preflight: Option<MemoryPreflight>,
}

impl Requested {
    pub fn is_explicit(&self) -> bool {
        self.jobs.is_some()
            || self.max_tasks.is_some()
            || self.max_threads.is_some()
            || self.memory_limit_bytes.is_some()
            || self.cpu_budget_us.is_some()
            || self.cpu_rate_percent.is_some()
        // `memory_metric` selects how the wrapper samples memory; it is not
        // a resource limit and does not change the report `policy` marker.
        // `host_memory_preflight` is likewise a wrapper-only launch guard.
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Effective {
    pub jobs: u32,
    pub max_tasks: u32,
    pub max_threads: u32,
    pub memory_limit_bytes: u64,
    pub cpu_budget_us: u64,
    pub cpu_rate_percent: u32,
    pub memory_metric: MemoryMetric,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    pub code: &'static str,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Computed {
    pub effective: Effective,
    pub policy: &'static str,
    pub jobs_policy: u32,
    pub memory_policy_bytes: u64,
    pub hard_ceiling_bytes: u64,
    pub rendered: Vec<Warning>,
}

/// Compute the effective limits from detected inputs and merged requests.
pub fn compute(detected: &Detected, requested: &Requested) -> Result<Computed, RunnerError> {
    // Range validation is repeated here so every caller (CLI, environment,
    // config, host runtime) gets the same errors.
    if let Some(jobs) = requested.jobs {
        if jobs == 0 || jobs > MAX_JOBS {
            return Err(RunnerError::usage(
                "RES-E-JOBS-RANGE",
                format!(
                    "--jobs expects an integer in 1..={} or auto, found {}",
                    MAX_JOBS, jobs
                ),
            ));
        }
    }
    if let Some(tasks) = requested.max_tasks {
        if tasks == 0 || tasks > MAX_TASKS_HARD {
            return Err(RunnerError::usage(
                "RES-E-TASKS-RANGE",
                format!(
                    "--tasks expects an integer in 1..={} or auto, found {}",
                    MAX_TASKS_HARD, tasks
                ),
            ));
        }
    }
    if let Some(threads) = requested.max_threads {
        if threads < FIXED_THREADS + 1 || threads > MAX_THREADS_HARD {
            return Err(RunnerError::usage(
                "RES-E-THREADS-RANGE",
                format!(
                    "--threads expects an integer in {}..={} or auto, found {}",
                    FIXED_THREADS + 1,
                    MAX_THREADS_HARD,
                    threads
                ),
            ));
        }
    }
    if let Some(memory) = requested.memory_limit_bytes {
        if memory < MIN_RUNTIME_MEMORY {
            return Err(RunnerError::usage(
                "RES-E-MEMORY-RANGE",
                format!(
                    "--memory-limit must be at least {} bytes ({} MiB), found {}",
                    MIN_RUNTIME_MEMORY,
                    MIN_RUNTIME_MEMORY / (1024 * 1024),
                    memory
                ),
            ));
        }
    }
    if let Some(cpu) = requested.cpu_budget_us {
        if cpu == 0 {
            return Err(RunnerError::usage(
                "RES-E-CPU-BUDGET-FORMAT",
                "--cpu-budget must be a positive duration or auto",
            ));
        }
    }
    if let Some(rate) = requested.cpu_rate_percent {
        if rate == 0 || rate > MAX_CPU_RATE_PERCENT {
            return Err(RunnerError::usage(
                "RES-E-CPU-RATE-RANGE",
                format!(
                    "--cpu-rate expects an integer in 1..={} or auto, found {}",
                    MAX_CPU_RATE_PERCENT, rate
                ),
            ));
        }
    }

    let mut warnings: Vec<Warning> = Vec::new();

    // Core policy: min(usable, floor(85 * total / 100)), clamped to 1..=256.
    // Detection failure for cores uses 1 worker.
    let cores_total = detected.cores_total.max(1) as u64;
    let cores_usable = detected.cores_usable.max(1) as u64;
    let cores_ok = detected.detection != "fallback" && detected.cores_total > 0;
    let jobs_policy = if cores_ok {
        let cap = PERCENT.saturating_mul(cores_total) / 100;
        cores_usable.min(cap).max(1).min(MAX_JOBS as u64) as u32
    } else {
        1
    };

    // Memory policy: min(available, floor(85 * total / 100)); detection
    // failure uses the fixed fallback budget.
    let memory_ok = detected.total_ram_bytes > 0
        && detected.available_ram_bytes > 0
        && detected.detection != "fallback";
    let (hard_ceiling_bytes, memory_policy_bytes) = if memory_ok {
        let total = detected.total_ram_bytes;
        let available = detected.available_ram_bytes.min(total);
        (
            available,
            available.min(PERCENT.saturating_mul(total) / 100),
        )
    } else {
        (FALLBACK_MEMORY, FALLBACK_MEMORY)
    };
    if detected.detection != "os" {
        warnings.push(Warning {
            code: "RES-W-DETECTION-FALLBACK",
            message: format!(
                "hardware detection was {}; using {} worker(s) and the fallback memory policy",
                detected.detection,
                if cores_ok { jobs_policy } else { 1 }
            ),
        });
    }

    // Jobs: explicit flag overrides the formula; auto uses the formula.
    let mut jobs = requested.jobs.unwrap_or(jobs_policy);

    // Threads and the jobs/threads cross-check.
    let max_threads = match (requested.jobs, requested.max_threads) {
        (Some(explicit_jobs), Some(threads)) => {
            if explicit_jobs + FIXED_THREADS > threads {
                return Err(RunnerError::usage(
                    "RES-E-THREADS-RANGE",
                    format!(
                        "--jobs {} requires --threads of at least {} ({} fixed runtime threads plus the workers), found {}",
                        explicit_jobs,
                        explicit_jobs + FIXED_THREADS,
                        FIXED_THREADS,
                        threads
                    ),
                ));
            }
            threads
        }
        (None, Some(threads)) => {
            let by_threads = threads.saturating_sub(FIXED_THREADS).max(1);
            if jobs > by_threads {
                warnings.push(Warning {
                    code: "RES-W-JOBS-CLAMPED",
                    message: format!(
                        "worker count {} was clamped to {} to fit --threads {} ({} fixed runtime threads)",
                        jobs, by_threads, threads, FIXED_THREADS
                    ),
                });
                jobs = by_threads;
            }
            threads
        }
        (_, None) => jobs + FIXED_THREADS,
    };

    // Default live-task capacity matches the task scheduler design: worker
    // slots plus its default queue of max(64, 4 * workers) queued tasks.
    let max_tasks = requested.max_tasks.unwrap_or_else(|| {
        jobs.saturating_add(jobs.saturating_mul(4).max(64))
            .min(MAX_TASKS_HARD)
    });
    if max_tasks < jobs {
        warnings.push(Warning {
            code: "RES-W-JOBS-CLAMPED",
            message: format!(
                "worker count {} is capped to --tasks {} because no more tasks than that may be live",
                jobs, max_tasks
            ),
        });
        jobs = max_tasks.max(1);
    }

    // Memory: explicit value is still clamped to the hard ceiling; the
    // minimum is a refusal, never an upward clamp.
    let memory_limit_bytes = match requested.memory_limit_bytes {
        Some(requested_memory) => {
            let effective = if requested_memory > hard_ceiling_bytes {
                warnings.push(Warning {
                    code: "RES-W-MEMORY-CLAMPED",
                    message: format!(
                        "--memory-limit {} bytes exceeds the hard ceiling of {} bytes (min(available, total)); using the ceiling",
                        requested_memory, hard_ceiling_bytes
                    ),
                });
                hard_ceiling_bytes
            } else {
                requested_memory
            };
            if effective < MIN_RUNTIME_MEMORY {
                return Err(RunnerError::new(
                    "RES-E-MEMORY-TOO-LOW",
                    format!(
                        "effective memory limit {} bytes is below the minimum runtime budget of {} bytes",
                        effective, MIN_RUNTIME_MEMORY
                    ),
                    EXIT_MEMORY_QUOTA,
                ));
            }
            effective
        }
        None => {
            if memory_policy_bytes < MIN_RUNTIME_MEMORY {
                return Err(RunnerError::new(
                    "RES-E-MEMORY-TOO-LOW",
                    format!(
                        "available memory {} bytes gives a policy budget of {} bytes, below the minimum runtime budget of {} bytes; free memory or raise --memory-limit",
                        detected.available_ram_bytes, memory_policy_bytes, MIN_RUNTIME_MEMORY
                    ),
                    EXIT_MEMORY_QUOTA,
                ));
            }
            memory_policy_bytes
        }
    };

    let cpu_budget_us = requested.cpu_budget_us.unwrap_or(0);
    let cpu_rate_percent = requested
        .cpu_rate_percent
        .unwrap_or(DEFAULT_CPU_RATE_PERCENT);
    let policy = if requested.is_explicit() {
        "explicit"
    } else {
        "auto"
    };

    Ok(Computed {
        effective: Effective {
            jobs,
            max_tasks,
            max_threads,
            memory_limit_bytes,
            cpu_budget_us,
            cpu_rate_percent,
            memory_metric: requested.memory_metric.unwrap_or_default(),
        },
        policy,
        jobs_policy,
        memory_policy_bytes,
        hard_ceiling_bytes,
        rendered: warnings,
    })
}

/// Parse `--memory-limit` values: a bare integer is MiB; suffixes `MB`, `MiB`,
/// `GB`, `GiB` are accepted case-insensitively; no sign, fraction, underscore
/// or spaces. `auto` is handled by the caller.
pub fn parse_memory_limit(text: &str) -> Result<u64, RunnerError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(format_error("--memory-limit", text));
    }
    let digits_end = trimmed
        .char_indices()
        .find(|(_, ch)| !ch.is_ascii_digit())
        .map(|(index, _)| index)
        .unwrap_or(trimmed.len());
    if digits_end == 0 {
        return Err(format_error("--memory-limit", text));
    }
    let number = &trimmed[..digits_end];
    let suffix = &trimmed[digits_end..];
    let value: u128 = number
        .parse()
        .map_err(|_| format_error("--memory-limit", text))?;
    let multiplier: u128 = match suffix.to_ascii_lowercase().as_str() {
        "" | "mib" => 1024 * 1024,
        "mb" => 1_000_000,
        "gib" => 1024 * 1024 * 1024,
        "gb" => 1_000_000_000,
        _ => return Err(format_error("--memory-limit", text)),
    };
    let bytes = value
        .checked_mul(multiplier)
        .ok_or_else(|| format_error("--memory-limit", text))?;
    if bytes > u64::MAX as u128 {
        return Err(format_error("--memory-limit", text));
    }
    Ok(bytes as u64)
}

fn format_error(flag: &str, text: &str) -> RunnerError {
    RunnerError::usage(
        "RES-E-MEMORY-FORMAT",
        format!(
            "{} expects a positive integer with optional MB, MiB, GB or GiB (a bare integer is MiB), found `{}`",
            flag, text
        ),
    )
}

/// Parse `--cpu-budget` values: a positive integer with optional `ms`, `s`,
/// `m` or `h`; a bare integer is milliseconds. `auto` is handled by the
/// caller. Returns microseconds.
pub fn parse_cpu_budget(text: &str) -> Result<u64, RunnerError> {
    let trimmed = text.trim();
    let error = || {
        RunnerError::usage(
            "RES-E-CPU-BUDGET-FORMAT",
            format!(
                "--cpu-budget expects a positive integer with optional ms, s, m or h (a bare integer is milliseconds) or auto, found `{}`",
                text
            ),
        )
    };
    if trimmed.is_empty() {
        return Err(error());
    }
    let digits_end = trimmed
        .char_indices()
        .find(|(_, ch)| !ch.is_ascii_digit())
        .map(|(index, _)| index)
        .unwrap_or(trimmed.len());
    if digits_end == 0 {
        return Err(error());
    }
    let value: u128 = trimmed[..digits_end].parse().map_err(|_| error())?;
    let suffix = &trimmed[digits_end..];
    let micros_per_unit: u128 = match suffix.to_ascii_lowercase().as_str() {
        "" | "ms" => 1_000,
        "s" => 1_000_000,
        "m" => 60_000_000,
        "h" => 3_600_000_000,
        _ => return Err(error()),
    };
    let micros = value.checked_mul(micros_per_unit).ok_or_else(error)?;
    if micros == 0 || micros > u64::MAX as u128 {
        return Err(error());
    }
    Ok(micros as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detected(total_cores: u32, usable_cores: u32) -> Detected {
        Detected::synthetic(
            total_cores,
            usable_cores,
            16 * 1024 * 1024 * 1024,
            12 * 1024 * 1024 * 1024,
        )
    }

    fn jobs_for(total: u32, usable: u32) -> u32 {
        let computed = compute(&detected(total, usable), &Requested::default()).expect("compute");
        computed.effective.jobs
    }

    #[test]
    fn default_jobs_table_matches_the_owner_formula() {
        for (total, usable, expected) in [
            (1, 1, 1),
            (2, 2, 1),
            (3, 3, 2),
            (4, 4, 3),
            (5, 5, 4),
            (6, 6, 5),
            (7, 7, 5),
            (8, 8, 6),
            (10, 10, 8),
            (12, 12, 10),
            (16, 16, 13),
            (20, 20, 17),
            (24, 24, 20),
            (32, 32, 27),
            (48, 48, 40),
            (64, 64, 54),
        ] {
            assert_eq!(
                jobs_for(total, usable),
                expected,
                "total={} usable={}",
                total,
                usable
            );
        }
    }

    #[test]
    fn usable_cores_bind_below_the_percentage() {
        assert_eq!(jobs_for(16, 2), 2);
        assert_eq!(jobs_for(8, 3), 3);
        assert_eq!(jobs_for(32, 4), 4);
        assert_eq!(jobs_for(16, 1), 1);
        // A total so large that 85 percent exceeds the hard cap is clamped.
        assert_eq!(jobs_for(1000, 1000), MAX_JOBS);
    }

    #[test]
    fn default_memory_is_min_of_available_and_85_percent_total() {
        let total = 16 * 1024 * 1024 * 1024u64;
        let available = 12 * 1024 * 1024 * 1024u64;
        let computed = compute(
            &Detected::synthetic(8, 8, total, available),
            &Requested::default(),
        )
        .expect("compute");
        assert_eq!(computed.effective.memory_limit_bytes, available);
        assert_eq!(computed.policy, "auto");
        assert_eq!(computed.effective.jobs, 6);
        assert_eq!(computed.effective.max_threads, 8);
        assert_eq!(computed.effective.max_tasks, 70);
        assert_eq!(computed.effective.cpu_budget_us, 0);
        assert_eq!(computed.effective.cpu_rate_percent, 85);

        // More than 85 percent free: the percentage binds.
        let computed = compute(
            &Detected::synthetic(8, 8, total, total),
            &Requested::default(),
        )
        .expect("compute");
        assert_eq!(computed.effective.memory_limit_bytes, PERCENT * total / 100);
    }

    #[test]
    fn explicit_flags_override_but_never_exceed_the_hard_ceiling() {
        let total = 16 * 1024 * 1024 * 1024u64;
        let available = 4 * 1024 * 1024 * 1024u64;
        let requested = Requested {
            jobs: Some(4),
            max_threads: Some(6),
            max_tasks: Some(8),
            memory_limit_bytes: Some(2 * 1024 * 1024 * 1024),
            cpu_budget_us: Some(5_000_000),
            cpu_rate_percent: Some(50),
            memory_metric: Some(MemoryMetric::Rss),
            host_memory_preflight: None,
        };
        let computed =
            compute(&Detected::synthetic(8, 8, total, available), &requested).expect("compute");
        assert_eq!(computed.policy, "explicit");
        assert_eq!(computed.effective.jobs, 4);
        assert_eq!(computed.effective.max_threads, 6);
        assert_eq!(computed.effective.max_tasks, 8);
        assert_eq!(
            computed.effective.memory_limit_bytes,
            2 * 1024 * 1024 * 1024
        );
        assert_eq!(computed.effective.cpu_budget_us, 5_000_000);
        assert_eq!(computed.effective.cpu_rate_percent, 50);
        assert_eq!(computed.effective.memory_metric, MemoryMetric::Rss);

        // Explicit memory above available is clamped to H = min(available,total).
        let requested = Requested {
            memory_limit_bytes: Some(64 * 1024 * 1024 * 1024),
            ..Requested::default()
        };
        let computed =
            compute(&Detected::synthetic(8, 8, total, available), &requested).expect("compute");
        assert_eq!(computed.effective.memory_limit_bytes, available);
        assert!(computed
            .rendered
            .iter()
            .any(|warning| warning.code == "RES-W-MEMORY-CLAMPED"));
    }

    #[test]
    fn explicit_below_the_minimum_is_a_usage_error() {
        let requested = Requested {
            memory_limit_bytes: Some(8 * 1024 * 1024),
            ..Requested::default()
        };
        let error = compute(&detected(8, 8), &requested).expect_err("error");
        assert_eq!(error.code, "RES-E-MEMORY-RANGE");
        assert_eq!(error.exit_code, 2);
    }

    #[test]
    fn derived_below_the_minimum_is_a_resource_refusal() {
        let detected = Detected::synthetic(2, 2, 8 * 1024 * 1024, 8 * 1024 * 1024);
        let error = compute(&detected, &Requested::default()).expect_err("error");
        assert_eq!(error.code, "RES-E-MEMORY-TOO-LOW");
        assert_eq!(error.exit_code, EXIT_MEMORY_QUOTA);
    }

    #[test]
    fn threads_and_jobs_cross_checks() {
        let requested = Requested {
            jobs: Some(4),
            max_threads: Some(5),
            ..Requested::default()
        };
        let error = compute(&detected(8, 8), &requested).expect_err("error");
        assert_eq!(error.code, "RES-E-THREADS-RANGE");

        // Auto jobs with a small explicit thread count clamp jobs.
        let requested = Requested {
            max_threads: Some(4),
            ..Requested::default()
        };
        let computed = compute(&detected(8, 8), &requested).expect("compute");
        assert_eq!(computed.effective.jobs, 2);
        assert_eq!(computed.effective.max_threads, 4);
        assert!(computed
            .rendered
            .iter()
            .any(|warning| warning.code == "RES-W-JOBS-CLAMPED"));

        let requested = Requested {
            max_tasks: Some(3),
            ..Requested::default()
        };
        let computed = compute(&detected(8, 8), &requested).expect("compute");
        assert_eq!(computed.effective.jobs, 3);
        assert_eq!(computed.effective.max_tasks, 3);
    }

    #[test]
    fn fallback_detection_uses_conservative_values() {
        let computed = compute(&Detected::fallback(), &Requested::default()).expect("compute");
        assert_eq!(computed.effective.jobs, 1);
        assert_eq!(computed.effective.memory_limit_bytes, FALLBACK_MEMORY);
        assert!(computed
            .rendered
            .iter()
            .any(|warning| warning.code == "RES-W-DETECTION-FALLBACK"));
    }

    #[test]
    fn memory_limit_parser_accepts_decimal_and_binary_units() {
        assert_eq!(parse_memory_limit("512MB").unwrap(), 512_000_000);
        assert_eq!(parse_memory_limit("512MiB").unwrap(), 512 * 1024 * 1024);
        assert_eq!(parse_memory_limit("2GB").unwrap(), 2_000_000_000);
        assert_eq!(parse_memory_limit("2GiB").unwrap(), 2 * 1024 * 1024 * 1024);
        assert_eq!(parse_memory_limit("512").unwrap(), 512 * 1024 * 1024);
        assert_eq!(parse_memory_limit("1gib").unwrap(), 1024 * 1024 * 1024);
        assert_eq!(parse_memory_limit("0").unwrap(), 0);
        for bad in ["", "-1", "1.5GiB", "12XB", "1 GiB", "GiB", "1e9"] {
            let error = parse_memory_limit(bad).expect_err("error");
            assert_eq!(error.code, "RES-E-MEMORY-FORMAT", "value {:?}", bad);
        }
        assert_eq!(
            parse_memory_limit("99999999999999999999999GiB")
                .expect_err("error")
                .code,
            "RES-E-MEMORY-FORMAT"
        );
    }

    #[test]
    fn cpu_budget_parser_and_rate_validation() {
        assert_eq!(parse_cpu_budget("500ms").unwrap(), 500_000);
        assert_eq!(parse_cpu_budget("30s").unwrap(), 30_000_000);
        assert_eq!(parse_cpu_budget("2m").unwrap(), 120_000_000);
        assert_eq!(parse_cpu_budget("1h").unwrap(), 3_600_000_000);
        assert_eq!(parse_cpu_budget("250").unwrap(), 250_000);
        for bad in ["", "0", "0ms", "-5s", "1.5s", "10x"] {
            assert_eq!(
                parse_cpu_budget(bad).expect_err("error").code,
                "RES-E-CPU-BUDGET-FORMAT",
                "value {:?}",
                bad
            );
        }
        let requested = Requested {
            cpu_rate_percent: Some(101),
            ..Requested::default()
        };
        assert_eq!(
            compute(&detected(8, 8), &requested)
                .expect_err("error")
                .code,
            "RES-E-CPU-RATE-RANGE"
        );
    }

    #[test]
    fn memory_metric_defaults_to_footprint_and_parses_both_values() {
        let computed = compute(&detected(8, 8), &Requested::default()).expect("compute");
        assert_eq!(computed.effective.memory_metric, MemoryMetric::Footprint);
        assert_eq!(MemoryMetric::parse("rss"), Some(MemoryMetric::Rss));
        assert_eq!(
            MemoryMetric::parse(" FOOTPRINT "),
            Some(MemoryMetric::Footprint)
        );
        assert_eq!(MemoryMetric::parse("auto"), None);
        assert_eq!(MemoryMetric::parse("resident"), None);
        let requested = Requested {
            memory_metric: Some(MemoryMetric::Rss),
            ..Requested::default()
        };
        let computed = compute(&detected(8, 8), &requested).expect("compute");
        // Metric selection is not a limit, so the auto policy marker is kept.
        assert_eq!(computed.policy, "auto");
        assert_eq!(computed.effective.memory_metric, MemoryMetric::Rss);
    }

    #[test]
    fn memory_preflight_defaults_to_off_and_parses_three_modes() {
        assert_eq!(MemoryPreflight::default(), MemoryPreflight::Off);
        assert_eq!(MemoryPreflight::parse("off"), Some(MemoryPreflight::Off));
        assert_eq!(
            MemoryPreflight::parse(" WARN "),
            Some(MemoryPreflight::Warn)
        );
        assert_eq!(
            MemoryPreflight::parse("Refuse"),
            Some(MemoryPreflight::Refuse)
        );
        assert_eq!(MemoryPreflight::parse("auto"), None);
        assert_eq!(MemoryPreflight::parse("on"), None);
        assert_eq!(MemoryPreflight::Off.as_str(), "off");
        assert_eq!(MemoryPreflight::Warn.as_str(), "warn");
        assert_eq!(MemoryPreflight::Refuse.as_str(), "refuse");

        let computed = compute(&detected(8, 8), &Requested::default()).expect("compute");
        assert_eq!(computed.policy, "auto");
        // The preflight mode is a wrapper guard, not a resource limit: it does
        // not make the policy marker explicit.
        let requested = Requested {
            host_memory_preflight: Some(MemoryPreflight::Refuse),
            ..Requested::default()
        };
        let computed = compute(&detected(8, 8), &requested).expect("compute");
        assert_eq!(computed.policy, "auto");
        assert!(!requested.is_explicit());
    }

    #[test]
    fn overhead_reserve_is_bounded() {
        assert_eq!(overhead_reserve_bytes(16 * 1024 * 1024), 2 * 1024 * 1024);
        assert_eq!(
            overhead_reserve_bytes(16 * 1024 * 1024 * 1024),
            32 * 1024 * 1024
        );
        assert_eq!(
            allocation_capacity_bytes(16 * 1024 * 1024),
            14 * 1024 * 1024
        );
    }
}

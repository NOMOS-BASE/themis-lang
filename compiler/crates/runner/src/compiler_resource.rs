// SPDX-License-Identifier: Apache-2.0

//! Compiler resource-manager R1 policy and CLI support for the stage0 tools
//! (`themis-build`, `themis-lower`, `themis-check`).
//!
//! This module is the reusable arithmetic/flag layer for
//! `docs/design/compiler-resource-manager.md` sections 2-3. It detects the
//! machine through [`crate::detect`], computes the 85 percent default policy
//! (`jobs = min(usable cores, floor(85 * total / 100))`,
//! `memory = min(available, floor(85 * total RAM / 100))`), validates
//! `--jobs`/`-j`, `--memory-limit` (with the compiler minimum of 64 MiB), and
//! formats the stable resource summary line and the
//! `themis.build_resources.v1` schema 1.1 report. It also owns the stage0
//! in-process RSS watchdog: a 50 ms daemon thread samples the tool process's
//! live resident/footprint bytes and exits with ordinary status 70 and
//! `RES-E-COMPILER-MEMORY` when the effective budget is exceeded. The watchdog
//! covers only the driver process, not clang/linker children. R1 compiles one
//! module per invocation, so the reported worker slots are policy/effective
//! slots and the actual concurrency is one unit (stated in the stage0 help
//! text).

use std::ffi::OsString;
use std::fs;

use crate::detect::{detect, Detected};
use crate::error::{RunnerError, EXIT_IO};
use crate::policy::{parse_memory_limit, Warning, PERCENT};

/// The compiler resource manager's minimum effective/default budget.
pub const MIN_COMPILER_MEMORY: u64 = 64 * 1024 * 1024;
/// Conservative budget when hardware detection fails.
pub const FALLBACK_MEMORY: u64 = 128 * 1024 * 1024;
/// Hard cap on worker slots (same constant as the runtime policy).
pub const MAX_COMPILER_JOBS: u32 = 256;
/// Report schema version emitted by [`render_report`].
pub const REPORT_SCHEMA_VERSION: &str = "1.1";
/// Estimate-table version recorded in reports and reserved for R2 admission.
pub const ESTIMATE_TABLE_VERSION: &str = "res-estimates-v1";
/// Exit status of the stage0 in-process memory watchdog (ordinary exit, not a
/// signal/abort; same memory-resource status as the runtime fail-fast).
pub const COMPILER_MEMORY_EXIT: i32 = 70;
/// Diagnostic code emitted by the stage0 memory watchdog.
pub const COMPILER_MEMORY_CODE: &str = "RES-E-COMPILER-MEMORY";
/// Sampling interval of the stage0 own-process RSS watchdog in milliseconds.
pub const WATCHDOG_INTERVAL_MS: u64 = 50;

/// Usage fragment appended to each stage0 tool's existing help text.
pub const USAGE_FRAGMENT: &str =
    "[--jobs N|auto] [-j N|auto] [--memory-limit SIZE|auto] [--resource-report FILE]";

/// Limits requested on the command line; `None` means `auto`/omitted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompilerRequested {
    pub jobs: Option<u32>,
    pub memory_limit_bytes: Option<u64>,
    /// True when the user wrote `--jobs=auto`/`-j auto` or
    /// `--memory-limit=auto`, which still counts as an explicit flag for
    /// duplicate detection and precedence even though the value is auto.
    pub jobs_flag_present: bool,
    pub memory_flag_present: bool,
}

impl CompilerRequested {
    pub fn is_explicit(&self) -> bool {
        self.jobs.is_some() || self.memory_limit_bytes.is_some()
    }
}

/// Effective compiler resource policy for one stage0 invocation.
#[derive(Clone, Debug, PartialEq)]
pub struct CompilerEffective {
    pub policy: &'static str,
    pub jobs_requested: Option<u32>,
    pub memory_requested_bytes: Option<u64>,
    pub jobs: u32,
    pub jobs_policy: u32,
    /// Single-unit tools have one module/unit in R1; the worker slots are
    /// reported for `--jobs` compatibility and the future module-graph driver.
    pub jobs_effective: u32,
    pub units: u32,
    pub memory_limit_bytes: u64,
    pub memory_policy_bytes: u64,
    pub hard_memory_ceiling_bytes: u64,
    pub driver_reserve_bytes: u64,
    pub cores_total: u32,
    pub cores_usable: u32,
    pub cores_affinity: u32,
    pub cgroup_cpu_quota_milli: Option<u64>,
    pub total_ram_bytes: u64,
    pub available_ram_bytes: u64,
    pub page_size: u64,
    pub load_avg: Option<[f64; 3]>,
    pub swap_used_bytes: Option<u64>,
    pub detection: &'static str,
}

/// Result of resolving a compiler policy: effective values plus warnings.
#[derive(Clone, Debug, PartialEq)]
pub struct CompilerComputed {
    pub effective: CompilerEffective,
    pub warnings: Vec<Warning>,
}

/// Driver reserve held back from unit reservations (design section 2.4):
/// `max(8 MiB, min(64 MiB, B / 10))`.
pub fn driver_reserve_bytes(memory_limit_bytes: u64) -> u64 {
    (memory_limit_bytes / 10).clamp(8 * 1024 * 1024, 64 * 1024 * 1024)
}

/// Resolve the compiler policy from detected hardware and requested limits.
pub fn resolve_compiler(
    detected: &Detected,
    requested: &CompilerRequested,
) -> Result<CompilerComputed, RunnerError> {
    let mut warnings = Vec::new();
    if detected.detection != "os" {
        warnings.push(Warning {
            code: "RES-W-DETECTION-FALLBACK",
            message: format!(
                "hardware detection is {}; using cores={} memory={} bytes",
                detected.detection, detected.cores_usable, detected.available_ram_bytes
            ),
        });
    }
    if let Some(jobs) = requested.jobs {
        if jobs == 0 || jobs > MAX_COMPILER_JOBS {
            return Err(RunnerError::usage(
                "RES-E-JOBS-RANGE",
                format!(
                    "--jobs expects an integer in 1..={} or auto, found {}",
                    MAX_COMPILER_JOBS, jobs
                ),
            ));
        }
    }

    // Detection failure uses the design's conservative fallback: 128 MiB
    // budget and one worker. A probe can return `partial` when only one of
    // cores/memory failed; the fallback memory pair is recognised explicitly so
    // an unavailable memory probe is never reduced again by the 85% formula.
    let memory_fallback = detected.detection == "fallback"
        || (detected.detection != "os"
            && detected.total_ram_bytes <= FALLBACK_MEMORY
            && detected.available_ram_bytes <= FALLBACK_MEMORY);
    let hard_ceiling = if memory_fallback {
        FALLBACK_MEMORY
    } else {
        detected.available_ram_bytes.min(detected.total_ram_bytes)
    };
    let memory_policy = if memory_fallback {
        FALLBACK_MEMORY
    } else {
        detected
            .available_ram_bytes
            .min(detected.total_ram_bytes.saturating_mul(PERCENT) / 100)
    };
    let core_policy = (PERCENT as u32).saturating_mul(detected.cores_total) / 100;
    let jobs_policy = if detected.detection == "fallback" {
        1
    } else {
        detected
            .cores_usable
            .min(core_policy)
            .clamp(1, MAX_COMPILER_JOBS)
    };

    let memory_limit_bytes = match requested.memory_limit_bytes {
        Some(requested_bytes) => {
            if requested_bytes < MIN_COMPILER_MEMORY {
                return Err(RunnerError::usage(
                    "RES-E-MEMORY-RANGE",
                    format!(
                        "--memory-limit must be at least {} bytes (64 MiB) for compiler tools, found {} bytes",
                        MIN_COMPILER_MEMORY, requested_bytes
                    ),
                ));
            }
            let clamped = requested_bytes.min(hard_ceiling);
            if requested_bytes > hard_ceiling {
                warnings.push(Warning {
                    code: "RES-W-MEMORY-CLAMPED",
                    message: format!(
                        "requested memory limit {} exceeds hard ceiling {} (min(available={}, total={})); clamping to {}",
                        requested_bytes,
                        hard_ceiling,
                        detected.available_ram_bytes,
                        detected.total_ram_bytes,
                        clamped
                    ),
                });
            }
            if clamped < MIN_COMPILER_MEMORY {
                return Err(RunnerError::new(
                    "RES-E-MEMORY-TOO-LOW",
                    format!(
                        "effective compiler memory budget {} is below the {} byte (64 MiB) minimum",
                        clamped, MIN_COMPILER_MEMORY
                    ),
                    1,
                ));
            }
            clamped
        }
        None => {
            if memory_policy < MIN_COMPILER_MEMORY {
                return Err(RunnerError::new(
                    "RES-E-MEMORY-TOO-LOW",
                    format!(
                        "default compiler memory budget {} is below the {} byte (64 MiB) minimum",
                        memory_policy, MIN_COMPILER_MEMORY
                    ),
                    1,
                ));
            }
            memory_policy
        }
    };

    let jobs = match requested.jobs {
        Some(jobs) => jobs,
        None => {
            if detected.detection == "fallback" {
                1
            } else {
                jobs_policy
            }
        }
    };
    let policy = if requested.is_explicit() {
        "explicit"
    } else {
        "auto"
    };
    let driver_reserve_bytes = driver_reserve_bytes(memory_limit_bytes);

    Ok(CompilerComputed {
        effective: CompilerEffective {
            policy,
            jobs_requested: requested.jobs,
            memory_requested_bytes: requested.memory_limit_bytes,
            jobs,
            jobs_policy,
            jobs_effective: 1,
            units: 1,
            memory_limit_bytes,
            memory_policy_bytes: memory_policy,
            hard_memory_ceiling_bytes: hard_ceiling,
            driver_reserve_bytes,
            cores_total: detected.cores_total,
            cores_usable: detected.cores_usable,
            cores_affinity: detected.cores_affinity.unwrap_or(detected.cores_usable),
            cgroup_cpu_quota_milli: detected.cgroup_cpu_quota_milli,
            total_ram_bytes: detected.total_ram_bytes,
            available_ram_bytes: detected.available_ram_bytes,
            page_size: detected.page_size,
            load_avg: detected.load_avg,
            swap_used_bytes: detected.swap_used_bytes,
            detection: detected.detection,
        },
        warnings,
    })
}

/// Convenience helper: detect the current machine and resolve the policy.
pub fn detect_and_resolve(requested: &CompilerRequested) -> Result<CompilerComputed, RunnerError> {
    resolve_compiler(&detect(), requested)
}

/// Configuration of the stage0 in-process memory watchdog recorded in the
/// report and used by [`start_memory_watchdog`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatchdogPlan {
    pub enabled: bool,
    pub interval_ms: u64,
    pub limit_bytes: u64,
    pub scope: &'static str,
    pub clang_children: &'static str,
}

/// The watchdog always enforces the effective budget, whether it came from
/// `--memory-limit` or from the default 85 percent policy.
pub fn watchdog_plan(effective: &CompilerEffective) -> WatchdogPlan {
    WatchdogPlan {
        enabled: true,
        interval_ms: WATCHDOG_INTERVAL_MS,
        limit_bytes: effective.memory_limit_bytes,
        scope: "self-process",
        clang_children: "not-sampled",
    }
}

/// Start a daemon thread that samples the tool process's own live RSS every
/// [`WATCHDOG_INTERVAL_MS`] milliseconds and terminates cleanly with exit 70
/// and a deterministic `RES-E-COMPILER-MEMORY` diagnostic when the effective
/// memory budget is exceeded.
///
/// Scope: the compiler driver process itself (including in-process LLVM
/// emission, TIR documents, buffers and allocator slack). It does **not**
/// sample `clang`/linker child processes; those are a declared residual until
/// process-group accounting lands. The thread is daemon-like: it is never
/// joined and dies with the process on normal exit.
pub fn start_memory_watchdog(
    tool: &'static str,
    effective: &CompilerEffective,
) -> Result<(), RunnerError> {
    let plan = watchdog_plan(effective);
    let limit = plan.limit_bytes;
    let policy = effective.policy;
    std::thread::Builder::new()
        .name(format!("{}-memory-watchdog", tool))
        .spawn(move || {
            let budget = limit;
            loop {
                if let Some(rss) = crate::sys::sample_self_rss() {
                    if rss > budget {
                        use std::io::Write as _;
                        let message = format!(
                            "{}: {}: process resident memory {} bytes exceeded effective memory budget {} bytes (policy={}, interval_ms={}); terminating with exit {}\n",
                            tool,
                            COMPILER_MEMORY_CODE,
                            rss,
                            budget,
                            policy,
                            plan.interval_ms,
                            COMPILER_MEMORY_EXIT
                        );
                        let mut stderr = std::io::stderr().lock();
                        let _ = stderr.write_all(message.as_bytes());
                        let _ = stderr.flush();
                        let _ = std::io::stdout().flush();
                        std::process::exit(COMPILER_MEMORY_EXIT);
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(plan.interval_ms));
            }
        })
        .map(|_handle| ())
        .map_err(|error| {
            RunnerError::new(
                COMPILER_MEMORY_CODE,
                format!("cannot start memory watchdog: {}", error),
                COMPILER_MEMORY_EXIT,
            )
        })
}

/// Stable one-line resource summary printed on stderr at startup
/// (design section 6.2). The existing tool-specific lines remain unchanged.
pub fn summary_line(tool: &str, effective: &CompilerEffective) -> String {
    format!(
        "{}: resources policy={} jobs={} jobs_effective={} units={} memory_bytes={} cores_total={} cores_usable={} total_ram={} available_ram={}",
        tool,
        effective.policy,
        effective.jobs,
        effective.jobs_effective,
        effective.units,
        effective.memory_limit_bytes,
        effective.cores_total,
        effective.cores_usable,
        effective.total_ram_bytes,
        effective.available_ram_bytes
    )
}

/// Parsed compiler-resource arguments and the remaining tool arguments.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CompilerCli {
    pub requested: CompilerRequested,
    pub report: Option<String>,
    /// Arguments not consumed by the resource parser, in original order.
    pub rest: Vec<OsString>,
}

fn usage_error(message: impl Into<String>) -> RunnerError {
    RunnerError::usage("RES-E-USAGE", message)
}

fn parse_jobs(value: &str) -> Result<Option<u32>, RunnerError> {
    if value == "auto" {
        return Ok(None);
    }
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(RunnerError::usage(
            "RES-E-JOBS-RANGE",
            format!(
                "--jobs expects an integer in 1..={} or auto, found `{}`",
                MAX_COMPILER_JOBS, value
            ),
        ));
    }
    let parsed: u32 = value.parse().map_err(|_| {
        RunnerError::usage(
            "RES-E-JOBS-RANGE",
            format!(
                "--jobs expects an integer in 1..={} or auto, found `{}`",
                MAX_COMPILER_JOBS, value
            ),
        )
    })?;
    if parsed == 0 || parsed > MAX_COMPILER_JOBS {
        return Err(RunnerError::usage(
            "RES-E-JOBS-RANGE",
            format!(
                "--jobs expects an integer in 1..={} or auto, found {}",
                MAX_COMPILER_JOBS, parsed
            ),
        ));
    }
    Ok(Some(parsed))
}

fn parse_memory(value: &str) -> Result<Option<u64>, RunnerError> {
    if value == "auto" {
        return Ok(None);
    }
    let bytes = parse_memory_limit(value)?;
    if bytes < MIN_COMPILER_MEMORY {
        return Err(RunnerError::usage(
            "RES-E-MEMORY-RANGE",
            format!(
                "--memory-limit must be at least {} bytes (64 MiB) for compiler tools, found {} bytes",
                MIN_COMPILER_MEMORY, bytes
            ),
        ));
    }
    Ok(Some(bytes))
}

fn take_value(flag: &str, args: &[OsString], index: &mut usize) -> Result<String, RunnerError> {
    *index += 1;
    let Some(value) = args.get(*index) else {
        return Err(usage_error(format!("{} requires a value", flag)));
    };
    value
        .to_str()
        .map(|text| text.to_string())
        .ok_or_else(|| usage_error(format!("{} value is not valid UTF-8", flag)))
}

/// Extract `--jobs`/`-j`, `--memory-limit` and `--resource-report` from argv.
///
/// Recognized flags may appear before or after positional arguments; scanning
/// stops at a literal `--`, which is removed and whose following arguments are
/// passed through untouched. Unknown options stay in `rest` so each tool keeps
/// its existing error text and help behavior. Duplicate limit flags are
/// rejected with `RES-E-USAGE-DUPLICATE`; missing values with `RES-E-USAGE`.
pub fn parse_args(args: &[OsString]) -> Result<CompilerCli, RunnerError> {
    let mut cli = CompilerCli::default();
    let mut seen_jobs = false;
    let mut seen_memory = false;
    let mut seen_report = false;
    let mut index = 0usize;
    while index < args.len() {
        let raw = &args[index];
        let Some(arg) = raw.to_str() else {
            cli.rest.push(raw.clone());
            index += 1;
            continue;
        };
        if arg == "--" {
            cli.rest.extend(args.iter().skip(index + 1).cloned());
            break;
        }
        let duplicate = |name: &str| -> RunnerError {
            RunnerError::usage(
                "RES-E-USAGE-DUPLICATE",
                format!("{} may appear at most once", name),
            )
        };
        if arg == "-j" || arg == "--jobs" {
            if seen_jobs {
                return Err(duplicate("--jobs"));
            }
            seen_jobs = true;
            let value = take_value("--jobs", args, &mut index)?;
            cli.requested.jobs_flag_present = true;
            cli.requested.jobs = parse_jobs(&value)?;
        } else if let Some(value) = arg.strip_prefix("--jobs=") {
            if seen_jobs {
                return Err(duplicate("--jobs"));
            }
            seen_jobs = true;
            cli.requested.jobs_flag_present = true;
            cli.requested.jobs = parse_jobs(value)?;
        } else if arg == "--memory-limit" {
            if seen_memory {
                return Err(duplicate("--memory-limit"));
            }
            seen_memory = true;
            let value = take_value("--memory-limit", args, &mut index)?;
            cli.requested.memory_flag_present = true;
            cli.requested.memory_limit_bytes = parse_memory(&value)?;
        } else if let Some(value) = arg.strip_prefix("--memory-limit=") {
            if seen_memory {
                return Err(duplicate("--memory-limit"));
            }
            seen_memory = true;
            cli.requested.memory_flag_present = true;
            cli.requested.memory_limit_bytes = parse_memory(value)?;
        } else if arg == "--resource-report" {
            if seen_report {
                return Err(duplicate("--resource-report"));
            }
            seen_report = true;
            let value = take_value("--resource-report", args, &mut index)?;
            if value.is_empty() {
                return Err(usage_error(
                    "--resource-report requires a non-empty path or -",
                ));
            }
            cli.report = Some(value);
        } else if let Some(value) = arg.strip_prefix("--resource-report=") {
            if seen_report {
                return Err(duplicate("--resource-report"));
            }
            seen_report = true;
            if value.is_empty() {
                return Err(usage_error(
                    "--resource-report requires a non-empty path or -",
                ));
            }
            cli.report = Some(value.to_string());
        } else {
            cli.rest.push(raw.clone());
        }
        index += 1;
    }
    Ok(cli)
}

/// Escape a string for a JSON value (ASCII control characters and quotes).
fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_u64(value: Option<u64>) -> String {
    match value {
        Some(value) => value.to_string(),
        None => "null".to_string(),
    }
}

fn requested_json(value: Option<u64>) -> String {
    match value {
        Some(value) => value.to_string(),
        None => json_string("auto"),
    }
}

fn load_avg_json(value: Option<[f64; 3]>) -> String {
    match value {
        Some([one, five, fifteen]) => format!("[{:.2}, {:.2}, {:.2}]", one, five, fifteen),
        None => "null".to_string(),
    }
}

/// Render a deterministic `themis.build_resources.v1` record (design section
/// 6.1) for one stage0 invocation. The sampled detection fields make the
/// record environment-dependent run evidence; it is never embedded in build
/// provenance or hashed into artifacts.
#[allow(clippy::too_many_arguments)]
pub fn render_report(
    tool: &str,
    version: &str,
    requested: &CompilerRequested,
    effective: &CompilerEffective,
    warnings: &[Warning],
    unit: &str,
    exit_status: i32,
    primary_code: Option<&str>,
) -> String {
    let mut events = Vec::new();
    let policy_detail = if effective.policy == "auto" {
        format!(
            "auto: jobs=min(usable={},floor(85*total={}/100)={})={}; memory=min(available={},floor(85*total={}/100)={})={}",
            effective.cores_usable,
            effective.cores_total,
            (PERCENT as u32).saturating_mul(effective.cores_total) / 100,
            effective.jobs_policy,
            effective.available_ram_bytes,
            effective.total_ram_bytes,
            effective.total_ram_bytes.saturating_mul(PERCENT) / 100,
            effective.memory_policy_bytes
        )
    } else {
        format!(
            "explicit: jobs={} memory_bytes={}",
            effective.jobs, effective.memory_limit_bytes
        )
    };
    events.push(format!(
        "{{\"seq\":0,\"kind\":\"policy\",\"detail\":{}}}",
        json_string(&policy_detail)
    ));
    for (index, warning) in warnings.iter().enumerate() {
        events.push(format!(
            "{{\"seq\":{},\"kind\":\"warning\",\"code\":{},\"detail\":{}}}",
            index + 1,
            json_string(warning.code),
            json_string(&warning.message)
        ));
    }
    let state = if primary_code.is_some() {
        "cancelled"
    } else {
        "done"
    };
    let result_code = match primary_code {
        Some(code) => json_string(code),
        None => "null".to_string(),
    };
    format!(
        concat!(
            "{{\n",
            "  \"schema_version\": \"{schema}\",\n",
            "  \"record_kind\": \"build_resources\",\n",
            "  \"tool\": {tool},\n",
            "  \"tool_version\": {version},\n",
            "  \"policy\": {policy},\n",
            "  \"requested\": {{\"jobs\": {jobs}, \"memory_limit\": {memory}}},\n",
            "  \"effective\": {{\"jobs\": {effective_jobs}, \"jobs_effective\": {jobs_effective}, \"units\": {units}, \"memory_limit_bytes\": {memory_bytes}}},\n",
            "  \"detected\": {{\n",
            "    \"detection\": {detection},\n",
            "    \"cores_total\": {cores_total},\n",
            "    \"cores_usable\": {cores_usable},\n",
            "    \"cores_affinity\": {cores_affinity},\n",
            "    \"cgroup_cpu_quota_milli\": {cgroup_quota},\n",
            "    \"total_ram_bytes\": {total_ram},\n",
            "    \"available_ram_bytes\": {available_ram},\n",
            "    \"page_size\": {page_size},\n",
            "    \"load_avg\": {load_avg},\n",
            "    \"swap_used_bytes\": {swap_used}\n",
            "  }},\n",
            "  \"limits\": {{\n",
            "    \"percent\": {percent},\n",
            "    \"max_workers\": {max_workers},\n",
            "    \"min_compiler_memory_bytes\": {min_memory},\n",
            "    \"hard_memory_ceiling_bytes\": {hard_ceiling},\n",
            "    \"driver_reserve_bytes\": {driver_reserve},\n",
            "    \"estimate_table_version\": {estimate_table}\n",
            "  }},\n",
            "  \"watchdog\": {{\"enabled\": {watchdog_enabled}, \"interval_ms\": {watchdog_interval}, \"limit_bytes\": {watchdog_limit}, \"scope\": {watchdog_scope}, \"clang_children\": {watchdog_clang}}},\n",
            "  \"events\": [{events}],\n",
            "  \"units\": [{{\"unit\": {unit}, \"kind\": \"module\", \"estimated_bytes\": null, \"peak_bytes\": null, \"state\": {unit_state}}}],\n",
            "  \"result\": {{\"exit_status\": {exit_status}, \"primary_code\": {result_code}}}\n",
            "}}"
        ),
        schema = REPORT_SCHEMA_VERSION,
        tool = json_string(tool),
        version = json_string(version),
        policy = json_string(effective.policy),
        jobs = requested_json(requested.jobs.map(u64::from)),
        memory = requested_json(requested.memory_limit_bytes),
        effective_jobs = effective.jobs,
        jobs_effective = effective.jobs_effective,
        units = effective.units,
        memory_bytes = effective.memory_limit_bytes,
        detection = json_string(effective.detection),
        load_avg = load_avg_json(effective.load_avg),
        swap_used = json_u64(effective.swap_used_bytes),
        cores_total = effective.cores_total,
        cores_usable = effective.cores_usable,
        cores_affinity = effective.cores_affinity,
        cgroup_quota = json_u64(effective.cgroup_cpu_quota_milli),
        total_ram = effective.total_ram_bytes,
        available_ram = effective.available_ram_bytes,
        page_size = effective.page_size,
        percent = PERCENT,
        max_workers = MAX_COMPILER_JOBS,
        min_memory = MIN_COMPILER_MEMORY,
        hard_ceiling = effective.hard_memory_ceiling_bytes,
        driver_reserve = effective.driver_reserve_bytes,
        estimate_table = json_string(ESTIMATE_TABLE_VERSION),
        watchdog_enabled = "true",
        watchdog_interval = WATCHDOG_INTERVAL_MS,
        watchdog_limit = effective.memory_limit_bytes,
        watchdog_scope = json_string("self-process"),
        watchdog_clang = json_string("not-sampled"),
        events = events.join(","),
        unit = json_string(unit),
        unit_state = json_string(state),
        exit_status = exit_status,
        result_code = result_code,
    )
}

/// True when the invocation asked for resource reporting: an explicit limit
/// flag or `--resource-report`. The default no-flag path stays silent so
/// existing stage0 suites that compare stderr across runs remain deterministic
/// (the sampled available RAM is intentionally not printed by default).
pub fn reporting_requested(requested: &CompilerRequested, report: Option<&str>) -> bool {
    report.is_some() || requested.jobs_flag_present || requested.memory_flag_present
}

/// Write the `themis.build_resources.v1` report when `--resource-report` was
/// supplied; a no-op otherwise.
#[allow(clippy::too_many_arguments)]
pub fn write_report_if_requested(
    report: Option<&str>,
    tool: &str,
    version: &str,
    requested: &CompilerRequested,
    effective: &CompilerEffective,
    warnings: &[Warning],
    unit: &str,
    exit_status: i32,
    primary_code: Option<&str>,
) -> Result<(), RunnerError> {
    let Some(path) = report else {
        return Ok(());
    };
    let rendered = render_report(
        tool,
        version,
        requested,
        effective,
        warnings,
        unit,
        exit_status,
        primary_code,
    );
    write_report(path, &rendered)
}

/// Write a rendered report to a path, or to stderr when `path` is `-`.
pub fn write_report(path: &str, rendered: &str) -> Result<(), RunnerError> {
    if path == "-" {
        eprint!("{}", rendered);
        if !rendered.ends_with('\n') {
            eprintln!();
        }
        return Ok(());
    }
    fs::write(path, rendered).map_err(|error| {
        RunnerError::new(
            "RES-E-IO",
            format!("cannot write resource report {}: {}", path, error),
            EXIT_IO,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detected(total_cores: u32, usable: u32, total: u64, available: u64) -> Detected {
        Detected::synthetic(total_cores, usable, total, available)
    }

    #[test]
    fn default_policy_uses_85_percent_and_available() {
        let det = detected(10, 10, 16 * 1024 * 1024 * 1024, 12 * 1024 * 1024 * 1024);
        let computed = resolve_compiler(&det, &CompilerRequested::default()).expect("policy");
        let effective = computed.effective;
        assert_eq!(effective.policy, "auto");
        assert_eq!(effective.jobs_policy, 8);
        assert_eq!(effective.jobs, 8);
        assert_eq!(effective.jobs_effective, 1);
        assert_eq!(effective.units, 1);
        assert_eq!(effective.memory_policy_bytes, 12 * 1024 * 1024 * 1024);
        assert_eq!(effective.memory_limit_bytes, 12 * 1024 * 1024 * 1024);
        assert_eq!(effective.driver_reserve_bytes, 64 * 1024 * 1024);
        assert!(computed.warnings.is_empty());

        let det = detected(10, 10, 16 * 1024 * 1024 * 1024, 16 * 1024 * 1024 * 1024);
        let computed = resolve_compiler(&det, &CompilerRequested::default()).expect("policy");
        assert_eq!(
            computed.effective.memory_limit_bytes,
            16 * 1024 * 1024 * 1024 * 85 / 100
        );
        assert_eq!(computed.effective.jobs, 8);
    }

    #[test]
    fn explicit_limits_override_and_clamp() {
        let det = detected(10, 10, 16 * 1024 * 1024 * 1024, 12 * 1024 * 1024 * 1024);
        let requested = CompilerRequested {
            jobs: Some(4),
            memory_limit_bytes: Some(4 * 1024 * 1024 * 1024),
            jobs_flag_present: true,
            memory_flag_present: true,
        };
        let computed = resolve_compiler(&det, &requested).expect("policy");
        let effective = computed.effective;
        assert_eq!(effective.policy, "explicit");
        assert_eq!(effective.jobs, 4);
        assert_eq!(effective.memory_limit_bytes, 4 * 1024 * 1024 * 1024);
        assert_eq!(effective.driver_reserve_bytes, 64 * 1024 * 1024);
        assert!(computed.warnings.is_empty());

        let requested = CompilerRequested {
            jobs: None,
            memory_limit_bytes: Some(64 * 1024 * 1024 * 1024),
            jobs_flag_present: false,
            memory_flag_present: true,
        };
        let computed = resolve_compiler(&det, &requested).expect("clamped");
        assert_eq!(
            computed.effective.memory_limit_bytes,
            12 * 1024 * 1024 * 1024
        );
        assert!(computed
            .warnings
            .iter()
            .any(|warning| warning.code == "RES-W-MEMORY-CLAMPED"));
    }

    #[test]
    fn memory_minimums_are_enforced() {
        let det = detected(10, 10, 16 * 1024 * 1024 * 1024, 12 * 1024 * 1024 * 1024);
        let requested = CompilerRequested {
            jobs: None,
            memory_limit_bytes: Some(32 * 1024 * 1024),
            jobs_flag_present: false,
            memory_flag_present: true,
        };
        let error = resolve_compiler(&det, &requested).expect_err("too small");
        assert_eq!(error.code, "RES-E-MEMORY-RANGE");
        assert_eq!(error.exit_code, 2);

        let low = detected(2, 2, 64 * 1024 * 1024, 64 * 1024 * 1024);
        let error = resolve_compiler(&low, &CompilerRequested::default()).expect_err("too low");
        assert_eq!(error.code, "RES-E-MEMORY-TOO-LOW");
        assert_eq!(error.exit_code, 1);

        let tiny = detected(2, 2, 48 * 1024 * 1024, 48 * 1024 * 1024);
        let requested = CompilerRequested {
            jobs: None,
            memory_limit_bytes: Some(64 * 1024 * 1024),
            jobs_flag_present: false,
            memory_flag_present: true,
        };
        let error = resolve_compiler(&tiny, &requested).expect_err("clamped too low");
        assert_eq!(error.code, "RES-E-MEMORY-TOO-LOW");
        assert_eq!(error.exit_code, 1);
    }

    #[test]
    fn fallback_detection_is_conservative_and_warned() {
        let det = Detected::fallback();
        let computed = resolve_compiler(&det, &CompilerRequested::default()).expect("fallback");
        assert_eq!(computed.effective.jobs, 1);
        assert_eq!(computed.effective.memory_limit_bytes, FALLBACK_MEMORY);
        assert_eq!(computed.effective.detection, "fallback");
        assert!(computed
            .warnings
            .iter()
            .any(|warning| warning.code == "RES-W-DETECTION-FALLBACK"));
    }

    #[test]
    fn parse_args_accepts_both_spellings_and_stops_at_double_dash() {
        let args: Vec<OsString> = [
            "--jobs=4",
            "-j",
            "auto",
            "--memory-limit=2GiB",
            "input.themis",
            "-o",
            "out",
            "--",
            "--jobs",
            "9",
        ]
        .iter()
        .map(OsString::from)
        .collect();
        // Duplicate --jobs is rejected even when the second value is auto.
        let error = parse_args(&args).expect_err("duplicate");
        assert_eq!(error.code, "RES-E-USAGE-DUPLICATE");

        let args: Vec<OsString> = [
            "--jobs=4",
            "--memory-limit",
            "2GiB",
            "--resource-report",
            "report.json",
            "input.themis",
            "-o",
            "out",
            "--",
            "--jobs",
            "9",
        ]
        .iter()
        .map(OsString::from)
        .collect();
        let cli = parse_args(&args).expect("parse");
        assert_eq!(cli.requested.jobs, Some(4));
        assert_eq!(
            cli.requested.memory_limit_bytes,
            Some(2 * 1024 * 1024 * 1024)
        );
        assert_eq!(cli.report.as_deref(), Some("report.json"));
        assert_eq!(
            cli.rest,
            ["input.themis", "-o", "out", "--jobs", "9"]
                .iter()
                .map(OsString::from)
                .collect::<Vec<_>>()
        );

        let auto: Vec<OsString> = ["-j", "auto", "--memory-limit=auto"]
            .iter()
            .map(OsString::from)
            .collect();
        let cli = parse_args(&auto).expect("auto parse");
        assert!(cli.requested.jobs.is_none());
        assert!(cli.requested.memory_limit_bytes.is_none());
        assert!(cli.requested.jobs_flag_present);
        assert!(cli.requested.memory_flag_present);
        assert!(!cli.requested.is_explicit());
    }

    #[test]
    fn parse_args_rejects_bad_values_and_missing_arguments() {
        for args in [
            vec!["--jobs", "0"],
            vec!["--jobs=257"],
            vec!["-j", "abc"],
            vec!["--jobs=1.5"],
        ] {
            let os: Vec<OsString> = args.iter().map(OsString::from).collect();
            let error = parse_args(&os).expect_err("bad jobs");
            assert_eq!(error.exit_code, 2, "{:?}", args);
        }
        let os: Vec<OsString> = ["--memory-limit", "32MiB"]
            .iter()
            .map(OsString::from)
            .collect();
        let error = parse_args(&os).expect_err("too small memory");
        assert_eq!(error.code, "RES-E-MEMORY-RANGE");
        assert_eq!(error.exit_code, 2);
        let os: Vec<OsString> = ["--memory-limit", "1.5GiB"]
            .iter()
            .map(OsString::from)
            .collect();
        let error = parse_args(&os).expect_err("malformed memory");
        assert_eq!(error.code, "RES-E-MEMORY-FORMAT");
        let os: Vec<OsString> = ["--memory-limit"].iter().map(OsString::from).collect();
        let error = parse_args(&os).expect_err("missing value");
        assert_eq!(error.code, "RES-E-USAGE");
        let os: Vec<OsString> = ["--jobs", "--json"].iter().map(OsString::from).collect();
        let error = parse_args(&os).expect_err("non-integer next token");
        assert_eq!(error.code, "RES-E-JOBS-RANGE");
        // Short-form `-jN` is not a recognized resource flag; it stays in the
        // tool argument list and the tool rejects it as an unknown option.
        let os: Vec<OsString> = ["-j4", "input.themis"].iter().map(OsString::from).collect();
        let cli = parse_args(&os).expect("short attached form is left to the tool");
        assert_eq!(cli.rest, os);
    }

    #[test]
    fn summary_and_report_are_stable() {
        let det = detected(10, 10, 16 * 1024 * 1024 * 1024, 12 * 1024 * 1024 * 1024);
        let computed = resolve_compiler(&det, &CompilerRequested::default()).expect("policy");
        let line = summary_line("themis-build", &computed.effective);
        assert_eq!(
            line,
            "themis-build: resources policy=auto jobs=8 jobs_effective=1 units=1 memory_bytes=12884901888 cores_total=10 cores_usable=10 total_ram=17179869184 available_ram=12884901888"
        );
        let report = render_report(
            "themis-build",
            "0.0.1",
            &CompilerRequested::default(),
            &computed.effective,
            &computed.warnings,
            "demo.core",
            0,
            None,
        );
        assert!(report.contains("\"record_kind\": \"build_resources\""));
        assert!(report.contains("\"schema_version\": \"1.1\""));
        assert!(report.contains("\"jobs\": 8"));
        assert!(report.contains("\"memory_limit_bytes\": 12884901888"));
        assert!(report.contains("\"unit\": \"demo.core\""));
        assert!(report.contains("\"exit_status\": 0"));
        assert!(report.contains("\"watchdog\": {\"enabled\": true, \"interval_ms\": 50"));
        assert!(report.contains("\"limit_bytes\": 12884901888"));
    }

    #[test]
    fn watchdog_plan_enforces_default_and_explicit_effective_budgets() {
        let det = detected(10, 10, 16 * 1024 * 1024 * 1024, 12 * 1024 * 1024 * 1024);
        let default = resolve_compiler(&det, &CompilerRequested::default()).expect("policy");
        let plan = watchdog_plan(&default.effective);
        assert!(plan.enabled);
        assert_eq!(plan.interval_ms, WATCHDOG_INTERVAL_MS);
        assert_eq!(plan.limit_bytes, 12 * 1024 * 1024 * 1024);
        assert_eq!(plan.scope, "self-process");
        assert_eq!(plan.clang_children, "not-sampled");

        let requested = CompilerRequested {
            jobs: Some(2),
            memory_limit_bytes: Some(64 * 1024 * 1024),
            jobs_flag_present: true,
            memory_flag_present: true,
        };
        let explicit = resolve_compiler(&det, &requested).expect("explicit policy");
        let plan = watchdog_plan(&explicit.effective);
        assert_eq!(plan.limit_bytes, 64 * 1024 * 1024);
        assert_eq!(plan.limit_bytes, explicit.effective.memory_limit_bytes);
    }
}

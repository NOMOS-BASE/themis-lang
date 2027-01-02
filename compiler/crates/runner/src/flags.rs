// SPDX-License-Identifier: Apache-2.0

//! Command line of `themis-run`. Options are parsed up to the first
//! non-option argument (the program); everything after the program is passed
//! to it unchanged, including strings that look like runner options.

use std::ffi::OsString;

use crate::error::RunnerError;
use crate::policy::{
    parse_cpu_budget, parse_memory_limit, MemoryMetric, MemoryPreflight, Requested, FIXED_THREADS,
    MAX_CPU_RATE_PERCENT, MAX_JOBS, MAX_TASKS_HARD, MAX_THREADS_HARD, MIN_RUNTIME_MEMORY,
};
use crate::preflight::{MAX_MIN_FREE_PERCENT, MAX_MIN_SWAP_FREE_MB};

pub const USAGE: &str = "\
usage: themis-run [OPTIONS] [--] <program> [args...]

Run a Themis application under a runtime resource policy. Options are parsed
only before <program>; arguments after it are passed to the application
unchanged.

  -j N, --jobs N, --jobs=N        worker slots (concurrent task bodies); 1..=256 or auto
      --tasks N, --tasks=N        maximum live task handles; 1..=4096 or auto
      --threads N, --threads=N    maximum runtime OS threads (>= jobs + 2); 3..=4096 or auto
      --memory-limit SIZE         memory budget for the runtime (MB/MiB/GB/GiB; bare = MiB) or auto
      --memory-metric METRIC      watchdog memory metric: footprint (default) or rss (resident size)
      --memory-preflight MODE     host-memory preflight: off (default), warn or refuse
      --host-min-free-percent N   host free-memory floor percent for preflight (default 15; 0 disables)
      --host-min-swap-free-mb N   host free-swap floor in MiB while memory is low (default 256; 0 disables)
      --cpu-budget TIME           absolute total CPU time (ms/s/m/h; bare = ms) or auto (no cap)
      --cpu-rate PERCENT          CPU-time rate ceiling as percent of total online cores (default 85)
      --resource-config FILE      JSON file with default limits (flags and environment override it)
      --resource-report FILE      write the themis.runtime_resources.v1 run record ('-' = stderr)
      --verbose                   print the effective resource summary to stderr
  -h, --help                      print this help
      --version                   print the runner version

The default policy is min(usable cores, floor(0.85 * total online cores)) workers,
min(available RAM, floor(0.85 * total RAM)) bytes of memory, swap excluded.
Automatic choice: if no limit is given, the effective memory budget is at least
16 MiB and the default worker count is at least 1.

The memory watchdog samples both resident size and physical footprint. The
default metric is footprint (application safety); --memory-metric rss selects
resident size for hosts/workloads where footprint is much larger than RSS.
THEMIS_RESOURCE_MEMORY_METRIC=rss|footprint is the lower-precedence environment
equivalent (flags override it).

Host-memory preflight is off by default (no host sampling; existing behavior is
unchanged). With --memory-preflight refuse the wrapper samples host memory
before spawning and declines to start the program (RES-E-HOST-MEMORY, exit 73,
no child) when an explicit --memory-limit plus a host reserve of
max(512 MiB, limit/4) exceeds available host memory, when available host
memory is below --host-min-free-percent (default 15) of total, or when swap is
nearly exhausted (>= 90% used or free swap below --host-min-swap-free-mb,
default 256 MiB) while available memory is below 25% of total. warn prints a
RES-W-HOST-MEMORY warning and continues. The ambient wrapper-only variable
THEMIS_RESOURCE_HOST_PREFLIGHT=off|warn|refuse and config key
host_memory_preflight are lower precedence than the flag; `auto`/empty in the
environment or config means unset, which resolves to the default off.
";

pub const VERSION: &str = "themis-run 0.0.1";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldPresence {
    pub jobs: bool,
    pub max_tasks: bool,
    pub max_threads: bool,
    pub memory_limit: bool,
    pub memory_metric: bool,
    pub memory_preflight: bool,
    pub cpu_budget: bool,
    pub cpu_rate: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunArgs {
    pub requested: Requested,
    pub present: FieldPresence,
    pub resource_config: Option<OsString>,
    pub resource_report: Option<OsString>,
    /// `--host-min-free-percent`, a CLI-only preflight threshold (None =
    /// default 15). Not exported to the child.
    pub host_min_free_percent: Option<u32>,
    /// `--host-min-swap-free-mb`, a CLI-only preflight threshold (None =
    /// default 256). Not exported to the child.
    pub host_min_swap_free_mb: Option<u64>,
    pub verbose: bool,
    pub program: OsString,
    pub program_args: Vec<OsString>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parsed {
    Help,
    Version,
    Run(RunArgs),
}

struct OptionState {
    args: RunArgs,
    seen: Vec<&'static str>,
}

impl OptionState {
    fn mark(&mut self, key: &'static str, flag: &str) -> Result<(), RunnerError> {
        if self.seen.contains(&key) {
            return Err(RunnerError::usage(
                "RES-E-USAGE-DUPLICATE",
                format!("{} may be given at most once", flag),
            ));
        }
        self.seen.push(key);
        Ok(())
    }
}

fn os_to_text(value: &OsString, flag: &str) -> Result<String, RunnerError> {
    value.to_str().map(|text| text.to_string()).ok_or_else(|| {
        RunnerError::usage(
            "RES-E-USAGE",
            format!("{} requires a valid UTF-8 value", flag),
        )
    })
}

fn parse_jobs_value(flag: &str, text: &str) -> Result<Option<u32>, RunnerError> {
    let trimmed = text.trim();
    if trimmed.eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    let digits = trimmed.strip_prefix('+').unwrap_or(trimmed);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(RunnerError::usage(
            "RES-E-JOBS-RANGE",
            format!(
                "{} expects an integer in 1..={} or auto, found `{}`",
                flag, MAX_JOBS, text
            ),
        ));
    }
    let value: u32 = digits.parse().map_err(|_| {
        RunnerError::usage(
            "RES-E-JOBS-RANGE",
            format!(
                "{} expects an integer in 1..={} or auto, found `{}`",
                flag, MAX_JOBS, text
            ),
        )
    })?;
    Ok(Some(value))
}

fn parse_positive_u32(
    flag: &str,
    text: &str,
    code: &'static str,
) -> Result<Option<u32>, RunnerError> {
    let trimmed = text.trim();
    if trimmed.eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    if trimmed.is_empty() || !trimmed.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(RunnerError::usage(
            code,
            format!("{} expects an integer or auto, found `{}`", flag, text),
        ));
    }
    let value: u32 = trimmed.parse().map_err(|_| {
        RunnerError::usage(
            code,
            format!("{} expects an integer or auto, found `{}`", flag, text),
        )
    })?;
    Ok(Some(value))
}

/// Parse a complete argument vector (without argv[0]).
pub fn parse(args: &[OsString]) -> Result<Parsed, RunnerError> {
    let mut state = OptionState {
        args: RunArgs {
            requested: Requested::default(),
            present: FieldPresence::default(),
            resource_config: None,
            resource_report: None,
            host_min_free_percent: None,
            host_min_swap_free_mb: None,
            verbose: false,
            program: OsString::new(),
            program_args: Vec::new(),
        },
        seen: Vec::new(),
    };
    let mut index = 0usize;
    let mut options_done = false;
    while index < args.len() {
        let arg = &args[index];
        let text = arg.to_string_lossy();
        if options_done || !text.starts_with('-') || text == "-" {
            state.args.program = arg.clone();
            state.args.program_args = args[index + 1..].to_vec();
            return Ok(Parsed::Run(state.args));
        }
        if text == "--" {
            options_done = true;
            index += 1;
            if index >= args.len() {
                break;
            }
            continue;
        }
        if text == "-h" || text == "--help" {
            return Ok(Parsed::Help);
        }
        if text == "--version" {
            return Ok(Parsed::Version);
        }
        if text == "--verbose" {
            state.args.verbose = true;
            index += 1;
            continue;
        }

        // Split `--flag=value` once; short options take a separate value.
        let (flag, inline_value): (String, Option<OsString>) = if text.starts_with("--") {
            match text.split_once('=') {
                Some((name, value)) => (name.to_string(), Some(OsString::from(value))),
                None => (text.to_string(), None),
            }
        } else {
            (text.to_string(), None)
        };
        let take_value = |flag_name: &str,
                          inline: Option<OsString>,
                          index: &mut usize|
         -> Result<OsString, RunnerError> {
            if let Some(value) = inline {
                if value.is_empty() {
                    return Err(RunnerError::usage(
                        "RES-E-USAGE",
                        format!("{} requires a value", flag_name),
                    ));
                }
                return Ok(value);
            }
            *index += 1;
            if *index >= args.len() {
                return Err(RunnerError::usage(
                    "RES-E-USAGE",
                    format!("{} requires a value", flag_name),
                ));
            }
            Ok(args[*index].clone())
        };

        match flag.as_str() {
            "-j" | "--jobs" => {
                state.mark("jobs", "--jobs")?;
                let value = take_value("--jobs", inline_value, &mut index)?;
                let text = os_to_text(&value, "--jobs")?;
                let jobs = parse_jobs_value("--jobs", &text)?;
                if let Some(value) = jobs {
                    if value == 0 || value > MAX_JOBS {
                        return Err(RunnerError::usage(
                            "RES-E-JOBS-RANGE",
                            format!(
                                "--jobs expects an integer in 1..={} or auto, found `{}`",
                                MAX_JOBS, text
                            ),
                        ));
                    }
                }
                state.args.requested.jobs = jobs;
                state.args.present.jobs = true;
            }
            "--tasks" => {
                state.mark("tasks", "--tasks")?;
                let value = take_value("--tasks", inline_value, &mut index)?;
                let text = os_to_text(&value, "--tasks")?;
                let tasks = parse_positive_u32("--tasks", &text, "RES-E-TASKS-RANGE")?;
                if let Some(value) = tasks {
                    if value == 0 || value > MAX_TASKS_HARD {
                        return Err(RunnerError::usage(
                            "RES-E-TASKS-RANGE",
                            format!(
                                "--tasks expects an integer in 1..={} or auto, found `{}`",
                                MAX_TASKS_HARD, text
                            ),
                        ));
                    }
                }
                state.args.requested.max_tasks = tasks;
                state.args.present.max_tasks = true;
            }
            "--threads" => {
                state.mark("threads", "--threads")?;
                let value = take_value("--threads", inline_value, &mut index)?;
                let text = os_to_text(&value, "--threads")?;
                let threads = parse_positive_u32("--threads", &text, "RES-E-THREADS-RANGE")?;
                if let Some(value) = threads {
                    if value < FIXED_THREADS + 1 || value > MAX_THREADS_HARD {
                        return Err(RunnerError::usage(
                            "RES-E-THREADS-RANGE",
                            format!(
                                "--threads expects an integer in {}..={} or auto, found `{}`",
                                FIXED_THREADS + 1,
                                MAX_THREADS_HARD,
                                text
                            ),
                        ));
                    }
                }
                state.args.requested.max_threads = threads;
                state.args.present.max_threads = true;
            }
            "--memory-limit" => {
                state.mark("memory-limit", "--memory-limit")?;
                let value = take_value("--memory-limit", inline_value, &mut index)?;
                let text = os_to_text(&value, "--memory-limit")?;
                if text.trim().eq_ignore_ascii_case("auto") {
                    state.args.requested.memory_limit_bytes = None;
                } else {
                    let bytes = parse_memory_limit(&text)?;
                    if bytes < MIN_RUNTIME_MEMORY {
                        return Err(RunnerError::usage(
                            "RES-E-MEMORY-RANGE",
                            format!(
                                "--memory-limit must be at least {} bytes ({} MiB), found `{}`",
                                MIN_RUNTIME_MEMORY,
                                MIN_RUNTIME_MEMORY / (1024 * 1024),
                                text
                            ),
                        ));
                    }
                    state.args.requested.memory_limit_bytes = Some(bytes);
                }
                state.args.present.memory_limit = true;
            }
            "--memory-metric" => {
                state.mark("memory-metric", "--memory-metric")?;
                let value = take_value("--memory-metric", inline_value, &mut index)?;
                let text = os_to_text(&value, "--memory-metric")?;
                let metric = MemoryMetric::parse(&text).ok_or_else(|| {
                    RunnerError::usage(
                        "RES-E-USAGE",
                        format!("--memory-metric expects rss or footprint, found `{}`", text),
                    )
                })?;
                state.args.requested.memory_metric = Some(metric);
                state.args.present.memory_metric = true;
            }
            "--memory-preflight" => {
                state.mark("memory-preflight", "--memory-preflight")?;
                let value = take_value("--memory-preflight", inline_value, &mut index)?;
                let text = os_to_text(&value, "--memory-preflight")?;
                let mode = MemoryPreflight::parse(&text).ok_or_else(|| {
                    RunnerError::usage(
                        "RES-E-USAGE",
                        format!(
                            "--memory-preflight expects off, warn or refuse, found `{}`",
                            text
                        ),
                    )
                })?;
                state.args.requested.host_memory_preflight = Some(mode);
                state.args.present.memory_preflight = true;
            }
            "--host-min-free-percent" => {
                state.mark("host-min-free-percent", "--host-min-free-percent")?;
                let value = take_value("--host-min-free-percent", inline_value, &mut index)?;
                let text = os_to_text(&value, "--host-min-free-percent")?;
                let trimmed = text.trim();
                let range_error = || {
                    RunnerError::usage(
                        "RES-E-USAGE",
                        format!(
                            "--host-min-free-percent expects an integer in 0..={}, found `{}`",
                            MAX_MIN_FREE_PERCENT, text
                        ),
                    )
                };
                if trimmed.is_empty() || !trimmed.bytes().all(|byte| byte.is_ascii_digit()) {
                    return Err(range_error());
                }
                let value: u32 = trimmed.parse().map_err(|_| range_error())?;
                if value > MAX_MIN_FREE_PERCENT {
                    return Err(range_error());
                }
                state.args.host_min_free_percent = Some(value);
            }
            "--host-min-swap-free-mb" => {
                state.mark("host-min-swap-free-mb", "--host-min-swap-free-mb")?;
                let value = take_value("--host-min-swap-free-mb", inline_value, &mut index)?;
                let text = os_to_text(&value, "--host-min-swap-free-mb")?;
                let trimmed = text.trim();
                let range_error = || {
                    RunnerError::usage(
                        "RES-E-USAGE",
                        format!(
                            "--host-min-swap-free-mb expects an integer in 0..={}, found `{}`",
                            MAX_MIN_SWAP_FREE_MB, text
                        ),
                    )
                };
                if trimmed.is_empty() || !trimmed.bytes().all(|byte| byte.is_ascii_digit()) {
                    return Err(range_error());
                }
                let value: u64 = trimmed.parse().map_err(|_| range_error())?;
                if value > MAX_MIN_SWAP_FREE_MB {
                    return Err(range_error());
                }
                state.args.host_min_swap_free_mb = Some(value);
            }
            "--cpu-budget" => {
                state.mark("cpu-budget", "--cpu-budget")?;
                let value = take_value("--cpu-budget", inline_value, &mut index)?;
                let text = os_to_text(&value, "--cpu-budget")?;
                if text.trim().eq_ignore_ascii_case("auto") {
                    state.args.requested.cpu_budget_us = None;
                } else {
                    state.args.requested.cpu_budget_us = Some(parse_cpu_budget(&text)?);
                }
                state.args.present.cpu_budget = true;
            }
            "--cpu-rate" => {
                state.mark("cpu-rate", "--cpu-rate")?;
                let value = take_value("--cpu-rate", inline_value, &mut index)?;
                let text = os_to_text(&value, "--cpu-rate")?;
                let rate = parse_positive_u32("--cpu-rate", &text, "RES-E-CPU-RATE-RANGE")?;
                if let Some(value) = rate {
                    if value == 0 || value > MAX_CPU_RATE_PERCENT {
                        return Err(RunnerError::usage(
                            "RES-E-CPU-RATE-RANGE",
                            format!(
                                "--cpu-rate expects an integer in 1..={} or auto, found `{}`",
                                MAX_CPU_RATE_PERCENT, text
                            ),
                        ));
                    }
                }
                state.args.requested.cpu_rate_percent = rate;
                state.args.present.cpu_rate = true;
            }
            "--resource-config" => {
                state.mark("resource-config", "--resource-config")?;
                let value = take_value("--resource-config", inline_value, &mut index)?;
                state.args.resource_config = Some(value);
            }
            "--resource-report" => {
                state.mark("resource-report", "--resource-report")?;
                let value = take_value("--resource-report", inline_value, &mut index)?;
                state.args.resource_report = Some(value);
            }
            other => {
                return Err(RunnerError::usage(
                    "RES-E-USAGE",
                    format!(
                        "unknown option {}; use -- before the program to pass options to it",
                        other
                    ),
                ));
            }
        }
        index += 1;
    }
    Err(RunnerError::usage(
        "RES-E-USAGE",
        "a program to run is required; usage: themis-run [OPTIONS] [--] <program> [args...]",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(|value| OsString::from(value)).collect()
    }

    #[test]
    fn parses_flags_and_stops_at_the_program() {
        let parsed = parse(&args(&[
            "--jobs",
            "4",
            "--memory-limit=512MiB",
            "-j",
            "4",
            "prog",
            "--jobs",
            "9",
        ]))
        .expect_err("duplicate -j");
        assert_eq!(parsed.code, "RES-E-USAGE-DUPLICATE");

        let parsed = parse(&args(&[
            "--jobs",
            "4",
            "--memory-limit=512MiB",
            "--memory-metric",
            "rss",
            "--memory-preflight",
            "refuse",
            "--host-min-free-percent",
            "20",
            "--host-min-swap-free-mb",
            "512",
            "--tasks",
            "12",
            "--threads",
            "6",
            "--cpu-budget",
            "30s",
            "--cpu-rate=50",
            "--verbose",
            "prog",
            "--jobs",
            "9",
            "tail",
        ]))
        .expect("parse");
        let Parsed::Run(run) = parsed else {
            panic!("expected run");
        };
        assert_eq!(run.requested.jobs, Some(4));
        assert_eq!(run.requested.memory_limit_bytes, Some(512 * 1024 * 1024));
        assert_eq!(run.requested.memory_metric, Some(MemoryMetric::Rss));
        assert_eq!(
            run.requested.host_memory_preflight,
            Some(MemoryPreflight::Refuse)
        );
        assert!(run.present.memory_preflight);
        assert_eq!(run.host_min_free_percent, Some(20));
        assert_eq!(run.host_min_swap_free_mb, Some(512));
        assert_eq!(run.requested.max_tasks, Some(12));
        assert_eq!(run.requested.max_threads, Some(6));
        assert_eq!(run.requested.cpu_budget_us, Some(30_000_000));
        assert_eq!(run.requested.cpu_rate_percent, Some(50));
        assert!(run.verbose);
        assert_eq!(run.program, OsString::from("prog"));
        assert_eq!(
            run.program_args,
            vec![
                OsString::from("--jobs"),
                OsString::from("9"),
                OsString::from("tail")
            ]
        );
    }

    #[test]
    fn memory_metric_accepts_equals_and_footprint() {
        let Parsed::Run(run) = parse(&args(&["--memory-metric=footprint", "prog"])).expect("parse")
        else {
            panic!("expected run");
        };
        assert!(run.present.memory_metric);
        assert_eq!(run.requested.memory_metric, Some(MemoryMetric::Footprint));
        assert!(run.program_args.is_empty());

        let Parsed::Run(run) = parse(&args(&["prog", "--memory-metric", "bogus"])).expect("parse")
        else {
            panic!("expected run");
        };
        assert_eq!(
            run.program_args,
            vec![OsString::from("--memory-metric"), OsString::from("bogus")]
        );
    }

    #[test]
    fn double_dash_ends_runner_options() {
        let Parsed::Run(run) = parse(&args(&["--", "--jobs", "-x"])).expect("parse") else {
            panic!("expected run");
        };
        assert_eq!(run.program, OsString::from("--jobs"));
        assert_eq!(run.program_args, vec![OsString::from("-x")]);
    }

    #[test]
    fn auto_sets_presence_without_a_numeric_override() {
        let Parsed::Run(run) = parse(&args(&["--jobs=auto", "prog"])).expect("parse") else {
            panic!("expected run");
        };
        assert!(run.present.jobs);
        assert_eq!(run.requested.jobs, None);
    }

    #[test]
    fn validation_errors_have_usage_status() {
        for (argv, code) in [
            (vec!["--jobs", "0", "prog"], "RES-E-JOBS-RANGE"),
            (vec!["--jobs", "257", "prog"], "RES-E-JOBS-RANGE"),
            (vec!["--jobs", "abc", "prog"], "RES-E-JOBS-RANGE"),
            (vec!["--tasks", "0", "prog"], "RES-E-TASKS-RANGE"),
            (vec!["--threads", "2", "prog"], "RES-E-THREADS-RANGE"),
            (
                vec!["--memory-limit", "12XB", "prog"],
                "RES-E-MEMORY-FORMAT",
            ),
            (vec!["--memory-limit", "8MiB", "prog"], "RES-E-MEMORY-RANGE"),
            (vec!["--memory-metric", "bogus", "prog"], "RES-E-USAGE"),
            (vec!["--memory-metric", "prog"], "RES-E-USAGE"),
            (vec!["--memory-preflight", "bogus", "prog"], "RES-E-USAGE"),
            (vec!["--memory-preflight", "auto", "prog"], "RES-E-USAGE"),
            (vec!["--memory-preflight", "prog"], "RES-E-USAGE"),
            (vec!["--host-min-free-percent", "-1", "prog"], "RES-E-USAGE"),
            (
                vec!["--host-min-free-percent", "101", "prog"],
                "RES-E-USAGE",
            ),
            (
                vec!["--host-min-free-percent", "abc", "prog"],
                "RES-E-USAGE",
            ),
            (
                vec!["--host-min-swap-free-mb", "abc", "prog"],
                "RES-E-USAGE",
            ),
            (
                vec!["--host-min-swap-free-mb", "1048577", "prog"],
                "RES-E-USAGE",
            ),
            (vec!["--host-min-swap-free-mb", "-1", "prog"], "RES-E-USAGE"),
            (
                vec![
                    "--memory-metric",
                    "rss",
                    "--memory-metric",
                    "footprint",
                    "prog",
                ],
                "RES-E-USAGE-DUPLICATE",
            ),
            (
                vec![
                    "--memory-preflight",
                    "warn",
                    "--memory-preflight=refuse",
                    "prog",
                ],
                "RES-E-USAGE-DUPLICATE",
            ),
            (
                vec![
                    "--host-min-free-percent",
                    "20",
                    "--host-min-free-percent=30",
                    "prog",
                ],
                "RES-E-USAGE-DUPLICATE",
            ),
            (
                vec!["--cpu-budget", "0s", "prog"],
                "RES-E-CPU-BUDGET-FORMAT",
            ),
            (vec!["--cpu-rate", "101", "prog"], "RES-E-CPU-RATE-RANGE"),
            (vec!["--bogus", "prog"], "RES-E-USAGE"),
            (vec!["--jobs"], "RES-E-USAGE"),
            (vec![], "RES-E-USAGE"),
        ] {
            let error = parse(&args(&argv)).expect_err("error");
            assert_eq!(error.code, code, "argv {:?}", argv);
            assert_eq!(error.exit_code, 2, "argv {:?}", argv);
        }
    }

    #[test]
    fn help_and_version_are_recognised() {
        assert!(USAGE.contains("--memory-metric"), "help lists metric flag");
        assert!(
            USAGE.contains("--memory-preflight"),
            "help lists preflight flag"
        );
        assert!(
            USAGE.contains("--host-min-free-percent") && USAGE.contains("--host-min-swap-free-mb"),
            "help lists preflight threshold flags"
        );
        assert!(
            USAGE.contains("THEMIS_RESOURCE_HOST_PREFLIGHT"),
            "help documents preflight env"
        );
        assert!(
            USAGE.contains("RES-E-HOST-MEMORY") && USAGE.contains("exit 73"),
            "help documents preflight refusal status"
        );
        assert!(
            USAGE.contains("THEMIS_RESOURCE_MEMORY_METRIC"),
            "help documents env"
        );
        assert_eq!(parse(&args(&["--help"])).expect("parse"), Parsed::Help);
        assert_eq!(parse(&args(&["-h"])).expect("parse"), Parsed::Help);
        assert_eq!(
            parse(&args(&["--version"])).expect("parse"),
            Parsed::Version
        );
    }

    #[test]
    fn memory_preflight_accepts_equals_and_zero_thresholds() {
        let Parsed::Run(run) = parse(&args(&[
            "--memory-preflight=warn",
            "--host-min-free-percent=0",
            "--host-min-swap-free-mb=0",
            "prog",
        ]))
        .expect("parse") else {
            panic!("expected run");
        };
        assert!(run.present.memory_preflight);
        assert_eq!(
            run.requested.host_memory_preflight,
            Some(MemoryPreflight::Warn)
        );
        assert_eq!(run.host_min_free_percent, Some(0));
        assert_eq!(run.host_min_swap_free_mb, Some(0));
        assert!(run.program_args.is_empty());

        let Parsed::Run(run) = parse(&args(&[
            "--memory-preflight=off",
            "--host-min-free-percent=100",
            "--host-min-swap-free-mb=1048576",
            "prog",
        ]))
        .expect("parse") else {
            panic!("expected run");
        };
        assert_eq!(
            run.requested.host_memory_preflight,
            Some(MemoryPreflight::Off)
        );
        assert_eq!(run.host_min_free_percent, Some(100));
        assert_eq!(run.host_min_swap_free_mb, Some(1_048_576));

        // Preflight is parsed only before the program, like every other option.
        let Parsed::Run(run) = parse(&args(&[
            "prog",
            "--memory-preflight",
            "refuse",
            "--host-min-free-percent",
            "100",
        ]))
        .expect("parse") else {
            panic!("expected run");
        };
        assert_eq!(run.requested.host_memory_preflight, None);
        assert_eq!(run.host_min_free_percent, None);
        assert_eq!(
            run.program_args,
            vec![
                OsString::from("--memory-preflight"),
                OsString::from("refuse"),
                OsString::from("--host-min-free-percent"),
                OsString::from("100"),
            ]
        );
    }
}
